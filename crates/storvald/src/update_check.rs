//! Storvald looks for a new version on GitHub (docs/todo-updates.md/UP4, UP9).
//!
//! With "Stable" or "Pre-release" picked in Settings, once the window shows and
//! every six hours after, it downloads the newest numbers
//! (`latest.version.txt`, 32 bytes) from that release (`Channel`): those alone,
//! when neither is newer than what runs. A program GitHub built carries its
//! build's number (`BUILD`); one a person built counts as older than any.
//! Otherwise the release's list too (`latest.jsonl`), signed: one signed with
//! another key is thrown away, as the program carries the public half of
//! Storvald's (`PUBLIC_KEY`). When the list's build is newer, the zip of the
//! program for this system is downloaded on the same thread, its size and
//! SHA-256 checked, and the program in it (`unzip`) waits beside the running
//! one (`OwnProgram::prepare`): the title bar shows Update, and What changed
//! for the release's changelog.
//!
//! The list holds the release's rules and skills too, and the same look takes
//! them when they are newer than the ones in use (`system_set::Sets::take`,
//! docs/todo-updates.md/UP7). A look's downloads share one client, and so its
//! connections. What writes both files: `scripts/release-list.py`.
//!
//! With "Local build" picked nothing looks here: Storvald builds itself
//! (`own_build`), and both would wait in one file (`storvald.new.exe`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::session_watch::Wake;
use crate::system_set::{self, Sets};
use crate::update::OwnProgram;

/// The number of the GitHub build this program is: `None` for one a person
/// built.
pub const BUILD: Option<&str> = option_env!("STORVALD_BUILD");

/// The public half of the key `latest.jsonl` is signed with
/// (`scripts/sign.sh`): ed25519.
const PUBLIC_KEY: [u8; 32] = [0x6d, 0x69, 0x9f, 0x74, 0xf7, 0x13, 0xe5, 0xb0, 0x48, 0x91, 0x65, 0x19, 0x64, 0x99, 0xcd, 0x05, 0x28, 0x1f, 0x13, 0xc6, 0x6e, 0xe6, 0x6e, 0xbb, 0x3b, 0x33, 0x79, 0x22, 0x42, 0xd3, 0x7f, 0xfc];

/// How often Storvald looks, at most: a few times a day.
const LOOK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The file in the data folder that says when Storvald looked last.
const FILE_NAME: &str = "updates.json";

/// The largest numbers, list, changelog and program a download takes: more is
/// a mistake.
const LONGEST_NEWEST: u64 = 4 * 1024;
const LONGEST_LIST: u64 = 4 * 1024 * 1024;
const LONGEST_CHANGELOG: u64 = 4 * 1024 * 1024;
const LONGEST_PROGRAM: u64 = 512 * 1024 * 1024;

/// Which of GitHub's releases updates come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Each version the person released.
    Stable,
    /// Each build whose tests passed.
    Edge,
}

impl Channel {
    /// The release's name on GitHub.
    fn name(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Edge => "edge",
        }
    }
}

/// The newest numbers of a release, as `latest.version.txt` says them:
/// `program: 428` and `system: 1797815792`, a line each.
///
/// Needed so a look downloads next to nothing while nothing is newer, however
/// much the list holds. They are not signed: they only say whether the list
/// is worth a download, and nothing is taken but from the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Newest {
    build: u64,
    set_version: u64,
}

impl Newest {
    /// Reads `text`. A line with another name is passed over: a later
    /// release may say more.
    ///
    /// Returns the numbers; or which one is missing.
    fn read(text: &[u8]) -> Result<Newest, String> {
        let text: String = String::from_utf8_lossy(text).into_owned();
        let number = |name: &str| -> Result<u64, String> {
            let said = text.lines().filter_map(|line| line.split_once(':')).find(|(said, _)| *said == name);
            said.and_then(|(_, number)| number.trim().parse().ok()).ok_or_else(|| format!("latest.version.txt has no number for {name}"))
        };
        Ok(Newest { build: number("program")?, set_version: number("system")? })
    }
}

/// What `latest.jsonl` says: its first line, and the rules and skills of a
/// line below it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Published {
    pub version: String,
    pub build: u64,
    pub commit: String,
    /// The zip of the program for each system (`this_system`), the program
    /// alone in it (`scripts/zip-program.py`).
    pub programs: BTreeMap<String, PublishedFile>,
    /// What changed in it. `None`: a release that does not say.
    pub changes: Option<PublishedChanges>,
    #[serde(skip)]
    pub system: Option<system_set::Published>,
}

