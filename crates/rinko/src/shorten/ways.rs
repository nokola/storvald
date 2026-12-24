//! Follows the numbers that are known on each way through a function, and
//! leaves out the questions whose answer is known there.
//!
//! Needed because `next()` makes a `Some` that the loop around it takes apart
//! at once: on the way with an item the loop need not ask again.

use std::cell::Cell;

use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::fill::{known_way, worked_out};
use super::locals::About;
use super::once::index_by_number;
use super::types::is_number;
use super::visit;
use crate::steps::*;
use crate::world::{Resolved, World};

/// A block with a question is copied to the ways that know the answer when it
/// has no more steps than this.
const STEPS_AT_MOST: usize = 12;
/// A loop that is known to end after so many turns is written out, when it has
/// no more steps than this then: `for axis in 0..3`.
const TURNS_AT_MOST: usize = 8;
const WRITTEN_OUT_STEPS_AT_MOST: usize = 240;

/// Locals with a number that is known, at one place.
type Facts<'db> = FxHashMap<LocalId, Constant<'db>>;

struct Follower<'a, 'db> {
    world: &'a World<'db>,
    locals: &'a [Local<'db>],
    /// By `LocalId`: the type of one with a number that only steps change.
    number_types: Vec<Option<Ty<'db>>>,
    has_changed: bool,
}

/// Whether anything is different now. `room`: how many more steps may be
/// copied.
pub(super) fn follow<'db>(world: &World<'db>, steps: &mut Steps<'db>, about: &[About], room: &Cell<usize>) -> bool {
    let number_types = steps.locals.iter().zip(about).map(|(local, about)| Some(local.ty).filter(|ty| !about.is_borrowed && is_number(*ty))).collect();
    let goes_on: Vec<bool> = go_on(steps, about);
    let locals: Vec<Local<'db>> = std::mem::take(&mut steps.locals);
    let mut follow = Follower { world, locals: &locals, number_types, has_changed: false };
    let from: Vec<Vec<BlockId>> = from_blocks(steps);
    let mut at_end: Vec<Option<Facts<'db>>> = vec![None; steps.blocks.len()];
    for index in 0..steps.blocks.len() {
        let mut facts: Facts<'db> = follow.at_start(steps, &from[index], &at_end, BlockId(index as u32));
        let Block { steps, end, .. } = &mut steps.blocks[index];
        steps.iter_mut().for_each(|step| follow.step(&mut step.kind, &mut facts));
        follow.end(end, &facts);
        facts.retain(|local, _| goes_on[local.0 as usize]);
        at_end[index] = Some(facts);
    }
    // Goes on with the copies: the next question can have a known answer there.
    let mut index: usize = 0;
    while index < at_end.len() {
        let mut to: Vec<BlockId> = Vec::new();
        visit::targets(&mut steps.blocks[index].end, |target| to.push(*target));
        for (at, question) in to.into_iter().enumerate() {
            let block: &Block<'db> = &steps.blocks[question.0 as usize];
            if !matches!(block.end, End::Switch { .. }) || from[question.0 as usize].len() < 2 {
                continue;
            }
            let Some(mut facts) = at_end[index].clone() else { continue };
            follow.edge(&steps.blocks[index].end, question, &mut facts);
            let Some(copy) = follow.answered(block, question, &mut facts).filter(|copy| copy.steps.len() < room.get()) else { continue };
            room.set(room.get() - copy.steps.len() - 1);
            follow.has_changed = true;
            steps.blocks.push(copy);
            facts.retain(|local, _| goes_on[local.0 as usize]);
            at_end.push(Some(facts));
            let new = BlockId(steps.blocks.len() as u32 - 1);
            let mut nth: usize = 0;
            visit::targets(&mut steps.blocks[index].end, |target| {
                if nth == at {
                    *target = new;
                }
                nth += 1;
            });
        }
        index += 1;
    }
    let has_changed: bool = follow.has_changed;
    steps.locals = locals;
    has_changed
}

/// By `LocalId`: whether its number is worth to know in the blocks after.
///
/// Not when one step sets it: `once` writes that number wherever it is read.
fn go_on(steps: &Steps<'_>, about: &[About]) -> Vec<bool> {
    let mut goes_on: Vec<bool> = about.iter().map(|about| about.writes > 1).collect();
    for block in &steps.blocks {
        if let End::Switch { value: Operand::Copy(place) | Operand::Move(place), .. } = &block.end {
            goes_on[place.local.0 as usize] = true;
        }
    }
    goes_on
}

