//! What an edit of a `use` reaches.

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::resolver::HasResolver;
use hir_def::{AdtId, ModuleDefId, ModuleId};
use hir_expand::mod_path::{ModPath, PathKind};
use hir_expand::name::Name;
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::FxHashSet;
use syntax::SourceFile;
use vfs::FileId;

use super::super::change::{self, OtherImport, Taken};
use super::super::sources::{db_text, parsed_in_program};
use super::places::functions_of;

/// Where a `use` of one file changes what names stand for.
pub(super) struct Within {
    /// The file, and those of modules in it that take in all of its names.
    pub(super) files: FxHashSet<FileId>,
    /// Not only bodies that have one of the names: `Built::names` has no names of
    /// macros.
    pub(super) is_every_body: bool,
    /// The same for functions alone, as a trait gives its methods.
    pub(super) is_every_function: bool,
}

impl Within {
    /// `None`: that can't be told.
    pub(super) fn of(db: &RootDatabase, live: &[Crate], file: FileId, imports: &[OtherImport]) -> Option<Within> {
        let mut within = Within { files: FxHashSet::from_iter([file]), is_every_body: false, is_every_function: false };
        for map in live.iter().map(|krate| crate_def_map(db, *krate)) {
            let own: Vec<ModuleId> = map.modules_for_file(db, file).collect();
            if own.is_empty() {
                continue;
            }
            for one in imports {
                let found = own[0].resolver(db).resolve_module_path_in_items(db, &path_of(&one.path));
                within.is_every_body |= found.is_none() || found.macros.is_some();
                within.is_every_function |= found.types.is_some_and(|of| matches!(of.def, ModuleDefId::TraitId(_)));
            }
            // What a module in it can call it.
            let mut called: Vec<String> = vec!["super".to_string(), "crate".to_string()];
            called.extend(own.iter().filter_map(|id| Some(id.name(db)?.as_str().to_string())));
            for (_, module) in map.modules().filter(|(id, _)| std::iter::successors(Some(*id), |id| map[*id].parent).any(|above| own.contains(&above))) {
                let Some(of) = module.origin.file_id().map(|of| of.file_id(db)).filter(|of| !within.files.contains(of)) else { continue };
                let tree: SourceFile = parsed_in_program(db, live, of);
                let taken: Taken = change::taken(&tree, &called);
                if imports.iter().any(|one| taken.names.contains(&one.name)) {
                    return None;
                }
                if taken.is_all {
                    let outside: FxHashSet<String> = change::names_outside(&tree);
                    if imports.iter().any(|one| outside.contains(&one.name)) {
                        return None;
                    }
                    within.files.insert(of);
                }
            }
        }
        Some(within)
    }
}

/// Whether a `use …::*` in the file brings something of this name too. What
/// others took from here by that name was this before.
pub(super) fn has_from_star(db: &RootDatabase, live: &[Crate], file: FileId, name: &str) -> bool {
    if !db_text(db, file).contains('*') {
        return false;
    }
    let stars: Vec<ModPath> = change::paths_with_star(&parsed_in_program(db, live, file)).iter().map(|path| path_of(path)).collect();
    let name = Name::new_symbol_root(Symbol::intern(name));
    let has = |from: ModuleId, path: &ModPath| match from.resolver(db).resolve_module_path_in_items(db, path).types.map(|of| of.def) {
        Some(ModuleDefId::ModuleId(of)) => !of.def_map(db)[of].scope.get(&name).is_none(),
        Some(ModuleDefId::AdtId(AdtId::EnumId(of))) => of.enum_variants(db).variant(&name).is_some(),
        _ => false,
    };
    !stars.is_empty() && live.iter().any(|krate| crate_def_map(db, *krate).modules_for_file(db, file).any(|own| stars.iter().any(|path| has(own, path))))
}

/// All functions of the trait that a file calls `path`. `None`: rust-analyzer
/// does not know it.
pub(super) fn names_in_trait(db: &RootDatabase, live: &[Crate], file: FileId, path: &str) -> Option<Vec<String>> {
    let path: ModPath = path_of(path.split('<').next()?);
    let found = live.iter().flat_map(|krate| crate_def_map(db, *krate).modules_for_file(db, file)).map(|own| own.resolver(db).resolve_module_path_in_items(db, &path).types);
    let mut traits: Vec<hir::Trait> = Vec::new();
    for of in found {
        let ModuleDefId::TraitId(of) = of?.def else { return None };
        traits.push(of.into());
    }
    (!traits.is_empty()).then(|| traits.into_iter().flat_map(|of| functions_of(db, of)).collect())
}

/// `path`: as the source has it, without spaces: `::super::sizes::Pad`.
pub(super) fn path_of(path: &str) -> ModPath {
    let mut kind = PathKind::Plain;
    let mut names: Vec<Name> = Vec::new();
    for part in path.split("::").map(str::trim).filter(|part| !part.is_empty()) {
        match (part, kind) {
            ("crate", _) => kind = PathKind::Crate,
            ("self", _) => kind = PathKind::SELF,
            ("super", PathKind::Super(count)) => kind = PathKind::Super(count + 1),
            ("super", _) => kind = PathKind::Super(1),
            _ => names.push(Name::new_symbol_root(Symbol::intern(change::plain(part)))),
        }
    }
    ModPath::from_segments(kind, names)
}
