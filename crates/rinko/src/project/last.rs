//! The program as it was at the end of the last session, kept on disk: the
//! next start shows it at once, and reads the project behind it.
//!
//! Reading a project takes seconds, whatever its size, because the standard
//! library comes with it. None of that is needed to run code that is there
//! already. The source it was made of is kept too: the project is read as it
//! was, and what changed since comes in like any other change.

use std::path::Path;

use rinko_player::encoded_structs;
use rinko_player::message::Change;
use rustc_hash::FxHashMap;

use super::files::LiveTexts;
use super::kept::{self, Times};
use super::metadata::Options;
use crate::written::Stamp;

/// How `kept` calls it.
const KIND: &str = "program";

/// What a program starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// The program live code runs in, and which build of it.
    pub(super) player: String,
    pub(super) built: Stamp,
    /// The function to run (`ToPlayer::Run`).
    pub main: String,
    pub code: Change,
}

impl Start {
    pub fn player(&self) -> &Path {
        Path::new(&self.player)
    }

    /// Whether a program that started with this can become `now`: with another
    /// player it has to start again.
    pub fn can_become(&self, now: &Start) -> bool {
        (&self.player, self.built, &self.main) == (&now.player, now.built, &now.main)
    }

    /// What a program that started with this lacks to be as `now`. `None`:
    /// see `can_become`.
    pub fn lacks_of(&self, now: &Start) -> Option<Change> {
        if !self.can_become(now) {
            return None;
        }
        let functions: FxHashMap<&str, _> = self.code.functions.iter().map(|one| (one.name.as_str(), one)).collect();
        let data: FxHashMap<&str, _> = self.code.data.iter().map(|one| (one.name.as_str(), one)).collect();
        Some(Change {
            number: now.code.number,
            functions: now.code.functions.iter().filter(|one| functions.get(one.name.as_str()) != Some(one)).cloned().collect(),
            data: now.code.data.iter().filter(|one| data.get(one.name.as_str()) != Some(one)).cloned().collect(),
            ..Change::default()
        })
    }
}

/// A start that was kept, and still runs.
pub struct Last {
    pub start: Start,
    /// The project's source it was made of. What is on disk now can be newer.
    pub texts: LiveTexts,
}

/// How it is on disk.
struct OnDisk {
    /// `kept::maker_of`.
    maker: u64,
    start: Start,
    texts: Vec<(String, String)>,
    /// `Sources::times_beside_source`. `None`: it has a window.
    beside: Option<Times>,
}

encoded_structs! {
    OnDisk { maker, start, texts, beside }
    Start { player, built, main, code }
}

impl Last {
    /// `None`: nothing was kept for these options, or another Rinko kept it, or
    /// the program it runs in was built again since.
    ///
    /// Also when something it is made of changed since and it has no window. Such
    /// a program does its work once and ends, often before the project is read:
    /// the person would see what the old code does, and it would be done.
    pub fn find(options: &Options) -> Option<Last> {
        kept::wait_for_writer(options);
        let OnDisk { maker, start, texts, beside } = kept::read(options, KIND)?;
        let still_runs: bool = maker == kept::maker_of(options) && Stamp::of(start.player()) == Some(start.built);
        let texts: LiveTexts = texts.into_iter().map(|(path, text)| (path.into(), text)).collect();
        let can_start: bool = still_runs && beside.is_none_or(|beside| texts.are_on_disk() && kept::have_same_times(&beside));
        can_start.then_some(Last { start, texts })
    }

    /// Has the next start begin with the source. For tests that need a first start.
    #[doc(hidden)]
    pub fn forget(options: &Options) {
        kept::forget(options, KIND);
    }

    /// Keeps it for the next start. `rinko_folder`: `Metadata::rinko_folder`.
    /// `beside`: see `OnDisk`.
    pub(super) fn keep(rinko_folder: &Path, options: &Options, start: Start, texts: Vec<(String, String)>, beside: Option<Times>) -> Result<(), String> {
        kept::write(rinko_folder, options, KIND, &OnDisk { maker: kept::maker_of(options), start, texts, beside }).map_err(|why| why.to_string())
    }
}

#[cfg(test)]
mod tests {
    use rinko_player::message::{AtPanic, Data, DataKind, Function, Unwind};

    use super::*;

    fn function(name: &str, code: u8) -> Function {
        Function { name: name.into(), code: vec![code].into(), links: Vec::new(), libraries: Vec::new(), unwind: Unwind::None, at_panic: AtPanic::default(), file: "".into(), lines: Vec::new(), copied: Vec::new() }
    }

    fn data(name: &str, byte: u8) -> Data {
        Data { name: name.into(), kind: DataKind::Constant, bytes: vec![byte].into(), align: 1, links: Vec::new(), init: None }
    }

    #[test]
    fn a_program_gets_what_it_lacks() {
        let start = Start { player: "player".into(), built: Stamp { bytes: 1, nanoseconds: 1 }, main: "run main".into(), code: Change { functions: vec![function("a", 1), function("b", 1)], data: vec![data("TEXT", 7)], ..Change::default() } };
        assert_eq!(start.lacks_of(&start), Some(Change::default()));
        let mut now: Start = start.clone();
        now.code.functions = vec![function("b", 2), function("a", 1), function("c", 1)];
        let lacks: Change = start.lacks_of(&now).unwrap();
        assert_eq!((lacks.functions, lacks.data), (vec![function("b", 2), function("c", 1)], Vec::new()));
        assert_eq!(start.lacks_of(&Start { built: Stamp { bytes: 1, nanoseconds: 2 }, ..start.clone() }), None);
    }
}
