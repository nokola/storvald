//! Finds every name and every trait's implementations of all crates, on all
//! cores.
//!
//! Needed because rust-analyzer does it when the first function asks, on that
//! function's thread, one crate after the other: seconds in which the other
//! cores wait.

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Condvar, Mutex};

use base_db::Crate;
use ide_db::RootDatabase;
use rustc_hash::FxHashMap;
use salsa::Cancelled;

use crate::quiet;

struct Work {
    /// Which crates use each.
    users: FxHashMap<Crate, Vec<Crate>>,
    now: Mutex<Now>,
    changed: Condvar,
}

struct Now {
    /// Crates whose dependencies are done.
    ready: Vec<Crate>,
    /// How many dependencies of each crate are not.
    waits_for: FxHashMap<Crate, usize>,
    left: usize,
    is_stopped: bool,
    /// Of a thread here, for the one that called.
    panic: Option<Box<dyn Any + Send>>,
}

/// `crates`: with all they depend on. `is_quiet`: every other thread goes first.
///
/// Returns whether it came to the end: a change of the database stops it, and
/// waits until it has. What was found until then stays known.
pub fn prime(db: &RootDatabase, crates: &[Crate], is_quiet: bool) -> bool {
    let mut users: FxHashMap<Crate, Vec<Crate>> = FxHashMap::default();
    let mut waits_for: FxHashMap<Crate, usize> = FxHashMap::default();
    for &one in crates {
        let dependencies = &one.data(db).dependencies;
        waits_for.insert(one, dependencies.len());
        dependencies.iter().for_each(|edge| users.entry(edge.crate_id).or_default().push(one));
    }
    let ready: Vec<Crate> = crates.iter().copied().filter(|one| waits_for[one] == 0).collect();
    let work = Work { users, now: Mutex::new(Now { ready, waits_for, left: crates.len(), is_stopped: false, panic: None }), changed: Condvar::new() };
    let count: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(1).max(1);
    std::thread::scope(|scope| {
        for _ in 0..count {
            let db: RootDatabase = db.clone();
            let work: &Work = &work;
            scope.spawn(move || {
                if is_quiet {
                    quiet::let_others_go_first();
                }
                while let Some(one) = work.next() {
                    if let Err(why) = panic::catch_unwind(AssertUnwindSafe(|| look_at(&db, one, work))) {
                        work.stop(why);
                    }
                }
            });
        }
    });
    let now: Now = work.now.into_inner().unwrap();
    if let Some(why) = now.panic {
        panic::resume_unwind(why);
    }
    !now.is_stopped
}

fn look_at(db: &RootDatabase, krate: Crate, work: &Work) {
    _ = hir::crate_def_map(db, krate);
    work.has_names_of(krate);
    hir::attach_db(db, || _ = hir::TraitImpls::for_crate(db, krate));
}

impl Work {
    fn next(&self) -> Option<Crate> {
        let mut now = self.now.lock().unwrap();
        loop {
            if now.left == 0 || now.is_stopped {
                return None;
            }
            if let Some(one) = now.ready.pop() {
                return Some(one);
            }
            now = self.changed.wait(now).unwrap();
        }
    }

    fn has_names_of(&self, krate: Crate) {
        let mut now = self.now.lock().unwrap();
        now.left -= 1;
        for user in self.users.get(&krate).into_iter().flatten() {
            let waits: &mut usize = now.waits_for.get_mut(user).expect("every crate is in the list");
            *waits -= 1;
            if *waits == 0 {
                now.ready.push(*user);
            }
        }
        self.changed.notify_all();
    }

    /// Ends the other threads too: they would wait for this one.
    fn stop(&self, why: Box<dyn Any + Send>) {
        let mut now = self.now.lock().unwrap();
        now.is_stopped = true;
        if !why.is::<Cancelled>() {
            now.panic.get_or_insert(why);
        }
        self.changed.notify_all();
    }
}
