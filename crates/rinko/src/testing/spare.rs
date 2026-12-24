//! Players that wait for the next round, with a program's code in them.
//!
//! Needed because to start one takes longer than most tests: a process, and
//! thousands of functions to put in their places. After an edit a spare player
//! gets what changed, and that is a few functions. No test has run in it: its
//! statics are as they were at the start.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::players::{Place, TestPlayer, frames_of};
use crate::player::Frame;
use crate::project::{HeldCode, TestCode};

/// How many of them there are, for all programs. Each takes about as much
/// memory as the program itself, with its code twice.
pub const AT_MOST: usize = 4;

/// One more is of no use for tests that take less than this.
const SHORT_WORK: Duration = Duration::from_millis(200);

type Coming = Receiver<Result<TestPlayer, String>>;

/// Those of one program, ready or on their way to that. They end when this is
/// dropped.
pub struct Spares {
    place: Place,
    held: HeldCode,
    players: Vec<Coming>,
    /// Closed as soon as nobody reads the project's code for them any more.
    reads_code: Receiver<()>,
}

/// Spare players for a round, and what they lack for it.
pub struct Taken {
    players: Mutex<Vec<Coming>>,
    lacks: Vec<Frame>,
}

impl Spares {
    /// Starts players with this code, on threads of their own.
    pub fn prepare(place: Place, code: TestCode, count: usize) -> Spares {
        let held: HeldCode = code.held();
        let (says, players): (Vec<_>, Vec<Coming>) = (0..count).map(|_| mpsc::channel()).unzip();
        let (reads, reads_code) = mpsc::channel::<()>();
        let of_players: Place = place.clone();
        std::thread::spawn(move || {
            let frames: Arc<Vec<Frame>> = Arc::new(frames_of(code.changes()));
            drop((code, reads));
            for say in says {
                let (place, frames): (Place, Arc<Vec<Frame>>) = (of_players.clone(), frames.clone());
                // An error: nobody waits for it any more.
                std::thread::spawn(move || _ = say.send(TestPlayer::start(&place, &frames, &|| false)));
            }
        });
        Spares { place, held, players, reads_code }
    }

    pub fn count(&self) -> usize {
        self.players.len()
    }

    /// Waits until the project's code can change: a moment, right after
    /// `prepare`.
    pub fn leave_code(&self) {
        _ = self.reads_code.recv();
    }

    /// `None`: they are of no use for it.
    pub fn take_for(self, place: &Place, code: &TestCode) -> Option<Taken> {
        if self.place != *place || !code.can_follow(&self.held) {
            return None;
        }
        let lacks: Vec<Frame> = frames_of(code.since(&self.held).into_iter().collect());
        Some(Taken { players: Mutex::new(self.players), lacks })
    }
}

impl Taken {
    pub fn count(&self) -> usize {
        self.players.lock().unwrap().len()
    }

    /// One with all it needs. `None`: none is left, or this one did not start or
    /// does not take the change. A new one may.
    pub fn next(&self) -> Option<TestPlayer> {
        let coming: Coming = self.players.lock().unwrap().pop()?;
        let mut player: TestPlayer = coming.recv().ok()?.ok()?;
        player.put_in(&self.lacks, &|| false).ok()?;
        Some(player)
    }
}

/// How many each program gets for the next round, which is about the same
/// tests, most likely. `work`: with each program, how long its tests ran.
pub fn shares(work: &[(usize, Duration)]) -> Vec<(usize, usize)> {
    let mut by_work: Vec<(usize, Duration)> = work.to_vec();
    by_work.sort_by_key(|(_, work)| std::cmp::Reverse(*work));
    by_work.truncate(AT_MOST);
    let mut shares: Vec<(usize, usize)> = by_work.iter().map(|(program, _)| (*program, 1)).collect();
    let left = |at: usize, count: usize| by_work[at].1 / count as u32;
    for _ in shares.len()..AT_MOST {
        let Some(most) = (0..shares.len()).max_by_key(|at| left(*at, shares[*at].1)).filter(|at| left(*at, shares[*at].1) > SHORT_WORK) else { break };
        shares[most].1 += 1;
    }
    shares
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_tests_get_more_players() {
        let after = |work: &[u64]| shares(&work.iter().enumerate().map(|(at, took)| (at, Duration::from_millis(*took))).collect::<Vec<_>>());
        assert_eq!(after(&[]), []);
        assert_eq!(after(&[50]), [(0, 1)]);
        assert_eq!(after(&[1200]), [(0, 4)]);
        assert_eq!(after(&[100, 1200]), [(1, 3), (0, 1)]);
        assert_eq!(after(&[10, 40, 20, 50, 30]), [(3, 1), (1, 1), (4, 1), (2, 1)]);
    }
}
