//! Code that runs once, and that a change came too late for: the loop of a thread
//! goes on as it was, and a value that the first use of a static made stays.

use std::thread;
use std::time::Duration;

use crate::calls::{self, Placed};
use crate::connection::Player;
use crate::loader::Program;
use crate::message::{FromPlayer, Target};
use crate::name::Name;
use crate::threads;

/// How long after a change the first look at the threads is. One that was about
/// to leave the code has left it by then.
const UNTIL_FIRST_LOOK: Duration = Duration::from_millis(300);
const BETWEEN_LOOKS: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct TooLate {
    /// Sorted by address.
    old: Vec<OldCode>,
    /// The statics that had their value when the code which makes it changed.
    made: Vec<Name>,
    told: Vec<Target>,
    is_looking: bool,
}

/// Code from before a change.
struct OldCode {
    placed: Placed,
    /// Whether a thread was in it at the last look.
    has_thread: bool,
}

/// What there is of the functions in `once` (`Change::once`). Ask before the
/// change goes in.
pub fn code_of(once: &[Target]) -> Vec<Placed> {
    calls::placed_as(|function| once.contains(&Target::Function(function)))
}

impl Player {
    /// A change is in. `before`: `code_of` it. `program`: still locked, so that no
    /// other change puts new code in the place of old one meanwhile.
    pub(crate) fn note_too_late(&self, once: &[Target], before: Vec<Placed>, program: &Program) {
        let mut late = self.too_late();
        late.old.retain(|one| calls::is_there(&one.placed));
        if threads::CAN_FIND {
            late.old.extend(before.into_iter().map(|placed| OldCode { placed, has_thread: false }));
            late.old.sort_by_key(|one| one.placed.start);
            late.old.dedup_by_key(|one| one.placed.start);
        }
        for target in once {
            if let Target::Data(name) = target
                && program.has_other_value(name)
                && !late.made.contains(name)
            {
                late.made.push(*name);
            }
        }
        if !late.old.is_empty() && !late.is_looking {
            let player: Player = self.clone();
            // Without a thread more nobody hears of it.
            late.is_looking = thread::Builder::new().name("rinko looks".into()).spawn(move || player.look_at_threads()).is_ok();
        }
    }

    /// Says what comes too late, unless that is known.
    pub(crate) fn tell_too_late(&self) {
        let mut late = self.too_late();
        let mut all: Vec<Target> = late.made.iter().map(|name| Target::Data(*name)).collect();
        for one in late.old.iter().filter(|one| one.has_thread) {
            let function = Target::Function(one.placed.function.name);
            if !all.contains(&function) {
                all.push(function);
            }
        }
        if late.told != all {
            late.told.clone_from(&all);
            self.tell(FromPlayer::TooLate(all));
        }
    }

    fn look_at_threads(&self) {
        thread::sleep(UNTIL_FIRST_LOOK);
        loop {
            {
                let _program = self.program();
                let mut late = self.too_late();
                let code: Vec<_> = late.old.iter().map(|one| one.placed.code_begun()).collect();
                let mut are_found: Vec<bool> = vec![false; code.len()];
                let has_seen_all: bool = threads::find_in(&code, &mut are_found);
                late.old.iter_mut().zip(are_found).for_each(|(one, is_found)| one.has_thread = is_found || (one.has_thread && !has_seen_all));
                if has_seen_all {
                    // Nothing leads back into old code.
                    late.old.retain(|one| one.has_thread);
                }
            }
            self.tell_too_late();
            let mut late = self.too_late();
            if late.old.is_empty() {
                late.is_looking = false;
                return;
            }
            drop(late);
            thread::sleep(BETWEEN_LOOKS);
        }
    }
}
