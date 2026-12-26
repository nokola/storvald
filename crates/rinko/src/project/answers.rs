//! What cargo and rustc said about the project at an earlier start. It holds
//! until a file changes that they said it for: a `Cargo.toml`, cargo's
//! settings, or which programs a package has.

use std::fs;
use std::mem;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rinko_player::encoded_structs;

use super::crates::Crates;
use super::kept::{self, Seen};
use super::metadata::{CargoSaid, Metadata, Options};
use crate::cargo_settings;
use crate::written::Stamp;

/// How `kept` calls it.
const KIND: &str = "crates";

/// A package's build script, unless its `Cargo.toml` names another.
const SCRIPT: &str = "build.rs";

#[derive(Clone, Debug, Default)]
pub struct Answers {
    pub said: CargoSaid,
    pub crates: Crates,
    /// The files of other people's crates, and of the standard library, that
    /// rust-analyzer read. Very many others belong to parts that are switched
    /// off.
    library_files: Vec<String>,
    /// The crates the program's code goes by (`needed`), by their places in
    /// `crates`.
    needed: Vec<u32>,
    /// A `needed` that was not enough.
    too_few: Vec<u32>,
    /// The player they are for: build scripts can switch parts on.
    library_of: Option<Stamp>,
    /// `kept::maker_of`.
    maker: u64,
    /// What `rustc -vV` said.
    pub rust: String,
    /// The files that decide which crates there are.
    deciders: Seen,
    /// The files that cargo takes for programs of a package although no
    /// `Cargo.toml` names them, by the package's folder.
    programs: Vec<(String, Vec<String>)>,
}

encoded_structs! {
    Answers { said, crates, library_files, needed, too_few, library_of, maker, rust, deciders, programs }
}

impl Answers {
    /// The last answer that was kept, if it was for the same question. `rust`:
    /// what `rustc -vV` says now.
    pub fn last(options: &Options, rust: &str) -> Option<Answers> {
        kept::read(options, KIND).filter(|answers: &Answers| answers.maker == kept::maker_of(options) && answers.rust == rust)
    }

    /// Whether cargo would say the same now.
    pub fn is_up_to_date(&self) -> bool {
        // The crates are in cargo's own folders, which a person can empty.
        self.changed().is_none() && self.has_same_programs() && self.crates.are_there() && self.crates.are_unnamed_still()
    }

    /// Its crates, when all but a `Cargo.toml` or a `Cargo.lock` is the same.
    pub fn crates_of_same_rust(&self) -> Option<&Crates> {
        let settings: Seen = self.deciders.iter().filter(|(file, _)| !file.ends_with("Cargo.toml") && !file.ends_with("Cargo.lock")).cloned().collect();
        kept::changed(&settings).is_none().then_some(&self.crates)
    }

    /// What cargo has just said. `started`: when it was asked. `crates` come
    /// later: rust-analyzer asks for them while the player is built.
    pub fn new(options: &Options, said: CargoSaid, metadata: &Metadata, started: SystemTime) -> Answers {
        let mut deciders: Seen = kept::see(deciders(metadata, options));
        // One that was written since may have been read before. It counts as
        // changed at the next start.
        let lock: String = kept::text(&metadata.workspace_root.join("Cargo.lock"));
        let is_newer = |file: &str| fs::metadata(file).and_then(|about| about.modified()).is_ok_and(|time| time >= started);
        deciders.iter_mut().filter(|(file, _)| *file != lock && is_newer(file)).for_each(|(_, number)| *number = None);
        Answers {
            said,
            maker: kept::maker_of(options),
            rust: metadata.rust.clone(),
            deciders,
            programs: metadata.local_folders().map(|folder| (kept::text(folder), programs_in(folder))).collect(),
            ..Answers::default()
        }
    }

    /// Whether no file has changed that says which crates there are. Not
    /// whether there is another program, such as a test: the one that runs
    /// does not change by it. Nor whether source names more crates.
    pub fn still_holds(&self) -> bool {
        let has_script = |programs: &[String]| programs.iter().any(|one| one == SCRIPT);
        self.changed().is_none() && self.programs.iter().all(|(folder, programs)| has_script(programs) == Path::new(folder).join(SCRIPT).is_file())
    }

    /// Whether cargo would find the same programs in the project's folders.
    pub fn has_same_programs(&self) -> bool {
        self.programs.iter().all(|(folder, programs)| programs_in(Path::new(folder)) == *programs)
    }

    /// The files that decide which crates there are.
    pub fn decided_by(&self) -> impl Iterator<Item = PathBuf> {
        self.deciders.iter().map(|(file, _)| file.into())
    }

    /// A file for which cargo has to be asked again.
    pub fn changed(&self) -> Option<&str> {
        kept::changed(&self.deciders)
    }

    /// The files to read for this player. Empty: not known.
    pub fn library_for(&self, player: &Path) -> &[String] {
        if self.library_of.is_some() && self.library_of == Stamp::of(player) { &self.library_files } else { &[] }
    }

    pub fn set_library(&mut self, files: Vec<String>, player: &Path) {
        (self.library_files, self.library_of) = (files, Stamp::of(player));
        (self.needed, self.too_few) = Default::default();
    }

    /// The crates to read for this player. `None`: all.
    pub fn needed_for(&self, player: &Path) -> Option<&[u32]> {
        let is_known: bool = !self.needed.is_empty() && self.library_of.is_some() && self.library_of == Stamp::of(player);
        (is_known && self.needed.len() < self.crates.all.len()).then_some(&self.needed)
    }

    /// After `set_library`. Returns whether that is new.
    pub fn set_needed(&mut self, places: Vec<u32>) -> bool {
        let is_new: bool = places != self.needed && places != self.too_few;
        if is_new {
            self.needed = places;
        }
        is_new
    }

    /// The program came out as another one with only those.
    pub fn refuse_needed(&mut self) {
        self.too_few = mem::take(&mut self.needed);
    }

    pub fn keep(&self, rinko_folder: &Path, options: &Options) -> Result<(), String> {
        kept::write(rinko_folder, options, KIND, self).map_err(|why| why.to_string())
    }
}

/// Files that decide which crates there are, and how they are built. Also
/// those that are not there: cargo looks for them.
fn deciders(metadata: &Metadata, options: &Options) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = metadata.local_folders().map(|folder| folder.join("Cargo.toml")).collect();
    all.extend([metadata.workspace_root.join("Cargo.toml"), metadata.workspace_root.join("Cargo.lock")]);
    all.extend(cargo_settings::files_for(&options.folder));
    all.extend(cargo_settings::folders_up(&options.folder).iter().flat_map(|folder| ["rust-toolchain.toml", "rust-toolchain"].map(|name| folder.join(name))));
    all.sort_unstable();
    all.dedup();
    all
}

/// What cargo finds by itself in a package: `src/main.rs`, `src/lib.rs`,
/// `build.rs`, and whatever is in some folders.
fn programs_in(package: &Path) -> Vec<String> {
    let files = ["src/main.rs", "src/lib.rs", SCRIPT].into_iter().filter(|file| package.join(file).is_file()).map(str::to_string);
    let in_folders = ["src/bin", "examples", "tests", "benches"].into_iter().flat_map(|folder| {
        let entries = fs::read_dir(package.join(folder)).into_iter().flatten().flatten();
        entries.map(move |entry| format!("{folder}/{}", entry.file_name().to_string_lossy()))
    });
    let mut all: Vec<String> = files.chain(in_folders).collect();
    all.sort_unstable();
    all
}
