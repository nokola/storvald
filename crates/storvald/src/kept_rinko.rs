//! The Rinko that Storvald gets from its releases: the program that runs a
//! project live (`live_run`), for a person who has not built one
//! (`live_program::find_rinko`).
//!
//! The first press on "Run live" gets it (`ComingRinko`), once. From then on it
//! lies in Storvald's data folder, each version in a folder of its own:
//! `rinko/12/rinko.exe`. A newer one comes with the look for updates
//! (`NewerRinko`), and the next start of a run uses it. A program that runs
//! keeps the file it was started from until then.
//!
//! What puts it into a release: `scripts/publish-rinko.sh`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;
use turbodot::Waker;
use turbodot::updates::{Published, PublishedFile, Release, ReleasePart, this_system};

/// What a release calls it, and its folder in the data folder.
const RINKO: &str = "rinko";

/// The name of its program on this system.
pub const PROGRAM: &str = if cfg!(windows) { "rinko.exe" } else { "rinko" };

/// What a release's list says of Rinko.
#[derive(Deserialize)]
struct PublishedRinko {
    /// How often its sources had changed on Storvald's main branch
    /// (scripts/rinko-version.sh): one with a larger number is newer.
    version: u64,
    /// The zip for each system (`this_system`).
    programs: BTreeMap<String, PublishedFile>,
}

impl PublishedRinko {
    fn read(said: &serde_json::Value) -> Result<PublishedRinko, String> {
        PublishedRinko::deserialize(said).map_err(|e| e.to_string())
    }

    /// The zip for this system.
    fn for_this_system(&self) -> Result<&PublishedFile, WhyNot> {
        let system: String = this_system();
        self.programs.get(&system).ok_or_else(|| WhyNot { says: format!("Rinko, which runs your app live, isn't available for {system} yet."), detail: String::new() })
    }
}

/// Why Rinko did not come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhyNot {
    /// In words for the person.
    pub says: String,
    /// What exactly went wrong. "": `says` has it all.
    pub detail: String,
}

impl WhyNot {
    /// A download that failed, or that brought something else.
    fn download(detail: String) -> WhyNot {
        WhyNot { says: "Storvald couldn't download Rinko. Check your network, then press Start again.".to_string(), detail }
    }
}

/// The versions of Rinko in Storvald's data folder.
#[derive(Clone, Debug)]
pub struct KeptRinko(PathBuf);

impl KeptRinko {
    pub fn in_data(data: &Path) -> KeptRinko {
        KeptRinko(data.join(RINKO))
    }

    /// The newest version, and its program. `None`: there is none.
    pub fn newest(&self) -> Option<(u64, PathBuf)> {
        self.versions().max()
    }

    fn versions(&self) -> impl Iterator<Item = (u64, PathBuf)> {
        let folders = std::fs::read_dir(&self.0).into_iter().flatten().filter_map(Result::ok);
        let version_in = |folder: std::fs::DirEntry| Some((folder.file_name().to_str()?.parse().ok()?, folder.path().join(PROGRAM)));
        folders.filter_map(version_in).filter(|(_, program)| program.is_file())
    }

    /// Puts `program` there as `version`. One that ends halfway leaves nothing
    /// that is taken for a program.
    ///
    /// Returns its file.
    fn keep(&self, version: u64, program: &[u8]) -> std::io::Result<PathBuf> {
        let file: PathBuf = self.0.join(version.to_string()).join(PROGRAM);
        let coming: PathBuf = file.with_extension("new");
        std::fs::create_dir_all(file.parent().unwrap_or(&self.0))?;
        let mut to_disk = std::fs::File::create(&coming)?;
        to_disk.write_all(program)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            to_disk.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        to_disk.sync_all()?;
        drop(to_disk);
        std::fs::rename(&coming, &file)?;
        Ok(file)
    }

    /// Downloads the one of `release` for this system. Calls `is_coming` with
    /// the size of its zip, in bytes, before that.
    ///
    /// Returns its file.
    fn get(&self, release: &Release, is_coming: impl FnOnce(u64)) -> Result<PathBuf, WhyNot> {
        let list: Published = release.download_list().map_err(WhyNot::download)?;
        let none = || WhyNot { says: "This Storvald release comes without Rinko. In Settings, Updates, pick Pre-release.".to_string(), detail: String::new() };
        let rinko: PublishedRinko = PublishedRinko::read(list.parts.get(RINKO).ok_or_else(none)?).map_err(WhyNot::download)?;
        is_coming(rinko.for_this_system()?.size);
        self.take(&rinko, release)
    }

    fn take(&self, rinko: &PublishedRinko, release: &Release) -> Result<PathBuf, WhyNot> {
        let program: Vec<u8> = release.download_program(rinko.for_this_system()?).map_err(WhyNot::download)?;
        self.keep(rinko.version, &program).map_err(|e| WhyNot { says: format!("Storvald couldn't save Rinko in {}.", self.0.display()), detail: e.to_string() })
    }

    /// Deletes every version but the newest, and those whose program is one of
    /// `in_use`.
    pub fn delete_old(&self, in_use: &[PathBuf]) {
        let newest: Option<(u64, PathBuf)> = self.newest();
        for (_, program) in self.versions().filter(|version| Some(version) != newest.as_ref()) {
            if !in_use.contains(&program) {
                // An error: another Storvald runs it. The next start of a run
                // tries again.
                let _ = std::fs::remove_file(&program).and_then(|()| std::fs::remove_dir_all(program.parent().unwrap_or(&program)));
            }
        }
    }
}

