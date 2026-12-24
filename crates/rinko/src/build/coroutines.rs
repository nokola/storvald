//! `async` blocks and functions, and `.await`.
//!
//! The body becomes one function here, as if it ran in one go, with a mark at
//! each place where it may stop and wait. `states` then turns it into what
//! `Future::poll` runs.
//!
//! Follows `expr.rs` of rustc_ast_lowering, for `.await`, and
//! `builder/expr/into.rs` of rustc_mir_build (MIT or Apache-2.0).

use hir_def::hir::{ClosureKind, CoroutineKind, Expr, ExprId};
use hir_def::{AdtId, EnumVariantId, FunctionId, TypeAliasId, VariantId};
use hir_expand::name::Name;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind, Ty as _};

use super::closures::Captures;
use super::places::Use;
use super::scopes::{ScopeId, ScopeIndex};
use super::{Adjusted, Builder, Done, states};
use crate::steps::*;
use crate::world::CoroutineId;

/// The coroutine itself: the first parameter.
pub const ITSELF: LocalId = LocalId(1);
/// The `&mut Context` of this call of `poll`: the second one.
pub const CONTEXT: LocalId = LocalId(2);

/// A place where the body stops and waits. The block's end is a `Switch` on
/// `Made::is_dropped_now`, though nothing ever sets that: 1 leads to where the
/// body goes on, 0 to the drops of a future that nobody polls any more.
pub struct Wait {
    pub block: BlockId,
    /// The innermost scope around it.
    pub scope: ScopeId,
    /// Locals from this one on did not exist yet.
    pub locals: u32,
}

impl<'db> Builder<'db> {
    pub fn coroutine(&mut self, id: CoroutineId<'db>) -> Done<(Steps<'db>, Coroutine<'db>)> {
        let expr: ExprId = id.loc(self.db).expr;
        self.here = expr;
        let &Expr::Closure { body, closure_kind: ClosureKind::Coroutine { kind: CoroutineKind::Async, .. }, .. } = &self.store[expr] else {
            return Err(self.refuse("`gen` blocks"));
        };
        let itself: Ty<'db> = self.infer.expr_ty(expr);
        let TyKind::Coroutine(_, args) = itself.kind() else {
            return Err(self.mistake("an `async` block without a type"));
        };
        let output: Ty<'db> = args.as_coroutine().return_ty();
        let (poll, context) = (self.poll_of(output)?, self.context()?);
        self.new_local(poll, None);
        self.new_local(itself, None);
        self.new_local(context, None);
        self.made.param_count = 2;
        self.made.captures = Some(self.captures_at(expr, Place::of(ITSELF)));
        self.made.is_coroutine = true;

        let root = Adjusted::fully(self, body);
        self.push_scope();
        let result: LocalId = self.new_temp(output);
        self.in_breakable(None, false, Place::of(result), |builder| {
            builder.in_scope(|builder| {
                let scope: ScopeIndex = builder.top_scope();
                builder.made.scopes.variables = Some(scope);
                builder.made.scopes.temporaries = Some(scope);
                builder.drop_at_end_of(Some(scope), ITSELF);
                builder.in_temporary_scope(|builder| builder.write(&Place::of(result), root))
            })
        })?;
        self.pop_scope();
        self.set_state(states::DONE);
        let result: Operand<'db> = self.consume(Place::of(result), output);
        self.set_poll(poll, self.types.interner().lang_items().PollReady, vec![result])?;
        self.end(End::Return);
        if let Some(end) = self.build_dropped_exits() {
            self.start(end);
            self.end(End::Return);
        }
        self.finish_coroutine(itself)
    }

    /// `poll` returns `variant` of `Poll`.
    fn set_poll(&mut self, poll: Ty<'db>, variant: Option<EnumVariantId>, fields: Vec<Operand<'db>>) -> Done<()> {
        let variant: VariantId = variant.ok_or_else(|| self.refuse("a program without `core`"))?.into();
        self.set(Place::of(RETURNED), Value::Aggregate { of: Aggregate::Adt { variant, ty: poll }, fields });
        Ok(())
    }

