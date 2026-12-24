//! `a = b`, `(a, b) = (b, a)` and `a += b`.

use hir_def::hir::{ArithOp, Expr, ExprId, Pat, PatId};
use hir_ty::next_solver::Ty;

use super::operators::arithmetic;
use super::places::{Spot, Use};
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// `target = value`: the value first, then what was there is dropped, and
    /// only then the place is set.
    pub fn assign(&mut self, target: PatId, value: ExprId) -> Done<()> {
        let value = Adjusted::fully(self, value);
        let Pat::Expr(target) = self.store[target] else {
            return self.assign_parts(target, value);
        };
        let target = Adjusted::fully(self, target);
        let ty: Ty<'db> = self.type_of(target);
        self.in_scope(|builder| {
            let is_later: bool = builder.types.needs_drop(ty) || !builder.is_quiet(target)?;
            let new: Value<'db> = match builder.value_at_once(value, is_later)? {
                Some(new) => new,
                None => Value::Use(builder.operand(value, if is_later { Use::Later } else { Use::Now })?),
            };
            let to: Place<'db> = builder.place(target, Use::Now)?;
            builder.replace(to, ty, new);
            Ok(())
        })
    }

    /// The new value of a place as one operation, with nothing in between.
    /// `None`: something runs before the place is set, or the value's parts
    /// would be read while the place is written.
    fn value_at_once(&mut self, value: Adjusted, is_later: bool) -> Done<Option<Value<'db>>> {
        let has_parts: bool = value.count == 0
            && matches!(self.store[value.id], Expr::Tuple { .. } | Expr::Array(_) | Expr::Closure { .. });
        if is_later || has_parts || self.is_place(value)? {
            return Ok(None);
        }
        self.at(value.id, |builder| builder.simple_value(value))
    }

    /// Drops what is in a place and sets it.
    fn replace(&mut self, to: Place<'db>, ty: Ty<'db>, new: Value<'db>) {
        if self.types.needs_drop(ty) && !self.is_dead() {
            self.drop_then_go_on(to.clone());
        }
        self.set_moving(&to, new);
    }

    /// `(a, b.c, _) = value`: the whole value first, then each target from
    /// left to right. `_` takes nothing.
    fn assign_parts(&mut self, target: PatId, value: Adjusted) -> Done<()> {
        self.in_temporary_scope(|builder| {
            // `(a, b) = pair` may set what it reads: a value that is a place
            // is read first, all of it.
            let is_place: bool = builder.is_place(value)?;
            let spot: Spot<'db> = builder.spot(value, Use::Later)?;
            builder.made.targets = Some(Vec::new());
            let wanted = builder.wanted(target, spot);
            let targets: Vec<(ExprId, Place<'db>)> = builder.made.targets.take().unwrap_or_default();
            wanted?;
            let mut parts: Vec<(Adjusted, Operand<'db>)> = Vec::with_capacity(targets.len());
            for (target, from) in targets {
                let target = Adjusted::fully(builder, target);
                let ty: Ty<'db> = builder.type_of(target);
                let mut new: Operand<'db> = builder.consume(from, ty);
                if is_place {
                    let temp: LocalId = builder.set_temp(ty, Value::Use(new));
                    builder.drop_at_end_of(Some(builder.top_scope()), temp);
                    new = builder.consume(Place::of(temp), ty);
                }
                parts.push((target, new));
            }
            for (target, new) in parts {
                let ty: Ty<'db> = builder.type_of(target);
                let to: Place<'db> = builder.place(target, Use::Now)?;
                builder.replace(to, ty, Value::Use(new));
            }
            Ok(())
        })
    }

    /// `x += y` on numbers. The right side is worked out first.
    pub fn assign_operation(&mut self, op: ArithOp, left: Adjusted, right: Adjusted) -> Done<()> {
        let when: Use = if self.is_quiet(left)? { Use::Now } else { Use::Later };
        let right: Operand<'db> = self.operand(right, when)?;
        let to: Place<'db> = self.place(left, Use::Now)?;
        let left = Operand::Copy(to.clone());
        self.set(to, Value::Binary { op: arithmetic(op), left, right });
        Ok(())
    }
}
