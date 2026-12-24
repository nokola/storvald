//! The place an expression names: a variable, a field, an item, what a
//! reference points at.
//!
//! Follows `builder/expr/as_place.rs` of rustc_mir_build (MIT or Apache-2.0).

use hir_def::hir::{BindingId, Expr, ExprId, UnaryOp};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use hir_ty::{Adjust, OverloadedDeref};
use rustc_ast_ir::{Mutability, UintTy};
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use super::names::Meaning;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

/// A place that may start at a variable of the function around a closure:
/// `settle` says where it is.
///
/// Needed because a closure may hold only a part of the variable: which one is
/// known once the whole path is.
#[derive(Clone, Debug)]
pub struct OpenPlace<'db> {
    pub base: Base,
    pub path: SmallVec<[Part<'db>; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Local(LocalId),
    Captured(BindingId),
}

impl<'db> OpenPlace<'db> {
    pub fn of(local: LocalId) -> OpenPlace<'db> {
        OpenPlace { base: Base::Local(local), path: SmallVec::new() }
    }

    pub fn then(mut self, part: Part<'db>) -> OpenPlace<'db> {
        self.path.push(part);
        self
    }
}

/// Whether anything can run between finding a place and using it.
///
/// Needed for `a[i]`: with `Later` the index gets a copy of its own, so that a
/// change of `i` in between does not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Now,
    Later,
}

