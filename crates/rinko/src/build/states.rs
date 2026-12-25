//! Makes `Future::poll` out of the body of an `async` block, and what drops
//! such a future.
//!
//! The future has a number that says where it is: its state. A call of `poll`
//! looks at that first and goes on there. Where the body waits, it notes the
//! next state and returns. Locals that are needed after a wait are fields of
//! the future (`kept`); all others live on the stack, as in any function.
//!
//! Follows `coroutine.rs` of rustc_mir_transform (MIT or Apache-2.0).

use hir_ty::next_solver::{DbInterner, GenericArgs, Ty};
use rustc_ast_ir::{Mutability, UintTy};
use rustc_type_ir::inherent::Ty as _;

use super::closures::Captures;
use super::coroutines::{CONTEXT, ITSELF};
use super::kept::{KeptLocals, find_kept};
use super::{Builder, Done, Made, OpenBlock, drops};
use crate::steps::visit::{places_of_cleanup, places_of_end, places_of_step};
use crate::steps::*;

/// Nobody has polled it yet: it holds what it captured, and nothing else.
pub const NEW: u32 = 0;
pub const DONE: u32 = 1;
/// The body runs now, or a panic has ended it.
pub const PANICKED: u32 = 2;
/// It waits at the first place where it can. The other places follow.
pub const FIRST_WAIT: u32 = 3;

pub fn state_type<'db>(interner: DbInterner<'db>) -> Ty<'db> {
    Ty::new_uint(interner, UintTy::U32)
}

/// Where the parts of a future are.
struct Future<'db> {
    ty: Ty<'db>,
    /// Its address, while `poll` or its drop runs.
    address: LocalId,
    /// By local, the field that has it.
    field_of: Vec<Option<u32>>,
    /// The field with its state. The captures come before it.
    state_field: u32,
}

impl<'db> Builder<'db> {
    /// The steps of `poll`, and what else the future needs. The body is what
    /// has been made so far.
    pub fn finish_coroutine(&mut self, ty: Ty<'db>) -> Done<(Steps<'db>, Coroutine<'db>)> {
        let mut made: Made<'db> = self.take_made();
        if self.checks_uses {
            self.refuse_misuse(&made)?;
        }
        let flag_count: usize = drops::settle(&self.types, &mut made).map_err(|what| self.refuse(what))?;
        let flags: Vec<LocalId> = self.copy_flags(&mut made, flag_count);
        let mut never: Vec<LocalId> = vec![RETURNED, ITSELF, CONTEXT];
        never.extend(made.is_dropped_now);
        let found: KeptLocals = find_kept(&mut made, &never, &flags);

        let state_field: u32 = made.captures.as_ref().map_or(0, Captures::count);
        let mut field_of: Vec<Option<u32>> = vec![None; made.locals.len()];
        for (index, local) in found.locals.iter().enumerate() {
            field_of[local.0 as usize] = Some(state_field + 1 + index as u32);
        }
        let types = found.locals.iter().map(|local| made.locals[local.0 as usize].ty.store()).collect();
        let kept = Kept { types, at_waits: found.at_waits, together: found.together };

        made.locals.push(Local { ty: self.types.reference(ty, Mutability::Mut), name: None });
        let future = Future { ty, address: LocalId(made.locals.len() as u32 - 1), field_of, state_field };
        for index in 0..made.blocks.len() {
            future.keep_in_block(&mut made, index, self.types.usize());
        }
        for cleanup in &mut made.cleanups {
            places_of_cleanup(cleanup, &mut |place, _| future.keep_whole(place));
        }
        let mut ways: Vec<Ways> = end_waits(&mut made);
        for (index, ways) in ways.iter_mut().enumerate() {
            let is_kept = |local: &LocalId| kept.at_waits[index].iter().any(|&kept| found.locals[kept as usize] == *local);
            for (flag, local) in flags.iter().enumerate().filter(|(_, local)| is_kept(local)) {
                let mut copy: Place<'db> = Place::of(*local);
                future.keep_whole(&mut copy);
                ways.goes_on = set_flag_again(&mut made.blocks, FlagId(flag as u32), &copy, ways.goes_on);
                ways.dropped = set_flag_again(&mut made.blocks, FlagId(flag as u32), &copy, ways.dropped);
            }
        }
        let at_drop: Steps<'db> = self.steps_of_drop(&made, &future, &ways, flag_count)?;
        let steps: Steps<'db> = self.steps_of_poll(made, &future, &ways, flag_count)?;
        Ok((steps, Coroutine { at_drop, kept }))
    }

