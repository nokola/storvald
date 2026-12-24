//! What an edit of a `use` reaches.

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::resolver::HasResolver;
use hir_def::{ModuleDefId, ModuleId};
use hir_expand::mod_path::{ModPath, PathKind};
use hir_expand::name::Name;
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::FxHashSet;
use syntax::SourceFile;
use vfs::FileId;

use super::super::change::{self, Taken};
use super::super::sources::parsed;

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
    /// `imports`: names, each with its path. `None`: that can't be told.
    pub(super) fn of(db: &RootDatabase, live: &[Crate], file: FileId, imports: &[(String, String)]) -> Option<Within> {
        let mut within = Within { files: FxHashSet::from_iter([file]), is_every_body: false, is_every_function: false };
        for map in live.iter().map(|krate| crate_def_map(db, *krate)) {
            let own: Vec<ModuleId> = map.modules_for_file(db, file).collect();
            if own.is_empty() {
                continue;
            }
            for (_, path) in imports {
                let found = own[0].resolver(db).resolve_module_path_in_items(db, &path_of(path));
                within.is_every_body |= found.is_none() || found.macros.is_some();
                within.is_every_function |= found.types.is_some_and(|of| matches!(of.def, ModuleDefId::TraitId(_)));
            }
            // What a module in it can call it.
            let mut called: Vec<String> = vec!["super".to_string(), "crate".to_string()];
            called.extend(own.iter().filter_map(|id| Some(id.name(db)?.as_str().to_string())));
            for (_, module) in map.modules().filter(|(id, _)| std::iter::successors(Some(*id), |id| map[*id].parent).any(|above| own.contains(&above))) {
                let Some(of) = module.origin.file_id().map(|of| of.file_id(db)).filter(|of| !within.files.contains(of)) else { continue };
                let tree: SourceFile = parsed(db, of);
                let taken: Taken = change::taken(&tree, &called);
                if imports.iter().any(|(name, _)| taken.names.contains(name)) {
                    return None;
                }
                if taken.is_all {
                    let outside: FxHashSet<String> = change::names_outside(&tree);
                    if imports.iter().any(|(name, _)| outside.contains(name)) {
                        return None;
                    }
                    within.files.insert(of);
                }
            }
        }
        Some(within)
    }
}

/// `path`: as the source has it, without spaces: `::super::sizes::Pad`.
fn path_of(path: &str) -> ModPath {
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
