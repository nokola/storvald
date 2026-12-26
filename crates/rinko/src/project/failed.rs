//! What could not be made, and which code needs it.

use std::collections::hash_map::Entry;

use hir_def::DefWithBodyId;
use rustc_hash::{FxHashMap, FxHashSet};

use super::made::{Made, Piece, PieceId, in_round};
use super::redo::Redo;
use crate::refusal::Refusal;
use crate::steps::Span;
use crate::world::{Home, Instance, Read, World};

pub struct Failed {
    /// Of the function, and after `note_who_needs` of the one at `place`.
    pub name: String,
    pub why: Refusal,
    /// Its own body, if that is the project's. After `note_who_needs` else the
    /// nearest one of the project that needs it.
    pub place: Option<DefWithBodyId>,
    pub is_live: bool,
    /// Whether the player goes on with an older version: its own, or a copy that is
    /// in others.
    pub has_old: bool,
    /// Whether the code needs it that the source has now. Else only an older
    /// version of something does, and the source may have it no more.
    pub is_needed: bool,
    pub(super) id: PieceId,
    /// The body it is of, if that is the project's.
    pub(super) read: Option<Read>,
}

impl Failed {
    /// Whether nothing of a change goes in because of this one.
    ///
    /// A change that reaches further than one function fits together or not at all: a
    /// new parameter without its new argument would crash. So would new code that calls
    /// something new with a mistake in it.
    pub fn keeps_out(&self, change: &Redo) -> bool {
        if self.has_old { change.reaches_others } else { self.why.is_mistake }
    }
}

/// The body of the project that an instance is made of. `None`: it is a library's,
/// or a constant in the type of a field.
pub(super) fn live_place<'db>(world: &World<'db>, instance: &Instance<'db>) -> Option<DefWithBodyId> {
    let body = world.body_id(instance.what)?;
    if !world.is_live(world.crate_of_body(body)) {
        return None;
    }
    Some(match Home::of(world.db, body)? {
        Home::Body(id) => id,
        Home::Head(id) => id.into(),
    })
}

/// Fills in what `Failed` says about the code that needs each one.
///
/// Needed because a mistake is told where a person can fix it, and once: what an
/// old version calls that has a mistake itself is not in the source.
///
/// `new`: the pieces that this round made. `roots`: where the program starts.
pub(super) fn note_who_needs(failed: &mut [Failed], world: &World<'_>, made: &Made, new: &[(PieceId, Piece)], roots: &[PieceId]) {
    let new: FxHashMap<PieceId, &Piece> = new.iter().map(|(id, piece)| (*id, piece)).collect();
    let old: FxHashSet<PieceId> = failed.iter().map(|one| one.id).filter(|id| !new.contains_key(id)).collect();
    // By piece, one that needs it. A root has itself.
    let mut needed_by: FxHashMap<PieceId, PieceId> = roots.iter().map(|root| (*root, *root)).collect();
    let mut waiting: Vec<PieceId> = roots.to_vec();
    while let Some(next) = waiting.pop() {
        let piece: Option<&Piece> = new.get(&next).copied().or_else(|| made.piece(next).filter(|_| !old.contains(&next)));
        for need in piece.into_iter().flat_map(|piece| &piece.needs) {
            if let Entry::Vacant(place) = needed_by.entry(*need) {
                place.insert(next);
                waiting.push(*need);
            }
        }
    }
    let instances = made.instances.lock().unwrap();
    for one in failed {
        one.is_needed = needed_by.contains_key(&one.id);
        if one.place.is_some() {
            continue;
        }
        let users = std::iter::successors(Some(one.id), |id| needed_by.get(id).filter(|user| *user != id).copied());
        let user = users.skip(1).map(|id| in_round(instances.get(id))).find_map(|user| Some((live_place(world, &user)?, user)));
        if let Some((place, user)) = user {
            (one.place, one.name, one.why.span) = (Some(place), world.shown_name(&user), Span::default());
        }
    }
}
