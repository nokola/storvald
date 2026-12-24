//! Players that wait for the next round, with a program's code in them.
//!
//! Needed because to start one takes longer than most tests: a process, and
//! thousands of functions to put in their places. After an edit a spare player
//! gets what changed, and that is a few functions. No test has run in it: its
//! statics are as they were at the start.

use std::sync::mpsc::{self, Receiver};

use super::players::{NewPlayer, Place, frames_of};
use crate::player::Frame;
use crate::project::{HeldCode, TestCode};

/// How many programs have one. Each takes about as much memory as the program
/// itself.
pub const AT_MOST: usize = 4;

type Coming = Receiver<Result<NewPlayer, String>>;

/// One program's, ready or on its way to that. It ends when this is dropped.
pub struct Spare {
    place: Place,
    held: HeldCode,
    player: Coming,
    /// Closed as soon as nobody reads the project's code for it any more.
    reads_code: Receiver<()>,
}

/// A spare player for a round, and what it lacks for it.
pub struct Taken {
    player: Coming,
    lacks: Vec<Frame>,
}

impl Spare {
    /// Starts a player with this code, on a thread of its own.
    pub fn prepare(place: Place, code: TestCode) -> Spare {
        let held: HeldCode = code.held();
        let (say, player) = mpsc::channel();
        let (reads, reads_code) = mpsc::channel::<()>();
        let of_player: Place = place.clone();
        std::thread::spawn(move || {
            let frames: Vec<Frame> = frames_of(code.changes());
            drop((code, reads));
            // An error: nobody waits for it any more.
            _ = say.send(NewPlayer::start(&of_player, &frames, &|| false));
        });
        Spare { place, held, player, reads_code }
    }

    /// Waits until the project's code can change: a moment, right after
    /// `prepare`.
    pub fn leave_code(&self) {
        _ = self.reads_code.recv();
    }

    /// `None`: it is of no use for it.
    pub fn take_for(self, place: &Place, code: &TestCode) -> Option<Taken> {
        if self.place != *place || !code.can_follow(&self.held) {
            return None;
        }
        let lacks: Vec<Frame> = frames_of(code.since(&self.held).into_iter().collect());
        Some(Taken { player: self.player, lacks })
    }
}

impl Taken {
    /// With all it needs. `None`: it did not start, or does not take the
    /// change. A new one may.
    pub fn ready(self) -> Option<NewPlayer> {
        let mut player: NewPlayer = self.player.recv().ok()?.ok()?;
        player.put_in(&self.lacks, &|| false).ok()?;
        Some(player)
    }
}
