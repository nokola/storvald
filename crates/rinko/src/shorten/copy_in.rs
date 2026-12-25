//! Puts a function's steps in the place of a call of it.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::Short;
use super::locals::About;
use super::types::type_of_operand;
use crate::steps::*;
use crate::world::{Instance, What, World};

/// Where the numbers of what is copied start in the function that gets it.
struct Numbers {
    /// By `LocalId`.
    locals: Vec<LocalId>,
    first_block: u32,
    first_flag: u32,
    first_cleanup: u32,
    first_copied: u32,
}

/// `at`: the block that ends with the call. `about`: of `into`, before anything
/// was copied. Whether it was possible.
pub(super) fn copy_in<'db>(world: &World<'db>, into: &mut Steps<'db>, about: &[About], at: BlockId, instance: Instance<'db>, short: &Short<'db>) -> bool {
    let block: &Block<'db> = &into.blocks[at.0 as usize];
    let End::Call(call) = &block.end else { return false };
    let (Some(then), Some(args)) = (call.then, args_one_by_one(world, into, instance, &call.args)) else { return false };
    let from: &Steps<'db> = &short.steps;
    if args.len() != from.param_count {
        return false;
    }
    let (to, span, at_panic): (Place<'db>, Span, Option<CleanupId>) = (call.to.clone(), block.end_span, block.end_at_panic);
    let mut steps: Vec<Step<'db>> = Vec::new();
    let mut push = |kind: StepKind<'db>| steps.push(Step { kind, span, at_panic });

    let mut locals: Vec<LocalId> = Vec::with_capacity(from.locals.len());
    // A place that only this call writes to is where the function writes to.
    // Not the own result: that one is never split into its fields.
    let returned: Ty<'db> = from.local(RETURNED).ty;
    let is_own: bool = to.path.is_empty() && to.local != RETURNED && about[to.local.0 as usize].writes == 1 && into.local(to.local).ty == returned;
    locals.push(if is_own { to.local } else { new_local(into, returned) });
    for (index, arg) in args.into_iter().enumerate() {
        let ty: Ty<'db> = from.locals[index + 1].ty;
        match own_local(into, about, &arg, ty) {
            Some(own) => locals.push(own),
            None => {
                let param: LocalId = new_local(into, ty);
                locals.push(param);
                push(StepKind::Set { to: Place::of(param), value: Value::Use(arg) });
            }
        }
    }
    locals.extend(from.locals[from.param_count + 1..].iter().map(|local| new_local(into, local.ty)));
    let numbers = Numbers { locals, first_block: into.blocks.len() as u32, first_flag: into.flag_count as u32, first_cleanup: into.cleanups.len() as u32, first_copied: into.copied.len() as u32 + 1 };
    // Each call starts with all flags false.
    (0..from.flag_count as u32).for_each(|flag| push(StepKind::SetFlag { flag: FlagId(numbers.first_flag + flag), to: false }));
    let after: BlockId = match is_own || world.layout(returned).is_ok_and(|of| of.has_no_bytes()) {
        true => then,
        false => BlockId(numbers.first_block + from.blocks.len() as u32),
    };

    into.flag_count += from.flag_count;
    into.copied.push(Copied { instance, called_at: span });
    into.copied.extend(from.copied.iter().map(|copied| Copied { called_at: numbers.span(copied.called_at), ..*copied }));
    into.cleanups.extend(from.cleanups.iter().map(|cleanup| {
        let mut cleanup: Cleanup<'db> = cleanup.clone();
        visit::places_of_cleanup(&mut cleanup, &mut |place, _| numbers.place(place));
        cleanup.flag = cleanup.flag.map(|flag| FlagId(numbers.first_flag + flag.0));
        cleanup.then = numbers.cleanup(cleanup.then, at_panic);
        cleanup
    }));
    into.blocks.extend(from.blocks.iter().map(|block| numbers.block(block, after, at_panic)));
    if after != then {
        let value: Value<'db> = Value::Use(Operand::Move(Place::of(numbers.locals[RETURNED.0 as usize])));
        into.blocks.push(Block { steps: vec![Step { kind: StepKind::Set { to, value }, span, at_panic }], end: End::Goto(then), end_span: span, end_at_panic: None });
    }
    let block: &mut Block<'db> = &mut into.blocks[at.0 as usize];
    block.steps.extend(steps);
    block.end = End::Goto(BlockId(numbers.first_block + START.0));
    block.end_at_panic = None;
    true
}

