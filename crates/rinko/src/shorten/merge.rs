//! Makes one local of two where one only hands its value on to the other.
//!
//! Needed because a function's result, and what it gets, go through locals in
//! between: each is a copy, and a large one a copy in memory.

use super::jumps::in_loops;
use super::locals::{About, about_locals_with};
use crate::steps::*;
use crate::world::World;

/// Whether anything is different now.
pub(super) fn merge<'db>(world: &World<'db>, steps: &mut Steps<'db>, may_be_unset: &[bool]) -> bool {
    let about: Vec<About> = about_locals_with(steps, may_be_unset);
    let is_in_loop: Vec<bool> = in_loops(steps);
    let is_param = |local: LocalId| (1..=steps.param_count).contains(&(local.0 as usize));
    // By `LocalId`: the local it is one with.
    let mut same_as: Vec<LocalId> = (0..steps.locals.len() as u32).map(LocalId).collect();
    let mut is_in_pair: Vec<bool> = vec![false; steps.locals.len()];
    for (block, is_in_loop) in steps.blocks.iter().zip(is_in_loop) {
        for step in &block.steps {
            let StepKind::Set { to, value: Value::Use(from) } = &step.kind else { continue };
            let (Operand::Copy(place) | Operand::Move(place)) = from else { continue };
            if !to.path.is_empty() || !place.path.is_empty() {
                continue;
            }
            let (to, from, is_moved): (LocalId, LocalId, bool) = (to.local, place.local, matches!(from, Operand::Move(_)));
            // Each is part of one pair at a time.
            if to == from || is_in_pair[to.0 as usize] || is_in_pair[from.0 as usize] || !can_be_one(world, steps, &about, to, from, is_moved) {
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
    }
    has_changed
}

/// Whether `to` can have the memory of `from`, whose value it gets.
///
/// Each is set in one step. Where `from` is set again, in a loop, `to` is over:
/// it is not read before it is set again too.
fn can_be_one<'db>(world: &World<'db>, steps: &Steps<'db>, about: &[About], to: LocalId, from: LocalId, is_moved: bool) -> bool {
    let (about_to, about_from): (&About, &About) = (&about[to.0 as usize], &about[from.0 as usize]);
    let ty = steps.local(from).ty;
    about_to.writes == 1
        && !about_to.may_be_unset
        && about_from.writes == 1
        && about_from.reads == 1
        && steps.local(to).ty == ty
        // A reference to a value that was moved is over. One to a value that
        // was copied would see what happens to the copy.
        && (!about_from.is_borrowed || (is_moved && !about_from.is_dropped_at_panic && !world.is_copy(ty)))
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
