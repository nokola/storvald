//! Puts the value of an expression into a place.
//!
//! Follows `builder/expr/into.rs` of rustc_mir_build (MIT or Apache-2.0).

use hir_def::VariantId;
use hir_def::hir::{Array, BinaryOp, Expr, ExprId, LogicOp, RecordLitField, RecordSpread, UnaryOp};
use hir_ty::Adjust;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::places::{OpenPlace, Use};
use super::scopes::{Leave, ScopeIndex};
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// Writes the value of `expr` into `to`, which holds nothing yet.
    pub fn write(&mut self, to: &Place<'db>, expr: Adjusted) -> Done<()> {
        self.at(expr.id, |builder| match expr.count {
            0 => builder.write_plain(to, expr.id),
            _ if matches!(builder.store[expr.id], Expr::IncludeBytes) => builder.write_included_as(to, expr),
            count => builder.write_adjusted(to, expr, &builder.adjustments(expr.id)[count - 1].kind),
        })
    }

    fn write_adjusted(&mut self, to: &Place<'db>, expr: Adjusted, last: &Adjust) -> Done<()> {
        match last {
            Adjust::NeverToAny if self.is_never(expr) => self.write(to, expr.without_last()),
            Adjust::NeverToAny => self.run_to_its_end(expr.without_last()),
            Adjust::Deref(_) => self.write_place(to, expr),
            Adjust::Borrow(_) => self.write_address(to, expr.without_last(), self.type_of(expr)),
            Adjust::Pointer(_) => self.write_simple(to, expr),
        }
    }

    /// Runs an expression of type `!`: nothing comes after it.
    fn run_to_its_end(&mut self, expr: Adjusted) -> Done<()> {
        let nowhere: LocalId = self.new_temp(self.type_of(expr));
        self.write(&Place::of(nowhere), expr)?;
        if !self.is_dead() {
            self.end(End::Unreachable { why: None });
            self.stop();
        }
        Ok(())
    }

    fn write_plain(&mut self, to: &Place<'db>, id: ExprId) -> Done<()> {
        let expr = Adjusted::plain(id);
        match &self.store[id] {
            Expr::Block { statements, tail, label: Some(label), .. } => {
                self.in_breakable(Some(*label), false, to.clone(), |builder| builder.block(to, id, statements, *tail))
            }
            Expr::Block { statements, tail, label: None, .. } => self.block(to, id, statements, *tail),
            &Expr::If { condition, then_branch, else_branch } => {
                self.write_if(to, id, condition, then_branch, else_branch)
            }
            Expr::Match { expr: value, arms } => self.write_match(to, id, *value, arms),
            &Expr::Loop { body, label, .. } => self.write_loop(to, body, label),
            Expr::Call { callee, args } => self.in_scope(|builder| builder.call_of(to, id, *callee, args)),
            Expr::MethodCall { receiver, args, .. } => {
                let args: Vec<ExprId> = std::iter::once(*receiver).chain(args.iter().copied()).collect();
                self.in_scope(|builder| builder.call_method(to, id, &args))
            }
            &Expr::BinaryOp { op: Some(BinaryOp::LogicOp(op)), lhs, rhs } => self.write_logic(to, op, lhs, rhs),
            &Expr::BinaryOp { op: Some(BinaryOp::Assignment { op: Some(op) }), lhs, rhs } => {
                match self.builtin_sides(lhs, rhs) {
                    Some((left, right)) => self.in_scope(|builder| builder.assign_operation(op, left, right)),
                    None => self.in_scope(|builder| builder.call_method(to, id, &[lhs, rhs])),
                }
            }
            &Expr::Assignment { target, value } => self.assign(target, value),
            &Expr::Ref { expr: inner, .. } => self.write_address(to, Adjusted::fully(self, inner), self.type_of(expr)),
            &Expr::Break { expr, label } => {
                self.leave(Leave::Break(label), expr.map(|expr| Adjusted::fully(self, expr)))
            }
            &Expr::Continue { label } => self.leave(Leave::Continue(label), None),
            &Expr::Return { expr } => self.leave(Leave::Return, expr.map(|expr| Adjusted::fully(self, expr))),
            Expr::RecordLit { fields, spread, .. } => self.in_scope(|builder| builder.construct_by_name(to, id, fields, *spread)),
            &Expr::Const(inner) => self.write_const_block(to, inner),
            Expr::Let { .. } => Err(self.mistake("`let` outside of a condition")),
            Expr::OffsetOf(of) => self.write_offset(to, of),
            Expr::IncludeBytes => self.write_included(to, id),
            Expr::Missing => Err(self.mistake("something is missing here")),
            Expr::Underscore => Err(self.mistake("`_` where a value belongs")),
            Expr::InlineAsm(_) => Err(self.refuse("inline assembly")),
            Expr::Become { .. } => Err(self.refuse("`become`")),
            Expr::Yield { .. } => Err(self.refuse("`yield`")),
            Expr::Yeet { .. } => Err(self.refuse("`do yeet`")),
            &Expr::Await { expr } => self.write_await(to, expr),
            Expr::Field { .. } | Expr::Index { .. } | Expr::UnaryOp { op: UnaryOp::Deref, .. } => {
                self.write_place(to, expr)
            }
            Expr::Path(_)
            | Expr::Literal(_)
            | Expr::UnaryOp { .. }
            | Expr::BinaryOp { .. }
            | Expr::Cast { .. }
            | Expr::Closure { .. }
            | Expr::Tuple { .. }
            | Expr::Array(Array::ElementList { .. } | Array::Repeat { .. }) => self.write_simple(to, expr),
        }
    }

    /// An operation on parts, a constant, or what a place holds.
    fn write_simple(&mut self, to: &Place<'db>, expr: Adjusted) -> Done<()> {
        if self.is_place(expr)? {
            return self.write_place(to, expr);
        }
        self.in_scope(|builder| {
            if let Some(value) = builder.simple_value(expr)? {
                builder.set_moving(to, value);
                return Ok(());
            }
            let ty: Ty<'db> = builder.type_of(expr);
            match builder.store[expr.id] {
                // The only constant that is not one operand.
                Expr::Path(_) if let Some(VariantId::EnumVariantId(id)) = builder.unit_variant(expr.id)? => {
                    let of = Aggregate::Adt { variant: id.into(), ty };
                    builder.set(to.clone(), Value::Aggregate { of, fields: Vec::new() });
                    Ok(())
                }
                Expr::UnaryOp { expr: inner, .. } => builder.call_method(to, expr.id, &[inner]),
                Expr::BinaryOp { lhs, rhs, .. } => builder.call_method(to, expr.id, &[lhs, rhs]),
                _ => Err(builder.refuse("an expression of a kind it does not know")),
            }
        })
    }

    fn unit_variant(&mut self, expr: ExprId) -> Done<Option<VariantId>> {
        let Expr::Path(path) = &self.store[expr] else { return Ok(None) };
        Ok(match self.meaning(expr, path)? {
            super::names::Meaning::Unit(variant) => Some(variant),
            _ => None,
        })
    }

    fn write_place(&mut self, to: &Place<'db>, expr: Adjusted) -> Done<()> {
        let from: Place<'db> = self.place(expr, Use::Now)?;
        let value: Operand<'db> = self.consume(from, self.type_of(expr));
        self.set(to.clone(), Value::Use(value));
        Ok(())
    }

    /// `&inner`, of type `ty`.
    fn write_address(&mut self, to: &Place<'db>, inner: Adjusted, ty: Ty<'db>) -> Done<()> {
        if let TyKind::Ref(_, _, mutability) = ty.kind()
            && let Some(index) = self.promote(inner, mutability)?
        {
            self.set(to.clone(), Value::Use(Operand::Constant(Constant::Promoted { index, ty })));
            return Ok(());
        }
        if let Some(reference) = self.fresh_reference(inner, ty)? {
            return self.write(to, reference);
        }
        let place: Place<'db> = self.place(inner, Use::Now)?;
        self.set(to.clone(), Value::Address(place));
        Ok(())
    }

    /// `&*x` is `x` again, where `x` is a reference that was made for it:
    /// what a call gave, or an `&y`. Rust adds many of these.
    fn fresh_reference(&mut self, place: Adjusted, ty: Ty<'db>) -> Done<Option<Adjusted>> {
        if place.count == 0 || !matches!(self.adjustments(place.id)[place.count - 1].kind, Adjust::Deref(None)) {
            return Ok(None);
        }
        let reference: Adjusted = place.without_last();
        let is_same: bool = match (self.type_of(reference).kind(), ty.kind()) {
            (TyKind::Ref(_, _, has), TyKind::Ref(_, _, wants)) => has == wants,
            _ => false,
        };
        Ok((is_same && !self.is_place(reference)?).then_some(reference))
    }

    fn write_if(
        &mut self,
        to: &Place<'db>,
        expr: ExprId,
        condition: ExprId,
        then_branch: ExprId,
        else_branch: Option<ExprId>,
    ) -> Done<()> {
        let outside: ScopeIndex = self.top_scope();
        // From edition 2024 on what an `if let` borrows is dropped before the
        // `else`, and before that at the end of the statement.
        let ends_with_then: bool = self.spans.edition(expr) >= span::Edition::Edition2024;
        let not_met: BlockId = self.in_condition(outside, |builder| {
            builder.in_scope(|builder| {
                let scope: ScopeIndex = builder.top_scope();
                let temporaries = builder.made.scopes.temporaries;
                if ends_with_then {
                    builder.made.scopes.temporaries = Some(scope);
                }
                builder.with_variables_in(Some(scope), |builder| {
                    builder.condition_term(condition)?;
                    let then_branch = Adjusted::fully(builder, then_branch);
                    builder.in_temporary_scope(|builder| builder.write(to, then_branch))
                })?;
                builder.made.scopes.temporaries = temporaries;
                Ok(())
            })
        })?;
        let met: BlockId = self.made.current;
        self.start(not_met);
        if let Some(other) = else_branch {
            let other = Adjusted::fully(self, other);
            self.in_temporary_scope(|builder| builder.write(to, other))?;
        }
        self.join(met);
        Ok(())
    }

    /// Goes on where the current block and `other` meet.
    pub fn join(&mut self, other: BlockId) {
        let current: BlockId = self.made.current;
        self.start(other);
        let other_is_dead: bool = self.is_dead();
        self.start(current);
        if other_is_dead {
            return;
        }
        if self.is_dead() {
            self.start(other);
            return;
        }
        let both: BlockId = self.new_block();
        self.goto(both);
        self.start(other);
        self.goto(both);
        self.start(both);
    }

    /// `a && b` and `a || b` as a value.
    fn write_logic(&mut self, to: &Place<'db>, op: LogicOp, left: ExprId, right: ExprId) -> Done<()> {
        let outside: ScopeIndex = self.top_scope();
        let not_met: BlockId = self.in_condition(outside, |builder| builder.condition_term(left))?;
        let met: BlockId = self.made.current;
        let (settled, open) = match op {
            LogicOp::And => (not_met, met),
            LogicOp::Or => (met, not_met),
        };
        self.start(settled);
        let answer = Constant::Bits { bits: (op == LogicOp::Or).into(), ty: self.types.bool() };
        self.set(to.clone(), Value::Use(Operand::Constant(answer)));
        self.start(open);
        let right = Adjusted::fully(self, right);
        self.in_temporary_scope(|builder| builder.write(to, right))?;
        self.join(settled);
        Ok(())
    }

    fn write_loop(&mut self, to: &Place<'db>, body: ExprId, label: Option<hir_def::hir::LabelId>) -> Done<()> {
        self.in_breakable(label, true, to.clone(), |builder| {
            let nothing: Place<'db> = builder.unit_place();
            let body = Adjusted::fully(builder, body);
            builder.in_temporary_scope(|builder| builder.write(&nothing, body))
        })
    }

    /// `Point { x: 1, ..other }`.
    fn construct_by_name(
        &mut self,
        to: &Place<'db>,
        expr: ExprId,
        fields: &[RecordLitField],
        spread: RecordSpread,
    ) -> Done<()> {
        let ty: Ty<'db> = self.infer.expr_ty(expr);
        let Some(variant) = self.infer.variant_resolution_for_expr(expr) else {
            return Err(self.mistake("`{ … }` of something that is no struct"));
        };
        let declared = variant.fields(self.db);
        let mut exprs: Vec<Adjusted> = Vec::with_capacity(fields.len());
        let mut places: Vec<u32> = Vec::with_capacity(fields.len());
        for field in fields {
            let Some(id) = declared.field(&field.name) else {
                return Err(self.mistake("a field the struct does not have"));
            };
            places.push(id.into_raw().into_u32());
            exprs.push(Adjusted::fully(self, field.expr));
        }
        let rest: Option<Adjusted> = match spread {
            RecordSpread::None => None,
            RecordSpread::Expr(other) => Some(Adjusted::fully(self, other)),
            RecordSpread::FieldDefaults => return Err(self.refuse("default values of fields")),
        };
        let values: Vec<Operand<'db>> = self.operands_before(&exprs, rest)?;
        if let VariantId::UnionId(_) = variant {
            let &[field] = places.as_slice() else {
                return Err(self.mistake("a union with more than one field"));
            };
            self.set_moving(to, Value::Aggregate { of: Aggregate::Union { field, ty }, fields: values });
            return Ok(());
        }
        let mut by_place: Vec<Option<Operand<'db>>> = vec![None; declared.len()];
        for (place, value) in places.into_iter().zip(values) {
            by_place[place as usize] = Some(value);
        }
        if let Some(rest) = rest {
            let open: OpenPlace<'db> = self.open_place(rest, Use::Now)?;
            let rest_ty: Ty<'db> = self.type_of(rest);
            for (index, value) in by_place.iter_mut().enumerate() {
                if value.is_some() {
                    continue;
                }
                let field = index as u32;
                let place = self.settle(&open.clone().then(Part::Field(field)));
                let field_ty = self.types.field(rest_ty, None, field);
                let (Some(place), Some(field_ty)) = (place, field_ty) else {
                    return Err(self.mistake("`..` of another type"));
                };
                *value = Some(self.consume(place, field_ty));
            }
        }
        let Some(fields) = by_place.into_iter().collect::<Option<Vec<Operand<'db>>>>() else {
            return Err(self.mistake("a struct with a field left out"));
        };
        self.set_moving(to, Value::Aggregate { of: Aggregate::Adt { variant, ty }, fields });
        Ok(())
    }
}
