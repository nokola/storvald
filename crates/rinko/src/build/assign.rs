//! `a = b`, `(a, b) = (b, a)` and `a += b`.

use hir_def::hir::{ArithOp, Expr, ExprId, Pat, PatId};
use hir_ty::next_solver::Ty;

use super::operators::arithmetic;
use super::places::{OpenPlace, Use};
use super::scopes::ScopeIndex;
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
        let target = Adjusted::plain(target);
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

    /// `(a, b.c, _) = value`: as if a `let` took the value apart, and each
    /// part went into its target after it. What `_` stands for is dropped with
    /// that `let`, before any target is set.
    fn assign_parts(&mut self, target: PatId, value: Adjusted) -> Done<()> {
        self.in_scope(|builder| {
            let scope: ScopeIndex = builder.top_scope();
            let parts: Vec<(Adjusted, LocalId)> = builder.in_temporary_scope(|builder| {
                let open: OpenPlace<'db> = builder.open_place(value, Use::Later)?;
                builder.made.targets = Some(Vec::new());
                let wanted = builder.wanted(target, open);
                let targets: Vec<(ExprId, Place<'db>)> = builder.made.targets.take().unwrap_or_default();
                wanted?;
                let mut parts: Vec<(Adjusted, LocalId)> = Vec::with_capacity(targets.len());
                for (target, from) in targets {
                    // rust-analyzer borrows a target that is a reference anew,
                    // as if it read it.
                    let target = Adjusted::plain(target);
                    let ty: Ty<'db> = builder.type_of(target);
                    let part: Operand<'db> = builder.consume(from, ty);
                    let temp: LocalId = builder.set_temp(ty, Value::Use(part));
                    builder.drop_at_end_of(Some(scope), temp);
                    parts.push((target, temp));
                }
                Ok(parts)
            })?;
            for (target, part) in parts {
                let ty: Ty<'db> = builder.type_of(target);
                let to: Place<'db> = builder.place(target, Use::Now)?;
                let part: Operand<'db> = builder.consume(Place::of(part), ty);
                builder.replace(to, ty, Value::Use(part));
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
