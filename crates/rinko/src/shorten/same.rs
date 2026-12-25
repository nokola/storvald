//! Works a sum out once where the source asks for it twice, and puts two sums
//! with known numbers into one.
//!
//! Needed because `cells[(y - 1) * WIDTH + x]` stands next to `cells[(y - 1) *
//! WIDTH + x + 1]`, and each `-`, `*` and `+` has a check. What was checked
//! once needs no other check.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::Checks;
use super::jumps::Before;
use super::locals::About;
use super::types::low_bytes;
use super::unused::only_answers;
use super::visit;
use crate::steps::*;
use crate::world::{Instance, World};

/// What a step works out of values that stay as they are.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Sum<'db> {
    Binary(BinaryOp, Operand<'db>, Operand<'db>),
    Cast(Cast, Operand<'db>, Ty<'db>),
    Not(Operand<'db>),
    Negate(Operand<'db>),
    Len(Place<'db>),
    Intrinsic(Instance<'db>, Vec<Operand<'db>>),
}

/// A local that has the answer.
#[derive(Clone, Copy)]
struct Answer {
    local: LocalId,
    block: BlockId,
    /// Whether the program would have stopped if it did not fit.
    is_checked: bool,
}

struct Finder<'a, 'db> {
    world: &'a World<'db>,
    about: &'a [About],
    before: &'a Before,
    answers: FxHashMap<Sum<'db>, Vec<Answer>>,
    /// The checked `+` and `-` with a known number that made a local.
    made_by: FxHashMap<LocalId, (BinaryOp, Operand<'db>, u128)>,
}

/// Whether anything is different now.
pub(super) fn reuse<'db>(world: &World<'db>, steps: &mut Steps<'db>, checks: &Checks, about: &[About], before: &Before) -> bool {
    let mut find = Finder { world, about, before, answers: FxHashMap::default(), made_by: FxHashMap::default() };
    let mut has_changed: bool = false;
    let Steps { blocks, locals, .. } = steps;
    for (index, block) in blocks.iter_mut().enumerate() {
        for step in &mut block.steps {
            let is_checked: bool = checks.are_for_overflow(step.span);
            if let StepKind::Set { value, .. } = &mut step.kind {
                has_changed |= is_checked && find.shorten(value);
            }
            has_changed |= find.reuse(BlockId(index as u32), &mut step.kind, locals, is_checked);
        }
    }
    has_changed
}

impl<'db> Finder<'_, 'db> {
    fn reuse(&mut self, block: BlockId, step: &mut StepKind<'db>, locals: &[Local<'db>], is_checked: bool) -> bool {
        let Some(sum) = self.sum(step, locals) else { return false };
        let to: Place<'db> = match step {
            StepKind::Set { to, .. } | StepKind::Intrinsic(Call { to, .. }) => to.clone(),
            StepKind::SetFlag { .. } => return false,
        };
        let answers: &mut Vec<Answer> = self.answers.entry(sum).or_default();
        if let Some(known) = answers.iter().find(|one| (one.is_checked || !is_checked) && self.before.comes_before(one.block, block)) {
            *step = StepKind::Set { to, value: Value::Use(Operand::Copy(Place::of(known.local))) };
            return true;
        }
        if to.path.is_empty() && to.local != RETURNED && self.about[to.local.0 as usize].keeps_its_value() {
            answers.push(Answer { local: to.local, block, is_checked });
            if let (true, StepKind::Set { value: Value::Binary { op: op @ (BinaryOp::Add | BinaryOp::Sub), left, right }, .. }) = (is_checked, &*step)
                && let (Some(from), Some(number)) = (self.lasting(left), self.whole_number(right))
            {
                self.made_by.insert(to.local, (*op, from, number));
            }
        }
        false
    }

    /// `x + 2 - 1` as `x + 1`. The first one had its check: `x + 1` fits too.
    fn shorten(&self, value: &mut Value<'db>) -> bool {
        let Value::Binary { op: op @ (BinaryOp::Add | BinaryOp::Sub), left, right: right @ Operand::Constant(_) } = value else { return false };
        let (Operand::Copy(place) | Operand::Move(place)) = &*left else { return false };
        let (Some(number), true) = (self.whole_number(right), place.path.is_empty()) else { return false };
        let Some((first, from, first_number)) = self.made_by.get(&place.local) else { return false };
        if first == op || number > *first_number {
            return false;
        }
        (*op, *left) = (*first, from.clone());
        if let Operand::Constant(Constant::Bits { bits, .. }) = right {
            *bits = first_number - number;
        }
        true
    }

    /// The number, when it is whole and not below 0.
    fn whole_number(&self, operand: &Operand<'db>) -> Option<u128> {
        let Operand::Constant(Constant::Bits { bits, ty }) = operand else { return None };
        let size_bytes: u64 = self.world.layout(*ty).ok()?.size_bytes();
        let bits: u128 = low_bytes(*bits, size_bytes);
        match ty.kind() {
            TyKind::Uint(_) => Some(bits),
            TyKind::Int(_) if bits >> (size_bytes * 8 - 1) == 0 => Some(bits),
            _ => None,
        }
    }

    /// `None`: it reads something that can change, or it is no sum.
    fn sum(&self, step: &StepKind<'db>, locals: &[Local<'db>]) -> Option<Sum<'db>> {
        let (to, value): (&Place<'db>, &Value<'db>) = match step {
            StepKind::Set { to, value } => (to, value),
            StepKind::Intrinsic(call) => {
                let intrinsic: Instance<'db> = only_answers(call)?;
                let args: Option<Vec<Operand<'db>>> = call.args.iter().map(|arg| self.lasting(arg)).collect();
                return Some(Sum::Intrinsic(intrinsic, args?));
            }
            StepKind::SetFlag { .. } => return None,
        };
        Some(match value {
            // `&*pointer` is `pointer`.
            Value::Address(place) if *place.path == [Part::Deref] && to.path.is_empty() => Sum::Cast(Cast::Pointer, self.lasting(&Operand::Copy(Place::of(place.local)))?, locals[to.local.0 as usize].ty),
            Value::Binary { op, left, right } => Sum::Binary(*op, self.lasting(left)?, self.lasting(right)?),
            Value::Cast { how: how @ (Cast::Number | Cast::Pointer), from, to } => Sum::Cast(*how, self.lasting(from)?, *to),
            Value::Not(from) => Sum::Not(self.lasting(from)?),
            Value::Negate(from) => Sum::Negate(self.lasting(from)?),
            // The length is in the pointer.
            Value::Len(place) if *place.path == [Part::Deref] && self.is_lasting(&Place::of(place.local)) => Sum::Len(place.clone()),
            _ => return None,
        })
    }

    fn lasting(&self, operand: &Operand<'db>) -> Option<Operand<'db>> {
        match operand {
            Operand::Copy(place) | Operand::Move(place) => self.is_lasting(place).then(|| Operand::Copy(place.clone())),
            Operand::Constant(Constant::Bits { .. }) => Some(operand.clone()),
            Operand::Constant(_) => None,
        }
    }

    fn is_lasting(&self, place: &Place<'db>) -> bool {
        self.about[place.local.0 as usize].keeps_its_value() && visit::is_in_local(place) && visit::indexes_in(place).next().is_none()
    }
}
