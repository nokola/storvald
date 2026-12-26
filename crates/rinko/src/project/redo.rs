//! What of the machine code an edit makes out of date.

use hir_def::signatures::FunctionSignature;
use hir_def::{ItemContainerId, Lookup};
use hir_ty::db::HirDatabase;
use intern::Symbol;
use rustc_hash::FxHashSet;
use smallvec::SmallVec;

use super::made::KeptInstance;
use crate::world::{Home, Instance, Mentions, Read, Reads, What, World};

#[derive(Clone, Default)]
pub struct Redo {
    /// All that has to do with the project's own crates.
    pub is_everything: bool,
    /// Whether that can include functions nobody edited.
    pub reaches_others: bool,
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
#[derive(Clone)]
pub struct Origin {
    pub reads: Reads,
    /// The names of the functions of traits that it calls. Which one that is
    /// for a type, no name in the source says: the type's own one, or the
    /// trait's.
    pub trait_names: SmallVec<[Symbol; 1]>,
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
        self.trait_names.extend(other.trait_names);
        self.callers.extend(other.callers);
    }

    pub fn is_nothing(&self) -> bool {
        !self.is_everything && self.reads.is_empty() && self.trait_names.is_empty() && self.callers.is_empty()
    }

    /// Whether the code of a function is out of date.
    pub fn changes(&self, instance: &KeptInstance, origin: &Origin) -> bool {
        let is_reached = || origin.reads.iter().any(|read| self.reads.contains(read)) || origin.trait_names.iter().any(|name| self.trait_names.contains(name)) || self.callers.contains(instance);
        !origin.is_settled && (self.is_everything || is_reached())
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
        Origin { reads, trait_names: SmallVec::new(), is_settled: body.is_none() && !has_live }
    }

    pub fn add(&mut self, other: &Origin) {
        self.is_settled &= other.is_settled;
        other.reads.iter().for_each(|read| read.add_to(&mut self.reads));
        other.trait_names.iter().for_each(|name| self.add_trait_name(name.clone()));
    }

    /// Adds a function that the code calls, or has the address of.
    pub fn add_call(&mut self, db: &dyn HirDatabase, of: &Instance<'_>) {
        let (What::Function(id) | What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id)) = of.what else { return };
        let is_for_trait: bool = match id.lookup(db).container {
            ItemContainerId::TraitId(_) => true,
            ItemContainerId::ImplId(within) => db.impl_trait(within).is_some(),
            _ => false,
        };
        if is_for_trait && !self.is_settled {
            self.add_trait_name(FunctionSignature::of(db, id).name.symbol().clone());
        }
    }

    fn add_trait_name(&mut self, name: Symbol) {
        if !self.trait_names.contains(&name) {
            self.trait_names.push(name);
        }
    }
}
