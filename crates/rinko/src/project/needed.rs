//! Which crates of the program its code goes by. The next start reads only
//! those.
//!
//! Needed because rust-analyzer wants to know every name in every crate below
//! the project before it says anything about the project's first line: 287
//! crates for a window with a few buttons, down to the bindings of each
//! operating system.
//!
//! A crate stays in when one of these holds (`Search`):
//! - The project names it, or it comes with Rust.
//! - It has a function, a type or a trait that the code goes by (`UsedItem`),
//!   or a trait that a method call of the project looks through.
//! - A macro of it is used in a crate that stays in.
//! - One that stays in finds such an item or macro through it: `pub use`.
//! - It has a type that an `impl` of such a trait for such a type names.
//! - It implements something, and all that the `impl` names is in crates that
//!   stay in.
//! - One that stays in uses it, and reading it takes little (`add_small`).
//!
//! Why no `impl` is missed that rustc would take: Rust lets a crate implement a
//! trait only if the trait or a type that the `impl` names is its own. So where
//! the code goes by the trait and by all of the types, the crate is in. The last
//! rule is for a crate that Rust lets do more.
//!
//! What the code goes by after an edit is looked at again (`left_out`).

use std::mem;
use std::ops::ControlFlow;
use std::path::Path;

use base_db::Crate;
use hir_def::nameres::{DefMap, crate_def_map};
use hir_def::resolver::HasResolver;
use hir_def::visibility::Visibility;
use hir_def::{AdtId, HasModule, ImplId, Lookup, MacroId, ModuleDefId, TraitId};
use hir_expand::{MacroCallId, MacroDefId};
use hir_ty::db::HirDatabase;
use hir_ty::method_resolution::TraitImpls;
use hir_ty::next_solver::{DbInterner, SimplifiedType, Ty, TyKind};
use ide_db::RootDatabase;
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::{BoundExistentialPredicates as _, IntoKind};
use rustc_type_ir::{TypeSuperVisitable, TypeVisitable, TypeVisitor};
use salsa::plumbing::ZalsaDatabase;

use super::imports;
use super::load::Loaded;
use super::sources::db_text;
use crate::world::UsedItem;

/// `loaded`: with every crate of the program. `used`: what its code goes by.
pub fn find(loaded: &Loaded, used: &FxHashSet<UsedItem>) -> FxHashSet<Crate> {
    let Loaded { db, crates: all, live, .. } = loaded;
    let in_modules = live.iter().flat_map(|one| crate_def_map(db, *one).modules()).flat_map(|(id, _)| id.resolver(db).traits_in_scope(db));
    let in_scope: Vec<TraitId> = in_modules.chain(imports::traits_in_functions(loaded)).collect();
    let named = used.iter().filter_map(|item| item.in_module()).chain(in_scope.iter().map(|id| ModuleDefId::from(*id)));
    let mut search = Search { db, needed: FxHashSet::default(), new: Vec::new(), named: named.collect(), macros_in: macros_in(db), macros: FxHashMap::default(), passes_on: FxHashMap::default(), has_more: false };

    let from_rust = all.iter().copied().filter(|one| one.data(db).origin.is_lang());
    let named_by_project = live.iter().flat_map(|one| one.data(db).dependencies.iter().map(|edge| edge.crate_id));
    live.iter().copied().chain(from_rust).chain(named_by_project).for_each(|one| search.add(one));
    in_scope.iter().map(|id| id.krate(db)).chain(used.iter().map(|item| item.krate(db))).for_each(|one| search.add(one));
    hir::attach_db(db, || search.add_named_by_impls(used, &in_scope));
    while mem::take(&mut search.has_more) {
        search.follow();
        for &one in all {
            if search.is_passed_through(one) || !search.needed.contains(&one) && search.implements_for_others(one) {
                search.add(one);
            }
        }
    }
    let mut needed: FxHashSet<Crate> = search.needed;
    add_small(loaded, &mut needed);
    needed
}

/// What a crate lacks is small up to this, or up to a part of the crate's own
/// size.
const SMALL_BYTES: usize = 256 << 10;
const SMALL_PART: usize = 6;