/// A line of `latest.jsonl` below the first: the rules and skills, or
/// something a later release says, which is passed over.
#[derive(Deserialize)]
struct FurtherLine {
    system: Option<system_set::Published>,
}

/// A line at the end of `latest.jsonl`: a signature, in hex, over every byte
/// above the first such line.
#[derive(Deserialize)]
struct SignatureLine {
    signature: String,
}

/// The release's changelog, and the heading its version stands under.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PublishedChanges {
    pub section: String,
    #[serde(flatten)]
    pub file: PublishedFile,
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

/// Reads the list `latest.jsonl`, when one of the signatures at its end is
/// Storvald's key's over all that stands above them.
///
/// More than one signature stands there while the key changes: a program
/// knows the old key or the new one.
///
/// Returns what it says; or why it is not taken.
pub fn checked_list(list: &[u8]) -> Result<Published, String> {
    use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
    // JSON has no line end inside a text, so this is the start of a line.
    const SIGNATURE: &[u8] = b"\n{\"signature\":";
    let signed: usize = 1 + list.windows(SIGNATURE.len()).position(|part| part == SIGNATURE).ok_or("latest.jsonl has no signature")?;
    let (said, signatures): (&[u8], &[u8]) = list.split_at(signed);
    let is_storvalds = |line: &[u8]| {
        let signature: Option<Vec<u8>> = serde_json::from_slice(line).ok().and_then(|line: SignatureLine| of_hex(&line.signature));
        signature.is_some_and(|signature| UnparsedPublicKey::new(&ED25519, &PUBLIC_KEY).verify(said, &signature).is_ok())
    };
    if !signatures.split(|&byte| byte == b'\n').any(is_storvalds) {
        return Err("latest.jsonl: its signature is not Storvald's".to_string());
    }
    let wrong = |e: serde_json::Error| format!("latest.jsonl: {e}");
    let mut lines = said.split(|&byte| byte == b'\n').filter(|line| !line.is_empty());
    let mut published: Published = serde_json::from_slice(lines.next().unwrap_or_default()).map_err(wrong)?;
    for line in lines {
        let further: FurtherLine = serde_json::from_slice(line).map_err(wrong)?;
        if further.system.is_some() {
            published.system = further.system;
        }
    }
    Ok(published)
}

/// The bytes `text` writes in hex, two letters each. `None`: it does not.
fn of_hex(text: &str) -> Option<Vec<u8>> {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok()).collect()
}

/// The SHA-256 of `bytes`, as hex.
fn sha256_of(bytes: &[u8]) -> String {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Checks that `bytes` are the file `file` names: its size and its SHA-256.
///
/// Returns why not.
pub fn check_file(bytes: &[u8], file: &PublishedFile) -> Result<(), String> {
    if bytes.len() as u64 != file.size {
        return Err(format!("{} came with {} bytes, not {}", file.name, bytes.len(), file.size));
    }
    if sha256_of(bytes) != file.sha256 {
        return Err(format!("{} is not the one the list names", file.name));
    }
    Ok(())
}

/// What `changelog` says from the heading `## <section>` on: that version,
/// and the ones before it. `None`: it has no such heading.
fn changes_from(changelog: &str, section: &str) -> Option<String> {
    let heading: String = format!("## {section}");
    let lines: Vec<&str> = changelog.lines().skip_while(|line| *line != heading).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The program's name in its zip, as a person who unpacks it runs it
/// (`scripts/zip-program.py`).
const PROGRAM: &str = if cfg!(windows) { "storvald.exe" } else { "storvald" };

/// The repository whose releases are Storvald's versions.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Where the release `channel` of the repository at `repository` keeps its
/// file `name`.
fn address(repository: &str, channel: Channel, name: &str) -> String {
    format!("{repository}/releases/download/{}/{name}", channel.name())
}

/// Downloads `url` with `client`, `limit` bytes at most.
///
/// Needed with one client for a whole look, so its downloads share
/// connections: `ureq::get` makes a client of its own for each.
///
/// Returns its bytes; or why not, with no network too.
fn download(client: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut answer = client.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    answer.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("{url}: {e}"))
}

/// A program from GitHub that waits beside the running one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The number of its build.
    pub build: u64,
    /// What changed, in Markdown (`changes_from`). `None`: its release does
    /// not say, or its changelog did not come.
    pub changes: Option<String>,
}

