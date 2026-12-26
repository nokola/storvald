//! What the project's own crates are called in the names of functions and
//! types.
//!
//! Needed because two of them can have one name: a package's program and its
//! library, a library and the same built with its tests, `tests/all.rs` of two
//! packages. Each has functions of its own, and no two functions of a player
//! may share a name.
//!
//! And which of them something has to do with (`CrateSet`).

use base_db::{Crate, TargetKind};
use cfg::CfgAtom;
use hir_ty::db::HirDatabase;
use intern::Symbol;
use rustc_hash::FxHashMap;

/// Some of the project's own crates: a bit for each, by its place among them
/// (`World::new`). All from the 64th on share one, and so each of those stands for
/// all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrateSet(u64);

impl CrateSet {
    pub const ALL: CrateSet = CrateSet(u64::MAX);

    /// `place`: among the project's own crates.
    pub fn of(place: usize) -> CrateSet {
        CrateSet(1 << place.min(u64::BITS as usize - 1))
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has_one_of(self, others: CrateSet) -> bool {
        self.0 & others.0 != 0
    }

    pub fn add(&mut self, others: CrateSet) {
        self.0 |= others.0;
    }
}

/// The name of each live crate: its own, with more behind it where another has
/// that one too.
pub fn names_of(db: &dyn HirDatabase, live: impl IntoIterator<Item = Crate>) -> FxHashMap<Crate, String> {
    let mut by_name: FxHashMap<String, Vec<Crate>> = FxHashMap::default();
    for krate in live {
        by_name.entry(short_name(db, krate)).or_default().push(krate);
    }
    let mut names: FxHashMap<Crate, String> = FxHashMap::default();
    for (name, crates) in by_name {
        if let [only] = crates.as_slice() {
            names.insert(*only, name);
            continue;
        }
        let with_kind: Vec<String> = crates.iter().map(|&krate| name.clone() + kind(db, krate)).collect();
        for (at, &krate) in crates.iter().enumerate() {
            let is_only: bool = with_kind.iter().filter(|other| **other == with_kind[at]).count() == 1;
            let package = || krate.env(db).get("CARGO_PKG_NAME").unwrap_or_default();
            names.insert(krate, if is_only { with_kind[at].clone() } else { format!("{} of {}", with_kind[at], package()) });
        }
    }
    names
}

/// As source calls it, whatever others are called.
pub fn short_name(db: &dyn HirDatabase, krate: Crate) -> String {
    krate.extra_data(db).display_name.as_ref().map_or_else(|| "unnamed".to_string(), |it| it.crate_name().to_string().replace('-', "_"))
}

/// Whether the crate is built with its tests (`cfg(test)`).
pub fn is_tested(db: &dyn HirDatabase, krate: Crate) -> bool {
    krate.cfg_options(db).check_atom(&CfgAtom::Flag(Symbol::intern("test")))
}

fn kind(db: &dyn HirDatabase, krate: Crate) -> &'static str {
    match (krate.data(db).target_kind, is_tested(db, krate)) {
        (TargetKind::Lib { .. }, false) | (TargetKind::Test, _) => "",
        (TargetKind::Lib { .. }, true) => " tests",
        (_, false) => " program",
        (_, true) => " program tests",
    }
}