/// Adds what crates in `needed` lack, where all that one lacks is small.
///
/// Needed for the moment when the others join (`left_out`): a crate that lacks one
/// is looked at once more then, with every macro in it.
fn add_small(loaded: &Loaded, needed: &mut FxHashSet<Crate>) {
    let bytes: FxHashMap<Crate, usize> = bytes_of_crates(loaded);
    let size_of = |one: &Crate| bytes.get(one).copied().unwrap_or_default();
    loop {
        let lacked_by = |one: &Crate| one.data(&loaded.db).dependencies.iter().map(|edge| edge.crate_id).filter(|used| !needed.contains(used)).collect();
        let lacked = needed.iter().map(|one| (size_of(one), lacked_by(one)));
        let small = lacked.filter(|(own, lacked): &(usize, Vec<Crate>)| lacked.iter().map(size_of).sum::<usize>() <= SMALL_BYTES.max(own / SMALL_PART));
        let new: Vec<Crate> = small.flat_map(|(_, lacked)| lacked).collect();
        if new.is_empty() {
            return;
        }
        needed.extend(new);
    }
}

/// How much text rust-analyzer has asked for of each.
fn bytes_of_crates(loaded: &Loaded) -> FxHashMap<Crate, usize> {
    let Loaded { db, files, crates, .. } = loaded;
    let folder_of = |one: &Crate| files.get(one.data(db).root_file_id).path.parent();
    let by_folder: FxHashMap<&Path, Crate> = crates.iter().filter_map(|one| Some((folder_of(one)?, *one))).collect();
    let mut bytes: FxHashMap<Crate, usize> = FxHashMap::default();
    for id in loaded.files_read() {
        if let Some(of) = files.get(id).path.ancestors().skip(1).find_map(|folder| by_folder.get(folder)) {
            *bytes.entry(*of).or_default() += db_text(db, id).len();
        }
    }
    bytes
}

/// Which macros are used in each crate, as far as anybody had to know.
fn macros_in(db: &RootDatabase) -> FxHashMap<Crate, FxHashSet<MacroDefId>> {
    let mut found: FxHashMap<Crate, FxHashSet<MacroDefId>> = FxHashMap::default();
    let zalsa = db.zalsa();
    for entry in MacroCallId::ingredient(zalsa).entries(zalsa) {
        let call = entry.as_struct().loc(db);
        found.entry(call.krate).or_default().insert(call.def);
    }
    found
}

struct Search<'a> {
    db: &'a RootDatabase,
    needed: FxHashSet<Crate>,
    /// Those of `needed` whose macros were not looked at.
    new: Vec<Crate>,
    /// What the code goes by, as modules name it.
    named: FxHashSet<ModuleDefId>,
    macros_in: FxHashMap<Crate, FxHashSet<MacroDefId>>,
    /// The macros that crates in `needed` use, each with those crates, and those
    /// that pass it on to them.
    macros: FxHashMap<MacroDefId, FxHashSet<Crate>>,
    passes_on: FxHashMap<Crate, PassedOn>,
    /// Whether something was found since that others can follow from.
    has_more: bool,
}

/// What a crate has from others under a name of its own.
struct PassedOn {
    has_named: bool,
    macros: FxHashSet<MacroDefId>,
    /// The crates whose modules it has: `pub use other::module`. A macro can be
    /// found through one, too.
    modules_of: FxHashSet<Crate>,
}

