//! Storvald looks for a new version on GitHub (docs/todo-updates.md/UP4, UP9).
//!
//! A program GitHub built carries its build's number (`BUILD`). Once its window
//! shows, and every six hours after, it downloads the list of the newest
//! version (`latest.json`, under 2 KB) from the release the settings name,
//! `stable` or `edge`, and the list's signature. A list signed with another key
//! is thrown away: the program carries the public half of Storvald's
//! (`PUBLIC_KEY`). When the list's build is newer, the zip of the program for
//! this system is downloaded on the same thread, its size and SHA-256 checked,
//! and the program in it (`unzip`) waits beside the running one
//! (`OwnProgram::prepare`): the title bar shows Update.
//!
//! The same look takes the release's rules and skills (`system.json`, signed
//! as the list is) when they are newer than the ones in use
//! (`system_set::Sets::take`, docs/todo-updates.md/UP7).
//!
//! A program built by a person carries no number and takes no update: one
//! would throw away their changes. Nor does one whose own sources are open,
//! which builds itself (`own_build`): its look stops when they open
//! (`UpdateCheck::stop`), as both would wait in one file
//! (`storvald.new.exe`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::session_watch::Wake;
use crate::system_set::{self, Sets};
use crate::update::OwnProgram;

/// The number of the GitHub build this program is: `None` for one a person
/// built.
pub const BUILD: Option<&str> = option_env!("STORVALD_BUILD");

/// The public half of the key `latest.json` is signed with
/// (`scripts/publish-release.sh`): ed25519.
const PUBLIC_KEY: [u8; 32] = [0x6d, 0x69, 0x9f, 0x74, 0xf7, 0x13, 0xe5, 0xb0, 0x48, 0x91, 0x65, 0x19, 0x64, 0x99, 0xcd, 0x05, 0x28, 0x1f, 0x13, 0xc6, 0x6e, 0xe6, 0x6e, 0xbb, 0x3b, 0x33, 0x79, 0x22, 0x42, 0xd3, 0x7f, 0xfc];

/// How often Storvald looks, at most: a few times a day.
const LOOK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The file in the data folder that says when Storvald looked last.
const FILE_NAME: &str = "updates.json";

/// The largest list and program a download takes: more is a mistake.
const LONGEST_LIST: u64 = 64 * 1024;
const LONGEST_SET: u64 = 4 * 1024 * 1024;
const LONGEST_PROGRAM: u64 = 512 * 1024 * 1024;

/// What `latest.json` says.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Published {
    pub version: String,
    pub build: u64,
    pub commit: String,
    /// The zip of the program for each system (`this_system`), the program
    /// alone in it (`scripts/zip-program.py`).
    pub zips: BTreeMap<String, PublishedFile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PublishedFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// When Storvald looked last.
#[derive(Default, Serialize, Deserialize)]
struct Looked {
    /// Seconds since 1970.
    at: u64,
}

/// This system, as the release names its program: `windows-x64`. `None`: no
/// program is published for it.
pub fn this_system() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("linux", "x86_64") => Some("linux-x64"),
        ("macos", "aarch64") => Some("macos-arm64"),
        _ => None,
    }
}

/// The number of this program's build, when GitHub built it.
pub fn own_build() -> Option<u64> {
    BUILD?.parse().ok()
}

/// Reads `list`, when `signature` is the signature of Storvald's key over it.
///
/// Returns what it says; or why it is not taken.
pub fn checked_list(list: &[u8], signature: &[u8]) -> Result<Published, String> {
    checked(list, signature, "latest.json")
}

/// Reads the file `name`, `bytes`, when `signature` is the signature of
/// Storvald's key over it.
///
/// Returns what it says; or why it is not taken.
fn checked<T: DeserializeOwned>(bytes: &[u8], signature: &[u8], name: &str) -> Result<T, String> {
    use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
    UnparsedPublicKey::new(&ED25519, &PUBLIC_KEY).verify(bytes, signature).map_err(|_| format!("{name}: its signature is not Storvald's"))?;
    serde_json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))
}

