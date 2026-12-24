//! Puts steps together, one after the other.

use hir_def::FunctionId;
use hir_ty::next_solver::{Const, GenericArg, GenericArgs, Region, Ty};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::Ty as _;

use crate::steps::*;
use crate::world::World;

pub(super) struct Writer<'a, 'db> {
    pub world: &'a World<'db>,
    locals: Vec<Local<'db>>,
    param_count: usize,
    blocks: Vec<Open<'db>>,
    /// Where the next step goes.
    current: BlockId,
    cleanups: Vec<Cleanup<'db>>,
    /// What a panic out of the next calls has to drop.
    pub at_panic: Option<CleanupId>,
}

#[derive(Default)]
struct Open<'db> {
    steps: Vec<Step<'db>>,
    /// `None`: it is not written yet.
    end: Option<End<'db>>,
    at_panic: Option<CleanupId>,
}

impl<'a, 'db> Writer<'a, 'db> {
    pub fn new(world: &'a World<'db>, params: &[Ty<'db>], returns: Ty<'db>) -> Writer<'a, 'db> {
        let types = std::iter::once(returns).chain(params.iter().copied());
        Writer { world, locals: types.map(|ty| Local { ty, name: None }).collect(), param_count: params.len(), blocks: vec![Open::default()], current: START, cleanups: Vec::new(), at_panic: None }
    }

    /// The function's end is where its last step is.
    pub fn finish(mut self) -> Steps<'db> {
        self.end(End::Return);
        let blocks = self.blocks.into_iter().map(|open| Block { steps: open.steps, end: open.end.unwrap_or(End::Unreachable { why: None }), end_span: Span::default(), end_at_panic: open.at_panic });
        Steps { locals: self.locals, param_count: self.param_count, blocks: blocks.collect(), flag_count: 0, closures: Vec::new(), cleanups: self.cleanups, scopes: Vec::new() }
    }

    /// Parameter `index`, from 0.
    pub fn param(&self, index: usize) -> Place<'db> {
        Place::of(LocalId(index as u32 + 1))
    }

    pub fn param_count(&self) -> usize {
        self.param_count
    }

    pub fn local(&mut self, ty: Ty<'db>) -> Place<'db> {
        self.locals.push(Local { ty, name: None });
        Place::of(LocalId(self.locals.len() as u32 - 1))
    }

    pub fn set(&mut self, to: Place<'db>, value: Value<'db>) {
        self.blocks[self.current.0 as usize].steps.push(Step::new(StepKind::Set { to, value }, Span::default()));
    }

    /// Something to drop at a panic, before `then`. Only a value that anyone
    /// misses.
    pub fn cleanup(&mut self, place: Place<'db>, ty: Ty<'db>, then: Option<CleanupId>) -> Option<CleanupId> {
        if !self.world.has_effect_when_dropped(ty) {
            return then;
        }
        self.add_cleanup(Cleanup::new(place, None, then))
    }

    pub fn add_cleanup(&mut self, cleanup: Cleanup<'db>) -> Option<CleanupId> {
        self.cleanups.push(cleanup);
        Some(CleanupId(self.cleanups.len() as u32 - 1))
    }

    pub fn new_block(&mut self) -> BlockId {
        self.blocks.push(Open::default());
        BlockId(self.blocks.len() as u32 - 1)
    }

    pub fn go_on_in(&mut self, block: BlockId) {
        self.current = block;
    }

    /// Ends the current block, unless it has its end already.
    pub fn end(&mut self, end: End<'db>) {
        let at_panic: Option<CleanupId> = self.at_panic.filter(|_| matches!(end, End::Call(_) | End::Drop { .. }));
        let open: &mut Open<'db> = &mut self.blocks[self.current.0 as usize];
        if open.end.is_none() {
            (open.end, open.at_panic) = (Some(end), at_panic);
        }
    }

    /// Ends the current block and goes on in a new one after it.
    pub fn end_and_go_on(&mut self, end: impl FnOnce(BlockId) -> End<'db>) {
        let next: BlockId = self.new_block();
        self.end(end(next));
        self.go_on_in(next);
    }

    pub fn call(&mut self, what: Callee<'db>, args: Vec<Operand<'db>>, to: Place<'db>) {
        self.end_and_go_on(|next| End::Call(Call { what, args, to, then: Some(next) }));
    }

    pub fn call_function(&mut self, id: FunctionId, types: &[GenericArg<'db>], args: Vec<Operand<'db>>, to: Place<'db>) {
        self.call(Callee::Function { id, args: GenericArgs::new_from_slice(types) }, args, to);
    }

    pub fn drop(&mut self, place: Place<'db>, what: DropWhat) {
        self.end_and_go_on(|then| End::Drop { place, what, flag: None, then });
    }

    /// Goes on in `then` where the `bool` is true, and in a new block where it
    /// is not.
    pub fn when(&mut self, condition: Place<'db>, then: BlockId) {
        self.end_and_go_on(|next| End::Switch { value: Operand::Copy(condition), targets: vec![(0, next)], otherwise: then });
    }

    /// Runs `body` with a place that counts from 0 up to `count`.
    pub fn for_each<E>(&mut self, count: Operand<'db>, body: impl FnOnce(&mut Self, LocalId) -> Result<(), E>) -> Result<(), E> {
        let usize: Ty<'db> = self.usize();
        let index: Place<'db> = self.local(usize);
        let end: Place<'db> = self.local(usize);
        let is_over: Place<'db> = self.local(self.bool());
        self.set(index.clone(), Value::Use(self.number(0, usize)));
        self.set(end.clone(), Value::Use(count));
        let (again, after): (BlockId, BlockId) = (self.new_block(), self.new_block());
        self.end(End::Goto(again));
        self.go_on_in(again);
        self.set(is_over.clone(), Value::Binary { op: BinaryOp::Ge, left: Operand::Copy(index.clone()), right: Operand::Copy(end) });
        self.when(is_over, after);
        body(self, index.local)?;
        // Below the end, so it can't overflow.
        self.set(index.clone(), Value::Binary { op: BinaryOp::Add, left: Operand::Copy(index), right: self.number(1, usize) });
        self.end(End::Goto(again));
        self.go_on_in(after);
        Ok(())
    }

    // ---- types and operands

    pub fn usize(&self) -> Ty<'db> {
        self.world.interner().default_types().types.usize
    }

    pub fn bool(&self) -> Ty<'db> {
        self.world.interner().default_types().types.bool
    }

    pub fn unit(&self) -> Ty<'db> {
        self.world.interner().default_types().types.unit
    }

    pub fn number(&self, bits: u128, ty: Ty<'db>) -> Operand<'db> {
        Operand::Constant(Constant::Bits { bits, ty })
    }

    pub fn usize_const(&self, value: Const<'db>) -> Result<Operand<'db>, crate::refusal::Refusal> {
        Ok(self.number(u128::from(self.world.usize_of(value)?), self.usize()))
    }

    pub fn reference(&self, to: Ty<'db>, mutability: Mutability) -> Ty<'db> {
        Ty::new_ref(self.world.interner(), Region::new_erased(self.world.interner()), to, mutability)
    }

    /// The address of a place, as a `&T`.
    pub fn borrow(&mut self, place: Place<'db>, ty: Ty<'db>) -> Operand<'db> {
        let reference: Ty<'db> = self.reference(ty, Mutability::Not);
        let local: Place<'db> = self.local(reference);
        self.set(local.clone(), Value::Address(place));
        Operand::Move(local)
    }
}
