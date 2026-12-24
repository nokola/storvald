//! Borrowed constant expressions. The `[1, 2, 3]` of `&[1, 2, 3]` lives as
//! long as the program, even in a function: it is made once, apart, and the
//! `&` is its address.
//!
//! Follows `promote_consts.rs` of rustc_mir_transform and `qualifs.rs` of
//! rustc_const_eval (MIT or Apache-2.0).

use hir_def::expr_store::path::Path;
use hir_def::hir::{ArithOp, Array, BinaryOp as WrittenOp, BindingAnnotation, ClosureKind, Expr, ExprId, LogicOp, PatId, RecordSpread, UnaryOp};
use hir_def::type_ref::Rawness;
use hir_def::signatures::{FnFlags, FunctionSignature};
use hir_def::src::HasSource;
use hir_def::{AdtId, CallableDefId, ConstId, DefWithBodyId, HasModule, ItemContainerId, Lookup, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use hir_ty::{Adjust, AutoBorrow};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};
use syntax::ast::{AstNode as _, HasAttrs as _};

use super::names::Meaning;
use super::places::OpenPlace;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

/// Why a value can't be made once and then be shared by everyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Obstacle {
    /// It has to be dropped.
    Drop,
    /// It can change behind a `&`.
    Cell,
}

impl<'db> Builder<'db> {
    /// Of a `&place`: when the value the place is in is a constant expression,
    /// makes it apart, and `promoted_place` knows it from then on. Gives its
    /// number in `Built::promoted` if the place is all of it.
    pub fn promote(&mut self, place: Adjusted, mutability: Mutability) -> Done<Option<u32>> {
        let Some(value) = self.borrowed_value(place)? else { return Ok(None) };
        if !self.promoted_exprs.contains_key(&value) {
            let can_be: bool = self.is_constant_to_borrow(value, mutability)?
                && !self.has_obstacle(value, Obstacle::Drop)?;
            if !can_be {
                return Ok(None);
            }
            let index: u32 = self.add_promoted(value)?;
            self.promoted_exprs.insert(value, index);
        }
        Ok((value == place).then(|| self.promoted_exprs[&value]))
    }

    /// As `promote`, of a value that these patterns take apart: a `ref` in one
    /// is a `&`.
    pub fn promote_for(&mut self, value: Adjusted, patterns: impl Iterator<Item = PatId> + Clone) -> Done<()> {
        let any = |which| patterns.clone().any(|pat| self.says_ref(pat, &[which]));
        if any(BindingAnnotation::Ref) && !any(BindingAnnotation::RefMut) {
            self.promote(value, Mutability::Not)?;
        }
        Ok(())
    }