/// The SHA-256 of `bytes`, as hex.
fn sha256_of(bytes: &[u8]) -> String {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Checks that `zip` is the one `file` names: its size and its SHA-256.
///
/// Returns why not.
pub fn check_zip(zip: &[u8], file: &PublishedFile) -> Result<(), String> {
    if zip.len() as u64 != file.size {
        return Err(format!("{} came with {} bytes, not {}", file.name, zip.len(), file.size));
    }
    if sha256_of(zip) != file.sha256 {
        return Err(format!("{} is not the zip the list names", file.name));
    }
    Ok(())
}

/// The program's name in its zip, as a person who unpacks it runs it
/// (`scripts/zip-program.py`).
const PROGRAM: &str = if cfg!(windows) { "storvald.exe" } else { "storvald" };

/// The repository whose releases are Storvald's versions.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Where the release `channel` of the repository at `repository` keeps its
/// file `name`.
fn address(repository: &str, channel: &str, name: &str) -> String {
    format!("{repository}/releases/download/{channel}/{name}")
}

/// Downloads `url`, `limit` bytes at most.
///
/// Returns its bytes; or why not, with no network too.
fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut answer = ureq::get(url).call().map_err(|e| format!("{url}: {e}"))?;
    answer.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("{url}: {e}"))
}

/// What the person set (`Settings`): whether Storvald looks, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub gets_updates: bool,
    /// `edge`, each build whose tests passed, not only `stable`.
    pub gets_early_versions: bool,
}

/// Storvald's look for updates on GitHub, on a thread of its own.
pub struct UpdateCheck {
    /// The build of the program that waits beside the running one.
    ready: Mutex<Option<u64>>,
    has_news: AtomicBool,
    to_thread: Mutex<Sender<Wanted>>,
    /// The rules and skills in use, which a look replaces with newer ones.
    sets: &'static Sets,
    /// Set by `stop`: no look waits or takes anything from then on.
    is_stopped: AtomicBool,
}

impl UpdateCheck {
    /// Looks now when the last look is `LOOK_EVERY` ago, and again each time
    /// it is, while the program runs. `wanted`: what the settings say; `data`:
    /// the data folder, where the last look's time is kept and a download
    /// waits; `own` has a downloaded program wait beside this one.
    pub fn start(own: Arc<dyn OwnProgram>, data: &Path, wanted: Wanted, wake: Option<Wake>) -> Arc<UpdateCheck> {
        let (to_thread, settings): (Sender<Wanted>, Receiver<Wanted>) = mpsc::channel();
        let check: Arc<UpdateCheck> = Arc::new(UpdateCheck { ready: Mutex::new(None), has_news: AtomicBool::new(false), to_thread: Mutex::new(to_thread), sets: &system_set::SETS, is_stopped: AtomicBool::new(false) });
        let (looks, data): (Arc<UpdateCheck>, PathBuf) = (check.clone(), data.to_path_buf());
        // An error: the OS has no thread to give, and Storvald looks at the
        // next start.
        let _ = std::thread::Builder::new().name("storvald-updates".to_string()).spawn(move || looks.follow(&*own, &data, wanted, &settings, wake.as_ref()));
        check
    }

