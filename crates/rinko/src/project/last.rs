//! The program as it was at the end of the last session, kept on disk: the
//! next start shows it at once, and reads the project behind it.
//!
//! Reading a project takes seconds, whatever its size, because the standard
//! library comes with it. None of that is needed to run code that is there
//! already. All that has to be known is that the same code would come out
//! again, and the files it was made of say so.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rayon::prelude::*;
use rinko_player::encoded_structs;
use rinko_player::message::Change;
use rustc_hash::{FxHashMap, FxHashSet};

use super::asked::Asked;
use super::files::{self, Folder, LiveTexts};
use super::kept::{self, Seen};
use super::metadata::Options;
use super::scripts;
use crate::written::{self, Stamp};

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

    /// What a program that started with this lacks to be as `now`. `None`:
    /// it needs another player, and has to start again.
    pub fn lacks_of(&self, now: &Start) -> Option<Change> {
        if (&self.player, self.built, &self.main) != (&now.player, now.built, &now.main) {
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

/// A start that was kept, and still fits what is on disk.
pub struct Last {
    pub start: Start,
    /// The project's source it was made of.
    pub texts: LiveTexts,
}

/// All that has to be as it was for the same code to come out.
#[derive(Clone, Debug, Default)]
pub(super) struct MadeOf {
    /// What cargo said, by its number (`Asked::number`).
    pub asked: u64,
    /// Notes (`written`) of what cargo built: the files they name have the
    /// times they had.
    pub notes: Vec<String>,
    /// What each build script watches, and the newest time of it.
    pub scripts: Vec<(Vec<String>, Option<u64>)>,
    /// Folders with source, and whether all their texts count. A new file in
    /// one can change what the code is.
    pub folders: Vec<(String, bool)>,
    /// The project's source, and what it takes in by name.
    pub files: Seen,
}

/// How it is on disk.
struct OnDisk {
    made_of: MadeOf,
    start: Start,
}

encoded_structs! {
    OnDisk { made_of, start }
    MadeOf { asked, notes, scripts, folders, files }
    Start { player, built, main, code }
}

impl Last {
    /// `None`: nothing was kept for these options, or something changed.
    pub fn find(options: &Options) -> Option<Last> {
        let OnDisk { made_of, start } = kept::read(options, KIND)?;
        let is_same: bool = Asked::find(options)?.number() == made_of.asked && Stamp::of(start.player()) == Some(start.built);
        is_same.then(|| Some(Last { texts: made_of.texts_if_same().ok()?, start })).flatten()
    }

    /// Keeps it for the next start. `own_dir`: `Metadata::own_dir`.
    pub(super) fn keep(own_dir: &Path, options: &Options, start: Start, made_of: MadeOf) -> Result<(), String> {
        kept::write(own_dir, options, KIND, &OnDisk { made_of, start }).map_err(|why| why.to_string())
    }
}

impl MadeOf {
    /// The live source, when everything is as it was. Otherwise the first
    /// thing that is not.
    pub fn texts_if_same(&self) -> Result<LiveTexts, String> {
        if let Some(note) = self.notes.iter().find(|note| !written::files_hold(Path::new(note))) {
            return Err(format!("a file changed that {note} names"));
        }
        let has_new_time = |(watched, time): &&(Vec<String>, Option<u64>)| nanoseconds(scripts::newest_of(watched.iter().map(Path::new))) != *time;
        if let Some((watched, _)) = self.scripts.iter().find(has_new_time) {
            return Err(format!("a build script has to run again for {}", watched.join(", ")));
        }
        let known: FxHashSet<String> = self.files.iter().map(|(path, _)| files::key(Path::new(path))).collect();
        let new_file = |(path, has_any_text): &(String, bool)| {
            let folder = Folder { path: path.into(), is_live: true, has_any_text: *has_any_text, is_fixed: false };
            files::list(&folder).into_iter().find(|path| !known.contains(&files::key(path)) && files::read_text(path).is_some())
        };
        if let Some(path) = self.folders.par_iter().find_map_any(new_file) {
            return Err(format!("{} is new", path.display()));
        }
        let read = |(path, number): &(String, Option<u64>)| {
            let (now, text) = kept::number_and_text(Path::new(path));
            match now == *number {
                true => Ok(text.map(|text| (PathBuf::from(path), text))),
                false => Err(format!("{path} changed")),
            }
        };
        let texts: Vec<Option<(PathBuf, String)>> = self.files.par_iter().map(read).collect::<Result<_, _>>()?;
        Ok(texts.into_iter().flatten().collect())
    }
}

pub(super) fn nanoseconds(time: Option<SystemTime>) -> Option<u64> {
    time.map(|time| written::nanoseconds(time) as u64)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use rinko_player::message::{AtPanic, Data, DataKind, Function, Unwind};

    use super::*;

    fn function(name: &str, code: u8) -> Function {
        Function { name: name.into(), code: vec![code], links: Vec::new(), unwind: Unwind::None, at_panic: AtPanic::default(), file: String::new(), lines: Vec::new(), copied: Vec::new() }
    }

    fn data(name: &str, byte: u8) -> Data {
        Data { name: name.into(), kind: DataKind::Constant, bytes: vec![byte], align: 1, links: Vec::new(), init: None }
    }

    #[test]
    fn the_source_is_the_same_until_something_changes() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-last-{}", std::process::id()));
        fs::create_dir_all(folder.join("src")).unwrap();
        fs::write(folder.join("src/main.rs"), "fn main() {}\r\n").unwrap();
        fs::write(folder.join("words.txt"), "one").unwrap();
        fs::write(folder.join("lib.rs"), "").unwrap();
        let later: SystemTime = SystemTime::now() + Duration::from_secs(5);
        written::note(&folder.join("note"), 1, &[folder.join("lib.rs")], later).unwrap();
        let words: PathBuf = folder.join("words.txt");
        let made_of = MadeOf {
            asked: 0,
            notes: vec![kept::text(&folder.join("note"))],
            scripts: vec![(vec![kept::text(&words)], nanoseconds(scripts::newest_of([words.as_path()].into_iter())))],
            folders: vec![(kept::text(&folder.join("src")), false)],
            files: kept::see([folder.join("src/main.rs")]),
        };
        let texts: LiveTexts = made_of.texts_if_same().unwrap();
        assert_eq!(texts.get(&folder.join("src/main.rs")).as_deref(), Some("fn main() {}\n"));

        for (file, says) in [("src/main.rs", "main.rs changed"), ("src/new.rs", "new.rs is new"), ("words.txt", "build script"), ("lib.rs", "names")] {
            let path: PathBuf = folder.join(file);
            let before: Option<(Vec<u8>, SystemTime)> = fs::read(&path).ok().map(|bytes| (bytes, path.metadata().unwrap().modified().unwrap()));
            fs::write(&path, "// another\n").unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();
            let why: String = made_of.texts_if_same().map(|_| ()).unwrap_err();
            assert!(why.contains(says), "{file}: {why}");
            match before {
                Some((bytes, time)) => {
                    fs::write(&path, bytes).unwrap();
                    fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
                }
                None => fs::remove_file(&path).unwrap(),
            }
            assert!(made_of.texts_if_same().is_ok(), "{file} is as before");
        }
        fs::remove_dir_all(&folder).unwrap();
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