/// What one look found: whether it took newer rules and skills, and the
/// program it had wait beside this one. Each with why not, apart: one that
/// fails never keeps the other.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    set: Result<bool, String>,
    program: Result<Option<Ready>, String>,
}

/// Reads the rules and skills taken at a start before, kept in the data folder
/// `data`, into `sets`. `wake` has the pages show what they changed.
///
/// WARNING: reads two files: off the window's thread.
pub fn read_kept_set(sets: &Sets, data: &Path, wake: Option<&Wake>) {
    sets.read_kept(data);
    if let Some(wake) = wake.filter(|_| sets.changes().is_some()) {
        wake();
    }
}

/// Storvald's look for updates in one release of GitHub's, on a thread of its
/// own. Another release picked in Settings gets a look of its own.
pub struct UpdateCheck {
    /// The release it looks in.
    pub channel: Channel,
    /// The program that waits beside the running one.
    ready: Mutex<Option<Ready>>,
    has_news: AtomicBool,
    /// Its thread waits for the next look until this is gone.
    lives: Mutex<Option<Sender<()>>>,
    /// The rules and skills in use, which a look replaces with newer ones.
    sets: &'static Sets,
    /// Set by `stop`: no look waits or takes anything from then on.
    is_stopped: AtomicBool,
}

impl UpdateCheck {
    fn new(channel: Channel, sets: &'static Sets, lives: Option<Sender<()>>) -> UpdateCheck {
        UpdateCheck { channel, ready: Mutex::new(None), has_news: AtomicBool::new(false), lives: Mutex::new(lives), sets, is_stopped: AtomicBool::new(false) }
    }

    /// Looks in the release `channel` of the repository at `repository` when
    /// the last look is `LOOK_EVERY` ago, or at once with `is_now`: the person
    /// just picked that release. Then each time it is, while the program runs.
    /// `data`: the data folder, where the last look's time is kept and a
    /// download waits; `own` has a downloaded program wait beside this one.
    pub fn start(own: Arc<dyn OwnProgram>, data: &Path, repository: &str, channel: Channel, is_now: bool, wake: Option<Wake>) -> Arc<UpdateCheck> {
        let (lives, is_gone): (Sender<()>, Receiver<()>) = mpsc::channel();
        let check: Arc<UpdateCheck> = Arc::new(UpdateCheck::new(channel, &system_set::SETS, Some(lives)));
        let (looks, data, repository): (Arc<UpdateCheck>, PathBuf, String) = (check.clone(), data.to_path_buf(), repository.to_string());
        // An error: the OS has no thread to give, and Storvald looks at the
        // next start.
        let _ = std::thread::Builder::new().name("storvald-updates".to_string()).spawn(move || looks.follow(&*own, &data, &repository, is_now, &is_gone, wake.as_ref()));
        check
    }

