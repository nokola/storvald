//! `a = b`, `(a, b) = (b, a)` and `a += b`.

use hir_def::hir::{ArithOp, Expr, ExprId, Pat, PatId};
use hir_ty::next_solver::{DbInterner, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::operators::arithmetic;
use super::places::{OpenPlace, Use};
use super::scopes::ScopeIndex;
use super::{Adjusted, Builder, Done, OpenBlock};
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
            if let Some(new) = builder.value_at_once(value, is_later)? {
                let to: Place<'db> = builder.place(target, Use::Now)?;
                // A panic names the sum that does not fit, not the assignment.
                return builder.at(value.id, |builder| {
                    builder.set_moving(&to, new);
                    Ok(())
                });
            }
            let new: Operand<'db> = builder.operand(value, if is_later { Use::Later } else { Use::Now })?;
            let to: Place<'db> = builder.place(target, Use::Now)?;
            builder.replace(to, ty, Value::Use(new));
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
            if self.types.has_effect_when_dropped(ty) {
                return self.replace_noticed(to, ty, new);
            }
            self.drop_then_go_on(to.clone());
        }
        self.set_moving(&to, new);
    }

    /// The same where the drop can panic: the place gets its new value even
    /// then.
    fn replace_noticed(&mut self, to: Place<'db>, ty: Ty<'db>, new: Value<'db>) {
        let new: LocalId = match new {
            Value::Use(Operand::Move(Place { local, path })) if path.is_empty() => local,
            new => self.set_temp(ty, new),
        };
        let put: Option<CleanupId> = (!self.can_move_out_of(&to)).then(|| self.put_at_panic(&to, ty, new));
        let block: BlockId = self.made.current;
        self.drop_then_go_on(to.clone());
        let block: &mut OpenBlock<'db> = &mut self.made.blocks[block.0 as usize];
        block.replaced_by = Some(new);
        block.end_at_panic = put.or(block.end_at_panic);
        self.set_moving(&to, Value::Use(Operand::Move(Place::of(new))));
    }

    /// Whether the rest of the local can be dropped without the place.
    fn can_move_out_of(&self, place: &Place<'db>) -> bool {
        let mut ty: Ty<'db> = self.made.locals[place.local.0 as usize].ty;
        for &part in &place.path {
            let of: Ty<'db> = self.types.normalize(ty);
            let next: Option<Ty<'db>> = match part {
                Part::Field(_) if matches!(of.kind(), TyKind::Adt(adt, _) if self.types.has_own_drop(adt.def_id())) => None,
                Part::Field(field) => self.types.field(of, None, field),
                Part::Deref => of.boxed_ty(),
                _ => None,
            };
            let Some(next) = next else { return false };
            ty = next;
        }
        true
    }

    /// Has a panic in the drop of what is in `to` put `new` there before it
    /// goes on.
    fn put_at_panic(&mut self, to: &Place<'db>, ty: Ty<'db>, new: LocalId) -> CleanupId {
        let interner: DbInterner<'db> = self.types.interner();
        let address_ty: Ty<'db> = Ty::new_ptr(interner, ty, Mutability::Mut);
        let address: LocalId = self.set_temp(address_ty, Value::Address(to.clone()));
        let both: LocalId = self.new_temp(Ty::new_tup(interner, &[address_ty, ty]));
        let part = |field: u32, local: LocalId| CleanupPart { path: Path::from_iter([Part::Field(field)]), value: Operand::Copy(Place::of(local)) };
        let parts: Vec<CleanupPart<'db>> = vec![part(0, address), part(1, new)];
        let then: Option<CleanupId> = self.at_panic();
        self.made.cleanups.push(Cleanup { what: CleanupWhat::PutInPlace, parts, ..Cleanup::new(Place::of(both), None, then) });
        CleanupId(self.made.cleanups.len() as u32 - 1)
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
