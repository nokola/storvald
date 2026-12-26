//! Which types an edit changed, and what in the program has values of them.

use base_db::Crate;
use hir_def::{AdtId, HasModule};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::Edit;
use crate::world::{LiveType, World, any_in};

pub struct Changed<'a, 'db> {
    world: &'a World<'db>,
    /// Whether the edit left the types and traits of the takers' own source as they
    /// were. Then those types are not among `before`: Rinko knows as little of them
    /// as if rustc had compiled the takers.
    ///
    /// Needed because a taker holds the project's values in types of its own, such as
    /// a `Plain<HomePage>`. It takes the new `HomePage` and puts one around it itself,
    /// and its source can't name what is in the project.
    pub are_takers_same: bool,
    before: FxHashMap<Ty<'db>, &'a LiveType<'db>>,
    /// The types whose values look different now, and those with such a value
    /// in them, however deep.
    types: FxHashSet<Ty<'db>>,
    /// Types the source had before and has no more, or not with these
    /// arguments, or in another file.
    gone: FxHashSet<Ty<'db>>,
    /// See `Edit`.
    traits: &'a [String],
    /// The types with a `dyn` value of one of these traits in them, however deep.
    /// They look as before.
    with_table: FxHashSet<Ty<'db>>,
}

impl<'a, 'db> Changed<'a, 'db> {
    pub fn of(edit: &Edit<'a, 'db>) -> Changed<'a, 'db> {
        let in_source: FxHashSet<AdtId> = declared(edit);
        let of_takers: Vec<Crate> = crates_of_takers(edit);
        let are_takers_same: bool = are_declared_as_before(edit, &of_takers);
        let before: FxHashMap<Ty<'db>, &'a LiveType<'db>> = edit.before.values().filter(|one| !are_takers_same || !of_takers.contains(&one.definition.krate)).map(|one| (one.definition.ty, one)).collect();
        let mut gone: FxHashSet<Ty<'db>> = FxHashSet::default();
        let mut types: FxHashSet<Ty<'db>> = FxHashSet::default();
        for one in before.values() {
            let ty: Ty<'db> = one.definition.ty;
            let is_same: bool = match edit.now.get(&one.name) {
                Some(now) => {
                    // Its file has another name: to rust-analyzer it is another
                    // type of that name.
                    if now.definition.id != one.definition.id {
                        gone.insert(ty);
                    }
                    now.shape == one.shape
                }
                None if !in_source.contains(&one.definition.id) || !edit.world.has_right_args(ty) => {
                    gone.insert(ty);
                    continue;
                }
                // The newest code has no value of it.
                None => edit.world.live_type(ty).is_some_and(|now| now.shape == one.shape),
            };
            if !is_same {
                types.insert(ty);
            }
        }
        add_around(&before, &mut types, |_| false);
        let mut with_table: FxHashSet<Ty<'db>> = FxHashSet::default();
        if !edit.traits.is_empty() {
            add_around(&before, &mut with_table, |part| edit.world.has_table_of(part, edit.traits));
        }
        Changed { world: edit.world, are_takers_same, before, types, gone, traits: edit.traits, with_table }
    }

    /// The types it knows of, as they were.
    pub fn known(&self) -> impl Iterator<Item = &'a LiveType<'db>> {
        self.before.values().copied()
    }

    pub fn types(&self) -> impl Iterator<Item = &'a LiveType<'db>> {
        self.types.iter().filter_map(|ty| self.before(*ty))
    }

    /// A type of the project as it was.
    pub fn before(&self, ty: Ty<'db>) -> Option<&'a LiveType<'db>> {
        self.before.get(&ty).copied()
    }

    /// A name for a message. rust-analyzer knows none for a type that is gone.
    pub fn name(&self, world: &World<'db>, ty: Ty<'db>) -> String {
        match self.before(ty) {
            Some(known) => known.name.clone(),
            None if any_in(ty, &mut |part| self.is_gone(part)) => "a type that is gone".to_string(),
            None => world.type_name(ty),
        }
    }

    /// Whether source needs a copy of this very type to name the old one.
    pub fn has_copy(&self, ty: Ty<'db>) -> bool {
        self.types.contains(&ty) || self.gone.contains(&ty)
    }

    pub fn is_gone(&self, ty: Ty<'db>) -> bool {
        self.gone.contains(&ty)
    }

    /// Whether the type names one that changed or is gone.
    pub fn is_in(&self, ty: Ty<'db>) -> bool {
        any_in(ty, &mut |part| self.has_copy(part))
    }

