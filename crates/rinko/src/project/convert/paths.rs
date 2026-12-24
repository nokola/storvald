//! The public name of a type or a trait in a crate that rustc compiled.
//!
//! rust-analyzer's own search for it reads every crate the project uses, which
//! takes a tenth of a second the first time. This one looks into `std`, then
//! into the item's own crate, and stops there most of the time.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;

use base_db::Crate;
use hir_def::nameres::DefMap;
use hir_def::visibility::Visibility;
use hir_def::{HasModule, ModuleDefId, ModuleId};
use hir_ty::db::HirDatabase;
use rustc_hash::{FxHashMap, FxHashSet};

/// What each crate looked into so far gives away.
///
/// Those of a compiled crate are kept for as long as the project is open: it
/// never changes. A crate of the project does, so it is read anew each time.
pub struct Paths {
    live: Vec<Crate>,
    of: RefCell<FxHashMap<Crate, Arc<PublicNames>>>,
}

/// By item: its shortest path, from the crate on.
type PublicNames = FxHashMap<ModuleDefId, String>;

impl Paths {
    /// `live`: the project's own crates.
    pub fn new(live: &[Crate]) -> Paths {
        Paths { live: live.to_vec(), of: RefCell::default() }
    }

    /// A path that source anywhere in the crate `from` can use:
    /// `::std::vec::Vec`. `None`: the item has no public name there.
    pub fn find(&self, db: &dyn HirDatabase, item: ModuleDefId, from: Crate) -> Option<String> {
        let own: Option<Crate> = match item {
            ModuleDefId::AdtId(id) => Some(id.krate(db)),
            ModuleDefId::TraitId(id) => Some(id.krate(db)),
            _ => None,
        };
        let mut used: Vec<_> = from.data(db).dependencies.iter().filter(|one| one.is_prelude()).collect();
        used.sort_by_key(|one| (!one.is_sysroot(), Some(one.crate_id) != own));
        used.into_iter().find_map(|one| Some(format!("::{}{}", one.name, self.names_in(db, one.crate_id).get(&item)?)))
    }

    fn names_in(&self, db: &dyn HirDatabase, krate: Crate) -> Arc<PublicNames> {
        if let Some(known) = self.of.borrow().get(&krate) {
            return known.clone();
        }
        let found: Arc<PublicNames> = Arc::new(public_names(db, krate));
        if !self.live.contains(&krate) {
            self.of.borrow_mut().insert(krate, found.clone());
        }
        found
    }
}

/// Every type and trait that is public in the crate, also those it gives away
/// for another one.
fn public_names(db: &dyn HirDatabase, krate: Crate) -> PublicNames {
    let mut found: PublicNames = PublicNames::default();
    let root: ModuleId = hir::Crate::from(krate).root_module(db).into();
    let mut seen: FxHashSet<ModuleId> = FxHashSet::from_iter([root]);
    let mut waiting: VecDeque<(ModuleId, String)> = VecDeque::from([(root, String::new())]);
    // The shortest path first.
    while let Some((module, path)) = waiting.pop_front() {
        let edition = module.krate(db).data(db).edition;
        let map: &DefMap = module.def_map(db);
        for (name, item) in map[module].scope.types().filter(|(_, item)| item.vis == Visibility::Public) {
            let name = || format!("{path}::{}", name.display_no_db(edition));
            match item.def {
                ModuleDefId::ModuleId(inner) if seen.insert(inner) => waiting.push_back((inner, name())),
                ModuleDefId::AdtId(_) | ModuleDefId::TraitId(_) => _ = found.entry(item.def).or_insert_with(name),
                _ => {}
            }
        }
    }
    found
}
