//! What the code goes by: which functions it calls, which types its values
//! have, which traits either needs.
//!
//! Needed to tell which crates hold none of it (`project::needed`).

mod find;

use base_db::Crate;
use hir_def::{AdtId, ConstId, FunctionId, GenericDefId, HasModule, ImplId, ItemContainerId, Lookup, ModuleDefId, StaticId, TraitId, TypeAliasId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::StoredTy;
use rustc_hash::FxHashSet;

use super::{BodyKey, World};

pub use find::UseOf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsedItem {
    Function(FunctionId),
    Type(AdtId),
    Trait(TraitId),
    Impl(ImplId),
    Const(ConstId),
    Static(StaticId),
    /// `type Name = …;`
    Alias(TypeAliasId),
}

/// What code goes by.
#[derive(Default)]
pub struct Used {
    pub items: FxHashSet<UsedItem>,
    /// The types it has values of.
    types: FxHashSet<StoredTy>,
    /// Bodies that no edit changes.
    lasting: FxHashSet<BodyKey<'static>>,
    /// Those whose source names something that is not there. What rust-analyzer
    /// says of them can be wrong without a word: a bound on a trait it does not
    /// find holds for every type.
    pub unsure: FxHashSet<UsedItem>,
}

impl Used {
    pub fn body_count(&self) -> usize {
        self.lasting.len()
    }

    /// See `UseOf::lasting_body`.
    pub fn has_body(&self, body: &BodyKey<'static>) -> bool {
        self.lasting.contains(body)
    }

    pub fn extend(&mut self, more: Used) {
        self.items.extend(more.items);
        self.types.extend(more.types);
        self.lasting.extend(more.lasting);
        self.unsure.extend(more.unsure);
    }
}

impl UsedItem {
    pub fn krate(self, db: &dyn HirDatabase) -> Crate {
        match self {
            UsedItem::Function(id) => id.krate(db),
            UsedItem::Type(id) => id.krate(db),
            UsedItem::Trait(id) => id.krate(db),
            UsedItem::Impl(id) => id.krate(db),
            UsedItem::Const(id) => id.krate(db),
            UsedItem::Static(id) => id.krate(db),
            UsedItem::Alias(id) => id.krate(db),
        }
    }

    /// As a module names it. `None`: an `impl` has no name.
    pub fn in_module(self) -> Option<ModuleDefId> {
        Some(match self {
            UsedItem::Function(id) => id.into(),
            UsedItem::Type(id) => id.into(),
            UsedItem::Trait(id) => id.into(),
            UsedItem::Const(id) => id.into(),
            UsedItem::Static(id) => id.into(),
            UsedItem::Alias(id) => id.into(),
            UsedItem::Impl(_) => return None,
        })
    }

    fn generics(self) -> GenericDefId {
        match self {
            UsedItem::Function(id) => id.into(),
            UsedItem::Type(id) => id.into(),
            UsedItem::Trait(id) => id.into(),
            UsedItem::Impl(id) => id.into(),
            UsedItem::Const(id) => id.into(),
            UsedItem::Static(id) => id.into(),
            UsedItem::Alias(id) => id.into(),
        }
    }

    fn container(self, world: &World<'_>) -> Option<ItemContainerId> {
        match self {
            UsedItem::Function(id) => Some(id.lookup(world.db).container),
            UsedItem::Const(id) => Some(id.lookup(world.db).container),
            _ => None,
        }
    }
}

impl<'db> World<'db> {
    /// The types whose layout it was asked for so far.
    pub fn laid_out(&self) -> Vec<StoredTy> {
        self.layouts.borrow().keys().map(|ty| ty.store()).collect()
    }
}
