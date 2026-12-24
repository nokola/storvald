//! Finds every name and every trait's implementations of all crates, on all
//! cores.
//!
//! Needed because rust-analyzer does it when the first function asks, on that
//! function's thread, one crate after the other: seconds in which the other
//! cores wait.

use std::sync::{Condvar, Mutex};

use base_db::Crate;
use ide_db::RootDatabase;
use rustc_hash::FxHashMap;

struct Work {
    /// Crates whose dependencies are done.
    ready: Vec<Crate>,
    /// How many dependencies of each crate are not.
    waits_for: FxHashMap<Crate, usize>,
    left: usize,
}

/// `crates`: with all they depend on.
pub fn prime(db: &RootDatabase, crates: &[Crate]) {
    let mut users: FxHashMap<Crate, Vec<Crate>> = FxHashMap::default();
    let mut waits_for: FxHashMap<Crate, usize> = FxHashMap::default();
    for &one in crates {
        let dependencies = &one.data(db).dependencies;
        waits_for.insert(one, dependencies.len());
        dependencies.iter().for_each(|edge| users.entry(edge.crate_id).or_default().push(one));
    }
    let ready: Vec<Crate> = crates.iter().copied().filter(|one| waits_for[one] == 0).collect();
    let work = Mutex::new(Work { ready, waits_for, left: crates.len() });
    let changed = Condvar::new();
    let count: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(1).max(1);
    std::thread::scope(|scope| {
        for _ in 0..count {
            let db: RootDatabase = db.clone();
            let (users, work, changed) = (&users, &work, &changed);
            scope.spawn(move || {
                while let Some(one) = next(work, changed) {
                    _ = hir::crate_def_map(&db, one);
                    let mut now = work.lock().unwrap();
                    now.left -= 1;
                    for user in users.get(&one).into_iter().flatten() {
                        let waits: &mut usize = now.waits_for.get_mut(user).expect("every crate is in the list");
                        *waits -= 1;
                        if *waits == 0 {
                            now.ready.push(*user);
                        }
                    }
                    changed.notify_all();
                    drop(now);
                    hir::attach_db(&db, || _ = hir::TraitImpls::for_crate(&db, one));
                }
            });
        }
    });
}

fn next(work: &Mutex<Work>, changed: &Condvar) -> Option<Crate> {
    let mut now = work.lock().unwrap();
    loop {
        if now.left == 0 {
            return None;
        }
        if let Some(one) = now.ready.pop() {
            return Some(one);
        }
        now = changed.wait(now).unwrap();
    }
}
