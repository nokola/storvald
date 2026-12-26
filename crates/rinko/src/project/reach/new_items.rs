//! What an edit reaches that brings something with a new name into a file, or takes
//! something with a name away.

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::resolver::HasResolver;
use hir_def::{ModuleDefId, ModuleId, ModuleIdLt};
use hir_expand::mod_path::{ModPath, PathKind};
use hir_expand::name::Name;
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::{FxHashMap, FxHashSet};
use vfs::FileId;

use super::super::change::{self, Had};
use super::super::sources::{db_text, parsed_in_program};
use super::within::{has_from_star, path_of};
use super::{Reach, Search};
use crate::world::Read;

impl Search<'_> {
    /// Bodies that can mean it by its name.
    ///
    /// `known`: what the file had by a name before. rust-analyzer can not say any more who
    /// else had it then. `lost_stars`: files that can have had it by a `use …::*` that is
    /// gone.
    pub(super) fn new_items(&mut self, names: Vec<(FileId, String)>, known: &FxHashMap<(FileId, String), Had>, lost_stars: &FxHashSet<FileId>) -> bool {
        let Reach { db, live, .. } = self.reach;
        let mut takers: FxHashMap<FileId, Option<FxHashSet<FileId>>> = FxHashMap::default();
        for new in names {
            let had: Option<Had> = known.get(&new).copied();
            let (file, name) = new;
            // The names of a file that `include!` takes in are those of the module around it.
            let is_module: bool = modules_of(db, live, file).next().is_some();
            let is_anyones: bool = !is_module || had == Some(Had::Alias) || (had == Some(Had::Item) && has_still(db, live, file, &name));
            let mut have_it: Option<FxHashSet<FileId>> = match is_anyones {
                true => None,
                false => takers.entry(file).or_insert_with(|| self.reach.takers_of(file)).clone(),
            };
            if let Some(files) = &mut have_it {
                files.insert(file);
                files.extend(lost_stars.iter().filter(|_| had.is_some()));
            }
            let has_outside = |id: FileId| id != file && self.reach.has_outside(id, &name);
            let is_taken: bool = match &have_it {
                _ if is_module && had.is_none() => is_taken_by_star(db, live, file, &name),
                Some(files) => files.iter().any(|id| has_outside(*id)),
                None => self.reach.files_with(&name).any(|(id, _)| self.reach.has_star(id) && has_outside(id)),
            };
            if is_taken || has_from_star(db, live, file, &name) {
                return false;
            }
            // What has it by a path says so by its types, and by what it reads.
            match have_it {
                Some(files) => self.bodies(self.reach.bodies_with(&name, &files)),
                None => _ = self.meanings.insert(Symbol::intern(&name)),
            }
        }
        true
    }
}

impl Reach<'_> {
    /// The files that take in all names of this one by a `use …::*`, or of one that does,
    /// and those where that can't be told. `None`: any can.
    fn takers_of(&self, file: FileId) -> Option<FxHashSet<FileId>> {
        let Reach { db, live, .. } = *self;
        let mut found: FxHashSet<FileId> = FxHashSet::default();
        let mut others: Vec<(FileId, Vec<FileId>)> = Vec::new();
        for (id, text) in self.files_with("*") {
            let paths: Option<Vec<String>> = self.searched.stars.borrow_mut().entry(id).or_insert_with(|| change::stars(|| parsed_in_program(db, live, id), text)).clone();
            match files_at(db, live, id, &paths?) {
                Some(files) => others.push((id, files)),
                None => _ = found.insert(id),
            }
        }
        loop {
            let more: Vec<FileId> = others.extract_if(.., |(_, files)| files.iter().any(|of| *of == file || found.contains(of))).map(|(id, _)| id).collect();
            if more.is_empty() {
                return Some(found);
            }
            found.extend(more);
        }
    }

    fn has_outside(&self, file: FileId, name: &str) -> bool {
        db_text(self.db, file).contains(name) && change::names_outside(&parsed_in_program(self.db, self.live, file)).contains(name)
    }

    fn bodies_with(&self, name: &str, files: &FxHashSet<FileId>) -> Vec<Read> {
        let name = Symbol::intern(name);
        let is_there = |read: &Read| files.contains(&read.place().file_id.original_file_respecting_includes(self.db).file_id(self.db));
        self.made.names().iter().filter(|(read, of)| of.all.contains(&name) && is_there(read)).map(|(read, _)| *read).collect()
    }
}

/// The modules that are a file by themselves, not those in braces.
fn modules_of(db: &RootDatabase, live: &[Crate], file: FileId) -> impl Iterator<Item = ModuleId> {
    live.iter().flat_map(move |krate| crate_def_map(db, *krate).modules_for_file(db, file))
}

/// Where a module is written, one in braces too.
fn file_of<'db>(db: &'db RootDatabase, module: ModuleIdLt<'db>) -> FileId {
    module.def_map(db)[module].definition_source_file_id().original_file_respecting_includes(db).file_id(db)
}

/// Whether another module takes in this name of something that the file declares, by a
/// `use …::*`, and has the name outside of the bodies of functions.
fn is_taken_by_star(db: &RootDatabase, live: &[Crate], file: FileId, name: &str) -> bool {
    let as_name = Name::new_symbol_root(Symbol::intern(name));
    let is_declared_here = |of: ModuleDefId| match of {
        ModuleDefId::ModuleId(of) => of.containing_module(db).is_some_and(|around| file_of(db, around) == file),
        of => of.module(db).is_some_and(|around| file_of(db, around) == file),
    };
    let mut modules = live.iter().flat_map(|krate| crate_def_map(db, *krate).modules());
    modules.any(|(id, module)| {
        let there = module.scope.get(&as_name);
        let has_it: bool = [there.take_types(), there.take_values()].into_iter().flatten().any(is_declared_here);
        has_it && file_of(db, id) != file && change::names_outside(&parsed_in_program(db, live, file_of(db, id))).contains(name)
    })
}

/// Whether one of the file's modules has something of this name.
fn has_still(db: &RootDatabase, live: &[Crate], file: FileId, name: &str) -> bool {
    let name = Name::new_symbol_root(Symbol::intern(name));
    let mut modules = live.iter().flat_map(|krate| crate_def_map(db, *krate).modules());
    modules.any(|(id, module)| !module.scope.get(&name).is_none() && file_of(db, id) == file)
}

/// Where the modules are written that a file names by these paths. `None`: that can't be
/// told of one.
fn files_at(db: &RootDatabase, live: &[Crate], file: FileId, paths: &[String]) -> Option<Vec<FileId>> {
    let mut found: Vec<FileId> = Vec::new();
    for path in paths.iter().map(|path| path_of(path)) {
        // In a module in braces, a `super` leads less far than from the file itself.
        let paths: Vec<ModPath> = match path.kind {
            PathKind::Super(count) => (0..=count).map(|count| ModPath::from_segments(PathKind::Super(count), path.segments().to_vec())).collect(),
            _ => vec![path],
        };
        let find = |own: ModuleId| paths.iter().filter_map(move |path| own.resolver(db).resolve_module_path_in_items(db, path).take_types());
        let mut there = modules_of(db, live, file).flat_map(find).peekable();
        there.peek()?;
        found.extend(there.filter_map(|of| if let ModuleDefId::ModuleId(of) = of { Some(file_of(db, of)) } else { None }));
    }
    Some(found)
}