    fn set_state(&mut self, state: u32) {
        let field: u32 = self.made.captures.as_ref().map_or(0, Captures::count);
        let value = Operand::Constant(Constant::Bits { bits: state.into(), ty: states::state_type(self.types.interner()) });
        self.set(Place::of(ITSELF).then(Part::Field(field)), Value::Use(value));
    }

    /// `Poll<output>`.
    fn poll_of(&mut self, output: Ty<'db>) -> Done<Ty<'db>> {
        let poll = self.types.interner().lang_items().Poll;
        let poll: AdtId = poll.ok_or_else(|| self.refuse("a program without `core`"))?.into();
        Ok(Ty::new_adt(self.types.interner(), poll, GenericArgs::new_from_slice(&[output.into()])))
    }

    /// `Pin<pointer>`.
    pub fn pin(&mut self, pointer: Ty<'db>) -> Done<Ty<'db>> {
        let interner = self.types.interner();
        let pin: AdtId = interner.lang_items().Pin.ok_or_else(|| self.refuse("a program without `core`"))?.into();
        Ok(Ty::new_adt(interner, pin, GenericArgs::new_from_slice(&[pointer.into()])))
    }

    /// `&mut Context<'_>`.
    fn context(&mut self) -> Done<Ty<'db>> {
        let interner = self.types.interner();
        let context = interner.lang_items().Context;
        let context: AdtId = context.ok_or_else(|| self.refuse("a program without `core`"))?.into();
        let lifetime = hir_ty::next_solver::Region::new_erased(interner);
        let context: Ty<'db> = Ty::new_adt(interner, context, GenericArgs::new_from_slice(&[lifetime.into()]));
        Ok(self.types.reference(context, Mutability::Mut))
    }

    /// `value.await`: asks the future again and again whether it is ready, and
    /// waits in between.
    pub fn write_await(&mut self, to: &Place<'db>, value: ExprId) -> Done<()> {
        if !self.made.is_coroutine {
            return Err(self.mistake("`.await` outside of `async`"));
        }
        let output: Ty<'db> = self.infer.expr_ty(self.here);
        let value = Adjusted::fully(self, value);
        self.in_scope(|builder| {
            let future: LocalId = builder.future_of(value)?;
            let again: BlockId = builder.new_block();
            builder.made.blocks[again.0 as usize].start_at_panic = builder.at_panic();
            builder.goto(again);
            builder.start(again);
            let answer: LocalId = builder.poll(future, output)?;
            builder.wait_or_take(to, answer, again)
        })
    }

    /// Puts the future that is awaited into a local: `IntoFuture::into_future`
    /// of the value. For a future that is the value itself.
    fn future_of(&mut self, value: Adjusted) -> Done<LocalId> {
        let interner = self.types.interner();
        let held: Ty<'db> = self.types.normalize(self.type_of(value));
        let into = interner.lang_items().IntoFuture;
        let into = into.ok_or_else(|| self.refuse("a program without `core`"))?;
        let name: Name = Name::new_symbol_root(intern::Symbol::intern("IntoFuture"));
        let kind: TypeAliasId = into.trait_items(self.db).associated_type_by_name(&name).ok_or_else(|| self.refuse("a program without `core`"))?;
        let ty: Ty<'db> = self.types.normalize(Ty::new_projection(interner, kind.into(), [held]));
        let scope: ScopeIndex = self.top_scope();
        if ty == held {
            return self.temporary(value, scope);
        }
        let future: LocalId = self.new_temp(ty);
        let operand: Operand<'db> = self.operand(value, Use::Now)?;
        let id: FunctionId = interner.lang_items().IntoFutureIntoFuture.ok_or_else(|| self.refuse("a program without `core`"))?;
        let args: GenericArgs<'db> = GenericArgs::new_from_slice(&[held.into()]);
        self.call(Callee::Function { id, args }, vec![operand], Place::of(future));
        self.drop_at_end_of(Some(scope), future);
        Ok(future)
    }

    /// `Future::poll(Pin::new(&mut future), context)`.
    fn poll(&mut self, future: LocalId, output: Ty<'db>) -> Done<LocalId> {
        let interner = self.types.interner();
        let id: FunctionId = interner.lang_items().FuturePoll.ok_or_else(|| self.refuse("a program without `core`"))?;
        let ty: Ty<'db> = self.made.locals[future.0 as usize].ty;
        let reference: Ty<'db> = self.types.reference(ty, Mutability::Mut);
        let address: LocalId = self.set_temp(reference, Value::Address(Place::of(future)));
        let pinned: Ty<'db> = self.pin(reference)?;
        let TyKind::Adt(pin, _) = pinned.kind() else { return Err(self.refuse("a program without `core`")) };
        let Some(variant) = VariantId::from_non_enum(pin.def_id()) else { return Err(self.refuse("a program without `core`")) };
        let value = Value::Aggregate {
            of: Aggregate::Adt { variant, ty: pinned },
            fields: vec![Operand::Move(Place::of(address))],
        };
        let pinned: LocalId = self.set_temp(pinned, value);
        let poll: Ty<'db> = self.poll_of(output)?;
        let answer: LocalId = self.new_temp(poll);
        let args = vec![Operand::Move(Place::of(pinned)), Operand::Copy(Place::of(CONTEXT))];
        self.call(Callee::Function { id, args: GenericArgs::new_from_slice(&[ty.into()]) }, args, Place::of(answer));
        Ok(answer)
    }

    /// Goes on with the value in `to` when the future had one, else waits and
    /// then goes back to `again`.
    fn wait_or_take(&mut self, to: &Place<'db>, answer: LocalId, again: BlockId) -> Done<()> {
        let lang_items = self.types.interner().lang_items();
        let (Some(poll), Some(ready)) = (lang_items.Poll, lang_items.PollReady) else {
            return Err(self.refuse("a program without `core`"));
        };
        let number_ty: Ty<'db> = self.types.discriminant(poll.into());
        let number: LocalId = self.set_temp(number_ty, Value::Discriminant(Place::of(answer)));
        let is_ready: u128 = self.types.variant_number(ready, number_ty).unwrap_or(0);
        if self.is_dead() {
            return Ok(());
        }
        let (taken, pending) = (self.new_block(), self.new_block());
        let value = Operand::Copy(Place::of(number));
        self.end(End::Switch { value, targets: vec![(is_ready, taken)], otherwise: pending });
        self.start(pending);
        self.wait()?;
        self.goto(again);

        self.start(taken);
        let held: Place<'db> = Place::of(answer).then(Part::Variant(ready)).then(Part::Field(0));
        let output: Ty<'db> = self.infer.expr_ty(self.here);
        let held: Operand<'db> = self.consume(held, output);
        self.set(to.clone(), Value::Use(held));
        if output.is_never() {
            self.end(End::Unreachable { why: None });
            self.stop();
        }
        Ok(())
    }

    /// Stops until the next call of `poll`, and goes on with it.
    fn wait(&mut self) -> Done<()> {
        let state: u32 = states::FIRST_WAIT + self.made.waits.len() as u32;
        self.set_state(state);
        let poll: Ty<'db> = self.made.locals[RETURNED.0 as usize].ty;
        self.set_poll(poll, self.types.interner().lang_items().PollPending, Vec::new())?;
        let (goes_on, dropped) = (self.new_block(), self.new_block());
        let scope: ScopeId = self.top_scope_id();
        self.made.waits.push(Wait { block: self.made.current, scope, locals: self.made.locals.len() as u32 });
        let is_dropped_now: LocalId = match self.made.is_dropped_now {
            Some(local) => local,
            None => self.new_temp(self.types.bool()),
        };
        self.made.is_dropped_now = Some(is_dropped_now);
        let value = Operand::Copy(Place::of(is_dropped_now));
        self.end(End::Switch { value, targets: vec![(0, dropped)], otherwise: goes_on });
        self.start(dropped);
        self.leave_dropped();
        self.start(goes_on);
        Ok(())
    }
}