/// By `BlockId`: the blocks that lead there, each once for every way.
fn from_blocks(steps: &mut Steps<'_>) -> Vec<Vec<BlockId>> {
    let mut from: Vec<Vec<BlockId>> = vec![Vec::new(); steps.blocks.len()];
    for (index, block) in steps.blocks.iter_mut().enumerate() {
        visit::targets(&mut block.end, |to| from[to.0 as usize].push(BlockId(index as u32)));
    }
    from
}

impl<'db> Follower<'_, 'db> {
    /// What every way to the block agrees on. One that comes back from a loop
    /// is not known yet, and agrees on nothing.
    fn at_start(&self, steps: &Steps<'db>, from: &[BlockId], at_end: &[Option<Facts<'db>>], block: BlockId) -> Facts<'db> {
        let mut together: Option<Facts<'db>> = None;
        for before in from {
            let Some(facts) = &at_end[before.0 as usize] else { return Facts::default() };
            let mut facts: Facts<'db> = facts.clone();
            self.edge(&steps.blocks[before.0 as usize].end, block, &mut facts);
            together = Some(match together {
                None => facts,
                Some(mut together) => {
                    together.retain(|local, number| facts.get(local) == Some(number));
                    together
                }
            });
        }
        // A way leads to the function's start from outside too.
        together.filter(|_| block != START).unwrap_or_default()
    }

    /// What the way from `end` to `to` says about the number it asked for.
    fn edge(&self, end: &End<'db>, to: BlockId, facts: &mut Facts<'db>) {
        let End::Switch { value: Operand::Copy(place) | Operand::Move(place), targets, otherwise } = end else { return };
        let Some(ty) = self.number_type(place) else { return };
        let mut answers = targets.iter().filter(|(_, target)| *target == to).map(|(bits, _)| *bits);
        let bits: Option<u128> = match (answers.next(), answers.next()) {
            (Some(bits), None) if *otherwise != to => Some(bits),
            // The other one of two.
            (None, None) if ty.is_bool() && targets.len() == 1 => Some(targets[0].0 ^ 1),
            _ => None,
        };
        if let Some(bits) = bits {
            facts.insert(place.local, Constant::Bits { bits, ty });
        }
    }

    /// The block for a way that knows what it asks: it goes straight on. `None`:
    /// this one does not know, or it would become too long. `facts`: what is
    /// known before it, and then what is known after it.
    ///
    /// A block that leads to itself is a loop. All of its turns are written
    /// out, or none.
    fn answered(&mut self, block: &Block<'db>, id: BlockId, facts: &mut Facts<'db>) -> Option<Block<'db>> {
        let had_changed: bool = self.has_changed;
        let (mut is_loop, mut all): (bool, Vec<Step<'db>>) = (false, Vec::new());
        visit::targets(&mut block.end.clone(), |to| is_loop |= *to == id);
        let (turns, steps_at_most): (usize, usize) = if is_loop { (TURNS_AT_MOST, WRITTEN_OUT_STEPS_AT_MOST) } else { (1, STEPS_AT_MOST) };
        let mut to: Option<BlockId> = Some(id);
        for _ in 0..turns {
            if to != Some(id) || all.len() + block.steps.len() > steps_at_most {
                break;
            }
            let mut copy: Block<'db> = block.clone();
            copy.steps.iter_mut().for_each(|step| self.step(&mut step.kind, facts));
            self.end(&mut copy.end, facts);
            all.extend(copy.steps);
            to = match copy.end {
                End::Goto(to) => Some(to),
                _ => None,
            };
        }
        self.has_changed = had_changed;
        let to: BlockId = to.filter(|to| *to != id)?;
        Some(Block { steps: all, end: End::Goto(to), ..block.clone() })
    }

    fn number_type(&self, place: &Place<'db>) -> Option<Ty<'db>> {
        place.path.is_empty().then(|| self.number_types[place.local.0 as usize]).flatten()
    }

    fn known(&mut self, operand: &mut Operand<'db>, facts: &Facts<'db>) {
        if let Operand::Copy(place) | Operand::Move(place) = operand
            && place.path.is_empty()
            && let Some(number) = facts.get(&place.local)
        {
            *operand = Operand::Constant(number.clone());
            self.has_changed = true;
        }
    }

    /// An index that is known.
    fn index(&mut self, place: &mut Place<'db>, facts: &Facts<'db>) {
        if visit::indexes_in(place).next().is_some() {
            self.has_changed |= index_by_number(self.world, self.locals, place, |local| match facts.get(&local) {
                Some(Constant::Bits { bits, .. }) => Some(*bits),
                _ => None,
            });
        }
    }

    fn step(&mut self, kind: &mut StepKind<'db>, facts: &mut Facts<'db>) {
        visit::places_of_step(kind, &mut |place, _| self.index(place, facts));
        visit::operands_of_step(kind, &mut |operand| self.known(operand, facts));
        let number: Option<Constant<'db>> = match kind {
            StepKind::SetFlag { .. } => return,
            StepKind::Set { value, .. } => worked_out(self.world, value),
            StepKind::Intrinsic(_) => None,
        };
        if let Some(number) = number {
            let to: Place<'db> = match kind {
                StepKind::Set { to, .. } => to.clone(),
                StepKind::Intrinsic(call) => call.to.clone(),
                StepKind::SetFlag { .. } => return,
            };
            *kind = StepKind::Set { to, value: Value::Use(Operand::Constant(number)) };
            self.has_changed = true;
        }
        if let Some((to, same)) = unchanged(kind) {
            *kind = StepKind::Set { to, value: Value::Use(same) };
            self.has_changed = true;
        }
        match &*kind {
            StepKind::Set { to, value: Value::Use(Operand::Constant(number @ Constant::Bits { ty, .. })) } if is_number(*ty) && self.number_type(to).is_some() => {
                facts.insert(to.local, number.clone());
            }
            StepKind::Set { to, .. } | StepKind::Intrinsic(Call { to, .. }) => {
                if visit::is_in_local(to) {
                    facts.remove(&to.local);
                }
            }
            StepKind::SetFlag { .. } => {}
        }
    }

    fn end(&mut self, end: &mut End<'db>, facts: &Facts<'db>) {
        visit::places_of_end(end, &mut |place, _| self.index(place, facts));
        visit::operands_of_end(end, &mut |operand| self.known(operand, facts));
        if let End::Switch { value, targets, otherwise } = end
            && let Some(to) = known_way(self.world, value, targets, *otherwise)
        {
            *end = End::Goto(to);
            self.has_changed = true;
        }
    }
}

