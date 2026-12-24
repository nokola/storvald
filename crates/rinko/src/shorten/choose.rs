//! Works a `bool` out where the steps have a way for each answer: `matches!(x,
//! 2 | 3)` is a question with two ways, and each only writes `true` or
//! `false`.
//!
//! Needed because a processor guesses which way comes next, and a wrong guess
//! costs as much as twenty sums.

use hir_ty::next_solver::Ty;

use super::types::type_of_operand;
use crate::steps::*;
use crate::world::World;

/// More questions than this cost more than a wrong guess now and then.
const QUESTIONS_AT_MOST: usize = 4;

/// What a block does that only writes a `bool` and goes on.
#[derive(Clone, Copy, PartialEq)]
struct Writes {
    to: LocalId,
    is_true: bool,
    then: BlockId,
}

/// Whether anything is different now.
pub(super) fn choose<'db>(world: &World<'db>, steps: &mut Steps<'db>) -> bool {
    let writes: Vec<Option<Writes>> = steps.blocks.iter().map(writes).collect();
    let bool: Ty<'db> = world.interner().default_types().types.bool;
    let mut has_changed: bool = false;
    let Steps { blocks, locals, .. } = steps;
    for block in blocks {
        let End::Switch { value, targets, otherwise } = &block.end else { continue };
        let Some(rest) = writes[otherwise.0 as usize] else { continue };
        let all: Option<Vec<(u128, Writes)>> = targets.iter().map(|(bits, to)| Some((*bits, writes[to.0 as usize]?))).collect();
        let Some(all) = all.filter(|all| all.iter().all(|(_, one)| (one.to, one.then) == (rest.to, rest.then))) else { continue };
        let Some(ty) = type_of_operand(world, locals, value) else { continue };
        // Those that differ from the rest.
        let numbers: Vec<u128> = all.iter().filter(|(_, one)| one.is_true != rest.is_true).map(|(bits, _)| *bits).collect();
        if numbers.len() > QUESTIONS_AT_MOST {
            continue;
        }
        let (value, mut answers): (Operand<'db>, Vec<Value<'db>>) = (as_copy(value), Vec::new());
        for bits in numbers {
            let op: BinaryOp = if rest.is_true { BinaryOp::Ne } else { BinaryOp::Eq };
            answers.push(Value::Binary { op, left: value.clone(), right: Operand::Constant(Constant::Bits { bits, ty }) });
        }
        // All of them say `Ne`, or one of them `Eq`.
        let together: BinaryOp = if rest.is_true { BinaryOp::BitAnd } else { BinaryOp::BitOr };
        let mut push = |to: LocalId, value: Value<'db>| block.steps.push(Step::new(StepKind::Set { to: Place::of(to), value }, block.end_span));
        let mut so_far: Option<LocalId> = None;
        for answer in answers {
            let mut new = |value: Value<'db>| {
                locals.push(Local { ty: bool, name: None });
                let new = LocalId(locals.len() as u32 - 1);
                push(new, value);
                new
            };
            let answer: LocalId = new(answer);
            so_far = Some(match so_far {
                None => answer,
                Some(before) => new(Value::Binary { op: together, left: Operand::Copy(Place::of(before)), right: Operand::Copy(Place::of(answer)) }),
            });
        }
        push(
            rest.to,
            Value::Use(match so_far {
                Some(answer) => Operand::Copy(Place::of(answer)),
                None => Operand::Constant(Constant::Bits { bits: u128::from(rest.is_true), ty: bool }),
            }),
        );
        block.end = End::Goto(rest.then);
        has_changed = true;
    }
    has_changed
}

fn writes(block: &Block<'_>) -> Option<Writes> {
    let ([Step { kind: StepKind::Set { to, value: Value::Use(Operand::Constant(Constant::Bits { bits, ty })) }, .. }], End::Goto(then)) = (block.steps.as_slice(), &block.end) else { return None };
    (to.path.is_empty() && ty.is_bool()).then_some(Writes { to: to.local, is_true: *bits & 1 == 1, then: *then })
}

fn as_copy<'db>(operand: &Operand<'db>) -> Operand<'db> {
    match operand {
        Operand::Move(place) => Operand::Copy(place.clone()),
        other => other.clone(),
    }
}