    /// Where the value of an expression is that `promote` made apart.
    pub fn promoted_place(&mut self, expr: Adjusted) -> Option<OpenPlace<'db>> {
        let index: u32 = *self.promoted_exprs.get(&expr)?;
        Some(self.promoted_memory(index, self.type_of(expr), Mutability::Not))
    }

    /// The expression that makes the value a place is in: `[1, 2]` in
    /// `[1, 2][i]`. `None`: the place is in a variable, or behind a pointer.
    fn borrowed_value(&mut self, place: Adjusted) -> Done<Option<Adjusted>> {
        if place.count > 0 {
            let is_value: bool = !matches!(self.adjustments(place.id)[place.count - 1].kind, Adjust::Deref(_));
            return Ok(is_value.then_some(place));
        }
        match self.store[place.id] {
            Expr::Field { expr: whole, .. } => self.borrowed_value(Adjusted::fully(self, whole)),
            Expr::Index { base, index } => match self.builtin_index(base, Adjusted::fully(self, index)) {
                Some(base) => self.borrowed_value(base),
                None => Ok(None),
            },
            _ => Ok((!self.is_place(place)?).then_some(place)),
        }
    }

    /// Whether `&value` can be a constant.
    fn is_constant_to_borrow(&mut self, value: Adjusted, mutability: Mutability) -> Done<bool> {
        if mutability == Mutability::Mut {
            // Nobody can change what has no bytes.
            return Ok(match &self.store[value.id] {
                Expr::Array(Array::ElementList { elements }) => value.count == 0 && elements.is_empty(),
                _ => false,
            });
        }
        Ok(self.is_constant(value)? && !self.has_obstacle(value, Obstacle::Cell)?)
    }

    /// Whether an expression gives the same value each time, runs no function
    /// that `core` does not name for it, and can't fail.
    fn is_constant(&mut self, expr: Adjusted) -> Done<bool> {
        if expr.count > 0 {
            let inner: Adjusted = expr.without_last();
            return match self.adjustments(expr.id)[expr.count - 1].kind {
                Adjust::Pointer(_) => self.is_constant(inner),
                Adjust::Borrow(AutoBorrow::Ref(mutability)) => self.is_constant_reference(inner, mutability.into()),
                Adjust::Borrow(AutoBorrow::RawPtr(_)) | Adjust::Deref(_) | Adjust::NeverToAny => Ok(false),
            };
        }
        match &self.store[expr.id] {
            Expr::Literal(_) | Expr::Const(_) => Ok(true),
            Expr::Path(path) => {
                Ok(!matches!(self.meaning(expr.id, path)?, Meaning::Variable(_) | Meaning::Static(_)))
            }
            Expr::Block { statements, tail: Some(tail), label: None, .. } if statements.is_empty() => {
                self.is_constant(Adjusted::fully(self, *tail))
            }
            Expr::Tuple { exprs: parts } | Expr::Array(Array::ElementList { elements: parts }) => {
                self.are_constant(parts.iter().copied())
            }
            &Expr::Array(Array::Repeat { initializer, .. }) => self.is_constant(Adjusted::fully(self, initializer)),
            Expr::RecordLit { fields, spread, .. } => Ok(match *spread {
                RecordSpread::None => true,
                RecordSpread::Expr(rest) => self.is_constant(Adjusted::fully(self, rest))?,
                RecordSpread::FieldDefaults => false,
            } && self.are_constant(fields.iter().map(|field| field.expr))?),
            Expr::Call { callee, args } => {
                let is_constant: bool = self.are_constant(args.iter().copied())?;
                Ok(is_constant && (self.is_constructor(*callee) || self.is_promotable(*callee)))
            }
            &Expr::Field { expr: whole, .. } => {
                let whole = Adjusted::fully(self, whole);
                let is_union: bool = matches!(
                    self.types.normalize(self.type_of(whole)).kind(),
                    TyKind::Adt(def, _) if matches!(def.def_id(), AdtId::UnionId(_))
                );
                Ok(!is_union && self.is_constant(whole)?)
            }
            &Expr::UnaryOp { expr: inner, op: UnaryOp::Neg | UnaryOp::Not }
                if self.infer.method_resolution(expr.id).is_none() || self.is_number(inner) =>
            {
                self.is_constant(Adjusted::fully(self, inner))
            }
            &Expr::BinaryOp { lhs, rhs, op: Some(op) } => self.is_constant_operation(op, lhs, rhs),
            &Expr::Cast { expr: from, .. } => {
                let is_number: bool = self.is_number(from) || self.infer.coercion_casts.contains(&from);
                Ok(is_number && self.is_constant(Adjusted::fully(self, from))?)
            }
            &Expr::Ref { expr: inner, rawness: Rawness::Ref, mutability } => {
                let mutability: Mutability = match mutability {
                    hir_def::type_ref::Mutability::Shared => Mutability::Not,
                    hir_def::type_ref::Mutability::Mut => Mutability::Mut,
                };
                self.is_constant_reference(Adjusted::fully(self, inner), mutability)
            }
            Expr::Closure { closure_kind: ClosureKind::Closure, .. } => Ok(self.captured(expr.id).next().is_none()),
            _ => Ok(false),
        }
    }

    /// Whether a call of this function is a constant expression too. `core`
    /// says so for a few: `size_of`, `RangeInclusive::new`.
    fn is_promotable(&self, callee: ExprId) -> bool {
        let TyKind::FnDef(id, _) = self.type_of(Adjusted::plain(callee)).kind() else { return false };
        let CallableDefId::FunctionId(id) = id.0 else { return false };
        id.krate(self.db).data(self.db).origin.is_lang()
            && FunctionSignature::of(self.db, id).flags.contains(FnFlags::CONST)
            && id.lookup(self.db).source(self.db).value.attrs().any(|attr| attr.syntax().text() == "#[rustc_promotable]")
    }

    fn are_constant(&mut self, exprs: impl Iterator<Item = ExprId>) -> Done<bool> {
        for expr in exprs {
            if !self.is_constant(Adjusted::fully(self, expr))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn is_number(&self, expr: ExprId) -> bool {
        let ty: Ty<'db> = self.type_of(Adjusted::fully(self, expr));
        matches!(ty.kind(), TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_))
    }

    fn is_constant_operation(&mut self, op: WrittenOp, left: ExprId, right: ExprId) -> Done<bool> {
        let Some((left, right)) = self.builtin_sides(left, right) else { return Ok(false) };
        if !self.is_number(left.id) {
            return Ok(false);
        }
        let can_fail: bool = match op {
            WrittenOp::LogicOp(LogicOp::And | LogicOp::Or) | WrittenOp::Assignment { .. } => return Ok(false),
            WrittenOp::ArithOp(ArithOp::Div | ArithOp::Rem) if !self.type_of(right).is_floating_point() => {
                // Fails by 0, and the smallest number by -1.
                let ty: Ty<'db> = self.type_of(right);
                match self.plain_constant(right.id)? {
                    Some(Constant::Bits { bits, .. }) => bits == 0 || bits == self.types.cut(u128::MAX, ty),
                    _ => true,
                }
            }
            WrittenOp::ArithOp(_) | WrittenOp::CmpOp(_) => false,
        };
        Ok(!can_fail && self.is_constant(left)? && self.is_constant(right)?)
    }

    /// Whether `&place` inside of a constant expression is one.
    fn is_constant_reference(&mut self, place: Adjusted, mutability: Mutability) -> Done<bool> {
        // `&*x` is `x` again.
        if place.count > 0 {
            if let Adjust::Deref(None) = self.adjustments(place.id)[place.count - 1].kind {
                let inner: Adjusted = place.without_last();
                return Ok(self.type_of(inner).is_ref() && self.is_constant(inner)?);
            }
        } else if let Expr::UnaryOp { expr: inner, op: UnaryOp::Deref } = self.store[place.id] {
            let inner = Adjusted::fully(self, inner);
            let is_builtin: bool = self.infer.method_resolution(place.id).is_none();
            return Ok(is_builtin && self.type_of(inner).is_ref() && self.is_constant(inner)?);
        }
        match self.borrowed_value(place)? {
            Some(value) if value == place => self.is_constant_to_borrow(value, mutability),
            _ => Ok(false),
        }
    }

    /// Whether something in the value of a constant expression is in the way.
    ///
    /// Looks at the value, not only at its type: `None::<String>` has nothing
    /// to drop.
    fn has_obstacle(&mut self, expr: Adjusted, obstacle: Obstacle) -> Done<bool> {
        let ty: Ty<'db> = self.type_of(expr);
        let can_have: bool = match obstacle {
            Obstacle::Drop => self.types.needs_drop(ty),
            Obstacle::Cell => self.types.has_cell(ty),
        };
        if !can_have || expr.count > 0 {
            return Ok(can_have);
        }
        if let TyKind::Adt(def, _) = self.types.normalize(ty).kind()
            && self.is_obstacle(def.def_id(), obstacle)
        {
            return Ok(true);
        }
        let mut parts: Vec<ExprId> = Vec::new();
        match &self.store[expr.id] {
            Expr::Block { tail: Some(tail), .. } => parts.push(*tail),
            Expr::Const(inner) | Expr::Array(Array::Repeat { initializer: inner, .. }) => parts.push(*inner),
            Expr::Tuple { exprs } | Expr::Array(Array::ElementList { elements: exprs }) => parts.extend(exprs),
            Expr::RecordLit { fields, spread: RecordSpread::None, .. } => {
                parts.extend(fields.iter().map(|field| field.expr));
            }
            Expr::Call { callee, args } if self.is_constructor(*callee) => parts.extend(args),
            Expr::Path(path) => return self.name_has_obstacle(expr.id, path, obstacle),
            _ => return Ok(true),
        }
        for part in parts {
            if self.has_obstacle(Adjusted::fully(self, part), obstacle)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_obstacle(&self, adt: AdtId, obstacle: Obstacle) -> bool {
        match obstacle {
            Obstacle::Drop => self.types.has_own_drop(adt),
            Obstacle::Cell => {
                let cell = self.types.interner().lang_items().UnsafeCell;
                matches!(adt, AdtId::StructId(id) if Some(id) == cell)
            }
        }
    }

    fn name_has_obstacle(&mut self, expr: ExprId, path: &Path, obstacle: Obstacle) -> Done<bool> {
        match self.meaning(expr, path)? {
            Meaning::Constant(id, _) => constant_has_obstacle(self, id, obstacle),
            Meaning::Unit(VariantId::EnumVariantId(_)) => Ok(false),
            _ => Ok(true),
        }
    }
}

/// Looks at how the constant itself is written. Each `impl` has its own for a
/// trait's: any of them can have anything.
fn constant_has_obstacle(builder: &Builder<'_>, id: ConstId, obstacle: Obstacle) -> Done<bool> {
    if let ItemContainerId::TraitId(_) = id.lookup(builder.db).container {
        return Ok(true);
    }
    let owner = DefWithBodyId::from(id).into();
    let mut inside: Builder<'_> = Builder::new(builder.db, owner);
    let root = Adjusted::fully(&inside, inside.here);
    inside.has_obstacle(root, obstacle)
}
