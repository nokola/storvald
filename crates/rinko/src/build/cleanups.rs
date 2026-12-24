//! What a panic drops on its way out of a function: a list for each place that
//! can panic, and no block, so that code without a panic does nothing for it.
//!
//! Up to `drops::settle` a list has all that the scopes around the place have.
//! Here it loses what has moved by then.
//!
//! Follows `elaborate_drops.rs` of rustc_mir_transform (MIT or Apache-2.0), but
//! for this: of an enum, a `Box` or an array that something was moved out of,
//! the rest is left behind.

use hir_def::{AdtId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use super::drops::Settler;
use super::moves::{Change, Flow, PathId, State};
use super::visit::{places_of_end, places_of_step};
use crate::steps::*;

/// Whether machine code adds a check to a step that panics.
pub fn can_step_panic(kind: &mut StepKind<'_>) -> bool {
    let StepKind::Set { value, .. } = kind else { return false };
    let is_checked: bool = match value {
        Value::Negate(_) => true,
        Value::Binary { op, .. } => {
            use BinaryOp::*;
            matches!(op, Add | Sub | Mul | Div | Rem | Shl | Shr)
        }
        _ => false,
    };
    is_checked || {
        let mut has_index: bool = false;
        places_of_step(kind, &mut |place, _| has_index |= is_index_checked(place));
        has_index
    }
}

pub fn can_end_panic(end: &mut End<'_>) -> bool {
    match end {
        End::Call(_) | End::Drop { .. } => true,
        End::Switch { .. } => {
            let mut has_index: bool = false;
            places_of_end(end, &mut |place, _| has_index |= is_index_checked(place));
            has_index
        }
        End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => false,
    }
}

fn is_index_checked(place: &Place<'_>) -> bool {
    place.path.iter().any(|part| matches!(part, Part::Index(_)))
}

impl<'db> Settler<'_, 'db> {
    /// Replaces every list by the one for what is there at its place.
    pub fn settle_cleanups(&mut self, flow: &Flow, order: &[BlockId]) {
        let all: Vec<Cleanup<'db>> = std::mem::take(&mut self.made.cleanups);
        if all.is_empty() {
            return;
        }
        for &block in order {
            let (Some(at_start), Some(at_end)) = (flow.at_start(block), flow.at_end(block)) else { continue };
            self.settle_steps(&all, block, at_start.clone(), flow.changes(block));
            let index: usize = block.0 as usize;
            if let Some(first) = self.made.blocks[index].start_at_panic {
                self.made.blocks[index].start_at_panic = self.settled(&all, first, at_start);
            }
            if let Some(first) = self.made.blocks[index].end_at_panic {
                // What a call takes belongs to it. What a drop drops is gone,
                // however that ends.
                let mut state: State = at_end.clone();
                let end = self.made.blocks[index].steps.len() as u32;
                let gone = flow.changes(block).iter().filter(|change| change.step == end && !change.holds);
                gone.for_each(|&change| state.apply(self.paths, change));
                if let Some(End::Drop { place, .. }) = &self.made.blocks[index].end
                    && self.paths.find(self.types, place).is_empty()
                    && let Some(path) = self.paths.root(place.local)
                {
                    // An old value in the middle of a larger one that stays.
                    // That one is left behind: it is not whole now.
                    state.apply(self.paths, Change { step: end, path, holds: false });
                }
                self.made.blocks[index].end_at_panic = self.settled(&all, first, &state);
            }
        }
    }

    fn settle_steps(&mut self, all: &[Cleanup<'db>], block: BlockId, mut state: State, changes: &[Change]) {
        let index: usize = block.0 as usize;
        if self.made.blocks[index].steps.iter().all(|step| step.at_panic.is_none()) {
            return;
        }
        let mut changes = changes.iter().peekable();
        for at in 0..self.made.blocks[index].steps.len() {
            if let Some(first) = self.made.blocks[index].steps[at].at_panic {
                let settled: Option<CleanupId> = self.settled(all, first, &state);
                self.made.blocks[index].steps[at].at_panic = settled;
            }
            while let Some(&change) = changes.next_if(|change| change.step == at as u32) {
                state.apply(self.paths, change);
            }
        }
    }

    /// The list that starts at `first`, without what is not there in `state`.
    fn settled(&mut self, all: &[Cleanup<'db>], first: CleanupId, state: &State) -> Option<CleanupId> {
        let mut locals: SmallVec<[LocalId; 8]> = SmallVec::new();
        let mut next: Option<CleanupId> = Some(first);
        while let Some(id) = next {
            locals.push(all[id.0 as usize].place.local);
            next = all[id.0 as usize].then;
        }
        let mut then: Option<CleanupId> = None;
        for local in locals.into_iter().rev() {
            if let Some(path) = self.paths.root(local) {
                then = self.clean_path(path, state, then);
            }
        }
        then
    }

    /// `then`, with what the path still holds before it.
    fn clean_path(&mut self, path: PathId, state: &State, then: Option<CleanupId>) -> Option<CleanupId> {
        let (may_hold, may_lack) = self.look_inside(path, state);
        if !may_hold || !self.types.has_effect_when_dropped(self.paths.get(path).ty) {
            return then;
        }
        let is_in_parts: bool = !self.paths.get(path).children.is_empty();
        if may_lack && is_in_parts || self.is_running_coroutine(path) {
            return self.clean_parts(path, state, then);
        }
        let flag: Option<FlagId> = may_lack.then(|| self.flag(path));
        Some(self.cleanup(Cleanup::new(self.paths.get(path).place.clone(), flag, then)))
    }

    fn clean_parts(&mut self, path: PathId, state: &State, mut then: Option<CleanupId>) -> Option<CleanupId> {
        let ty: Ty<'db> = self.types.normalize(self.paths.get(path).ty);
        let count: usize = match ty.kind() {
            TyKind::Adt(def, _) => match def.def_id() {
                AdtId::StructId(id) if !ty.is_box() => VariantId::from(id).fields(self.types.db).len(),
                _ => 0,
            },
            TyKind::Tuple(fields) => fields.as_slice().len(),
            _ => self.types.captured(ty).and_then(|all| all.as_tuple()).map_or(0, |all| all.as_slice().len()),
        };
        for field in (0..count as u32).rev() {
            let part = Part::Field(field);
            if let Some(child) = self.paths.get(path).child(part) {
                then = self.clean_path(child, state, then);
            } else if state.may_hold(path)
                && self.types.field(ty, None, field).is_some_and(|ty| self.types.has_effect_when_dropped(ty))
            {
                let flag: Option<FlagId> = state.may_lack(path).then(|| self.flag(path));
                then = Some(self.cleanup(Cleanup::new(self.paths.get(path).place.then(part), flag, then)));
            }
        }
        then
    }

    fn cleanup(&mut self, cleanup: Cleanup<'db>) -> CleanupId {
        let all: &mut Vec<Cleanup<'db>> = &mut self.made.cleanups;
        *self.cleanups.entry(cleanup).or_insert_with_key(|cleanup| {
            all.push(cleanup.clone());
            CleanupId(all.len() as u32 - 1)
        })
    }
}