    /// Has a local follow each drop flag. A flag is gone when `poll` returns, a
    /// local can be kept.
    fn copy_flags(&mut self, made: &mut Made<'db>, count: usize) -> Vec<LocalId> {
        let bool: Ty<'db> = self.types.bool();
        let first = made.locals.len() as u32;
        let set = |flag: u32, to: bool| {
            let value = Value::Use(Operand::Constant(Constant::Bits { bits: to.into(), ty: bool }));
            Step::new(StepKind::Set { to: Place::of(LocalId(first + flag)), value }, Span::default())
        };
        made.locals.extend((0..count).map(|_| Local { ty: bool, name: None }));
        // They live as long as the body does.
        made.homes.resize(made.locals.len(), super::scopes::ScopeId(0));
        for block in &mut made.blocks {
            if !block.steps.iter().any(|step| matches!(step.kind, StepKind::SetFlag { .. })) {
                continue;
            }
            for step in std::mem::take(&mut block.steps) {
                let copy: Option<Step<'db>> = match step.kind {
                    StepKind::SetFlag { flag, to } => Some(set(flag.0, to)),
                    StepKind::Set { .. } | StepKind::Intrinsic(_) => None,
                };
                block.steps.push(step);
                block.steps.extend(copy);
            }
        }
        made.blocks[START.0 as usize].steps.splice(0..0, (0..count as u32).map(|flag| set(flag, false)));
        (first..first + count as u32).map(LocalId).collect()
    }

    /// `poll`: goes on where the body has stopped.
    fn steps_of_poll(&mut self, mut made: Made<'db>, future: &Future<'db>, ways: &[Ways], flag_count: usize) -> Done<Steps<'db>> {
        let pinned = Place::of(ITSELF).then(Part::Field(0));
        made.locals[ITSELF.0 as usize].ty = self.pin(self.types.reference(future.ty, Mutability::Mut))?;

        let body: BlockId = add_block(&mut made.blocks, OpenBlock::new(false));
        made.blocks.swap(START.0 as usize, body.0 as usize);
        let mut targets: Vec<(u128, BlockId)> = vec![(NEW.into(), body)];
        for (state, why) in [(DONE, "completion"), (PANICKED, "panicking")] {
            let text: String = format!("`async fn` resumed after {why}");
            targets.push((state.into(), self.panic_block(&mut made, &text)?));
        }
        for (index, ways) in ways.iter().enumerate() {
            targets.push(((FIRST_WAIT + index as u32).into(), ways.goes_on));
        }
        let otherwise: BlockId = add_block(&mut made.blocks, OpenBlock::ending(End::Unreachable { why: None }));
        self.look_at_state(&mut made, future, Operand::Copy(pinned), targets, otherwise);

        let running = Constant::Bits { bits: PANICKED.into(), ty: state_type(self.types.interner()) };
        let kind = StepKind::Set { to: future.field(future.state_field), value: Value::Use(Operand::Constant(running)) };
        made.blocks[START.0 as usize].steps.push(Step::new(kind, Span::default()));
        self.finished(made, flag_count)
    }

    /// Drops a future, wherever it is.
    fn steps_of_drop(&mut self, made: &Made<'db>, future: &Future<'db>, ways: &[Ways], flag_count: usize) -> Done<Steps<'db>> {
        let interner: DbInterner<'db> = self.types.interner();
        let mut blocks: Vec<OpenBlock<'db>> = made.blocks.clone();
        let mut locals: Vec<Local<'db>> = made.locals.clone();
        let address: Ty<'db> = Ty::new_ptr(interner, future.ty, Mutability::Mut);
        locals[RETURNED.0 as usize].ty = self.types.unit();
        locals[ITSELF.0 as usize].ty = address;
        locals[future.address.0 as usize].ty = address;

        blocks[START.0 as usize] = OpenBlock::new(false);
        let end: BlockId = add_block(&mut blocks, OpenBlock::ending(End::Return));
        let mut captures: BlockId = end;
        for field in (0..future.state_field).rev() {
            if self.types.field(future.ty, None, field).is_some_and(|ty| self.types.needs_drop(ty)) {
                let drop = End::Drop { place: future.field(field), what: DropWhat::All, flag: None, then: captures };
                captures = add_block(&mut blocks, OpenBlock::ending(drop));
            }
        }
        let mut targets: Vec<(u128, BlockId)> = vec![(NEW.into(), captures)];
        for (index, ways) in ways.iter().enumerate() {
            targets.push(((FIRST_WAIT + index as u32).into(), ways.dropped));
        }
        let mut dropping = Made { locals, param_count: 1, blocks, cleanups: made.cleanups.clone(), ..Made::new() };
        self.look_at_state(&mut dropping, future, Operand::Copy(Place::of(ITSELF)), targets, end);
        self.finished(dropping, flag_count)
    }

    /// Fills the first block: goes to the target for the future's state.
    fn look_at_state(
        &mut self,
        made: &mut Made<'db>,
        future: &Future<'db>,
        address: Operand<'db>,
        targets: Vec<(u128, BlockId)>,
        otherwise: BlockId,
    ) {
        made.locals.push(Local { ty: state_type(self.types.interner()), name: None });
        let state: Place<'db> = Place::of(LocalId(made.locals.len() as u32 - 1));
        let find = StepKind::Set { to: Place::of(future.address), value: Value::Use(address) };
        let from = Operand::Copy(future.field(future.state_field));
        let read = StepKind::Set { to: state.clone(), value: Value::Use(from) };
        let start: &mut OpenBlock<'db> = &mut made.blocks[START.0 as usize];
        start.steps = vec![Step::new(find, Span::default()), Step::new(read, Span::default())];
        start.end = Some(End::Switch { value: Operand::Copy(state), targets, otherwise });
    }

    fn panic_block(&mut self, made: &mut Made<'db>, text: &str) -> Done<BlockId> {
        let id = self.types.interner().lang_items().Panic;
        let id = id.ok_or_else(|| self.refuse("a program without `core`"))?;
        made.locals.push(Local { ty: self.types.interner().default_types().types.never, name: None });
        let call = End::Call(Call {
            what: Callee::Function { id, args: GenericArgs::empty() },
            args: vec![Operand::Constant(Constant::Str(text.into()))],
            to: Place::of(LocalId(made.locals.len() as u32 - 1)),
            then: None,
        });
        let block = OpenBlock { end_span: self.span(), ..OpenBlock::ending(call) };
        Ok(add_block(&mut made.blocks, block))
    }
}

