//! Which of the project's crates an edit can have to do with at all.

use base_db::Crate;
use hir_def::include_macro_invoc;
use hir_def::nameres::crate_def_map;
use ide_db::RootDatabase;
use rustc_hash::FxHashMap;
use vfs::FileId;

use crate::world::CrateSet;

/// The crates that each file is source of: as a module, or by `include!`.
pub struct CratesOfFiles(FxHashMap<FileId, CrateSet>);

impl CratesOfFiles {
    /// `live`: the project's crates.
    pub fn new(db: &RootDatabase, live: &[Crate]) -> CratesOfFiles {
        let mut found: FxHashMap<FileId, CrateSet> = FxHashMap::default();
        for (place, krate) in live.iter().enumerate() {
            let modules = crate_def_map(db, *krate).modules().filter_map(|(_, module)| module.origin.file_id());
            let included = include_macro_invoc(db, *krate).values().flatten().map(|(_, file)| *file);
            modules.chain(included).for_each(|file| found.entry(file.file_id(db)).or_default().add(CrateSet::of(place)));
        }
        CratesOfFiles(found)
    }

    /// None where no code is made of the file.
    pub fn of(&self, file: FileId) -> CrateSet {
        self.0.get(&file).copied().unwrap_or_default()
    }
}

/// These crates, and all that use one of them.
pub fn with_users(db: &RootDatabase, live: &[Crate], crates: CrateSet) -> CrateSet {
    let places: FxHashMap<Crate, CrateSet> = live.iter().enumerate().map(|(place, krate)| (*krate, CrateSet::of(place))).collect();
    let is_one = |krate: &Crate| places.get(krate).is_some_and(|one| one.has_one_of(crates));
    let mut found: CrateSet = crates;
    for (krate, own) in &places {
        if krate.transitive_deps(db).iter().any(is_one) {
            found.add(*own);
        }
    }
    found
}
