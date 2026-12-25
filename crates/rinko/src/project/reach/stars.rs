//! What an edit of a `use …::*` reaches.

use std::collections::BTreeMap;

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::per_ns::PerNs;
use hir_def::resolver::HasResolver;
use hir_def::{AdtId, ModuleDefId, ModuleId, TraitId};
use hir_expand::mod_path::ModPath;
use hir_expand::name::Name;
use ide_db::RootDatabase;
use rustc_hash::FxHashSet;
use syntax::SourceFile;
use vfs::FileId;

use super::super::change::{self, OtherImport, OtherStar, These};
use super::within::path_of;

/// Whether a name stands for the same in a file as in what the file takes all names
/// of. It can stand for a type, a value and a macro at once.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IsSame {
    No,
    InPart,
    Yes,
}

impl These {
    /// Puts the names that each `use …::*` brings in its place. `None`: that can't
    /// be told.
    ///
    /// `tree`: the file's.
    pub(super) fn with_names_of_stars(mut self, db: &RootDatabase, live: &[Crate], file: FileId, tree: &SourceFile) -> Option<These> {
        let stars: Vec<OtherStar> = std::mem::take(&mut self.stars).into_iter().collect();
        let outside: FxHashSet<String> = if stars.is_empty() { FxHashSet::default() } else { change::names_outside(tree) };
        for OtherStar { path, is_gone, attributes } in stars {
            for (name, is_same) in names_of(db, live, file, &path)? {
                let import = OtherImport { path: format!("{path}::{name}"), name: name.clone(), is_given_on: false, attributes };
                if is_same == IsSame::Yes && self.imports.remove(&import) {
                    // `use sizes::*;` for `use sizes::Row;`, or the other way round.
                    if !self.new_names.contains(&name) {
                        self.heads.remove(&name);
                    }
                } else if is_same != if is_gone { IsSame::Yes } else { IsSame::No } {
                    if outside.contains(&name) {
                        self.heads.insert(name);
                    }
                    self.imports.insert(import);
                }
            }
        }
        Some(self)
    }
}

/// All names of what a file calls `path`, a module or an enum. `None`:
/// rust-analyzer does not know it.
fn names_of(db: &RootDatabase, live: &[Crate], file: FileId, path: &str) -> Option<BTreeMap<String, IsSame>> {
    let path: ModPath = path_of(path);
    let mut found: BTreeMap<String, IsSame> = BTreeMap::new();
    for own in live.iter().flat_map(|krate| crate_def_map(db, *krate).modules_for_file(db, file)) {
        let here = |name: &Name| own.def_map(db)[own].scope.get(name);
        let mut add = |name: &str, is_same: IsSame| {
            found.entry(change::plain(name).to_string()).and_modify(|known| if *known != is_same { *known = IsSame::InPart }).or_insert(is_same);
        };
        match own.resolver(db).resolve_module_path_in_items(db, &path).types?.def {
            ModuleDefId::ModuleId(of) => {
                of.def_map(db)[of].scope.entries().for_each(|(name, there)| add(name.as_str(), is_same(there, here(name))));
                if has_trait_without_a_name(db, of) {
                    add("_", IsSame::InPart);
                }
            }
            ModuleDefId::AdtId(AdtId::EnumId(of)) => {
                for (name, (variant, _)) in &of.enum_variants(db).variants {
                    let is_there: bool = here(name).take_types() == Some((*variant).into());
                    add(name.as_str(), if is_there { IsSame::Yes } else { IsSame::No });
                }
            }
            _ => return None,
        }
    }
    Some(found)
}

/// `pub use std::fmt::Write as _;`
fn has_trait_without_a_name(db: &RootDatabase, of: ModuleId) -> bool {
    let named = |of: ModuleId| of.def_map(db)[of].scope.entries().filter_map(|(_, one)| if let Some(ModuleDefId::TraitId(one)) = one.take_types() { Some(one) } else { None }).collect::<FxHashSet<TraitId>>();
    let mut known: FxHashSet<TraitId> = named(of);
    // Every module has those.
    if let Some(ModuleDefId::ModuleId(prelude)) = of.resolver(db).resolve_module_path_in_items(db, &path_of("std::prelude::rust_2024")).take_types() {
        known.extend(named(prelude));
    }
    of.resolver(db).traits_in_scope(db).iter().any(|one| !known.contains(one))
}

fn is_same(there: PerNs, here: PerNs) -> IsSame {
    let kinds: [Option<bool>; 3] = [
        there.take_types().map(|one| here.take_types() == Some(one)),
        there.take_values().map(|one| here.take_values() == Some(one)),
        there.take_macros().map(|one| here.take_macros() == Some(one)),
    ];
    let is = |wanted: bool| kinds.iter().flatten().any(|is_same| *is_same == wanted);
    match (is(true), is(false)) {
        (true, false) => IsSame::Yes,
        (true, true) => IsSame::InPart,
        (false, _) => IsSame::No,
    }
}
