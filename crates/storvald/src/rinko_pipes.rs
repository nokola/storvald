//! The pipes to a Rinko that runs: what it says, and what it is told, a line
//! each (`rinko_talk`). A thread reads its lines into what is known of it
//! (`Heard`), and wakes the window that shows it.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use rinko_talk::line_of;
use serde::Serialize;
use turbodot::Waker;

use crate::own_build::end_behind;

/// What is known of a Rinko by what it said.
pub trait Heard: Default + Send + 'static {
    /// How often it changed. A new one goes on from the one before, so that who
    /// shows it sees that it is another.
    fn version_mut(&mut self) -> &mut u64;

    /// Takes in a line of what it says. One that nobody knows changes nothing.
    fn take(&mut self, line: &str);

    /// Takes in a line of its last words, as it fails.
    fn keep_line(&mut self, line: String);

    /// The system did not start it, and says `why`.
    fn did_not_start(&mut self, why: String);

    /// It has ended.
    fn end(&mut self);

    /// Whether nobody has anything to tell it any more.
    fn is_finished(&self) -> bool {
        false
    }
}

/// What the threads that hear a Rinko share with who started it.
pub struct Talk<T> {
    said: Mutex<T>,
    /// Rinko's standard input. Closed, Rinko ends itself and what it runs.
    to_rinko: Mutex<Option<ChildStdin>>,
    waker: Waker,
}

/// The ends of a Rinko's pipes, as they were taken from its process.
pub struct Pipes {
    pub stdin: Option<ChildStdin>,
    pub stdout: Option<ChildStdout>,
    pub stderr: Option<ChildStderr>,
}

impl<T: Heard> Talk<T> {
    pub fn said(&self) -> MutexGuard<'_, T> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn to_rinko(&self) -> MutexGuard<'_, Option<ChildStdin>> {
        self.to_rinko.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes what was said with `change`, and wakes the window to show it.
    pub fn tell(&self, change: impl FnOnce(&mut T)) {
        let mut said: MutexGuard<'_, T> = self.said();
        change(&mut said);
        *said.version_mut() += 1;
        if said.is_finished() {
            self.close();
        }
        drop(said);
        self.waker.wake();
    }

    /// Has Rinko end itself, and what it runs.
    pub fn close(&self) {
        *self.to_rinko() = None;
    }

    /// Tells Rinko one line.
    pub fn ask(&self, ask: &impl Serialize) {
        if let Some(to_rinko) = &mut *self.to_rinko() {
            // An error: Rinko has ended, and what is known of it says so.
            let _ = writeln!(to_rinko, "{}", line_of(ask)).and_then(|()| to_rinko.flush());
        }
    }

    /// Hands `take` each line of `from`, on a thread, until its end.
    fn hear(self: &Arc<Talk<T>>, from: impl Read + Send + 'static, take: fn(&mut T, String)) -> std::io::Result<JoinHandle<()>> {
        let talk: Arc<Talk<T>> = self.clone();
        let read = move || {
            let mut from = BufReader::new(from);
            let mut line: Vec<u8> = Vec::new();
            while from.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
                let text: String = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
                talk.tell(|said| take(said, text));
                line.clear();
            }
        };
        std::thread::Builder::new().name("storvald-live-run".to_string()).spawn(read)
    }

    /// With nobody there to say anything yet. `version`: of what was said
    /// before, which this follows.
    pub fn waiting(version: u64, waker: Waker) -> Arc<Talk<T>> {
        let mut said: T = T::default();
        *said.version_mut() = version + 1;
        Arc::new(Talk { said: Mutex::new(said), to_rinko: Mutex::default(), waker })
    }

    /// Hears a Rinko that has just started, until its end. `version`: as
    /// `waiting` has it.
    pub fn start(pipes: Pipes, version: u64, waker: Waker) -> std::io::Result<Arc<Talk<T>>> {
        let talk: Arc<Talk<T>> = Talk::waiting(version, waker);
        talk.go_on_with(pipes)?;
        Ok(talk)
    }

    /// Hears the Rinko that this waited for, until its end.
    pub fn go_on_with(self: &Arc<Talk<T>>, pipes: Pipes) -> std::io::Result<()> {
        *self.to_rinko() = pipes.stdin;
        let last_words = pipes.stderr.map(|errors| self.hear(errors, T::keep_line)).transpose()?;
        let news = pipes.stdout.map(|news| self.hear(news, |said, line| said.take(&line))).transpose()?;
        let of_thread: Arc<Talk<T>> = self.clone();
        // Once both are read to their ends: why Rinko failed is there when the
        // pane says that it did.
        let end = move || {
            [last_words, news].into_iter().flatten().for_each(|thread| _ = thread.join());
            of_thread.tell(T::end);
        };
        std::thread::Builder::new().name("storvald-live-end".to_string()).spawn(end)?;
        Ok(())
    }
}

/// The process of a Rinko, from its start on a thread to its end.
///
/// Needed because a start takes up to seconds on a PC that has much to do, and
/// the window would stand still.
#[derive(Default)]
pub struct RinkoProcess(Mutex<HowFar>);

#[derive(Default)]
enum HowFar {
    #[default]
    Starts,
    Runs(Child),
    /// It is not wanted any more: one that has not started yet doesn't.
    IsOver,
}

impl RinkoProcess {
    fn how_far(&self) -> MutexGuard<'_, HowFar> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts `command` on a thread, and has `talk` hear it.
    pub fn start<T: Heard>(mut command: Command, talk: Arc<Talk<T>>) -> Arc<RinkoProcess> {
        let process: Arc<RinkoProcess> = Arc::default();
        let of_thread: Arc<RinkoProcess> = process.clone();
        std::thread::spawn(move || {
            let mut how_far: MutexGuard<'_, HowFar> = of_thread.how_far();
            if matches!(*how_far, HowFar::IsOver) {
                return;
            }
            let started = command.spawn().and_then(|mut rinko| {
                let pipes = Pipes { stdin: rinko.stdin.take(), stdout: rinko.stdout.take(), stderr: rinko.stderr.take() };
                *how_far = HowFar::Runs(rinko);
                talk.go_on_with(pipes)
            });
            if let Err(why) = started {
                talk.tell(|said| said.did_not_start(why.to_string()));
            }
        });
        process
    }

    /// Ends it, and waits for nothing: neither its start nor its end.
    pub fn end(self: Arc<RinkoProcess>) {
        let end = |how_far: &mut HowFar| if let HowFar::Runs(rinko) = std::mem::replace(how_far, HowFar::IsOver) { end_behind(rinko) };
        // One that is locked is being started.
        if let Ok(mut how_far) = self.0.try_lock() {
            return end(&mut how_far);
        }
        std::thread::spawn(move || end(&mut self.how_far()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when the window stands still until a Rinko has started, only to end
    /// it.
    #[test]
    fn a_rinko_that_is_being_started_is_ended_without_a_wait() {
        let rinko: Arc<RinkoProcess> = Arc::default();
        let starting = rinko.how_far();
        rinko.clone().end();
        drop(starting);
        while !matches!(*rinko.how_far(), HowFar::IsOver) {
            std::thread::yield_now();
        }
    }
}