impl Search<'_> {
    fn add(&mut self, krate: Crate) {
        if self.needed.insert(krate) {
            self.new.push(krate);
            self.has_more = true;
        }
    }

    fn follow(&mut self) {
        while let Some(krate) = self.new.pop() {
            for of in self.macros_in.remove(&krate).unwrap_or_default() {
                self.macros.entry(of).or_default().insert(krate);
                self.add(of.krate);
            }
        }
    }

    /// Adds what the `impl`s of these traits for these types name. One that names
    /// an unknown type fits every type to rust-analyzer: `impl From<Unknown> for
    /// Value` leaves open which `From` a `value.into()` is.
    fn add_named_by_impls(&mut self, used: &FxHashSet<UsedItem>, in_scope: &[TraitId]) {
        let db: &RootDatabase = self.db;
        let traits: FxHashSet<TraitId> = used.iter().filter_map(|item| if let UsedItem::Trait(id) = item { Some(*id) } else { None }).chain(in_scope.iter().copied()).collect();
        let types: Vec<AdtId> = used.iter().filter_map(|item| if let UsedItem::Type(id) = item { Some(*id) } else { None }).collect();
        let mut named = CratesOf { db, found: Vec::new(), has_unknown: false };
        for (of, ty) in traits.iter().flat_map(|of| types.iter().map(move |ty| (*of, *ty))) {
            let (by_trait, by_type): (Crate, Crate) = (of.krate(db), ty.krate(db));
            for krate in [Some(by_trait), (by_type != by_trait).then_some(by_type)].into_iter().flatten() {
                let (impls, _) = TraitImpls::for_crate(db, krate).for_trait_and_self_ty(of, &SimplifiedType::Adt(ty.into()));
                let headers = impls.iter().filter_map(|id| db.impl_trait(*id));
                headers.for_each(|of| _ = of.skip_binder().args.visit_with(&mut named));
            }
        }
        named.found.into_iter().for_each(|one| self.add(one));
    }

    /// Whether a crate that stays in can find something through this one.
    fn is_passed_through(&mut self, krate: Crate) -> bool {
        let db: &RootDatabase = self.db;
        let uses_it = |one: &Crate| one.data(db).dependencies.iter().any(|edge| edge.crate_id == krate);
        if !self.needed.iter().any(uses_it) {
            return false;
        }
        let PassedOn { has_named, macros, modules_of } = self.passes_on.entry(krate).or_insert_with(|| passed_on(db, krate, &self.named));
        let mut passes_macro: bool = false;
        for (of, seekers) in &mut self.macros {
            if (macros.contains(of) || modules_of.contains(&of.krate)) && seekers.iter().any(uses_it) {
                self.has_more |= seekers.insert(krate);
                passes_macro = true;
            }
        }
        *has_named || passes_macro
    }

    /// Whether it has an `impl` that names nothing of its own, and nothing of a
    /// crate that is left out.
    fn implements_for_others(&self, krate: Crate) -> bool {
        let map: &DefMap = crate_def_map(self.db, krate);
        let mut impls = map.modules().flat_map(|(_, module)| module.scope.trait_impls());
        hir::attach_db(self.db, || impls.any(|id| self.is_for_others(krate, id)))
    }

    fn is_for_others(&self, krate: Crate, id: ImplId) -> bool {
        let Some(of) = self.db.impl_trait(id) else { return false };
        let of = of.skip_binder();
        let mut names = CratesOf { db: self.db, found: vec![of.def_id.0.krate(self.db)], has_unknown: false };
        _ = of.args.visit_with(&mut names);
        !names.has_unknown && names.found.iter().all(|one| *one != krate && self.needed.contains(one))
    }
}

fn passed_on(db: &RootDatabase, krate: Crate, named: &FxHashSet<ModuleDefId>) -> PassedOn {
    let mut found = PassedOn { has_named: false, macros: FxHashSet::default(), modules_of: FxHashSet::default() };
    let named_in: FxHashSet<Crate> = named.iter().filter_map(|def| Some(def.module(db)?.krate(db))).collect();
    let is_named_elsewhere = |def: ModuleDefId| {
        let def: ModuleDefId = if let ModuleDefId::EnumVariantId(id) = def { AdtId::from(id.lookup(db).parent).into() } else { def };
        named.contains(&def) && def.module(db).is_some_and(|of| of.krate(db) != krate)
    };
    for (_, module) in crate_def_map(db, krate).modules() {
        for (_, names) in module.scope.entries() {
            let is_public = |visibility: Visibility| matches!(visibility, Visibility::Public);
            found.has_named |= names.types.is_some_and(|one| is_public(one.vis) && is_named_elsewhere(one.def));
            found.has_named |= names.values.is_some_and(|one| is_public(one.vis) && is_named_elsewhere(one.def));
            if let Some(ModuleDefId::ModuleId(of)) = names.types.filter(|one| is_public(one.vis)).map(|one| one.def) {
                found.modules_of.insert(of.krate(db));
                found.has_named |= of.krate(db) != krate && !of.krate(db).data(db).origin.is_lang() && named_in.contains(&of.krate(db));
            }
            let of_macro: Option<MacroId> = names.macros.filter(|one| is_public(one.vis)).map(|one| one.def);
            found.macros.extend(of_macro.map(|id| id.definition(db)).filter(|def| def.krate != krate));
        }
    }
    // Many have `pub use core;` for their macros, and Rust's own always stay.
    found.modules_of.retain(|one| *one != krate && !one.data(db).origin.is_lang());
    found
}

/// The crates of the types that an `impl` names.
struct CratesOf<'db> {
    db: &'db dyn HirDatabase,
    found: Vec<Crate>,
    has_unknown: bool,
}

impl<'db> TypeVisitor<DbInterner<'db>> for CratesOf<'db> {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
        match ty.kind() {
            TyKind::Adt(adt, _) => self.found.push(adt.def_id().krate(self.db)),
            TyKind::Dynamic(bounds, _) => self.found.extend(bounds.principal().map(|of| of.skip_binder().def_id.0.krate(self.db))),
            TyKind::Error(_) => self.has_unknown = true,
            _ => {}
        }
        ty.super_visit_with(self)
    }
}
