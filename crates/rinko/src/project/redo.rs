//! What of the machine code an edit makes out of date.

use hir_def::signatures::FunctionSignature;
use hir_def::{HasModule, ItemContainerId, Lookup};
use intern::Symbol;
use rustc_hash::FxHashSet;
use smallvec::SmallVec;

use super::made::KeptInstance;
use crate::world::{CrateSet, Home, Instance, Mentions, Read, Reads, What, World};

/// An edit has to do with the crates it is in, and with all that use them
/// (`reach::with_users`). Code that has to do with none of those stays as it is:
/// its source can't name anything that was edited, and neither can the types it is
/// made for.
#[derive(Clone, Default)]
pub struct Redo {
    /// Everything that has to do with one of these crates.
    pub all_of: CrateSet,
    /// Whether that can include functions nobody edited.
    pub reaches_others: bool,
    /// The crates that `reads` and `trait_names` count in.
    pub crates: CrateSet,
    /// Whatever is made of these.
    pub reads: FxHashSet<Read>,
    /// Functions that a type has for a trait now and did not before, or the
    /// other way round: what calls one by this name.
    pub trait_names: FxHashSet<Symbol>,
    /// Functions that a new start makes in another way because of one that they
    /// call (`callers`), or because it is in another C library now. Whoever has
    /// one of them copied in is one too. And `What::BeforeMain` with others to call.
    pub callers: FxHashSet<KeptInstance>,
}

/// What of the project's source some code is made of.
#[derive(Clone, Default)]
pub struct Origin {
    pub reads: Reads,
    /// The names of the functions of traits that it calls. Which one that is
    /// for a type, no name in the source says: the type's own one, or the
    /// trait's.
    pub trait_names: SmallVec<[Symbol; 1]>,
    /// The project's own crates that it has to do with: those of the source it is
    /// made of, and of the types and traits it is made for.
    pub crates: CrateSet,
}

impl Redo {
    pub fn everything() -> Redo {
        Redo::everything_of(CrateSet::ALL)
    }

    pub fn everything_of(crates: CrateSet) -> Redo {
        Redo { all_of: crates, reaches_others: true, ..Redo::default() }
    }

    /// Both.
    pub fn add(&mut self, other: Redo) {
        self.all_of.add(other.all_of);
        self.reaches_others |= other.reaches_others;
        self.crates.add(other.crates);
        self.reads.extend(other.reads);
        self.trait_names.extend(other.trait_names);
        self.callers.extend(other.callers);
    }

    pub fn is_nothing(&self) -> bool {
        self.all_of.is_empty() && self.reads.is_empty() && self.trait_names.is_empty() && self.callers.is_empty()
    }

    /// Whether the code of a function is out of date.
    pub fn changes(&self, instance: &KeptInstance, origin: &Origin) -> bool {
        let is_reached = || origin.reads.iter().any(|read| self.reads.contains(read)) || origin.trait_names.iter().any(|name| self.trait_names.contains(name));
        self.all_of.has_one_of(origin.crates) || (self.crates.has_one_of(origin.crates) && is_reached()) || (!origin.is_settled() && self.callers.contains(instance))
    }
}

impl Origin {
    /// As far as the types that name the function tell.
    pub fn of<'db>(world: &World<'db>, instance: &Instance<'db>) -> Origin {
        let body = world.body_id(instance.what).filter(|body| world.is_live(world.crate_of_body(*body)));
        let Mentions { mut reads, mut crates } = world.mentions(instance);
        if let Some(body) = body {
            crates.add(world.set_of(world.crate_of_body(body)));
            Home::of(world.db, body).into_iter().for_each(|home| home.add_to(world.db, &mut reads));
        }
        Origin { reads, trait_names: SmallVec::new(), crates }
    }

    /// Whether nothing of the project is in it, so that no edit changes it.
    pub fn is_settled(&self) -> bool {
        self.crates.is_empty()
    }

    pub fn add(&mut self, other: &Origin) {
        self.crates.add(other.crates);
        other.reads.iter().for_each(|read| read.add_to(&mut self.reads));
        other.trait_names.iter().for_each(|name| self.add_trait_name(name.clone()));
    }

    /// Adds a function that the code calls, or has the address of.
    pub fn add_call<'db>(&mut self, world: &World<'db>, of: &Instance<'db>) {
        let db = world.db;
        let (What::Function(id) | What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id)) = of.what else { return };
        // One that an `extern` block means can be in a crate that nobody names.
        self.crates.add(world.set_of(id.krate(db)));
        let is_for_trait: bool = match id.lookup(db).container {
            ItemContainerId::TraitId(_) => true,
            ItemContainerId::ImplId(within) => db.impl_trait(within).is_some(),
            _ => false,
        };
        if is_for_trait && !self.is_settled() {
            self.add_trait_name(FunctionSignature::of(db, id).name.symbol().clone());
        }
    }

    fn add_trait_name(&mut self, name: Symbol) {
        if !self.trait_names.contains(&name) {
            self.trait_names.push(name);
        }
    }
}
