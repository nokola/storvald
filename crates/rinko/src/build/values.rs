//! What an operator, a call or a `Set` takes: a constant, a place to read, or
//! a value worked out first.
//!
//! Follows `builder/expr/as_operand.rs`, `as_temp.rs` and `as_rvalue.rs` of
//! rustc_mir_build (MIT or Apache-2.0).

use hir_def::hir::{Array, Expr, ExprId, UnaryOp};
use hir_ty::next_solver::{Ty, TyKind};
use hir_ty::{Adjust, PointerCast};
use rustc_type_ir::inherent::IntoKind;

use super::names::Meaning;
use super::places::Use;
use super::scopes::ScopeIndex;
use super::types::is_scalar;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// Reads a place: a copy where the type is `Copy`, else what is in it
    /// moves out.
    pub fn consume(&mut self, place: Place<'db>, ty: Ty<'db>) -> Operand<'db> {
        if self.types.is_copy(ty) {
            return Operand::Copy(place);
        }
        if self.types.needs_drop(ty) && !self.made.moved.contains(&place) {
            self.made.moved.push(place.clone());
        }
        Operand::Move(place)
    }

    /// An expression's value for an operator or a call. With `Use::Later`
    /// something else runs before it is used, so it gets a local of its own
    /// unless it can't change.
    pub fn operand(&mut self, expr: Adjusted, when: Use) -> Done<Operand<'db>> {
        self.at(expr.id, |builder| {
            if let Some(constant) = builder.constant_operand(expr)? {
                return Ok(Operand::Constant(constant));
            }
            let ty: Ty<'db> = builder.type_of(expr);
            if builder.is_place(expr)? && (when == Use::Now || !builder.types.is_sized(ty)) {
                let place: Place<'db> = builder.place(expr, Use::Now)?;
                // A step of its own: two indexes in one step have one place in
                // the source.
                let can_panic: bool = place.path.iter().any(|part| matches!(part, Part::Index(_)));
                let value: Operand<'db> = builder.consume(place, ty);
                return Ok(match can_panic && is_scalar(ty) {
                    true => Operand::Copy(Place::of(builder.set_temp(ty, Value::Use(value)))),
                    false => value,
                });
            }
            let temp: LocalId = builder.temporary(expr, builder.top_scope())?;
            Ok(builder.consume(Place::of(temp), ty))
        })
    }

    /// The operands of one call or one value, worked out from left to right.
    pub fn operands(&mut self, exprs: &[Adjusted]) -> Done<Vec<Operand<'db>>> {
        self.operands_before(exprs, None)
    }

    /// The same, with one more expression worked out after them, by the
    /// caller.
    pub fn operands_before(&mut self, exprs: &[Adjusted], last: Option<Adjusted>) -> Done<Vec<Operand<'db>>> {
        // From the last one back: up to where nothing after it changes a
        // place, so that it can be read when it is used.
        let mut quiet_from: usize = exprs.len();
        if let Some(last) = last
            && !self.is_quiet(last)?
        {
            quiet_from += 1;
        }
        while quiet_from > 0 && quiet_from <= exprs.len() && self.is_quiet(exprs[quiet_from - 1])? {
            quiet_from -= 1;
        }
        let mut operands: Vec<Operand<'db>> = Vec::with_capacity(exprs.len());
        for (index, &expr) in exprs.iter().enumerate() {
            let when: Use = if index + 1 >= quiet_from { Use::Now } else { Use::Later };
            operands.push(self.operand(expr, when)?);
        }
        Ok(operands)
    }

    /// Puts an expression's value into a new local, dropped at the end of
    /// `scope`.
    pub fn temporary(&mut self, expr: Adjusted, scope: ScopeIndex) -> Done<LocalId> {
        let known: Option<LocalId> = self.made.guard_temporaries.get(&expr).copied();
        let temp: LocalId = known.unwrap_or_else(|| self.new_temp(self.type_of(expr)));
        if self.made.guard_scope == Some(scope) {
            self.made.guard_temporaries.insert(expr, temp);
        }
        self.write(&Place::of(temp), expr)?;
        self.drop_at_end_of(Some(scope), temp);
        Ok(temp)
    }

    /// Whether working it out changes nothing, runs nothing that can and
    /// always gets to its end: a constant, a variable, a field of one, and a
    /// reference to one.
    pub fn is_quiet(&mut self, expr: Adjusted) -> Done<bool> {
        if expr.count > 0 {
            return match self.adjustments(expr.id)[expr.count - 1].kind {
                Adjust::Deref(None) | Adjust::Borrow(_) => self.is_quiet(expr.without_last()),
                _ => Ok(false),
            };
        }
        match &self.store[expr.id] {
            Expr::Literal(_) | Expr::Path(_) => Ok(true),
            &Expr::Ref { expr, .. } | &Expr::Field { expr, .. } => self.is_quiet(Adjusted::fully(self, expr)),
            &Expr::UnaryOp { expr: inner, op: UnaryOp::Deref } if self.infer.method_resolution(expr.id).is_none() => {
                self.is_quiet(Adjusted::fully(self, inner))
            }
            _ => Ok(false),
        }
    }

    /// Whether an expression names a place and does not make a value.
    pub fn is_place(&mut self, expr: Adjusted) -> Done<bool> {
        if expr.count > 0 {
            return Ok(matches!(self.adjustments(expr.id)[expr.count - 1].kind, Adjust::Deref(_)));
        }
        Ok(match &self.store[expr.id] {
            Expr::Field { .. } | Expr::Index { .. } | Expr::UnaryOp { op: UnaryOp::Deref, .. } => true,
            Expr::Path(path) => {
                matches!(self.meaning(expr.id, path)?, Meaning::Variable(_) | Meaning::Static(_))
            }
            _ => false,
        })
    }

    /// An expression that is a constant by itself. `None` for one whose type
    /// has something to drop: it needs a place to be dropped from.
    fn constant_operand(&mut self, expr: Adjusted) -> Done<Option<Constant<'db>>> {
        if expr.count > 0 {
            return Ok(None);
        }
        let constant: Option<Constant<'db>> = self.plain_constant(expr.id)?;
        Ok(constant.filter(|_| !self.types.needs_drop(self.type_of(expr))))
    }

    /// The constant that an expression is, without its adjustments.
    pub fn plain_constant(&mut self, expr: ExprId) -> Done<Option<Constant<'db>>> {
        let ty: Ty<'db> = self.infer.expr_ty(expr);
        Ok(match &self.store[expr] {
            Expr::Literal(literal) => {
                let given: Option<Constant<'db>> = self.given_by_macro(expr, literal, ty);
                Some(given.unwrap_or_else(|| self.literal(literal, ty, false)))
            }
            &Expr::UnaryOp { expr: number, op: UnaryOp::Neg } if self.adjustments(number).is_empty() => {
                match &self.store[number] {
                    Expr::Literal(literal) => Some(self.literal(literal, ty, true)),
                    _ => None,
                }
            }
            Expr::Path(path) => match self.meaning(expr, path)? {
                Meaning::Constant(id, args) => Some(self.named_constant(ConstBody::Const(id), args, ty)),
                Meaning::ConstParam(id) => Some(self.const_param(id)),
                Meaning::Function => Some(Constant::NoBytes(ty)),
                Meaning::Unit(hir_def::VariantId::StructId(_)) => Some(Constant::NoBytes(ty)),
                Meaning::Unit(_) | Meaning::Variable(_) | Meaning::Static(_) => None,
            },
            Expr::Tuple { exprs } if exprs.is_empty() => Some(Constant::NoBytes(ty)),
            _ => None,
        })
    }

    /// What `Builder::write` sets a place to, for expressions that are one
    /// operation on their parts. `None`: it is of another kind.
    pub fn simple_value(&mut self, expr: Adjusted) -> Done<Option<Value<'db>>> {
        if expr.count > 0 {
            let Adjust::Pointer(cast) = self.adjustments(expr.id)[expr.count - 1].kind else { return Ok(None) };
            let from: Operand<'db> = self.operand(expr.without_last(), Use::Now)?;
            return Ok(Some(Value::Cast { how: how_to_cast(cast), from, to: self.type_of(expr) }));
        }
        if let Some(constant) = self.plain_constant(expr.id)? {
            return Ok(Some(Value::Use(Operand::Constant(constant))));
        }
        let ty: Ty<'db> = self.type_of(expr);
        Ok(match &self.store[expr.id] {
            &Expr::UnaryOp { expr: inner, op } if op != UnaryOp::Deref => self.unary(expr.id, op, inner)?,
            &Expr::BinaryOp { lhs, rhs, op: Some(op) } => self.binary(op, lhs, rhs)?,
            &Expr::Cast { expr: from, .. } => Some(self.cast(from, ty)?),
            Expr::Closure { .. } => Some(self.closure_value(expr.id)?),
            Expr::Tuple { exprs } => {
                let fields: Vec<Operand<'db>> = self.parts(exprs)?;
                Some(Value::Aggregate { of: Aggregate::Tuple(ty), fields })
            }
            Expr::Array(Array::ElementList { elements }) => {
                let fields: Vec<Operand<'db>> = self.parts(elements)?;
                Some(Value::Aggregate { of: Aggregate::Array(ty), fields })
            }
            &Expr::Array(Array::Repeat { initializer, .. }) => Some(self.repeat(initializer, ty)?),
            _ => None,
        })
    }

    pub fn parts(&mut self, exprs: &[ExprId]) -> Done<Vec<Operand<'db>>> {
        let exprs: Vec<Adjusted> = exprs.iter().map(|&expr| Adjusted::fully(self, expr)).collect();
        self.operands(&exprs)
    }

    /// `[item; count]`.
    fn repeat(&mut self, item: ExprId, ty: Ty<'db>) -> Done<Value<'db>> {
        let TyKind::Array(_, count) = self.types.normalize(ty).kind() else {
            return Err(self.mistake("`[…; n]` that is no array"));
        };
        let item = Adjusted::fully(self, item);
        // A constant is worked out anew for each item, one that is dropped too.
        if item.count == 0
            && let Some(constant) = self.plain_constant(item.id)?
        {
            return Ok(Value::Repeat { item: Operand::Constant(constant), count });
        }
        let item_ty: Ty<'db> = self.type_of(item);
        let value: Operand<'db> = self.operand(item, Use::Now)?;
        // Nothing takes the item of an array without any: it is dropped here.
        if let Operand::Move(place) = &value
            && hir_ty::consteval::try_const_usize(self.db, count) == Some(0)
            && self.types.needs_drop(item_ty)
        {
            self.drop_then_go_on(place.clone());
            return Ok(Value::Aggregate { of: Aggregate::Array(ty), fields: Vec::new() });
        }
        Ok(Value::Repeat { item: value, count })
    }

    pub fn is_never(&self, expr: Adjusted) -> bool {
        self.type_of(expr).is_never()
    }
}

fn how_to_cast(cast: PointerCast) -> Cast {
    match cast {
        PointerCast::ReifyFnPointer | PointerCast::ClosureFnPointer(_) => Cast::FunctionPointer,
        PointerCast::UnsafeFnPointer | PointerCast::MutToConstPointer | PointerCast::ArrayToPointer => Cast::Pointer,
        PointerCast::Unsize => Cast::Unsize,
    }
}
