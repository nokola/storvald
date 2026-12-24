//! What of the machine code an edit makes out of date.

use rustc_hash::FxHashSet;

use super::made::KeptInstance;
use crate::world::{Home, Instance, Mentions, Read, Reads, World};

#[derive(Clone, Default)]
pub struct Redo {
    /// All that has to do with the project's own crates.
    pub is_everything: bool,
    /// Whether that can include functions nobody edited.
    pub reaches_others: bool,
    /// Whatever is made of these.
    pub reads: FxHashSet<Read>,
    /// Functions that call one that may take long now, or no longer does: that
    /// decides what is copied into them (`shorten::waits`).
    pub callers: FxHashSet<KeptInstance>,
}

/// What of the project's source some code is made of.
pub struct Origin {
    pub reads: Reads,
    /// Nothing of the project is in it, so no edit changes it.
    pub is_settled: bool,
}

impl Redo {
    pub fn everything() -> Redo {
        Redo { is_everything: true, reaches_others: true, ..Redo::default() }
    }

    /// Both.
    pub fn add(&mut self, other: Redo) {
        self.is_everything |= other.is_everything;
        self.reaches_others |= other.reaches_others;
        self.reads.extend(other.reads);
        self.callers.extend(other.callers);
    }

    pub fn is_nothing(&self) -> bool {
        !self.is_everything && self.reads.is_empty()
    }

    /// Whether the code of a function is out of date.
    pub fn changes(&self, instance: &KeptInstance, origin: &Origin) -> bool {
        !origin.is_settled && (self.is_everything || origin.reads.iter().any(|read| self.reads.contains(read)) || self.callers.contains(instance))
    }
}

impl Origin {
    /// As far as the types that name the function tell.
    pub fn of<'db>(world: &World<'db>, instance: &Instance<'db>) -> Origin {
        let body = world.body_id(instance.what).filter(|body| world.is_live(world.crate_of_body(*body)));
        let Mentions { mut reads, has_live } = world.mentions(instance);
        if let Some(body) = body {
            Home::of(world.db, body).into_iter().for_each(|home| home.add_to(world.db, &mut reads));
        }
        Origin { reads, is_settled: body.is_none() && !has_live }
    }

    pub fn add(&mut self, other: &Origin) {
        self.is_settled &= other.is_settled;
        other.reads.iter().for_each(|read| read.add_to(&mut self.reads));
    }
}