/// Where the answer goes and the number itself, when nothing is done to it:
/// `x + 0`, `x * 1`, a pointer moved by 0 items.
fn unchanged<'db>(kind: &StepKind<'db>) -> Option<(Place<'db>, Operand<'db>)> {
    let is = |operand: &Operand<'db>, wanted: u128| matches!(operand, Operand::Constant(Constant::Bits { bits, ty }) if *bits == wanted && matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_)));
    match kind {
        StepKind::Set { to, value: Value::Binary { op, left, right } } => {
            let same: &Operand<'db> = match op {
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::AddWraps | BinaryOp::SubWraps | BinaryOp::Shl | BinaryOp::Shr | BinaryOp::BitOr | BinaryOp::BitXor if is(right, 0) => left,
                BinaryOp::Mul | BinaryOp::MulWraps | BinaryOp::Div if is(right, 1) => left,
                BinaryOp::Add | BinaryOp::AddWraps | BinaryOp::BitOr | BinaryOp::BitXor if is(left, 0) => right,
                BinaryOp::Mul | BinaryOp::MulWraps if is(left, 1) => right,
                _ => return None,
            };
            Some((to.clone(), same.clone()))
        }
        StepKind::Intrinsic(call) => {
            let (Callee::Known(resolved), [left, right]) = (&call.what, call.args.as_slice()) else { return None };
            let Resolved::Intrinsic { name, .. } = &**resolved else { return None };
            (matches!(name.as_str(), "offset" | "arith_offset") && is(right, 0)).then(|| (call.to.clone(), left.clone()))
        }
        _ => None,
    }
}
