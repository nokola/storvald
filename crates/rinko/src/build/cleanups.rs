//! What a panic drops on its way out of a function: a list for each place that
//! can panic, and no block, so that code without a panic does nothing for it.
//!
//! Up to `drops::settle` a list has all that the scopes around the place have.
//! Here it loses what has moved by then.
//!
//! Follows `elaborate_drops.rs` of rustc_mir_transform (MIT or Apache-2.0), but
//! for this: of a `Box` that something was moved out of, the memory is left
//! behind, and where that `Box` is a field, so is the rest of what it holds.

use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use super::drops::{PartToDrop, Settler, Whole};
use super::moves::{Change, Flow, PathId, State};
use crate::steps::visit::{places_of_end, places_of_step};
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
        let mut is_settled: Vec<bool> = vec![false; self.made.blocks.len()];
        for &block in order {
            let (Some(at_start), Some(at_end)) = (flow.at_start(block), flow.at_end(block)) else { continue };
            is_settled[block.0 as usize] = true;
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
                self.made.blocks[index].end_at_panic = match self.made.blocks[index].replaced_by {
                    Some(new) => self.settled_with_new(&all, first, state, block, new),
                    None => self.settled(&all, first, &state),
                };
            }
        }
        // Nothing reaches the others, so no list of theirs is made anew, and the
        // number of an old one means nothing any more.
        for (block, _) in self.made.blocks.iter_mut().zip(is_settled).filter(|(_, is_settled)| !is_settled) {
            (block.start_at_panic, block.end_at_panic) = (None, None);
            block.steps.iter_mut().for_each(|step| step.at_panic = None);
        }
    }

    /// The list for the drop at the end of `block`, which makes room for `new`.
    fn settled_with_new(&mut self, all: &[Cleanup<'db>], first: CleanupId, mut state: State, block: BlockId, new: LocalId) -> Option<CleanupId> {
        if let Some(path) = self.paths.root(new) {
            state.apply(self.paths, Change { step: 0, path, holds: false });
        }
        let put: &Cleanup<'db> = &all[first.0 as usize];
        if put.what == CleanupWhat::PutInPlace {
            let then: Option<CleanupId> = put.then.and_then(|first| self.settled(all, first, &state));
            return Some(self.cleanup(Cleanup { then, ..put.clone() }));
        }
        if let Some(End::Drop { place, .. }) = &self.made.blocks[block.0 as usize].end
            && let &[path] = self.paths.find(self.types, place).as_slice()
        {
            self.replaced = Some((path, new));
        }
        let settled: Option<CleanupId> = self.settled(all, first, &state);
        self.replaced = None;
        settled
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
    pub fn clean_path(&mut self, path: PathId, state: &State, then: Option<CleanupId>) -> Option<CleanupId> {
        let ty: Ty<'db> = self.paths.get(path).ty;
        if !self.types.has_effect_when_dropped(ty) {
            return then;
        }
        let mut gets_new: bool = false;
        if let Some((replaced, new)) = self.replaced {
            if replaced == path {
                return Some(self.cleanup(Cleanup::new(Place::of(new), None, then)));
            }
            self.paths.for_each_inside(path, &mut |inside| gets_new |= inside == replaced);
        }
        let (may_hold, may_lack) = self.look_inside(path, state);
        let is_in_parts: bool = !self.paths.get(path).children.is_empty();
        if may_lack && is_in_parts || gets_new || self.is_running_coroutine(path) {
            return self.clean_parts(path, state, then);
        }
        if !may_hold {
            return then;
        }
        let flag: Option<FlagId> = may_lack.then(|| self.flag(path));
        self.clean_place(self.paths.get(path).place.clone(), flag, then)
    }

    fn clean_parts(&mut self, path: PathId, state: &State, then: Option<CleanupId>) -> Option<CleanupId> {
        let ty: Ty<'db> = self.types.normalize(self.paths.get(path).ty);
        let whole = Whole { state, path };
        match ty.kind() {
            TyKind::Adt(..) if ty.is_box() => match self.paths.get(path).child(Part::Deref) {
                Some(child) => self.clean_path(child, state, then),
                None => then,
            },
            TyKind::Adt(def, _) if let AdtId::EnumId(id) = def.def_id() => {
                let variants = &id.enum_variants(self.types.db).variants;
                variants.values().rev().fold(then, |then, &(variant, _)| self.clean_variant(whole, variant, then))
            }
            _ => {
                let parts: Vec<PartToDrop<'db>> = self.parts_of(path).unwrap_or_default();
                let place: &Place<'db> = &self.paths.get(path).place;
                parts.iter().rev().fold(then, |then, part| self.clean_part(whole, place, part, then))
            }
        }
    }

    /// `then`, with what is left where the enum holds this variant.
    fn clean_variant(&mut self, whole: Whole<'_>, variant: EnumVariantId, then: Option<CleanupId>) -> Option<CleanupId> {
        let Whole { state, path } = whole;
        let known: Option<PathId> = self.paths.get(path).child(Part::Variant(variant));
        if known.is_some_and(|known| !state.may_hold(known)) {
            return then;
        }
        // Something surely moved out of it: it is this one.
        let is_sure: bool = known.is_some_and(|known| !state.may_lack(known) && self.has_surely_lost(known, state));
        let asked: bool = self.asks_variant;
        self.asks_variant |= !is_sure;
        let place: Place<'db> = self.paths.get(path).place.then(Part::Variant(variant));
        let count: usize = VariantId::from(variant).fields(self.types.db).len();
        let parts: Vec<PartToDrop<'db>> = self.fields_of(self.paths.get(path).ty, known, Some(variant), count);
        let first: Option<CleanupId> = parts.iter().rev().fold(then, |then, part| self.clean_part(whole, &place, part, then));
        self.asks_variant = asked;
        first
    }

    fn has_surely_lost(&self, path: PathId, state: &State) -> bool {
        let mut has_lost: bool = false;
        self.paths.for_each_inside(path, &mut |inside| has_lost |= !state.may_hold(inside));
        has_lost
    }

    /// `then`, with a part of `whole` before it. `of`: the place that it is a
    /// part of, a variant's where `whole` is an enum.
    pub fn clean_part(&mut self, whole: Whole<'_>, of: &Place<'db>, part: &PartToDrop<'db>, then: Option<CleanupId>) -> Option<CleanupId> {
        let Whole { state, path } = whole;
        if let Some(child) = part.path {
            return self.clean_path(child, state, then);
        }
        if !state.may_hold(path) || !self.types.has_effect_when_dropped(part.ty) {
            return then;
        }
        let flag: Option<FlagId> = state.may_lack(path).then(|| self.flag(path));
        self.clean_place(of.then(part.part), flag, then)
    }

    fn clean_place(&mut self, place: Place<'db>, flag: Option<FlagId>, then: Option<CleanupId>) -> Option<CleanupId> {
        // Only a local can have the address that machine code counts from.
        if place.path.iter().skip(1).any(|part| *part == Part::Deref) {
            return then;
        }
        Some(self.cleanup(Cleanup { asks_variant: self.asks_variant, ..Cleanup::new(place, flag, then) }))
    }

    fn cleanup(&mut self, cleanup: Cleanup<'db>) -> CleanupId {
        let all: &mut Vec<Cleanup<'db>> = &mut self.made.cleanups;
        *self.cleanups.entry(cleanup).or_insert_with_key(|cleanup| {
            all.push(cleanup.clone());
            CleanupId(all.len() as u32 - 1)
        })
    }
}
