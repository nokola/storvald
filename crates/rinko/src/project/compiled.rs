//! The crates of this computer that a `Cargo.toml` asks to have compiled, and
//! which of them Rinko makes code of all the same.
//!
//! Cargo takes minutes to compile such a crate again. So one whose source changed
//! since it was compiled is live, with all that use it (`Graph::live_packages`):
//! each change shows in a moment, and the crate's code runs a little slower. That
//! goes on, over the end of the program too, until the crate is compiled again:
//! by `rinko build`, or quietly by a session (`session::quiet_compile`).
//!
//! But cargo compiles all of them, each time, where one has code that Rinko can't
//! run (`can_run_live`): that may be why a `Cargo.toml` asks for it. So it does
//! where one uses another `rinko-player` than Rinko's own
//! (`Graph::uses_other_player_crate`).
//!
//! So a project can have two players, each with a folder for its files. The first
//! has all of these crates compiled, and its note says which changed since. The
//! second lacks those that are live. The programs of both lie in the folder of the
//! first (`player_program`).

use std::env::consts::EXE_SUFFIX;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::metadata::Purpose;
use super::scripts::add_rust_files;
use crate::player_build;

/// What becomes of a compiled crate whose source changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    /// It is live. So are these, by name, changed or not: they are live in the
    /// program that runs, and a crate that goes back makes it start again.
    GoesLive { with: Vec<String> },
    /// Cargo compiles it.
    IsCompiled,
}

impl Default for Changed {
    fn default() -> Changed {
        Changed::GoesLive { with: Vec::new() }
    }
}

impl Changed {
    /// The packages that are to be live. `compiled`: the folder of the player that
    /// has all of them compiled. `package_of`: whose file it is.
    pub fn names(&self, compiled: &Path, package_of: impl Fn(&Path) -> Option<String>) -> Vec<String> {
        let Changed::GoesLive { with } = self else { return Vec::new() };
        let mut names: Vec<String> = with.clone();
        for name in player_build::changed_since(compiled).iter().filter_map(|file| package_of(file)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

/// Whether the package in this folder has none of what Rinko can't run: inline
/// assembly, and lists that a linker makes. By its words, so that a comment about
/// them counts too: then cargo compiles it, as it does without this.
pub fn can_run_live(package: &Path) -> bool {
    let mut files: Vec<PathBuf> = Vec::new();
    add_rust_files(&package.join("src"), &mut files);
    let has_none = |file: &PathBuf| std::fs::read_to_string(file).is_ok_and(|text| !["asm!", "linkme"].iter().any(|word| text.contains(word)));
    files.par_iter().all(has_none)
}

/// The folder for the files of a project's player, in `Metadata::rinko_folder`.
/// `packages`: whose programs run. `has_all`: whether it has all crates that a
/// `Cargo.toml` asks to have compiled.
pub fn player_folder(rinko_folder: &Path, purpose: Purpose, packages: &[String], has_all: bool) -> PathBuf {
    let name: String = match (purpose, packages) {
        (Purpose::Run, packages) => packages[0].clone(),
        (Purpose::Test, [only]) => format!("{only}-tests"),
        (Purpose::Test, _) => "all-tests".to_string(),
    };
    rinko_folder.join(if has_all { "player" } else { "player-without-live" }).join(name)
}

/// The player's program itself. `folder`: `player_folder` of the one that has all.
/// `name`: a person sees it among the programs that run.
///
/// In one folder for both players, because a program may keep files beside itself
/// (`current_exe`): it finds them when a save has it start again as the other
/// player. Under two names, because Windows lets nobody write the file of a program
/// that runs.
pub fn player_program(folder: &Path, name: &str, has_all: bool) -> PathBuf {
    folder.join(format!("{name}{}{EXE_SUFFIX}", if has_all { "" } else { ".live" }))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::written;

    #[test]
    fn whose_source_changed_is_live_until_it_is_compiled() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-changed-{}", std::process::id()));
        let source = |name: &str| folder.join(name).join("src/lib.rs");
        let write = |name: &str, text: &str| {
            std::fs::create_dir_all(source(name).parent().unwrap()).unwrap();
            std::fs::write(source(name), text).unwrap();
        };
        write("rules", "");
        write("words", "");
        write("sums", "// `asm!` would be faster\n");
        let compiled = |started: SystemTime| written::note(&folder.join("made-of.txt"), 7, &["rules", "words"].map(source), started).unwrap();
        let package_of = |file: &Path| Some(file.strip_prefix(&folder).ok()?.iter().next()?.to_string_lossy().into_owned());
        let names = |with: &[&str]| Changed::GoesLive { with: with.iter().map(ToString::to_string).collect() }.names(&folder, package_of);

        assert_eq!(names(&[]), Vec::<String>::new(), "nothing was ever compiled");
        compiled(SystemTime::now() + Duration::from_secs(1));
        assert_eq!(names(&["rules"]), ["rules"]);
        std::fs::File::options().write(true).open(source("words")).unwrap().set_modified(SystemTime::now() + Duration::from_secs(9)).unwrap();
        assert_eq!((names(&[]), names(&["rules", "words"])), (vec!["words".to_string()], vec!["rules".to_string(), "words".to_string()]));
        assert_eq!(Changed::IsCompiled.names(&folder, package_of), Vec::<String>::new());
        compiled(SystemTime::now() + Duration::from_secs(10));
        assert_eq!(names(&[]), Vec::<String>::new());
        assert_eq!(["rules", "sums"].map(|name| can_run_live(&folder.join(name))), [true, false]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
