//! The look for a new version (`UpdateCheck`), on a thread of its own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::program_file::ProgramFile;
use super::release::{Newest, Published, PublishedFile, changes_from, this_system};
use super::unzip::only_file;
use crate::{NewVersion, Release, Waker};

/// How often a program looks, at most: a few times a day.
const LOOK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The file in the data folder that says when it looked last.
const FILE_NAME: &str = "updates.json";

/// The program out of its zip, in the data folder, until it waits.
const DOWNLOADED: &str = "update.download";

/// The largest numbers, list, changelog and program a download takes: more is
/// a mistake.
const LONGEST_NEWEST: u64 = 4 * 1024;
const LONGEST_LIST: u64 = 4 * 1024 * 1024;
const LONGEST_CHANGELOG: u64 = 4 * 1024 * 1024;
const LONGEST_PROGRAM: u64 = 512 * 1024 * 1024;

/// Something a release carries besides the program, with a version of its own:
/// the levels of a game, the rules Storvald gives Claude. It is in the signed
/// list, so it comes with no other download, and with no restart.
pub trait ReleasePart: Send + Sync {
    /// Its name in the release's numbers and in its list.
    fn name(&self) -> &str;

    /// Reads what it took at a start before. Called once, on the thread that
    /// looks.
    ///
    /// Returns whether that is something to show: the window then wakes.
    fn read_kept(&self) -> bool {
        false
    }

    /// Whether `version` of it is newer than what the program has.
    fn would_take(&self, version: u64) -> bool;

    /// Takes `said`, what the list says of it, when that is newer.
    ///
    /// Returns whether it did: the window then wakes. Or why it did not.
    fn take(&self, said: &serde_json::Value) -> Result<bool, String>;
}

/// When the program looked last.
#[derive(Default, Serialize, Deserialize)]
struct Looked {
    /// Seconds since 1970. 0: look at the next start.
    at: u64,
}

impl Looked {
    /// An error keeps nothing, and the next start looks again.
    fn write(at: u64, file: &Path) {
        let _ = crate::write_whole(file, serde_json::to_string(&Looked { at }).expect("a number"));
    }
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

/// What one look found: whether it took newer parts, and the program it had
/// wait beside this one. Each with why not, apart: one that fails never keeps
/// the other.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    parts: Result<bool, String>,
    program: Result<Option<NewVersion>, String>,
}

/// Looks for new versions in one release, on a thread of its own, until it is
/// dropped or stopped. Another release gets a look of its own.
pub struct UpdateCheck {
    release: Release,
    /// The data folder: when it looked last is kept there, and a download
    /// lies there until it waits.
    data: PathBuf,
    parts: Vec<Arc<dyn ReleasePart>>,
    /// The program that waits beside the running one.
    ready: Mutex<Option<NewVersion>>,
    has_news: AtomicBool,
    /// Its thread waits for the next look until this is gone.
    lives: Mutex<Option<Sender<()>>>,
    /// Set by `stop`: no look waits or takes anything from then on.
    is_stopped: AtomicBool,
}

impl UpdateCheck {
    fn new(release: Release, data: &Path, parts: Vec<Arc<dyn ReleasePart>>, lives: Option<Sender<()>>) -> UpdateCheck {
        UpdateCheck { release, data: data.to_path_buf(), parts, ready: Mutex::new(None), has_news: AtomicBool::new(false), lives: Mutex::new(lives), is_stopped: AtomicBool::new(false) }
    }

    /// Looks in `release` when the last look is six hours ago, or at once with
    /// `is_now`: the person just asked for it. Then each time it is, while the
    /// program runs. `data`: the program's data folder. `parts`: what the
    /// release carries besides the program. `own` has a downloaded program wait
    /// beside this one, and `waker` wakes the window for news.
    pub fn start(release: Release, data: &Path, parts: Vec<Arc<dyn ReleasePart>>, own: Arc<dyn ProgramFile>, is_now: bool, waker: Waker) -> Arc<UpdateCheck> {
        let (lives, is_gone): (Sender<()>, Receiver<()>) = mpsc::channel();
        let check: Arc<UpdateCheck> = Arc::new(UpdateCheck::new(release, data, parts, Some(lives)));
        let looks: Arc<UpdateCheck> = check.clone();
        // An error: the OS has no thread to give, and the program looks at the
        // next start.
        let _ = std::thread::Builder::new().name("turbodot-updates".to_string()).spawn(move || looks.follow(&*own, is_now, &is_gone, &waker));
        check
    }