    /// The build that waits for a press on Update.
    pub fn ready(&self) -> Option<u64> {
        *self.ready.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether something changed since the last call.
    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::AcqRel)
    }

    /// Looks no more, and has no program wait beside this one: Storvald
    /// builds itself from its own sources from now on. A look that runs
    /// takes nothing.
    ///
    /// Needed because a download from GitHub and Storvald's own build wait in
    /// one file (`storvald.new.exe`): Update would swap in the one that came
    /// last, whatever its button says.
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = None;
        // The thread hears that its sender is gone, and ends.
        *self.to_thread.lock().unwrap_or_else(PoisonError::into_inner) = mpsc::channel().0;
        self.has_news.store(true, Ordering::Release);
    }

    /// Whether `stop` was called.
    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Acquire)
    }

    /// The person changed a setting: a look follows it at once.
    pub fn set_wanted(&self, wanted: Wanted) {
        // An error: the thread is gone.
        let _ = self.to_thread.lock().unwrap_or_else(PoisonError::into_inner).send(wanted);
    }

    fn follow(&self, own: &dyn OwnProgram, data: &Path, mut wanted: Wanted, settings: &Receiver<Wanted>, wake: Option<&Wake>) {
        let Some(build) = own_build() else { return };
        let wake_up = || {
            if let Some(wake) = wake {
                wake();
            }
        };
        // The rules and skills taken at a start before: the pages show them
        // once they are read.
        self.sets.read_kept(data);
        if self.sets.changes().is_some() {
            wake_up();
        }
        let file: PathBuf = data.join(FILE_NAME);
        let mut is_changed: bool = false;
        loop {
            let looked: Looked = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
            let now: u64 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let since: Duration = Duration::from_secs(now.saturating_sub(looked.at));
            if wanted.gets_updates && (is_changed || since >= LOOK_EVERY) {
                // An error: no look is kept, and the next start looks again.
                let _ = crate::settings::write_whole(&file, &Looked { at: now });
                match self.look_for_set(data, channel_of(wanted), REPOSITORY) {
                    Ok(true) => wake_up(),
                    Ok(false) => {}
                    Err(why) => log::info!("STORVALD_UPDATE no new rules or skills: {why}"),
                }
                match self.look(own, data, wanted, build, REPOSITORY) {
                    Ok(Some(ready)) => {
                        // Stopped while it looked: Storvald builds itself.
                        if self.is_stopped() {
                            return;
                        }
                        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = Some(ready);
                        self.has_news.store(true, Ordering::Release);
                        wake_up();
                    }
                    Ok(None) => {}
                    // With no network too: it looks again later, and says
                    // nothing.
                    Err(why) => log::info!("STORVALD_UPDATE no update: {why}"),
                }
            }
            let wait: Duration = if since >= LOOK_EVERY || is_changed { LOOK_EVERY } else { LOOK_EVERY - since };
            match settings.recv_timeout(wait) {
                Ok(new) => (wanted, is_changed) = (new, true),
                Err(RecvTimeoutError::Timeout) => is_changed = false,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Looks once in the releases of the repository at `repository`, and has
    /// a program newer than `build` wait beside this one.
    ///
    /// Returns its build; `None` when there is none newer, or it waits
    /// already.
    fn look(&self, own: &dyn OwnProgram, data: &Path, wanted: Wanted, build: u64, repository: &str) -> Result<Option<u64>, String> {
        let channel: &str = channel_of(wanted);
        let list: Vec<u8> = download(&address(repository, channel, "latest.json"), LONGEST_LIST)?;
        let signature: Vec<u8> = download(&address(repository, channel, "latest.json.sig"), LONGEST_LIST)?;
        let published: Published = checked_list(&list, &signature)?;
        if published.build <= build || self.ready() == Some(published.build) {
            return Ok(None);
        }
        let system: &str = this_system().ok_or("no program is published for this system")?;
        let file: &PublishedFile = published.zips.get(system).ok_or_else(|| format!("build {} has no program for {system}", published.build))?;
        let zip: Vec<u8> = download(&address(repository, channel, &file.name), LONGEST_PROGRAM)?;
        check_zip(&zip, file)?;
        let program: Vec<u8> = crate::unzip::only_file(&zip, PROGRAM, LONGEST_PROGRAM)?;
        let downloaded: PathBuf = data.join(PROGRAM);
        if self.is_stopped() {
            return Ok(None);
        }
        std::fs::write(&downloaded, &program).map_err(|e| format!("{}: {e}", downloaded.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&downloaded, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        let prepared: Result<(), String> = own.prepare(&downloaded);
        // An error: it stays until the next download writes over it.
        let _ = std::fs::remove_file(&downloaded);
        prepared.map(|()| Some(published.build))
    }

    /// Looks once in the release `channel` of the repository at `repository`
    /// for rules and skills newer than the ones in use, and takes them, kept
    /// in the data folder `data`.
    ///
    /// Returns whether it took them; or why not, with no network too.
    fn look_for_set(&self, data: &Path, channel: &str, repository: &str) -> Result<bool, String> {
        let set: Vec<u8> = download(&address(repository, channel, "system.json"), LONGEST_SET)?;
        let signature: Vec<u8> = download(&address(repository, channel, "system.json.sig"), LONGEST_LIST)?;
        let published: system_set::Published = checked(&set, &signature, "system.json")?;
        // Stopped while it looked: the sources' own rules and skills come
        // with the next build.
        if self.is_stopped() {
            return Ok(false);
        }
        self.sets.take(data, published)
    }
}

/// The release the settings name: `edge` with "Early versions" on.
fn channel_of(wanted: Wanted) -> &'static str {
    if wanted.gets_early_versions { "edge" } else { "stable" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a list signed with another key, or a list changed after it
    /// was signed, is taken. The list and its signature were made with
    /// `openssl` and Storvald's key, as the release's are.
    #[test]
    fn only_a_list_signed_with_storvalds_key_is_taken() {
        let list: &[u8] = include_bytes!("../tests/updates/latest.json");
        let signature: &[u8] = include_bytes!("../tests/updates/latest.json.sig");
        let published: Published = checked_list(list, signature).expect("signed with Storvald's key");
        assert_eq!(published.build, 7);
        assert_eq!(published.zips["windows-x64"].name, "storvald-windows-x64.zip");
        let mut changed: Vec<u8> = list.to_vec();
        let at: usize = changed.windows(9).position(|word| word == b"\"build\":7").expect("the build's number") + 8;
        changed[at] = b'9';
        assert!(checked_list(&changed, signature).is_err(), "a build's number changed");
        assert!(checked_list(list, &[0; 64]).is_err(), "another signature");
    }

    #[test]
    fn a_zip_is_checked_by_its_size_and_its_sum() {
        let zip: &[u8] = b"a program";
        let file = |size: u64, sha256: &str| PublishedFile { name: "storvald-windows-x64.zip".to_string(), size, sha256: sha256.to_string() };
        // `printf 'a program' | sha256sum`
        let sum: String = sha256_of(zip);
        assert_eq!(sum, "d69ea8cda2433733c1ce02de65da8f48e6a3dbba6bb18876a2062908e54ef7cb");
        assert!(check_zip(zip, &file(9, &sum)).is_ok());
        assert!(check_zip(zip, &file(10, &sum)).is_err());
        assert!(check_zip(zip, &file(9, &"0".repeat(64))).is_err());
    }

    #[test]
    fn the_releases_address_is_the_repositorys() {
        assert_eq!(address(REPOSITORY, "edge", "latest.json"), "https://github.com/nokola/storvald/releases/download/edge/latest.json");
    }

    /// Serves `files`, by their paths, on this PC, as GitHub serves a
    /// release's files. Returns its address.
    fn serve(files: Vec<(String, Vec<u8>)>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener: std::net::TcpListener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let address: String = format!("http://127.0.0.1:{}/nokola/storvald", listener.local_addr().expect("its address").port());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().filter_map(Result::ok) {
                let mut asked: String = String::new();
                let mut reader = BufReader::new(stream.try_clone().expect("a stream"));
                reader.read_line(&mut asked).expect("a request");
                let mut header: String = String::new();
                while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                    header.clear();
                }
                let path: &str = asked.split(' ').nth(1).unwrap_or_default();
                let answer: Vec<u8> = match files.iter().find(|(served, _)| path.ends_with(served.as_str())) {
                    Some((_, bytes)) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).into_bytes(), bytes.clone()].concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = stream.write_all(&answer);
            }
        });
        address
    }

    /// What a look had wait beside the running program.
    #[derive(Default)]
    struct Prepared(Mutex<Vec<Vec<u8>>>);

    impl OwnProgram for Prepared {
        fn build(&self, _folder: &Path) -> Result<crate::own_build::Built, String> {
            Err(String::new())
        }

        fn was_built(&self, _folder: &Path) -> bool {
            false
        }

        fn built_at(&self) -> Option<SystemTime> {
            None
        }

        fn prepare(&self, program: &Path) -> Result<(), String> {
            self.0.lock().unwrap().push(std::fs::read(program).map_err(|e| e.to_string())?);
            Ok(())
        }

        fn swap_in(&self) -> Result<(), String> {
            Ok(())
        }

        fn has_version_before(&self) -> bool {
            false
        }

        fn go_back(&self) -> Result<(), String> {
            Ok(())
        }

        fn open_beside(&self, _program: &Path, _data: &Path) -> Result<(), String> {
            Ok(())
        }
    }

    /// A look downloads the signed list, and the zip of a newer program, which
    /// it checks and whose program it has wait; one as old as the running one
    /// is no update, and a zip that is not the one the list names never gives
    /// a program.
    ///
    /// Red when a program the list does not name waits to take the running
    /// one's place, or an older build is taken.
    #[test]
    fn a_newer_build_is_downloaded_checked_and_waits() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_update_check_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let system: &str = this_system().expect("a system programs are published for");
        // `a program`, in the zip `scripts/zip-program.py` made of it.
        let zip: &[u8] = match system {
            "windows-x64" => include_bytes!("../tests/updates/storvald-windows-x64.zip"),
            "linux-x64" => include_bytes!("../tests/updates/storvald-linux-x64.zip"),
            _ => include_bytes!("../tests/updates/storvald-macos-arm64.zip"),
        };
        let release = |zip: &[u8]| vec![("stable/latest.json".to_string(), include_bytes!("../tests/updates/latest.json").to_vec()), ("stable/latest.json.sig".to_string(), include_bytes!("../tests/updates/latest.json.sig").to_vec()), (format!("stable/storvald-{system}.zip"), zip.to_vec())];
        let wanted: Wanted = Wanted { gets_updates: true, gets_early_versions: false };
        let own: Prepared = Prepared::default();
        let check = UpdateCheck { ready: Mutex::new(None), has_news: AtomicBool::new(false), to_thread: Mutex::new(mpsc::channel().0), sets: Box::leak(Box::new(Sets::new())), is_stopped: AtomicBool::new(false) };

        let github: String = serve(release(zip));
        assert_eq!(check.look(&own, &data, wanted, 3, &github), Ok(Some(7)));
        assert_eq!(*own.0.lock().unwrap(), [b"a program".to_vec()]);
        assert_eq!(check.look(&own, &data, wanted, 7, &github), Ok(None), "the build that runs");
        assert!(!data.join(PROGRAM).exists(), "the download is not kept");

        let mut changed: Vec<u8> = zip.to_vec();
        let at: usize = changed.windows(PROGRAM.len()).position(|word| word == PROGRAM.as_bytes()).expect("the program's name");
        changed[at] = b'S';
        let changed: String = serve(release(&changed));
        assert!(check.look(&own, &data, wanted, 3, &changed).is_err());
        assert_eq!(own.0.lock().unwrap().len(), 1, "it never waits");

        check.stop();
        assert_eq!(check.look(&own, &data, wanted, 3, &github), Ok(None), "Storvald builds itself");
        assert_eq!(own.0.lock().unwrap().len(), 1, "nothing waits in the file of its own build");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A look takes the release's rules and skills, signed, once; a set
    /// changed after it was signed is never taken.
    ///
    /// Red when a set signed with no key of Storvald's is taken, or the same
    /// one is taken again.
    #[test]
    fn newer_rules_and_skills_are_checked_and_taken() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_update_set_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let (set, signature): (&[u8], &[u8]) = (include_bytes!("../tests/updates/system.json"), include_bytes!("../tests/updates/system.json.sig"));
        let release = |set: &[u8]| vec![("edge/system.json".to_string(), set.to_vec()), ("edge/system.json.sig".to_string(), signature.to_vec())];
        let sets: &'static Sets = Box::leak(Box::new(Sets::new()));
        let check = UpdateCheck { ready: Mutex::new(None), has_news: AtomicBool::new(false), to_thread: Mutex::new(mpsc::channel().0), sets, is_stopped: AtomicBool::new(false) };

        let mut changed: Vec<u8> = set.to_vec();
        let at: usize = changed.windows(5).position(|word| word == b"short").expect("a word to change");
        changed[at] = b'S';
        assert!(check.look_for_set(&data, "edge", &serve(release(&changed))).is_err());
        assert_eq!(sets.version(), system_set::CARRIED_VERSION, "nothing taken");

        let github: String = serve(release(set));
        assert_eq!(check.look_for_set(&data, "edge", &github), Ok(true));
        assert_eq!(sets.version(), 4102444800);
        assert_eq!(sets.rules().iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["plain-words.md"]);
        assert_eq!(check.look_for_set(&data, "edge", &github), Ok(false), "the set in use");
        assert!(check.look_for_set(&data, "stable", &github).is_err(), "a release with no set");
        let _ = std::fs::remove_dir_all(&data);
    }
}
