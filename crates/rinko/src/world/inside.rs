//! What of the project's types and traits the code depends on that is made now.
//!
//! Code reads a field at its offset, makes room for a value, drops what is in
//! it: another field changes all of that. So whatever `World` answers about
//! the insides of a type, it notes the type. The same for a trait, and where its
//! functions are in the table of a `dyn` value.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::sync::Arc;

use hir_def::{AdtId, HasModule, Lookup, TraitId};
use hir_expand::{ErasedAstId, HirFileId, MacroCallKind};
use hir_ty::all_super_traits;
use hir_ty::db::HirDatabase;
use rustc_hash::FxHashSet;

use super::World;

/// The project's own types that a value has in it, however deep, and itself.
/// Not what it has behind a pointer.
pub type Inside = Arc<[AdtId]>;

#[derive(Default)]
pub struct Noted {
    types: RefCell<FxHashSet<AdtId>>,
    traits: RefCell<FxHashSet<TraitId>>,
    /// The traits of all work so far (`noting`).
    all_traits: RefCell<FxHashSet<TraitId>>,
    /// The last list that was noted. Most are asked for many times in a row.
    last: Cell<Option<*const [AdtId]>>,
}

impl World<'_> {
    pub(super) fn note(&self, id: AdtId) {
        if self.is_live(id.krate(self.db)) {
            self.noted.types.borrow_mut().insert(id);
        }
    }

    /// The trait, and all whose functions are in its table too.
    pub(super) fn note_table(&self, of: TraitId) {
        let traits = all_super_traits(self.db, of).iter().copied().filter(|id| self.is_live(id.krate(self.db)));
        self.noted.traits.borrow_mut().extend(traits);
    }

    /// The project's own traits that the work so far called through a table, or
    /// made one for.
    pub(super) fn traits_with_table(&self) -> Vec<TraitId> {
        self.noted.all_traits.borrow().iter().copied().collect()
    }

    pub(super) fn note_all(&self, inside: &Inside) {
        let list: *const [AdtId] = Arc::as_ptr(inside);
        if !inside.is_empty() && !self.noted.last.replace(Some(list)).is_some_and(|last| ptr::eq(last, list)) {
            self.noted.types.borrow_mut().extend(inside.iter().copied());
        }
    }

    /// Runs `work`. Also returns where the types and traits are written that it
    /// asked about: those of `work` inside of another `work` are not among them.
    pub fn noting<T>(&self, work: impl FnOnce() -> T) -> (T, FxHashSet<ErasedAstId>) {
        let before: (FxHashSet<AdtId>, FxHashSet<TraitId>) = (self.noted.types.take(), self.noted.traits.take());
        self.noted.last.take();
        let done: T = work();
        let types: FxHashSet<AdtId> = self.noted.types.replace(before.0);
        let traits: FxHashSet<TraitId> = self.noted.traits.replace(before.1);
        self.noted.last.take();
        self.noted.all_traits.borrow_mut().extend(&traits);
        let sources = types.into_iter().map(|id| source_of(self.db, id)).chain(traits.into_iter().map(|id| id.lookup(self.db).id.map(|id| id.erase())));
        (done, sources.flat_map(|source| written_for(self.db, source.file_id).chain([source])).collect())
    }
}

/// Where a type is written.
pub fn source_of(db: &dyn HirDatabase, id: AdtId) -> ErasedAstId {
    match id {
        AdtId::StructId(id) => id.lookup(db).id.map(|id| id.erase()),
        AdtId::EnumId(id) => id.lookup(db).id.map(|id| id.erase()),
        AdtId::UnionId(id) => id.lookup(db).id.map(|id| id.erase()),
    }
}

/// The types that a `#[derive]` made this source for: it is made anew when
/// they change. More than one where the source of a `#[derive]` has another
/// one in it.
pub fn written_for(db: &dyn HirDatabase, mut file: HirFileId) -> impl Iterator<Item = ErasedAstId> {
    std::iter::from_fn(move || {
        loop {
            match &file.macro_file()?.loc(db).kind {
                MacroCallKind::Derive { ast_id, .. } => {
                    file = ast_id.file_id;
                    return Some(ast_id.map(|id| id.erase()));
                }
                MacroCallKind::FnLike { ast_id, .. } => file = ast_id.file_id,
                MacroCallKind::Attr { ast_id, .. } => file = ast_id.file_id,
            }
        }
    })
}