    /// The release it looks in.
    pub fn release(&self) -> &Release {
        &self.release
    }

    /// The version that waits for a press on Update.
    pub fn ready(&self) -> Option<NewVersion> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether something changed since the last call.
    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::AcqRel)
    }

    /// Looks no more, and has no program wait beside this one: the person
    /// picked another place for updates. A look that runs takes nothing.
    ///
    /// Needed because one program waits beside the running one, wherever it
    /// came from: Update would swap in the one that came last, whatever its
    /// button says.
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.lives.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Whether `stop` was called.
    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Acquire)
    }

    fn follow(&self, own: &dyn ProgramFile, mut is_now: bool, is_gone: &Receiver<()>, waker: &Waker) {
        let client: ureq::Agent = ureq::Agent::new_with_defaults();
        for part in &self.parts {
            if part.read_kept() {
                waker.wake();
            }
        }
        let file: PathBuf = self.data.join(FILE_NAME);
        loop {
            let looked: Looked = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
            let now: u64 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let since: Duration = Duration::from_secs(now.saturating_sub(looked.at));
            let is_due: bool = is_now || since >= LOOK_EVERY;
            is_now = false;
            if is_due {
                Looked::write(now, &file);
                // An error, with no network too: it looks again later, and
                // says nothing to the person.
                let found: Found = self.look(&client, own).unwrap_or_else(|why| Found { parts: Err(why.clone()), program: Err(why) });
                match found.parts {
                    Ok(true) => waker.wake(),
                    Ok(false) => {}
                    Err(why) => log::info!("TURBODOT_UPDATE nothing new besides the program: {why}"),
                }
                match found.program {
                    Ok(Some(ready)) => {
                        if self.is_stopped() {
                            return;
                        }
                        // Closed with no press on Update, the program offers
                        // it at the next start, not six hours later.
                        Looked::write(0, &file);
                        *self.ready.lock().unwrap_or_else(PoisonError::into_inner) = Some(ready);
                        self.has_news.store(true, Ordering::Release);
                        waker.wake();
                    }
                    Ok(None) => {}
                    Err(why) => log::info!("TURBODOT_UPDATE no new version: {why}"),
                }
            }
            let wait: Duration = if is_due { LOOK_EVERY } else { LOOK_EVERY - since };
            if is_gone.recv_timeout(wait) != Err(mpsc::RecvTimeoutError::Timeout) {
                return;
            }
        }
    }

    /// Looks once, with `client`: downloads the newest numbers alone when none
    /// is newer than what the program has. Otherwise the list too, and takes
    /// what is newer: the parts, and a program newer than the running one,
    /// which waits beside it.
    ///
    /// Returns what it found; or why it found nothing, with no network too.
    fn look(&self, client: &ureq::Agent, own: &dyn ProgramFile) -> Result<Found, String> {
        let would_take_build = |newest: u64| newest > self.release.build && self.ready().is_none_or(|ready| ready.build != newest);
        let newest: Newest = Newest::read(&download(client, &self.release.file("latest.version.txt"), LONGEST_NEWEST)?)?;
        let has_newer_part: bool = self.parts.iter().any(|part| newest.part(part.name()).is_some_and(|version| part.would_take(version)));
        if !has_newer_part && !would_take_build(newest.build()) {
            return Ok(Found { parts: Ok(false), program: Ok(None) });
        }
        let published: Published = Published::read_signed(&download(client, &self.release.file("latest.jsonl"), LONGEST_LIST)?, &self.release.public_key)?;
        // The list's own numbers decide from here on: the ones above are not
        // signed.
        let mut parts: Result<bool, String> = Ok(false);
        for (part, said) in self.parts.iter().filter_map(|part| Some((part, published.parts.get(part.name())?))) {
            // Stopped while it looked: another release may have others.
            if self.is_stopped() {
                break;
            }
            match part.take(said) {
                Ok(is_taken) => parts = parts.map(|before| before || is_taken),
                Err(why) => parts = Err(format!("{}: {why}", part.name())),
            }
        }
        let program: Result<Option<NewVersion>, String> = if would_take_build(published.build) { self.take_program(client, own, &published) } else { Ok(None) };
        Ok(Found { parts, program })
    }

    /// Downloads the program `published` names for this system, with `client`,
    /// and has it wait beside this one. Then its changelog: with none, the
    /// program waits all the same.
    ///
    /// Returns it; `None` once the look is stopped.
    fn take_program(&self, client: &ureq::Agent, own: &dyn ProgramFile, published: &Published) -> Result<Option<NewVersion>, String> {
        let system: String = this_system();
        let file: &PublishedFile = published.programs.get(&system).ok_or_else(|| format!("build {} has no program for {system}", published.build))?;
        let zip: Vec<u8> = download(client, &self.release.file(&file.name), LONGEST_PROGRAM)?;
        file.check(&zip)?;
        let program: Vec<u8> = only_file(&zip, LONGEST_PROGRAM)?;
        if self.is_stopped() {
            return Ok(None);
        }
        let downloaded: PathBuf = self.data.join(DOWNLOADED);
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
            let changelog: Result<Vec<u8>, String> = download(client, &self.release.file(&changes.file.name), LONGEST_CHANGELOG).and_then(|bytes| changes.file.check(&bytes).map(|()| bytes));
            match changelog {
                Ok(changelog) => changes_from(&String::from_utf8_lossy(&changelog), &changes.section),
                Err(why) => {
                    log::info!("TURBODOT_UPDATE no changelog: {why}");
                    None
                }
            }
        });
        Ok(Some(NewVersion { version: published.version.clone(), build: published.build, changes }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, AtomicUsize};

    use super::super::release::tests::{Key, entry};
    use super::*;

    /// A release's files, served on this PC: what was asked, and over how many
    /// connections.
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

    /// Serves `files`, by their names, in the folder `moon` of a web server on
    /// this PC: a connection stays open for the next request.
    fn serve(files: Vec<(String, Vec<u8>)>) -> Served {
        use std::io::{BufRead, BufReader, Write};
        let listener: std::net::TcpListener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let address: String = format!("http://127.0.0.1:{}/moon", listener.local_addr().expect("its address").port());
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
                        let answer: Vec<u8> = match files.iter().find(|(name, _)| path == format!("/moon/{name}")) {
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

    impl ProgramFile for Prepared {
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
    }

    /// The levels of the release, of which it has version 1.
    struct Levels(AtomicU64);

    impl ReleasePart for Levels {
        fn name(&self) -> &str {
            "levels"
        }

        fn would_take(&self, version: u64) -> bool {
            version > self.0.load(Ordering::Acquire)
        }

        fn take(&self, said: &serde_json::Value) -> Result<bool, String> {
            let version: u64 = said["version"].as_u64().ok_or("no version")?;
            let is_newer: bool = self.would_take(version);
            self.0.fetch_max(version, Ordering::AcqRel);
            Ok(is_newer)
        }
    }

    const CHANGELOG: &str = "# Changelog\n\n## 0.7.0\n\n- A moon.\n\n## 0.6.0\n\n- The first.\n";
    /// `a program`, as a file of its own.
    const ZIP: &[u8] = include_bytes!("../../tests/updates/program.zip");
    const ZIP_NAME: &str = "moon.zip";

    fn list_with_build(key: &Key, build: u64) -> Vec<u8> {
        let changes: String = entry("CHANGELOG.md", CHANGELOG.as_bytes()).replacen('{', "{\"section\":\"0.7.0\",", 1);
        key.sign(&format!("{{\"version\":\"0.7.0\",\"build\":{build},\"changes\":{changes},\"programs\":{{\"{}\":{}}}}}\n{{\"levels\":{{\"version\":3}}}}\n", this_system(), entry(ZIP_NAME, ZIP)))
    }

    /// A look downloads the newest numbers, the list, the zip of a newer
    /// program, which it checks and whose program it has wait, and its
    /// changelog, over one connection; then the numbers alone, while none is
    /// newer. A list changed after it was signed, numbers the list doesn't bear
    /// out, or a zip that is not the one the list names, never give a program.
    /// A changelog that is not the one it names is not shown, and the program
    /// waits all the same. A newer part is taken with no newer program.
    ///
    /// Red when a program the list does not name waits to take the running
    /// one's place, an older build is taken, a look that finds nothing newer
    /// downloads more than the numbers, or a look's downloads don't share a
    /// connection.
    #[test]
    fn a_newer_build_is_downloaded_checked_and_waits() {
        let data: PathBuf = std::env::temp_dir().join(format!("turbodot_update_check_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let key: Key = Key::new();
        const NEWEST: &[u8] = b"program: 7\nlevels: 3\n";
        let list: Vec<u8> = list_with_build(&key, 7);
        let release = |newest: &[u8], list: &[u8], zip: &[u8], changelog: &[u8]| serve(vec![("latest.version.txt".to_string(), newest.to_vec()), ("latest.jsonl".to_string(), list.to_vec()), (ZIP_NAME.to_string(), zip.to_vec()), ("CHANGELOG.md".to_string(), changelog.to_vec())]);
        let own: Prepared = Prepared::default();
        let levels: Arc<Levels> = Arc::new(Levels(AtomicU64::new(1)));
        let check = |served: &Served, build: u64| UpdateCheck::new(Release { address: served.address.clone(), public_key: key.public(), build }, &data, vec![levels.clone()], None);
        let client: ureq::Agent = ureq::Agent::new_with_defaults();
        let nothing = || Found { parts: Ok(false), program: Ok(None) };

        let web: Served = release(NEWEST, &list, ZIP, CHANGELOG.as_bytes());
        let ready = |changes: Option<&str>| NewVersion { version: "0.7.0".to_string(), build: 7, changes: changes.map(str::to_string) };
        assert_eq!(check(&web, 3).look(&client, &own), Ok(Found { parts: Ok(true), program: Ok(Some(ready(Some("## 0.7.0\n\n- A moon.\n\n## 0.6.0\n\n- The first.")))) }));
        assert_eq!((own.0.lock().unwrap().as_slice(), levels.0.load(Ordering::Acquire)), ([b"a program".to_vec()].as_slice(), 3));
        assert_eq!(web.asked(), ["latest.version.txt", "latest.jsonl", ZIP_NAME, "CHANGELOG.md"]);
        assert_eq!(web.connections.load(Ordering::Acquire), 1, "the look's downloads share a connection");
        assert_eq!(check(&web, 7).look(&client, &own), Ok(nothing()), "the build and the levels that it has");
        assert_eq!(web.asked(), ["latest.version.txt"], "the numbers alone");
        assert!(!data.join(DOWNLOADED).exists(), "the download is not kept");
        levels.0.store(2, Ordering::Release);
        assert_eq!(check(&web, 7).look(&client, &own), Ok(Found { parts: Ok(true), program: Ok(None) }), "newer levels alone");

        let ahead: Served = release(b"program: 9\nlevels: 4\n", &list, ZIP, b"");
        assert_eq!(check(&ahead, 7).look(&client, &own), Ok(nothing()), "the signed list names nothing newer");
        assert_eq!(ahead.asked(), ["latest.version.txt", "latest.jsonl"]);
        let forged: Vec<u8> = String::from_utf8(list.clone()).unwrap().replacen("\"build\":7", "\"build\":9", 1).into_bytes();
        assert!(check(&release(b"program: 9\n", &forged, ZIP, b""), 7).look(&client, &own).is_err(), "a list changed after it was signed");
        assert!(check(&release(b"program: 7\n", &list_with_build(&Key::new(), 7), ZIP, b""), 3).look(&client, &own).is_err(), "another maker's list");
        let mut changed: Vec<u8> = ZIP.to_vec();
        changed[40] ^= 1;
        assert!(matches!(check(&release(NEWEST, &list, &changed, b""), 3).look(&client, &own), Ok(Found { program: Err(_), .. })), "another zip");
        assert_eq!(own.0.lock().unwrap().len(), 1, "nothing more waits");

        assert_eq!(check(&release(NEWEST, &list, ZIP, b"another's"), 3).look(&client, &own), Ok(Found { parts: Ok(false), program: Ok(Some(ready(None))) }), "a changelog the list does not name");
        assert_eq!(own.0.lock().unwrap().len(), 2);

        let stopped: UpdateCheck = check(&web, 3);
        stopped.stop();
        levels.0.store(1, Ordering::Release);
        assert_eq!(stopped.look(&client, &own), Ok(nothing()), "updates come from another place");
        assert_eq!(own.0.lock().unwrap().len(), 2, "nothing waits in the file of another place");
        assert!(check(&serve(Vec::new()), 3).look(&client, &own).is_err(), "no release there");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// Red when a program that just looked looks again at each start, a press
    /// on "look now" waits for the next time, or a version nobody took is
    /// offered six hours later.
    #[test]
    fn a_program_looks_a_few_times_a_day_and_when_asked() {
        let data: PathBuf = std::env::temp_dir().join(format!("turbodot_update_follow_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let key: Key = Key::new();
        let web: Served = serve(vec![("latest.version.txt".to_string(), b"program: 7\n".to_vec()), ("latest.jsonl".to_string(), list_with_build(&key, 7)), (ZIP_NAME.to_string(), ZIP.to_vec()), ("CHANGELOG.md".to_string(), CHANGELOG.as_bytes().to_vec())]);
        let woken: Arc<AtomicUsize> = Arc::default();
        let start = |build: u64, is_now: bool| {
            let woken: Arc<AtomicUsize> = woken.clone();
            UpdateCheck::start(Release { address: web.address.clone(), public_key: key.public(), build }, &data, Vec::new(), Arc::new(Prepared::default()), is_now, Waker::new(move || _ = woken.fetch_add(1, Ordering::AcqRel)))
        };
        let wait_for_it = |check: &UpdateCheck| {
            let started: std::time::Instant = std::time::Instant::now();
            while check.ready().is_none() {
                assert!(started.elapsed() < Duration::from_secs(20), "the new version never waits");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let first: Arc<UpdateCheck> = start(3, false);
        wait_for_it(&first);
        assert_eq!((first.take_news(), first.take_news(), woken.load(Ordering::Acquire) <= 1), (true, false, true));
        assert_eq!(web.asked().len(), 4);
        first.stop();
        assert_eq!(first.ready(), None);

        // It was closed with no press on Update.
        wait_for_it(&start(3, false));
        assert_eq!(web.asked().len(), 4);
        // Updated: it looks once, and at the start after that not at all.
        let is_asked_within = |build: u64, is_now: bool, limit: Duration| {
            let _check: Arc<UpdateCheck> = start(build, is_now);
            let started: std::time::Instant = std::time::Instant::now();
            while web.asked.lock().unwrap().is_empty() && started.elapsed() < limit {
                std::thread::sleep(Duration::from_millis(2));
            }
            web.asked() == ["latest.version.txt"]
        };
        assert!(is_asked_within(7, false, Duration::from_secs(20)));
        assert!(!is_asked_within(7, false, Duration::from_millis(100)));
        assert!(is_asked_within(7, true, Duration::from_secs(20)));
        let _ = std::fs::remove_dir_all(&data);
    }
}