    /// The program that waits for a press on Update.
    pub fn ready(&self) -> Option<Ready> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether something changed since the last call.
    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::AcqRel)
    }

    /// Looks no more, and has no program wait beside this one: the person
    /// picked another place for updates. A look that runs takes nothing.
    ///
    /// Needed because a download from GitHub and Storvald's own build wait in
    /// one file (`storvald.new.exe`): Update would swap in the one that came
    /// last, whatever its button says.
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.lives.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Whether `stop` was called.
    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Acquire)
    }

    fn follow(&self, own: &dyn OwnProgram, data: &Path, repository: &str, mut is_now: bool, is_gone: &Receiver<()>, wake: Option<&Wake>) {
        // One a person built: older than any release.
        let build: u64 = own_build().unwrap_or(0);
        let client: ureq::Agent = ureq::Agent::new_with_defaults();
        let wake_up = || {
            if let Some(wake) = wake {
                wake();
            }
        };
        read_kept_set(self.sets, data, wake);
        let file: PathBuf = data.join(FILE_NAME);
        loop {
            let looked: Looked = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
            let now: u64 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let since: Duration = Duration::from_secs(now.saturating_sub(looked.at));
            let is_due: bool = is_now || since >= LOOK_EVERY;
            is_now = false;
            if is_due {
                // An error: no look is kept, and the next start looks again.
                let _ = crate::settings::write_whole(&file, &Looked { at: now });
                // An error, with no network too: it looks again later, and
                // says nothing.
                let found: Found = self.look(&client, own, data, build, repository).unwrap_or_else(|why| Found { set: Err(why.clone()), program: Err(why) });
                match found.set {
                    Ok(true) => wake_up(),
                    Ok(false) => {}
                    Err(why) => log::info!("STORVALD_UPDATE no new rules or skills: {why}"),
                }
                match found.program {
                    Ok(Some(ready)) => {
                        if self.is_stopped() {
                            return;
                        }
                        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = Some(ready);
                        self.has_news.store(true, Ordering::Release);
                        wake_up();
                    }
                    Ok(None) => {}
                    Err(why) => log::info!("STORVALD_UPDATE no update: {why}"),
                }
            }
            let wait: Duration = if is_due { LOOK_EVERY } else { LOOK_EVERY - since };
            if is_gone.recv_timeout(wait) != Err(mpsc::RecvTimeoutError::Timeout) {
                return;
            }
        }
    }

    /// Looks once in the release of the repository at `repository`, with
    /// `client`: downloads the newest numbers alone when neither is newer
    /// than what runs. Otherwise the list too, and takes what is newer: the
    /// rules and skills, kept in the data folder `data`, and a program newer
    /// than `build`, which waits beside this one.
    ///
    /// Returns what it found; or why it found nothing, with no network too.
    fn look(&self, client: &ureq::Agent, own: &dyn OwnProgram, data: &Path, build: u64, repository: &str) -> Result<Found, String> {
        let would_take_build = |newest: u64| newest > build && self.ready().is_none_or(|ready| ready.build != newest);
        let newest: Newest = Newest::read(&download(client, &address(repository, self.channel, "latest.version.txt"), LONGEST_NEWEST)?)?;
        if !self.sets.would_take(data, newest.set_version) && !would_take_build(newest.build) {
            return Ok(Found { set: Ok(false), program: Ok(None) });
        }
        let mut published: Published = checked_list(&download(client, &address(repository, self.channel, "latest.jsonl"), LONGEST_LIST)?)?;
        // The list's own numbers decide from here on: the ones above are not
        // signed.
        let set: Result<bool, String> = match published.system.take() {
            // Stopped while it looked: another release may have others.
            Some(set) if !self.is_stopped() => self.sets.take(data, set),
            _ => Ok(false),
        };
        let program: Result<Option<Ready>, String> = if would_take_build(published.build) { self.take_program(client, own, data, repository, &published) } else { Ok(None) };
        Ok(Found { set, program })
    }

    /// Downloads the program `published` names for this system from the
    /// release of the repository at `repository`, with `client`, and has it
    /// wait beside this one. Then its changelog: with none, the program waits
    /// all the same.
    ///
    /// Returns it; `None` once the look is stopped.
    fn take_program(&self, client: &ureq::Agent, own: &dyn OwnProgram, data: &Path, repository: &str, published: &Published) -> Result<Option<Ready>, String> {
        let system: &str = this_system().ok_or("no program is published for this system")?;
        let file: &PublishedFile = published.programs.get(system).ok_or_else(|| format!("build {} has no program for {system}", published.build))?;
        let zip: Vec<u8> = download(client, &address(repository, self.channel, &file.name), LONGEST_PROGRAM)?;
        check_file(&zip, file)?;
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
        prepared?;
        let changes: Option<String> = published.changes.as_ref().and_then(|changes| {
            let changelog: Result<Vec<u8>, String> = download(client, &address(repository, self.channel, &changes.file.name), LONGEST_CHANGELOG).and_then(|bytes| check_file(&bytes, &changes.file).map(|()| bytes));
            match changelog {
                Ok(changelog) => changes_from(&String::from_utf8_lossy(&changelog), &changes.section),
                Err(why) => {
                    log::info!("STORVALD_UPDATE no changelog: {why}");
                    None
                }
            }
        });
        Ok(Some(Ready { build: published.build, changes }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// A release's list as `scripts/release-list.py` writes it, signed with
    /// `openssl` and Storvald's key as the release's are, with a line this
    /// Storvald does not know.
    const LIST: &[u8] = include_bytes!("../tests/updates/latest.jsonl");

    /// The changelog it names.
    const CHANGELOG: &[u8] = include_bytes!("../tests/updates/CHANGELOG.md");

    /// Its numbers.
    const NEWEST: &[u8] = include_bytes!("../tests/updates/latest.version.txt");

    /// Where `part` starts in the list.
    fn place_of(part: &str) -> usize {
        LIST.windows(part.len()).position(|word| word == part.as_bytes()).expect("the list has it")
    }

    /// The list with the byte at `at` changed to `to`.
    fn list_with(at: usize, to: u8) -> Vec<u8> {
        let mut list: Vec<u8> = LIST.to_vec();
        list[at] = to;
        list
    }

    /// Red when a list signed with another key, with none, or changed after
    /// it was signed, is taken; when what stands below its signature is read;
    /// or when a line of a later release stops the ones below it.
    #[test]
    fn only_a_list_signed_with_storvalds_key_is_taken() {
        let published: Published = checked_list(LIST).expect("signed with Storvald's key");
        assert_eq!(published.build, 7);
        assert_eq!(published.programs["windows-x64"].name, "storvald-windows-x64.zip");
        assert_eq!(published.system.as_ref().map(|set| set.version), Some(4102444800), "below a line this Storvald does not know");

        assert!(checked_list(&list_with(place_of("\"build\":7") + 8, b'9')).is_err(), "a build's number changed");
        assert!(checked_list(&list_with(place_of("short"), b'S')).is_err(), "a rule changed");
        let (said, signature): (&[u8], &[u8]) = LIST.split_at(place_of("{\"signature\""));
        assert!(checked_list(said).is_err(), "no signature");
        let anothers: String = format!("{{\"signature\":\"{}\"}}\n", "0".repeat(128));
        assert!(checked_list(&[said, anothers.as_bytes()].concat()).is_err(), "another key's");
        assert_eq!(checked_list(&[said, anothers.as_bytes(), signature].concat()).as_ref(), Ok(&published), "another key's and Storvald's, while the key changes");
        let below: &[u8] = b"{\"system\":{\"version\":4102444801,\"rules\":{},\"skills\":{}}}\n";
        assert_eq!(checked_list(&[LIST, below].concat()), Ok(published), "a line nobody signed");
    }

    /// Red when a number is read under another's name, or a page that is not
    /// the numbers is taken for them.
    #[test]
    fn the_newest_numbers_are_read_by_their_names() {
        assert_eq!(Newest::read(NEWEST), Ok(Newest { build: 7, set_version: 4102444800 }));
        assert_eq!(Newest::read(b"later: 1.2\nsystem: 17\r\nprogram: 428"), Ok(Newest { build: 428, set_version: 17 }));
        assert!(Newest::read(b"program: 428\n").is_err());
        assert!(Newest::read(b"<html>not found</html>").is_err());
    }

    #[test]
    fn a_zip_is_checked_by_its_size_and_its_sum() {
        let zip: &[u8] = b"a program";
        let file = |size: u64, sha256: &str| PublishedFile { name: "storvald-windows-x64.zip".to_string(), size, sha256: sha256.to_string() };
        // `printf 'a program' | sha256sum`
        let sum: String = sha256_of(zip);
        assert_eq!(sum, "d69ea8cda2433733c1ce02de65da8f48e6a3dbba6bb18876a2062908e54ef7cb");
        assert!(check_file(zip, &file(9, &sum)).is_ok());
        assert!(check_file(zip, &file(10, &sum)).is_err());
        assert!(check_file(zip, &file(9, &"0".repeat(64))).is_err());
    }

    /// Red when a person who presses "What changed" reads of a version that is
    /// not in the release, or of none.
    #[test]
    fn the_changes_start_at_the_releases_version() {
        let changelog: &str = "# Changelog\r\n\r\n## 0.7.0\r\n\r\n- Later.\r\n\r\n## 0.6.0\r\n\r\n- Now.\r\n\r\n## 0.5.0\r\n\r\n- Before.\r\n";
        assert_eq!(changes_from(changelog, "0.6.0").as_deref(), Some("## 0.6.0\n\n- Now.\n\n## 0.5.0\n\n- Before."));
        assert_eq!(changes_from(changelog, "0.6"), None);
    }

    #[test]
    fn the_releases_address_is_the_repositorys() {
        assert_eq!(address(REPOSITORY, Channel::Edge, "latest.jsonl"), "https://github.com/nokola/storvald/releases/download/edge/latest.jsonl");
        assert_eq!(address(REPOSITORY, Channel::Stable, "CHANGELOG.md"), "https://github.com/nokola/storvald/releases/download/stable/CHANGELOG.md");
    }

    /// A release's files, served on this PC as GitHub serves them: what was
    /// asked, and over how many connections.
    struct Served {
        address: String,
        asked: Arc<Mutex<Vec<String>>>,
        connections: Arc<AtomicUsize>,
    }

    impl Served {
        /// The names of the files asked since the last call.
        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut *self.asked.lock().unwrap()).iter().map(|path| path.rsplit('/').next().unwrap_or_default().to_string()).collect()
        }
    }

    /// Serves `files`, by their paths, on this PC, as GitHub serves a
    /// release's files: a connection stays open for the next request.
    fn serve(files: Vec<(String, Vec<u8>)>) -> Served {
        use std::io::{BufRead, BufReader, Write};
        let listener: std::net::TcpListener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let address: String = format!("http://127.0.0.1:{}/nokola/storvald", listener.local_addr().expect("its address").port());
        let (asked, connections): (Arc<Mutex<Vec<String>>>, Arc<AtomicUsize>) = (Arc::default(), Arc::default());
        let (files, records, count) = (Arc::new(files), asked.clone(), connections.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                count.fetch_add(1, Ordering::AcqRel);
                let (files, records) = (files.clone(), records.clone());
                // A thread for each connection: a client keeps one open while
                // it opens another.
                std::thread::spawn(move || {
                    let mut writer: std::net::TcpStream = stream.try_clone().expect("a stream");
                    let mut reader = BufReader::new(stream);
                    let mut request: String = String::new();
                    while reader.read_line(&mut request).is_ok_and(|read| read > 0) {
                        let mut header: String = String::new();
                        while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                            header.clear();
                        }
                        let path: String = request.split(' ').nth(1).unwrap_or_default().to_string();
                        let answer: Vec<u8> = match files.iter().find(|(served, _)| path.ends_with(served.as_str())) {
                            Some((_, bytes)) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", bytes.len()).into_bytes(), bytes.clone()].concat(),
                            None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
                        };
                        records.lock().unwrap().push(path);
                        if writer.write_all(&answer).is_err() {
                            return;
                        }
                        request.clear();
                    }
                });
            }
        });
        Served { address, asked, connections }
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

    /// A look downloads the newest numbers, the list, the zip of a newer
    /// program, which it checks and whose program it has wait, and its
    /// changelog, over one connection; then the numbers alone, while neither
    /// is newer. A list changed after it was signed, numbers the list doesn't
    /// bear out, or a zip that is not the one the list names, never give a
    /// program. A changelog that is not the one it names is not shown, and
    /// the program waits all the same.
    ///
    /// Red when a program the list does not name waits to take the running
    /// one's place, an older build is taken, a look that finds nothing newer
    /// downloads more than the numbers, or a look's downloads don't share a
    /// connection.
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
        let zip_name: String = format!("storvald-{system}.zip");
        let release = |newest: &[u8], list: &[u8], zip: &[u8]| vec![("stable/latest.version.txt".to_string(), newest.to_vec()), ("stable/latest.jsonl".to_string(), list.to_vec()), (format!("stable/{zip_name}"), zip.to_vec()), ("stable/CHANGELOG.md".to_string(), CHANGELOG.to_vec())];
        let own: Prepared = Prepared::default();
        let check: UpdateCheck = UpdateCheck::new(Channel::Stable, Box::leak(Box::new(Sets::new())), None);
        let client: ureq::Agent = ureq::Agent::new_with_defaults();
        let nothing = || Found { set: Ok(false), program: Ok(None) };

        let github: Served = serve(release(NEWEST, LIST, zip));
        let changes: Option<String> = Some("## 0.6.0\n\n- **Updates in place**: press **Update**.\n\n## 0.5.0\n\n- The first version.".to_string());
        assert_eq!(check.look(&client, &own, &data, 3, &github.address), Ok(Found { set: Ok(true), program: Ok(Some(Ready { build: 7, changes })) }));
        assert_eq!(*own.0.lock().unwrap(), [b"a program".to_vec()]);
        assert_eq!(github.asked(), ["latest.version.txt", "latest.jsonl", zip_name.as_str(), "CHANGELOG.md"]);
        assert_eq!(github.connections.load(Ordering::Acquire), 1, "the look's downloads share a connection");
        assert_eq!(check.look(&client, &own, &data, 7, &github.address), Ok(nothing()), "the build and the set that run");
        assert_eq!(github.asked(), ["latest.version.txt"], "the numbers alone");
        assert!(!data.join(PROGRAM).exists(), "the download is not kept");

        let ahead: Served = serve(release(b"program: 9\nsystem: 4102444801\n", LIST, zip));
        assert_eq!(check.look(&client, &own, &data, 7, &ahead.address), Ok(nothing()), "the signed list names nothing newer");
        assert_eq!(ahead.asked(), ["latest.version.txt", "latest.jsonl"]);
        let forged: Vec<u8> = list_with(place_of("\"build\":7") + 8, b'9');
        assert!(check.look(&client, &own, &data, 7, &serve(release(b"program: 9\nsystem: 1\n", &forged, zip)).address).is_err(), "a list changed after it was signed");
        assert_eq!(own.0.lock().unwrap().len(), 1, "nothing more waits");

        let mut changed: Vec<u8> = zip.to_vec();
        let at: usize = changed.windows(PROGRAM.len()).position(|word| word == PROGRAM.as_bytes()).expect("the program's name");
        changed[at] = b'S';
        let found: Result<Found, String> = check.look(&client, &own, &data, 3, &serve(release(NEWEST, LIST, &changed)).address);
        assert!(matches!(found, Ok(Found { program: Err(_), .. })), "{found:?}");
        assert_eq!(own.0.lock().unwrap().len(), 1, "it never waits");

        let mut others: Vec<(String, Vec<u8>)> = release(NEWEST, LIST, zip);
        others.last_mut().expect("the changelog").1[0] = b'X';
        assert_eq!(check.look(&client, &own, &data, 3, &serve(others).address), Ok(Found { set: Ok(false), program: Ok(Some(Ready { build: 7, changes: None })) }), "a changelog the list does not name");
        assert_eq!(own.0.lock().unwrap().len(), 2);

        check.stop();
        assert_eq!(check.look(&client, &own, &data, 3, &github.address), Ok(nothing()), "updates come from another place");
        assert_eq!(own.0.lock().unwrap().len(), 2, "nothing waits in the file of Storvald's own build");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A look takes the release's rules and skills, signed, once, with no
    /// newer program too; a set changed after it was signed is never taken.
    ///
    /// Red when a set signed with no key of Storvald's is taken, or the same
    /// one is taken again.
    #[test]
    fn newer_rules_and_skills_are_checked_and_taken() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_update_set_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let release = |list: &[u8]| vec![("edge/latest.version.txt".to_string(), NEWEST.to_vec()), ("edge/latest.jsonl".to_string(), list.to_vec())];
        let sets: &'static Sets = Box::leak(Box::new(Sets::new()));
        let (edge, stable): (UpdateCheck, UpdateCheck) = (UpdateCheck::new(Channel::Edge, sets, None), UpdateCheck::new(Channel::Stable, sets, None));
        let (client, own): (ureq::Agent, Prepared) = (ureq::Agent::new_with_defaults(), Prepared::default());
        // Build 7, the list's own, runs.
        let look = |github: &str, check: &UpdateCheck| check.look(&client, &own, &data, 7, github);

        let changed: Vec<u8> = list_with(place_of("short"), b'S');
        assert!(look(&serve(release(&changed)).address, &edge).is_err());
        assert_eq!(sets.version(), system_set::CARRIED_VERSION, "nothing taken");

        let github: String = serve(release(LIST)).address;
        assert_eq!(look(&github, &edge), Ok(Found { set: Ok(true), program: Ok(None) }));
        assert_eq!(sets.version(), 4102444800);
        assert_eq!(sets.rules().iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["plain-words.md"]);
        assert_eq!(look(&github, &edge), Ok(Found { set: Ok(false), program: Ok(None) }), "the set in use");
        assert!(look(&github, &stable).is_err(), "no such release");
        let _ = std::fs::remove_dir_all(&data);
    }
}
