//! Makes one local of two where one only hands its value on to the other.
//!
//! Needed because a function's result, and what it gets, go through locals in
//! between: each is a copy, and a large one a copy in memory.

use super::jumps::in_loops;
use super::locals::About;
use crate::steps::*;
use crate::world::World;

/// Whether anything is different now.
pub(super) fn merge<'db>(world: &World<'db>, steps: &mut Steps<'db>, about: &[About]) -> bool {
    if !has_pair(world, steps, about) {
        return false;
    }
    let is_in_loop: Vec<bool> = in_loops(steps);
    let is_param = |local: LocalId| (1..=steps.param_count).contains(&(local.0 as usize));
    // By `LocalId`: the local it is one with.
    let mut same_as: Vec<LocalId> = (0..steps.locals.len() as u32).map(LocalId).collect();
    let mut is_in_pair: Vec<bool> = vec![false; steps.locals.len()];
    for (block, is_in_loop) in steps.blocks.iter().zip(is_in_loop) {
        for step in &block.steps {
            let Some((to, from, is_moved)) = handed_on(step) else { continue };
            // Each is part of one pair at a time.
            if is_in_pair[to.0 as usize] || is_in_pair[from.0 as usize] || !can_be_one(world, steps, about, to, from, is_moved) {
                continue;
            }
            // Who has its address may read the value of the turn before.
            if is_in_loop && about[to.0 as usize].is_borrowed {
                continue;
            }
            // What the caller has a place for keeps its own.
            match (to == RETURNED, is_param(from)) {
                (true, true) => continue,
                (true, false) => same_as[from.0 as usize] = to,
                (false, _) => same_as[to.0 as usize] = from,
            }
            is_in_pair[to.0 as usize] = true;
            is_in_pair[from.0 as usize] = true;
        }
    }
    let has_changed: bool = is_in_pair.contains(&true);
    if has_changed {
        rename(steps, &same_as);
        // To `separate` the copy would be another value, with a local of its
        // own.
        steps.blocks.iter_mut().for_each(|block| block.steps.retain(|step| !is_onto_itself(step)));
    }
    has_changed
}

fn has_pair<'db>(world: &World<'db>, steps: &Steps<'db>, about: &[About]) -> bool {
    let mut pairs = steps.blocks.iter().flat_map(|block| &block.steps).filter_map(handed_on);
    pairs.any(|(to, from, is_moved)| can_be_one(world, steps, about, to, from, is_moved))
}

/// The local that gets the whole value of another one, that one, and whether
/// the value is moved.
fn handed_on(step: &Step<'_>) -> Option<(LocalId, LocalId, bool)> {
    let StepKind::Set { to, value: Value::Use(from @ (Operand::Copy(place) | Operand::Move(place))) } = &step.kind else { return None };
    let is_whole: bool = to.path.is_empty() && place.path.is_empty() && to.local != place.local;
    is_whole.then_some((to.local, place.local, matches!(from, Operand::Move(_))))
}

/// Whether `to` can have the memory of `from`, whose value it gets.
///
/// Each is set in one step, and none is read before that. So every way that
/// reads `to` sets `from`, then `to`, then reads it, in each turn of a loop.
///
/// WARNING: both halves are needed. In `loop { old = last; last = new; use(old)
/// }` the copy reads what the turn before has set, and `old` is still read when
/// `last` has its next value. `last` may be unset there: the first turn has none.
fn can_be_one<'db>(world: &World<'db>, steps: &Steps<'db>, about: &[About], to: LocalId, from: LocalId, is_moved: bool) -> bool {
    let (about_to, about_from): (&About, &About) = (&about[to.0 as usize], &about[from.0 as usize]);
    let ty = steps.local(from).ty;
    about_to.writes == 1
        && !about_to.may_be_unset
        && about_from.writes == 1
        && !about_from.may_be_unset
        && about_from.reads == 1
        && steps.local(to).ty == ty
        // A reference to a value that was moved is over. One to a value that
        // was copied would see what happens to the copy.
        && (!about_from.is_borrowed || (is_moved && !about_from.is_dropped_at_panic && !world.is_copy(ty)))
}

/// `x = x`.
pub(super) fn is_onto_itself(step: &Step<'_>) -> bool {
    matches!(&step.kind, StepKind::Set { to, value: Value::Use(Operand::Copy(from) | Operand::Move(from)) } if to == from && super::visit::indexes_in(to).next().is_none())
}

fn rename<'db>(steps: &mut Steps<'db>, same_as: &[LocalId]) {
    super::visit::places(steps, &mut |place, _| {
        place.local = same_as[place.local.0 as usize];
        for part in &mut place.path {
            if let Part::Index(local) = part {
                *local = same_as[local.0 as usize];
            }
        }
    });
}
