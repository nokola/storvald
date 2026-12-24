//! Works a `bool` out where the steps have a way for each answer: `matches!(x,
//! 2 | 3)` is a question with two ways, and each only writes `true` or
//! `false`. A way may ask a little itself: `a && b < 3`.
//!
//! Needed because a processor guesses which way comes next, and a wrong guess
//! costs as much as twenty sums.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::locals::About;
use super::types::type_of_operand;
use crate::steps::*;
use crate::world::World;

/// More sums than this cost more than a wrong guess now and then.
const SUMS_AT_MOST: usize = 12;

/// What a block does that only works a `bool` out and goes on.
struct Way<'a, 'db> {
    to: LocalId,
    /// Sums that can't fail.
    before: &'a [Step<'db>],
    /// What goes into `to`.
    value: &'a Value<'db>,
    then: BlockId,
}

/// Numbers next to each other: one question tells whether a number without a
/// sign is one of them.
struct Numbers {
    first: u128,
    count: u128,
}

/// The sums that take the place of a question, before they are put into its
/// block.
struct Sums<'a, 'db> {
    steps: Vec<StepKind<'db>>,
    locals: &'a mut Vec<Local<'db>>,
    bool: Ty<'db>,
}

/// Whether anything is different now.
pub(super) fn choose<'db>(world: &World<'db>, steps: &mut Steps<'db>, about: &[About]) -> bool {
    let bool: Ty<'db> = world.interner().default_types().types.bool;
    let mut has_changed: bool = false;
    let Steps { blocks, locals, .. } = steps;
    for index in 0..blocks.len() {
        let locals_before: usize = locals.len();
        let mut sums = Sums { steps: Vec::new(), locals, bool };
        let Some(then) = in_place_of(world, blocks, &blocks[index], about, &mut sums) else {
            locals.truncate(locals_before);
            continue;
        };
        let new: Vec<StepKind<'db>> = sums.steps;
        let block: &mut Block<'db> = &mut blocks[index];
        block.steps.extend(new.into_iter().map(|kind| Step::new(kind, block.end_span)));
        block.end = End::Goto(then);
        has_changed = true;
    }
    has_changed
}

/// Writes the sums that take the place of the question at the end of `block`.
/// Returns where it goes on then.
fn in_place_of<'db>(world: &World<'db>, blocks: &[Block<'db>], block: &Block<'db>, about: &[About], sums: &mut Sums<'_, 'db>) -> Option<BlockId> {
    let End::Switch { value, targets, otherwise } = &block.end else { return None };
    let way = |to: BlockId| way(&blocks[to.0 as usize], about).filter(|way| sums.locals[way.to.0 as usize].ty.is_bool());
    let rest: Way<'_, 'db> = way(*otherwise)?;
    let ty: Ty<'db> = type_of_operand(world, sums.locals, value)?;
    let has_no_sign: bool = matches!(ty.kind(), TyKind::Uint(_));
    let mut ways: Vec<(Numbers, Way<'_, 'db>)> = Vec::new();
    for (bits, to) in targets {
        let one: Way<'_, 'db> = way(*to).filter(|one| (one.to, one.then) == (rest.to, rest.then))?;
        let answer: Option<bool> = known(one.value);
        // What the rest answers too needs no question.
        if answer.is_some() && answer == known(rest.value) {
            continue;
        }
        match ways.last_mut() {
            Some((numbers, last)) if has_no_sign && answer.is_some() && answer == known(last.value) && *bits == numbers.first + numbers.count => numbers.count += 1,
            _ => ways.push((Numbers { first: *bits, count: 1 }, one)),
        }
    }
    if ways.len() > SUMS_AT_MOST {
        return None;
    }
    let number = |bits: u128| Operand::Constant(Constant::Bits { bits, ty });
    let is_one_of = |numbers: &Numbers, is_it: bool, sums: &mut Sums<'_, 'db>| match numbers.count {
        1 => Value::Binary { op: if is_it { BinaryOp::Eq } else { BinaryOp::Ne }, left: as_copy(value), right: number(numbers.first) },
        _ => {
            let from_first: LocalId = sums.set(ty, Value::Binary { op: BinaryOp::SubWraps, left: as_copy(value), right: number(numbers.first) });
            Value::Binary { op: if is_it { BinaryOp::Lt } else { BinaryOp::Ge }, left: Operand::Copy(Place::of(from_first)), right: number(numbers.count) }
        }
    };
    let mut answer: Option<LocalId> = None;
    // The rest counts where none of the others does.
    if known(rest.value) != Some(false) {
        let mut is_rest: Option<LocalId> = None;
        for (numbers, _) in &ways {
            let is_other: Value<'db> = is_one_of(numbers, false, sums);
            is_rest = Some(sums.and(is_rest, is_other));
        }
        answer = Some(sums.answer_of(is_rest, &rest));
    }
    for (numbers, one) in ways.iter().filter(|(_, one)| known(one.value) != Some(false)) {
        let is_it: Value<'db> = is_one_of(numbers, true, sums);
        let is_it: LocalId = sums.answer(is_it);
        let one: LocalId = sums.answer_of(Some(is_it), one);
        answer = Some(match answer {
            None => one,
            Some(before) => sums.answer(both(BinaryOp::BitOr, before, one)),
        });
    }
    let value: Operand<'db> = match answer {
        Some(answer) => Operand::Copy(Place::of(answer)),
        None => Operand::Constant(Constant::Bits { bits: 0, ty: sums.bool }),
    };
    sums.steps.push(StepKind::Set { to: Place::of(rest.to), value: Value::Use(value) });
    (sums.steps.len() <= SUMS_AT_MOST).then_some(rest.then)
}