    /// The type that changed or is gone in what this one names, or in what a
    /// future keeps while it waits. Also a `dyn` type with another table.
    pub fn part_in(&self, ty: Ty<'db>) -> Option<Ty<'db>> {
        let mut found: Option<Ty<'db>> = None;
        any_in(ty, &mut |part| {
            found = match part.kind() {
                _ if self.has_copy(part) || self.with_table.contains(&part) || self.world.has_table_of(part, self.traits) => Some(part),
                TyKind::Coroutine(id, args) => self.world.kept_types(id.0, args).unwrap_or_default().into_iter().find_map(|kept| self.part_in(kept)),
                _ => None,
            };
            found.is_some()
        });
        found
    }

    /// Whether a value of this type has a changed one in it, and can live
    /// from one moment to the next: it borrows nothing.
    pub fn is_held_in(&self, ty: Ty<'db>) -> bool {
        match ty.kind() {
            TyKind::Adt(_, args) => args.as_slice().iter().all(|arg| arg.region().is_none()) && (self.types.contains(&ty) || args.as_slice().iter().filter_map(|arg| arg.ty()).any(|arg| self.is_held_in(arg))),
            TyKind::Tuple(items) => items.as_slice().iter().any(|item| self.is_held_in(*item)),
            TyKind::Array(item, _) | TyKind::Slice(item) | TyKind::RawPtr(item, _) => self.is_held_in(item),
            TyKind::Closure(_, args) => self.is_held_in(args.as_closure().tupled_upvars_ty()),
            TyKind::Coroutine(id, args) => {
                // What it has while it waits.
                let kept = self.world.kept_types(id.0, args);
                self.is_held_in(args.as_coroutine().tupled_upvars_ty()) || kept.map_or(true, |kept| kept.into_iter().any(|one| self.is_held_in(one)))
            }
            _ => false,
        }
    }
}

/// Adds the types that have one of `types` in a field, or one that `is_it` says
/// yes to, and those that have such a type, and so on.
fn add_around<'db>(before: &FxHashMap<Ty<'db>, &LiveType<'db>>, types: &mut FxHashSet<Ty<'db>>, is_it: impl Fn(Ty<'db>) -> bool) {
    loop {
        let has_one = |ty: Ty<'db>| any_in(ty, &mut |part| types.contains(&part) || is_it(part));
        let around = before.values().map(|one| &one.definition).filter(|one| !types.contains(&one.ty));
        let more: Vec<Ty<'db>> = around.filter(|one| one.variants.iter().flat_map(|variant| &variant.fields).any(|field| has_one(field.ty))).map(|one| one.ty).collect();
        if more.is_empty() {
            return;
        }
        types.extend(more);
    }
}

/// The takers, and the crates of the project that they use.
fn crates_of_takers(edit: &Edit<'_, '_>) -> Vec<Crate> {
    let mut found: Vec<Crate> = edit.takers.iter().map(|taker| taker.krate).collect();
    let mut at: usize = 0;
    while let Some(krate) = found.get(at).copied() {
        let used = krate.data(edit.world.db).dependencies.iter().map(|one| one.crate_id);
        let new: Vec<Crate> = used.filter(|one| edit.live.contains(one) && !found.contains(one)).collect();
        found.extend(new);
        at += 1;
    }
    found
}

/// Whether the source of these crates declares its types and traits as it did. A type
/// that no new code asks for counts as the same.
fn are_declared_as_before(edit: &Edit<'_, '_>, crates: &[Crate]) -> bool {
    let is_same = |one: &LiveType<'_>| edit.now.get(&one.name).is_none_or(|now| now.definition == one.definition);
    let is_theirs = |of_trait: &String| crates.iter().any(|krate| of_trait.strip_prefix(&edit.world.crate_name(*krate)).is_some_and(|rest| rest.starts_with("::")));
    edit.before.values().filter(|one| crates.contains(&one.definition.krate)).all(is_same) && !edit.traits.iter().any(is_theirs)
}

/// Every struct, union and enum the project declares now, but for those
/// inside of functions.
fn declared(edit: &Edit<'_, '_>) -> FxHashSet<AdtId> {
    let db = edit.world.db;
    let modules = edit.live.iter().flat_map(|krate| hir::Crate::from(*krate).modules(db));
    let items = modules.flat_map(|module| module.declarations(db));
    items.filter_map(|item| if let hir::ModuleDef::Adt(adt) = item { Some(adt.into()) } else { None }).collect()
}

/// The crates of the project whose types it names.
pub fn live_crates_in<'db>(world: &World<'db>, ty: Ty<'db>, to: &mut Vec<Crate>) {
    any_in(ty, &mut |part| {
        if let TyKind::Adt(adt, _) = part.kind()
            && world.is_live_adt(part)
            && let krate = adt.def_id().krate(world.db)
            && !to.contains(&krate)
        {
            to.push(krate);
        }
        false
    });
}