fn new_local<'db>(steps: &mut Steps<'db>, ty: Ty<'db>) -> LocalId {
    steps.locals.push(Local { ty, name: None });
    LocalId(steps.locals.len() as u32 - 1)
}

/// A closure's own steps have its parameters one by one, a call of it has them
/// in a tuple.
fn args_one_by_one<'db>(world: &World<'db>, steps: &Steps<'db>, instance: Instance<'db>, args: &[Operand<'db>]) -> Option<Vec<Operand<'db>>> {
    if !matches!(instance.what, What::Closure(_)) {
        return Some(args.to_vec());
    }
    let [this, tuple] = args else { return None };
    let TyKind::Tuple(items) = type_of_operand(world, &steps.locals, tuple)?.kind() else { return None };
    let count: u32 = items.as_slice().len() as u32;
    let mut all: Vec<Operand<'db>> = vec![this.clone()];
    match tuple {
        Operand::Copy(place) => all.extend((0..count).map(|field| Operand::Copy(place.then(Part::Field(field))))),
        Operand::Move(place) => all.extend((0..count).map(|field| Operand::Move(place.then(Part::Field(field))))),
        Operand::Constant(_) if count > 0 => return None,
        Operand::Constant(_) => {}
    }
    Some(all)
}

/// The local that only this call reads: the function can have it as its
/// parameter. A reference to it is over: its value is moved.
fn own_local<'db>(steps: &Steps<'db>, about: &[About], arg: &Operand<'db>, ty: Ty<'db>) -> Option<LocalId> {
    let Operand::Move(place) = arg else { return None };
    let about: &About = &about[place.local.0 as usize];
    let is_it: bool = place.path.is_empty() && about.reads == 1 && steps.local(place.local).ty == ty;
    is_it.then_some(place.local)
}

impl Numbers {
    fn span(&self, span: Span) -> Span {
        Span { within: CopiedId(self.first_copied + span.within.0), ..span }
    }

    /// `after`: what the call's own place drops at a panic.
    fn cleanup(&self, id: Option<CleanupId>, after: Option<CleanupId>) -> Option<CleanupId> {
        id.map(|id| CleanupId(self.first_cleanup + id.0)).or(after)
    }

    fn place(&self, place: &mut Place<'_>) {
        place.local = self.locals[place.local.0 as usize];
        for part in &mut place.path {
            if let Part::Index(local) = part {
                *local = self.locals[local.0 as usize];
            }
        }
    }

    fn block<'db>(&self, block: &Block<'db>, after: BlockId, at_panic: Option<CleanupId>) -> Block<'db> {
        let mut block: Block<'db> = block.clone();
        for step in &mut block.steps {
            if let StepKind::SetFlag { flag, .. } = &mut step.kind {
                flag.0 += self.first_flag;
            }
            visit::places_of_step(&mut step.kind, &mut |place, _| self.place(place));
            step.span = self.span(step.span);
            step.at_panic = self.cleanup(step.at_panic, at_panic);
        }
        visit::places_of_end(&mut block.end, &mut |place, _| self.place(place));
        visit::targets(&mut block.end, |to| to.0 += self.first_block);
        match &mut block.end {
            End::Drop { flag: Some(flag), .. } => flag.0 += self.first_flag,
            End::Return => block.end = End::Goto(after),
            _ => {}
        }
        block.end_span = self.span(block.end_span);
        block.end_at_panic = self.cleanup(block.end_at_panic, at_panic);
        block
    }
}