impl<'db> Future<'db> {
    fn field(&self, field: u32) -> Place<'db> {
        Place::of(self.address).then(Part::Deref).then(Part::Field(field))
    }

    /// Has a block use the future's fields in place of the locals it keeps.
    fn keep_in_block(&self, made: &mut Made<'db>, index: usize, usize: Ty<'db>) {
        let block: &mut OpenBlock<'db> = &mut made.blocks[index];
        let mut steps: Vec<Step<'db>> = Vec::with_capacity(block.steps.len());
        for mut step in std::mem::take(&mut block.steps) {
            let span: Span = step.span;
            let mut keep = |place: &mut Place<'db>, _| self.keep(place, &mut made.locals, &mut steps, usize, span);
            places_of_step(&mut step.kind, &mut keep);
            steps.push(step);
        }
        if let Some(end) = &mut block.end {
            let span: Span = block.end_span;
            places_of_end(end, &mut |place, _| self.keep(place, &mut made.locals, &mut steps, usize, span));
        }
        block.steps = steps;
    }

    /// `before`: gets the steps that have to run first.
    fn keep(
        &self,
        place: &mut Place<'db>,
        locals: &mut Vec<Local<'db>>,
        before: &mut Vec<Step<'db>>,
        usize: Ty<'db>,
        span: Span,
    ) {
        for part in &mut place.path {
            if let Part::Index(index) = part
                && let Some(field) = self.field_of[index.0 as usize]
            {
                // Only a local can be an index.
                locals.push(Local { ty: usize, name: None });
                *index = LocalId(locals.len() as u32 - 1);
                let value = Value::Use(Operand::Copy(self.field(field)));
                before.push(Step::new(StepKind::Set { to: Place::of(*index), value }, span));
            }
        }
        self.keep_whole(place);
    }

    /// As `keep`, for a place without an index.
    fn keep_whole(&self, place: &mut Place<'db>) {
        let mut kept: Place<'db> = match self.field_of.get(place.local.0 as usize) {
            _ if place.local == ITSELF => Place::of(self.address).then(Part::Deref),
            Some(&Some(field)) => self.field(field),
            _ => return,
        };
        kept.path.extend(std::mem::take(&mut place.path).iter().copied());
        *place = kept;
    }
}

/// Where the body goes on after a wait, and where it goes when the future is
/// dropped there.
struct Ways {
    goes_on: BlockId,
    dropped: BlockId,
}

/// Has `poll` return at every wait.
fn end_waits(made: &mut Made<'_>) -> Vec<Ways> {
    let mut ways: Vec<Ways> = Vec::with_capacity(made.waits.len());
    for wait in &made.waits {
        let end: &mut Option<End<'_>> = &mut made.blocks[wait.block.0 as usize].end;
        if let Some(End::Switch { targets, otherwise, .. }) = end {
            ways.push(Ways { goes_on: *otherwise, dropped: targets[0].1 });
            *end = Some(End::Return);
        }
    }
    ways
}

/// Gives a block that sets a flag to what its copy says, then goes to `then`.
/// Every flag starts false.
fn set_flag_again<'db>(blocks: &mut Vec<OpenBlock<'db>>, flag: FlagId, copy: &Place<'db>, then: BlockId) -> BlockId {
    let mut set: OpenBlock<'db> = OpenBlock::ending(End::Goto(then));
    set.steps.push(Step::new(StepKind::SetFlag { flag, to: true }, Span::default()));
    let otherwise: BlockId = add_block(blocks, set);
    let look = End::Switch { value: Operand::Copy(copy.clone()), targets: vec![(0, then)], otherwise };
    add_block(blocks, OpenBlock::ending(look))
}

fn add_block<'db>(blocks: &mut Vec<OpenBlock<'db>>, block: OpenBlock<'db>) -> BlockId {
    blocks.push(block);
    BlockId(blocks.len() as u32 - 1)
}