/// Newer versions of a Rinko that Storvald got before. A person who never ran
/// anything live gets none.
pub struct NewerRinko {
    pub kept: KeptRinko,
    /// Where its zips are.
    pub release: Release,
}

impl ReleasePart for NewerRinko {
    fn name(&self) -> &str {
        RINKO
    }

    fn would_take(&self, version: u64) -> bool {
        self.kept.newest().is_some_and(|(kept, _)| kept < version)
    }

    /// Returns false though it came: nothing that shows changes with it.
    fn take(&self, said: &serde_json::Value) -> Result<bool, String> {
        let rinko: PublishedRinko = PublishedRinko::read(said)?;
        if self.would_take(rinko.version) {
            self.kept.take(&rinko, &self.release).map_err(|why| format!("{} {}", why.says, why.detail))?;
        }
        Ok(false)
    }
}

/// How far a Rinko on its way is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coming {
    /// Its size is not known yet.
    Asked,
    /// Its zip has so many bytes.
    Downloads(u64),
    /// It is in this file.
    Here(PathBuf),
    Failed(WhyNot),
}

/// A Rinko that is downloaded now, on a thread of its own, for whoever waits.
pub struct ComingRinko(Mutex<Coming>);

impl ComingRinko {
    /// Gets the one of `release` into `kept`. `waker` wakes the window as it
    /// gets further.
    pub fn start(kept: KeptRinko, release: Release, waker: Waker) -> Arc<ComingRinko> {
        let coming: Arc<ComingRinko> = Arc::new(ComingRinko(Mutex::new(Coming::Asked)));
        let of_thread: Arc<ComingRinko> = coming.clone();
        let work = move || {
            let tell = |now: Coming| {
                *of_thread.0.lock().unwrap_or_else(PoisonError::into_inner) = now;
                waker.wake();
            };
            let got: Result<PathBuf, WhyNot> = kept.get(&release, |bytes| tell(Coming::Downloads(bytes)));
            tell(got.map_or_else(Coming::Failed, Coming::Here));
        };
        if let Err(why) = std::thread::Builder::new().name("storvald-rinko".to_string()).spawn(work) {
            *coming.0.lock().unwrap_or_else(PoisonError::into_inner) = Coming::Failed(WhyNot::download(why.to_string()));
        }
        coming
    }

    pub fn now(&self) -> Coming {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(name: &str) -> KeptRinko {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_kept_rinko_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        KeptRinko::in_data(&data)
    }

    /// Red when an old version runs in place of a newer one ("9" comes after
    /// "12" as a text), or one that came halfway is taken for a program.
    #[test]
    fn the_newest_whole_version_is_used() {
        let kept: KeptRinko = kept("newest");
        assert_eq!(kept.newest(), None);
        let of_12: PathBuf = kept.keep(12, b"twelve").expect("the disk has room");
        kept.keep(9, b"nine").expect("the disk has room");
        let half: PathBuf = kept.0.join("13").join("rinko.new");
        std::fs::create_dir_all(half.parent().expect("a folder")).and_then(|()| std::fs::write(half, "thir")).expect("the file can be written");
        assert_eq!(kept.newest(), Some((12, of_12.clone())));
        assert_eq!(std::fs::read(of_12).expect("it is there"), b"twelve");
        let _ = std::fs::remove_dir_all(&kept.0);
    }

    /// Red when the version another project runs with is deleted under it, or
    /// old ones pile up.
    #[test]
    fn old_versions_go_once_nothing_uses_them() {
        let kept: KeptRinko = kept("old");
        let [of_9, of_10, of_12]: [PathBuf; 3] = [9, 10, 12].map(|version| kept.keep(version, b"a program").expect("the disk has room"));
        kept.delete_old(std::slice::from_ref(&of_10));
        assert_eq!([&of_9, &of_10, &of_12].map(|file| file.is_file()), [false, true, true]);
        kept.delete_old(&[]);
        assert_eq!([&of_10, &of_12].map(|file| file.is_file()), [false, true]);
        assert!(!kept.0.join("10").exists(), "its folder too");
        let _ = std::fs::remove_dir_all(&kept.0);
    }

    /// Red when a person who never ran a project live downloads Rinko, or one
    /// who did gets an older one.
    #[test]
    fn only_a_newer_one_than_the_one_here_is_taken() {
        let kept: KeptRinko = kept("newer");
        let newer = NewerRinko { kept: kept.clone(), release: Release { address: "http://127.0.0.1:1".to_string(), public_key: [0; 32], build: 0 } };
        assert!(!newer.would_take(13), "nobody asked for one");
        kept.keep(12, b"twelve").expect("the disk has room");
        assert_eq!([11, 12, 13].map(|version| newer.would_take(version)), [false, false, true]);
        let of_version = |version: u64| serde_json::json!({ "version": version, "programs": {} });
        assert_eq!(newer.take(&of_version(12)), Ok(false));
        assert!(newer.take(&of_version(13)).is_err_and(|why| why.contains(&this_system())), "none for this system");
        let _ = std::fs::remove_dir_all(&kept.0);
    }
}