impl<'db> Builder<'db> {
    /// The place of a whole expression.
    pub fn place(&mut self, expr: Adjusted, when: Use) -> Done<Place<'db>> {
        let open: OpenPlace<'db> = self.open_place(expr, when)?;
        self.settle(&open).ok_or_else(|| self.refuse("a variable its closure does not hold"))
    }

    /// As `place`, and still without an answer where a closure holds none of
    /// it: `let _ = x;` in a closure uses nothing of `x`.
    pub fn open_place(&mut self, expr: Adjusted, when: Use) -> Done<OpenPlace<'db>> {
        self.at(expr.id, |builder| builder.find_open_place(expr, when))
    }

    fn find_open_place(&mut self, expr: Adjusted, when: Use) -> Done<OpenPlace<'db>> {
        if expr.count > 0 {
            return match self.adjustments(expr.id)[expr.count - 1].kind {
                Adjust::Deref(None) => Ok(self.open_place(expr.without_last(), when)?.then(Part::Deref)),
                Adjust::Deref(Some(OverloadedDeref(mutability))) => {
                    self.overloaded_deref(expr.without_last(), mutability)
                }
                Adjust::NeverToAny | Adjust::Borrow(_) | Adjust::Pointer(_) => self.temporary_place(expr),
            };
        }
        match &self.store[expr.id] {
            Expr::Path(path) => match self.meaning(expr.id, path)? {
                Meaning::Variable(id) => Ok(self.variable_place(id)),
                Meaning::Static(id) => {
                    let (address, ty) = self.static_address(id, expr.id);
                    let temp: LocalId = self.set_temp(ty, Value::Use(Operand::Constant(address)));
                    Ok(OpenPlace::of(temp).then(Part::Deref))
                }
                _ => self.temporary_place(expr),
            },
            &Expr::Field { expr: whole, .. } => {
                let field: u32 = self.field_index(expr.id)?;
                let whole = Adjusted::fully(self, whole);
                Ok(self.open_place(whole, when)?.then(Part::Field(field)))
            }
            &Expr::UnaryOp { expr: pointer, op: UnaryOp::Deref } => {
                let pointer = Adjusted::fully(self, pointer);
                match self.infer.method_resolution(expr.id) {
                    None => Ok(self.open_place(pointer, when)?.then(Part::Deref)),
                    Some((id, args)) => {
                        let pointer: Operand<'db> = self.operand(pointer, Use::Now)?;
                        let span: Span = self.span();
                        self.pointed_at_by_call(span, id, args, vec![pointer], self.type_of(expr))
                    }
                }
            }
            &Expr::Index { base, index } => self.index_place(expr, base, index, when),
            _ => self.temporary_place(expr),
        }
    }

    pub fn variable_place(&mut self, id: BindingId) -> OpenPlace<'db> {
        if let Some(&(_, reference)) = self.made.by_reference.iter().rfind(|(variable, _)| *variable == id) {
            return OpenPlace::of(reference).then(Part::Deref);
        }
        match self.made.variables.get(&id) {
            Some(&local) => OpenPlace::of(local),
            None => OpenPlace { base: Base::Captured(id), path: SmallVec::new() },
        }
    }

    /// A value that needs a place: it gets a local, dropped with the other
    /// temporaries around it.
    fn temporary_place(&mut self, expr: Adjusted) -> Done<OpenPlace<'db>> {
        if let Some(open) = self.promoted_place(expr) {
            return Ok(open);
        }
        let ty: Ty<'db> = self.type_of(expr);
        match self.scope_of_temporary(expr.id) {
            Some(scope) if !self.made.is_constant || self.types.needs_drop(ty) => {
                Ok(OpenPlace::of(self.temporary(expr, scope)?))
            }
            _ => {
                let kept: OpenPlace<'db> = self.lasting_memory(ty);
                let place: Place<'db> = self.settle(&kept).expect("starts at a local");
                self.write(&place, expr)?;
                Ok(kept)
            }
        }
    }

    fn field_index(&mut self, expr: ExprId) -> Done<u32> {
        match self.infer.field_resolution(expr) {
            Some(either::Either::Left(field)) => Ok(field.local_id.into_raw().into_u32()),
            Some(either::Either::Right(field)) => Ok(field.index),
            None => Err(self.mistake("a field the type does not have")),
        }
    }

    fn overloaded_deref(&mut self, whole: Adjusted, mutability: Mutability) -> Done<OpenPlace<'db>> {
        let held: Ty<'db> = self.type_of(whole);
        let target: Ty<'db> = self.adjustments(whole.id)[whole.count].target.as_ref();
        let place: Place<'db> = self.place(whole, Use::Now)?;
        let reference: LocalId = self.set_temp(self.types.reference(held, mutability), Value::Address(place));
        self.deref_call(Operand::Move(Place::of(reference)), held, target, mutability)
    }

    /// Where `Deref::deref` of a reference to a `held` points.
    pub fn deref_call(
        &mut self,
        reference: Operand<'db>,
        held: Ty<'db>,
        target: Ty<'db>,
        mutability: Mutability,
    ) -> Done<OpenPlace<'db>> {
        let lang_items = self.types.interner().lang_items();
        let id = match mutability {
            Mutability::Not => lang_items.Deref_deref,
            Mutability::Mut => lang_items.DerefMut_deref_mut,
        };
        let Some(id) = id else { return Err(self.refuse("a program without `core`")) };
        let args: GenericArgs<'db> = GenericArgs::new_from_slice(&[held.into()]);
        let span: Span = self.span();
        self.pointed_at_by_call(span, id, args, vec![reference], target)
    }

    /// Calls a function that gives a reference, and goes on where it points:
    /// `Deref::deref`, `Index::index` and their `Mut` ones.
    fn pointed_at_by_call(
        &mut self,
        span: Span,
        id: hir_def::FunctionId,
        args: GenericArgs<'db>,
        operands: Vec<Operand<'db>>,
        target: Ty<'db>,
    ) -> Done<OpenPlace<'db>> {
        let lang_items = self.types.interner().lang_items();
        let is_mut: bool = [lang_items.DerefMut_deref_mut, lang_items.IndexMut_index_mut].contains(&Some(id));
        let mutability: Mutability = if is_mut { Mutability::Mut } else { Mutability::Not };
        let to: LocalId = self.new_temp(self.types.reference(target, mutability));
        self.call_at(span, Callee::Function { id, args }, operands, Place::of(to));
        Ok(OpenPlace::of(to).then(Part::Deref))
    }

    fn index_place(&mut self, expr: Adjusted, base: ExprId, index: ExprId, when: Use) -> Done<OpenPlace<'db>> {
        let index = Adjusted::fully(self, index);
        if let Some(base) = self.builtin_index(base, index) {
            // The base stays in use while the index is worked out.
            let base_use: Use = if self.is_quiet(index)? { when } else { Use::Later };
            let base: OpenPlace<'db> = self.open_place(base, base_use)?;
            let at: LocalId = match self.variable(index)? {
                Some(id) if when == Use::Now && self.made.variables.contains_key(&id) && self.made.by_reference.is_empty() => {
                    self.made.variables[&id]
                }
                _ => self.temporary(index, self.top_scope())?,
            };
            let span: Span = self.spans.of_expr(expr.id);
            self.made.indexes.insert(at, span);
            return Ok(base.then(Part::Index(at)));
        }
        let Some((id, args)) = self.infer.method_resolution(expr.id) else {
            return Err(self.mistake("an index the type does not take"));
        };
        let base = Adjusted::fully(self, base);
        let operands: Vec<Operand<'db>> = self.operands(&[base, index])?;
        let span: Span = self.spans.of_name(expr.id);
        self.pointed_at_by_call(span, id, args, operands, self.type_of(expr))
    }

    /// The array or slice of an index that needs no call, without the `&` that
    /// rust-analyzer adds for one.
    pub fn builtin_index(&self, base: ExprId, index: Adjusted) -> Option<Adjusted> {
        if !matches!(self.type_of(index).kind(), TyKind::Uint(UintTy::Usize)) {
            return None;
        }
        let mut base: Adjusted = Adjusted::fully(self, base);
        while base.count > 0
            && !matches!(self.adjustments(base.id)[base.count - 1].kind, Adjust::Deref(_) | Adjust::NeverToAny)
        {
            base = base.without_last();
        }
        matches!(self.types.normalize(self.type_of(base)).kind(), TyKind::Array(..) | TyKind::Slice(_)).then_some(base)
    }
}
