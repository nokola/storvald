//! Storvald takes a new version of itself (docs/todo-updates.md): TurboDot
//! finds, checks and swaps it (`turbodot::updates`). Here is what is
//! Storvald's: where its releases are, the key they are signed with, the rules
//! and skills they carry, and the program it builds of its own sources
//! (`own_build`), which waits in the same place as a download.
//!
//! What writes a release: `scripts/publish-release.sh`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use turbodot::updates::{ProgramFile, Release, ReleasePart, RunningProgram};

use crate::own_build::{Built, CargoBuild};
use crate::settings::UpdatesFrom;
use crate::system_set::{self, Sets};

/// The repository whose releases are Storvald's versions.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The public half of the key the releases are signed with
/// (`scripts/sign.sh`): ed25519.
const PUBLIC_KEY: [u8; 32] = [0x6d, 0x69, 0x9f, 0x74, 0xf7, 0x13, 0xe5, 0xb0, 0x48, 0x91, 0x65, 0x19, 0x64, 0x99, 0xcd, 0x05, 0x28, 0x1f, 0x13, 0xc6, 0x6e, 0xe6, 0x6e, 0xbb, 0x3b, 0x33, 0x79, 0x22, 0x42, 0xd3, 0x7f, 0xfc];

/// The number of this program's build, when GitHub built it. `None`: a person
/// did.
pub fn own_build() -> Option<u64> {
    option_env!("STORVALD_BUILD")?.parse().ok()
}

/// The releases of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Releases {
    /// Its address.
    pub repository: String,
    /// The public half of the key they are signed with.
    pub public_key: [u8; 32],
}

impl Releases {
    pub fn of_storvald() -> Releases {
        Releases { repository: REPOSITORY.to_string(), public_key: PUBLIC_KEY }
    }

    /// The release that updates come from with `from` picked. `None`: none of
    /// these. For a program a person built any of its builds is newer.
    pub fn picked(&self, from: UpdatesFrom) -> Option<Release> {
        Some(self.named(from.release()?, own_build().unwrap_or(0)))
    }

    /// The release that Rinko comes from (`kept_rinko`) with `from` picked: the
    /// same, the newest for one who builds Storvald from its sources, and the
    /// stable one for one who takes no updates. No Storvald in it is newer than
    /// this one.
    pub fn for_rinko(&self, from: UpdatesFrom) -> Release {
        let name: &str = from.release().unwrap_or(if from == UpdatesFrom::LocalBuild { "pre-release" } else { "stable" });
        self.named(name, u64::MAX)
    }

    fn named(&self, name: &str, build: u64) -> Release {
        Release { address: format!("{}/releases/download/{name}", self.repository), public_key: self.public_key, build }
    }
}

/// Storvald's rules and skills in a release: `sets` takes them when they are
/// newer than the ones in use, and keeps them in the data folder `data`.
pub struct RulesAndSkills {
    pub sets: &'static Sets,
    pub data: PathBuf,
}

impl ReleasePart for RulesAndSkills {
    fn name(&self) -> &str {
        "system"
    }

    fn read_kept(&self) -> bool {
        self.sets.read_kept(&self.data);
        self.sets.changes().is_some()
    }

    fn would_take(&self, version: u64) -> bool {
        self.sets.would_take(&self.data, version)
    }

    fn take(&self, said: &serde_json::Value) -> Result<bool, String> {
        let set: system_set::Published = serde::Deserialize::deserialize(said).map_err(|e: serde_json::Error| e.to_string())?;
        self.sets.take(&self.data, set)
    }
}

/// What Storvald does to its own program file besides what an update does:
/// builds it from its sources.
///
/// Needed behind a trait so a test builds nothing: it says what a build gave
/// and sees what was asked.
pub trait OwnProgram: ProgramFile {
    /// Builds Storvald from the sources in `folder`.
    ///
    /// Returns the program and the files it was built from; or what the
    /// build said, when it failed. It ends early once `is_stopped` says so.
    ///
    /// WARNING: takes seconds to minutes: call it on a thread.
    fn build(&self, folder: &Path, is_stopped: &dyn Fn() -> bool) -> Result<Built, String>;

    /// The files the last build of the sources in `folder` was made from.
    /// `None`: they were never built, and their first build takes minutes,
    /// not seconds.
    fn sources(&self, folder: &Path) -> Option<Vec<PathBuf>>;

    /// When the running program was built: the time its file was written.
    fn built_at(&self) -> Option<SystemTime>;
}

impl OwnProgram for RunningProgram {
    fn build(&self, folder: &Path, is_stopped: &dyn Fn() -> bool) -> Result<Built, String> {
        CargoBuild::of(folder).run(is_stopped)
    }

    fn sources(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        CargoBuild::of(folder).sources()
    }

    fn built_at(&self) -> Option<SystemTime> {
        std::env::current_exe().and_then(std::fs::metadata).and_then(|file| file.modified()).ok()
    }
}

#[cfg(test)]
mod tests {
    use turbodot::updates::Published;

    use super::*;

    /// A release's list as `scripts/release-list.py` writes it, signed with
    /// `openssl` and Storvald's key as the releases' are.
    const LIST: &[u8] = include_bytes!("../tests/updates/latest.jsonl");

    /// Red when a release of Storvald's is not taken for one: another key, a
    /// list written in another way, or an address GitHub does not serve.
    #[test]
    fn a_release_signed_with_storvalds_key_is_storvalds() {
        let releases: Releases = Releases::of_storvald();
        let stable: Release = releases.picked(UpdatesFrom::Stable).expect("it comes from GitHub");
        assert_eq!(stable.address, "https://github.com/nokola/storvald/releases/download/stable");
        let name = |from: UpdatesFrom| releases.for_rinko(from).address.rsplit('/').next().unwrap_or_default().to_string();
        assert_eq!([UpdatesFrom::Stable, UpdatesFrom::PreRelease, UpdatesFrom::LocalBuild, UpdatesFrom::Off].map(name), ["stable", "pre-release", "pre-release", "stable"]);
        let published: Published = Published::read_signed(LIST, &stable.public_key).expect("signed with Storvald's key");
        assert_eq!((published.build, published.programs["windows-x64"].name.as_str()), (7, "storvald-windows-x64.zip"));
    }

    /// Red when the rules and skills of a release do not reach the set in use,
    /// or the same ones are taken again.
    #[test]
    fn newer_rules_and_skills_are_taken_once() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_update_set_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let sets: &'static Sets = Box::leak(Box::new(Sets::new()));
        let rules: RulesAndSkills = RulesAndSkills { sets, data: data.clone() };
        let published: Published = Published::read_signed(LIST, &PUBLIC_KEY).expect("signed with Storvald's key");
        assert!(rules.would_take(4102444800) && !rules.read_kept());
        assert_eq!(rules.take(&published.parts[rules.name()]), Ok(true));
        assert_eq!((sets.version(), sets.rules().iter().map(|(name, _)| *name).collect::<Vec<_>>()), (4102444800, vec!["plain-words.md"]));
        assert_eq!((rules.would_take(4102444800), rules.take(&published.parts[rules.name()])), (false, Ok(false)), "the set in use");
        assert!(rules.take(&serde_json::json!({ "version": 4102444801_u64 })).is_err(), "no rules in it");
        let _ = std::fs::remove_dir_all(&data);
    }
}