impl<'db> Sums<'_, 'db> {
    /// A new local with the answer to a question.
    fn answer(&mut self, value: Value<'db>) -> LocalId {
        self.set(self.bool, value)
    }

    fn set(&mut self, ty: Ty<'db>, value: Value<'db>) -> LocalId {
        self.locals.push(Local { ty, name: None });
        let new = LocalId(self.locals.len() as u32 - 1);
        self.steps.push(StepKind::Set { to: Place::of(new), value });
        new
    }

    /// `before & value`.
    fn and(&mut self, before: Option<LocalId>, value: Value<'db>) -> LocalId {
        let value: LocalId = self.answer(value);
        match before {
            None => value,
            Some(before) => self.answer(both(BinaryOp::BitAnd, before, value)),
        }
    }

    /// What `way` answers where `is_it` is true, else `false`.
    fn answer_of(&mut self, is_it: Option<LocalId>, way: &Way<'_, 'db>) -> LocalId {
        self.steps.extend(way.before.iter().map(|step| step.kind.clone()));
        match (is_it, way.value) {
            (Some(is_it), value) if known(value) == Some(true) => is_it,
            (None, Value::Use(Operand::Copy(place) | Operand::Move(place))) => place.local,
            (Some(is_it), Value::Use(Operand::Copy(place) | Operand::Move(place))) => self.answer(both(BinaryOp::BitAnd, is_it, place.local)),
            (_, value) => self.and(is_it, value.clone()),
        }
    }
}

fn both<'db>(op: BinaryOp, left: LocalId, right: LocalId) -> Value<'db> {
    Value::Binary { op, left: Operand::Copy(Place::of(left)), right: Operand::Copy(Place::of(right)) }
}

/// The block as a way of a question. Its sums are worked out on every way then:
/// none may fail, and nothing may read an older value of what they write.
fn way<'a, 'db>(block: &'a Block<'db>, about: &[About]) -> Option<Way<'a, 'db>> {
    let (last, before) = block.steps.split_last()?;
    let (StepKind::Set { to, value }, End::Goto(then)) = (&last.kind, &block.end) else { return None };
    // A local that is not in `about` yet was made for a question before this one.
    let has_one_value = |local: LocalId| about.get(local.0 as usize).is_some_and(|about| about.has_one_value());
    let is_fine = |step: &Step<'db>| matches!(&step.kind, StepKind::Set { to, value } if to.path.is_empty() && has_one_value(to.local) && is_plain_sum(value));
    let is_answer: bool = matches!(value, Value::Use(operand) if is_near(operand)) || is_plain_sum(value);
    (to.path.is_empty() && is_answer && before.len() < SUMS_AT_MOST && before.iter().all(is_fine)).then_some(Way { to: to.local, before, value, then: *then })
}

/// A number, or a local as a whole.
fn is_near(operand: &Operand<'_>) -> bool {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => place.path.is_empty(),
        Operand::Constant(constant) => matches!(constant, Constant::Bits { .. }),
    }
}

/// Whether it can be worked out where its answer is not needed: it neither
/// panics nor reads through a pointer.
fn is_plain_sum(value: &Value<'_>) -> bool {
    use BinaryOp::*;
    match value {
        Value::Binary { op: Eq | Ne | Lt | Le | Gt | Ge | BitAnd | BitOr | BitXor | AddWraps | SubWraps, left, right } => is_near(left) && is_near(right),
        Value::Not(operand) => is_near(operand),
        _ => false,
    }
}

/// The answer, where it is a constant.
fn known(value: &Value<'_>) -> Option<bool> {
    match value {
        Value::Use(Operand::Constant(Constant::Bits { bits, .. })) => Some(*bits & 1 == 1),
        _ => None,
    }
}

fn as_copy<'db>(operand: &Operand<'db>) -> Operand<'db> {
    match operand {
        Operand::Move(place) => Operand::Copy(place.clone()),
        other => other.clone(),
    }
}
