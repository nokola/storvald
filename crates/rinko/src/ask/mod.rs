//! `rinko ask`: words for the program that runs live in a folder, and their
//! answer.
//!
//! - The session that runs there opens a door (`Door`): it listens on this
//!   computer alone, and writes its port, a secret word and its project's folder
//!   into a file in `target/rinko/sessions`.
//! - `ask` finds the file of the project it is asked in, says the word and the
//!   asker's words, and waits for the answer. Each side sends one line of JSON.
//! - The door does what Rinko knows itself: `status`, `start again`, `stop`,
//!   `wait`. Any other words go to the program, whose library knows them
//!   (`turbodot::live`).
//! - Several commands come with commas between: one after the other, up to the
//!   first that can't be done.
//!
//! Here is who asks, and what both sides say to each other. `door` is who
//! answers, `status` what there is to say of the session, and `words` what a
//! shell gave.

mod door;
mod status;
mod words;

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::tools;

pub(crate) use door::Door;

/// The files of the sessions, in cargo's target folder: `<port>.json`.
///
/// One each, because several projects can have one target folder: the packages
/// of a workspace, and all projects of who sets `CARGO_TARGET_DIR`.
const SESSIONS: &str = "rinko/sessions";

/// For who listens it takes no time. Windows tries for seconds where nobody does.
const TIME_TO_CONNECT: Duration = Duration::from_secs(2);

/// A session says at once that it heard, and some seconds later while cargo builds
/// on all cores.
const TIME_TO_HEAR: Duration = Duration::from_secs(10);

/// The most bytes of one line: a long text to type is the longest.
const MOST_BYTES: u64 = 1 << 20;

/// What there is to say to words, and whether what they asked for is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub is_done: bool,
}

/// Asks the session that runs `folder`'s project, from `folder` or one above it.
///
/// `words`: as a shell gives them. A comma at the end of one starts the next
/// command.
///
/// Returns why nothing was asked when no session runs there.
pub fn ask(folder: &Path, words: &[String]) -> Result<Answer, String> {
    let written: PathBuf = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let is_status: bool = words::commands_in(words).iter().any(|command| command == &["status"]);
    let line = |word: &str| json!({ "word": word, "words": words, "folder": written.display().to_string() });
    let folder: PathBuf = whole_path(folder);
    // First without cargo, which takes longer than the answer does.
    for above in folder.ancestors() {
        if let Some(answer) = ask_in(&above.join("target").join(SESSIONS), &folder, is_status, &line, TIME_TO_HEAR)? {
            return Ok(answer);
        }
    }
    let is_in_project: bool = folder.ancestors().any(|above| above.join("Cargo.toml").is_file());
    let projects: Vec<PathBuf> = if is_in_project { vec![folder.clone()] } else { projects_below(&folder) };
    let as_usual = projects.iter().filter(|_| !is_in_project).map(|project| project.join("target"));
    for target in as_usual.chain(projects.iter().filter_map(|project| target_folder(project))) {
        if let Some(answer) = ask_in(&target.join(SESSIONS), &folder, is_status, &line, TIME_TO_HEAR)? {
            return Ok(answer);
        }
    }
    Err("Nothing runs live here. Start it with `rinko run`, or press Run in Storvald's \"Run live\" tab.".to_string())
}

/// The projects one folder down: the Rust of an app can lie beside its other
/// parts, and Storvald runs it from the folder above.
fn projects_below(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut found: Vec<PathBuf> = entries.filter(|path| path.join("Cargo.toml").is_file()).collect();
    found.sort();
    found
}

/// From the disk's root, and the same for each way to write it: `d:\Games` and
/// `D:\games` are one folder on Windows.
fn whole_path(folder: &Path) -> PathBuf {
    folder.canonicalize().or_else(|_| std::path::absolute(folder)).unwrap_or_else(|_| folder.to_path_buf())
}

/// What a session's file says.
#[derive(Clone, Debug, PartialEq)]
struct Session {
    file: PathBuf,
    port: u16,
    word: String,
    /// Its project's.
    folder: PathBuf,
}

/// Asks the session for `folder` among those with a file in `sessions`. `None`:
/// there is none. The file of one that crashed is deleted.
///
/// `line`: what is said to it, with its secret word. `tells_others`: whether to
/// say that the project runs live more than once. `time_to_hear`: `TIME_TO_HEAR`,
/// or less in a test.
fn ask_in(sessions: &Path, folder: &Path, tells_others: bool, line: &dyn Fn(&str) -> Value, time_to_hear: Duration) -> Result<Option<Answer>, String> {
    let mut all: Vec<Session> = sessions_in(sessions);
    while let Some(Session { file, port, word, folder: of }) = nearest(all, folder)? {
        let mut from: BufReader<TcpStream> = match say_to_session(port, &line(&word), time_to_hear) {
            Ok(from) => from,
            // The file stays: without it nobody could ask that session again.
            Err(Unheard::Slow) => return Err(format!("Rinko has not answered for {} seconds. Ask again. If nothing runs live here, delete `{}`.", time_to_hear.as_secs(), file.display())),
            Err(Unheard::Gone) if fs::remove_file(file).is_ok() => {
                all = living(sessions_in(sessions));
                continue;
            }
            Err(Unheard::Gone) => return Ok(None),
        };
        let answer: Value = read_line(&mut from).map_err(|_| "The session ended before it answered.")?;
        let mut text: String = answer["text"].as_str().unwrap_or_default().to_string();
        if tells_others && living(sessions_in(sessions)).iter().any(|other| other.port != port && other.folder == of) {
            text.push_str("\nThis project runs live more than once: this is the one that was started last.");
        }
        return Ok(Some(Answer { text, is_done: answer["is_done"] == true }));
    }
    Ok(None)
}

/// The one that started last comes last.
fn sessions_in(folder: &Path) -> Vec<Session> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut files: Vec<PathBuf> = files.collect();
    files.sort_by_cached_key(|file| file.metadata().and_then(|about| about.modified()).ok());
    files.into_iter().filter_map(|file| session_of(&fs::read_to_string(&file).ok()?, file)).collect()
}

/// Those that somebody still listens for. The file of each other one is deleted: its
/// session crashed, or was ended with its computer.
///
/// All at once, because Windows takes `TIME_TO_CONNECT` for each of them, and there can
/// be dozens.
fn living(sessions: Vec<Session>) -> Vec<Session> {
    let find = |session: Session| match connect(session.port) {
        Ok(_) => Some(session),
        Err(_) => {
            // An error: another one deletes it.
            _ = fs::remove_file(&session.file);
            None
        }
    };
    thread::scope(|scope| {
        let found: Vec<_> = sessions.into_iter().map(|session| scope.spawn(move || find(session))).collect();
        found.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
    })
}

fn session_of(text: &str, file: PathBuf) -> Option<Session> {
    let said: Value = serde_json::from_str(text).ok()?;
    Some(Session { file, port: said["port"].as_u64()? as u16, word: said["word"].as_str()?.to_string(), folder: said["folder"].as_str()?.into() })
}

/// The session of the project that `folder` is in, else the only one of a
/// project in `folder`: a workspace's, with one of its programs running. Of two
/// for one project, the later one in `sessions`.
fn nearest(mut sessions: Vec<Session>, folder: &Path) -> Result<Option<Session>, String> {
    let folders: Vec<PathBuf> = sessions.iter().map(|session| session.folder.clone()).collect();
    let mut at: usize = 0;
    sessions.retain(|session| {
        at += 1;
        !folders[at..].contains(&session.folder)
    });
    let (around, inside): (Vec<Session>, Vec<Session>) = sessions.into_iter().filter(|session| folder.starts_with(&session.folder) || session.folder.starts_with(folder)).partition(|session| folder.starts_with(&session.folder));
    let inside_names = |inside: &[Session]| inside.iter().map(|session| format!("`{}`", from_folder(&session.folder, folder))).collect::<Vec<String>>().join(", ");
    match (around.into_iter().max_by_key(|session| session.folder.components().count()), inside.as_slice()) {
        (Some(session), _) => Ok(Some(session)),
        (None, []) => Ok(None),
        (None, [one]) => Ok(Some(one.clone())),
        (None, several) => Err(format!("Several programs run live here. Ask in the folder of one: {}.", inside_names(several))),
    }
}

/// Why a session did not say that it heard.
#[derive(Debug, PartialEq)]
enum Unheard {
    /// Nobody listens at its port, or another program has that now.
    Gone,
    /// Somebody listens, and has said nothing yet.
    Slow,
}

/// Sends `line`, and waits until the session says that it heard it.
fn say_to_session(port: u16, line: &Value, time_to_hear: Duration) -> Result<BufReader<TcpStream>, Unheard> {
    let say = || -> io::Result<BufReader<TcpStream>> {
        let stream: TcpStream = connect(port)?;
        stream.set_nodelay(true)?;
        write_line(&stream, line)?;
        stream.set_read_timeout(Some(time_to_hear))?;
        Ok(BufReader::new(stream))
    };
    let mut from: BufReader<TcpStream> = say().map_err(|_| Unheard::Gone)?;
    match read_line(&mut from) {
        Ok(heard) if heard["heard"] == true => {}
        Err(why) if matches!(why.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Err(Unheard::Slow),
        _ => return Err(Unheard::Gone),
    }
    // Its commands may wait.
    from.get_ref().set_read_timeout(None).map_err(|_| Unheard::Gone)?;
    Ok(from)
}

fn connect(port: u16) -> io::Result<TcpStream> {
    TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), TIME_TO_CONNECT)
}

/// Where cargo builds the project of `folder`. `None`: there is no project, or a
/// `Cargo.toml` of it is broken.
fn target_folder(folder: &Path) -> Option<PathBuf> {
    // Also while cargo can't read the project: that is when someone asks.
    if let Some(set) = std::env::var_os("CARGO_TARGET_DIR") {
        return Some(folder.join(set));
    }
    let output = tools::run(tools::cargo("metadata", folder).args(["--no-deps", "--format-version", "1"])).ok()?;
    let described: Value = serde_json::from_slice(&output.stdout).ok()?;
    described["target_directory"].as_str().map(PathBuf::from)
}

fn write_line(mut to: &TcpStream, line: &Value) -> io::Result<()> {
    to.write_all(format!("{line}\n").as_bytes())
}

fn read_line(from: &mut impl BufRead) -> io::Result<Value> {
    let mut line: String = String::new();
    from.take(MOST_BYTES).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

/// The path from `folder`, with `/`.
fn from_folder(file: &Path, folder: &Path) -> String {
    let inside: Option<PathBuf> = file.strip_prefix(folder).map(Path::to_path_buf).ok().or_else(|| whole_path(file).strip_prefix(whole_path(folder)).map(Path::to_path_buf).ok());
    inside.unwrap_or_else(|| file.to_path_buf()).display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;

    /// Red when a slow answer leaves a session that nobody can ask any more.
    #[test]
    fn a_slow_session_can_be_asked_again() {
        let sessions: PathBuf = std::env::temp_dir().join(format!("rinko-slow-session-{}", std::process::id()));
        fs::create_dir_all(&sessions).unwrap();
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port: u16 = listener.local_addr().unwrap().port();
        let file: PathBuf = sessions.join(format!("{port}.json"));
        fs::write(&file, json!({ "port": port, "word": "", "folder": "/game" }).to_string()).unwrap();
        let ask = || ask_in(&sessions, Path::new("/game"), false, &|_| json!({}), Duration::from_millis(50));

        let said: String = ask().unwrap_err();
        assert!(said.contains("Ask again.") && file.exists(), "{said}");
        drop(listener);
        assert_eq!(ask(), Ok(None));
        assert!(!file.exists(), "nobody is there");
        fs::remove_dir_all(&sessions).unwrap();
    }

    /// Red when an ask tries one crashed session after the other, which takes Windows a
    /// minute for thirty, or leaves their files for the next ask.
    #[test]
    fn crashed_sessions_hold_nobody_up() {
        let sessions: PathBuf = std::env::temp_dir().join(format!("rinko-crashed-sessions-{}", std::process::id()));
        fs::create_dir_all(&sessions).unwrap();
        let listeners: Vec<TcpListener> = (0..30).map(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()).collect();
        for listener in &listeners {
            let port: u16 = listener.local_addr().unwrap().port();
            fs::write(sessions.join(format!("{port}.json")), json!({ "port": port, "word": "", "folder": "/game" }).to_string()).unwrap();
        }
        assert_eq!(living(sessions_in(&sessions)).len(), 30);
        drop(listeners);
        let started: Instant = Instant::now();
        assert_eq!(ask_in(&sessions, Path::new("/game"), true, &|_| json!({}), TIME_TO_HEAR), Ok(None));
        assert!(started.elapsed() < TIME_TO_CONNECT * 5, "{:?}", started.elapsed());
        assert_eq!(sessions_in(&sessions), []);
        fs::remove_dir_all(&sessions).unwrap();
    }

    /// The projects of one target folder are told apart by their folders.
    #[test]
    fn an_ask_goes_to_the_project_it_is_asked_in() {
        let sessions = || ["/w", "/w/game", "/w/tool", "/other"].map(|folder| Session { file: "x".into(), port: 1, word: String::new(), folder: folder.into() });
        let asked_in = |sessions: Vec<Session>, folder: &str| nearest(sessions, Path::new(folder)).map(|found| found.map(|session| session.folder));
        assert_eq!(asked_in(sessions().into(), "/w/game/src"), Ok(Some("/w/game".into())));
        assert_eq!(asked_in(sessions().into(), "/w/docs"), Ok(Some("/w".into())));
        assert_eq!(asked_in(sessions().into(), "/elsewhere"), Ok(None));
        assert_eq!(asked_in(sessions()[1..2].into(), "/w"), Ok(Some("/w/game".into())));
        // One that runs twice: the later one.
        let twice = [1, 2].map(|port| Session { port, ..sessions()[1].clone() });
        assert_eq!(nearest(twice.into(), Path::new("/w")).unwrap().unwrap().port, 2);
        let twice = [1, 2].map(|port| Session { port, ..sessions()[1].clone() });
        assert_eq!(nearest(twice.into(), Path::new("/w/game")).unwrap().unwrap().port, 2);
        assert_eq!(asked_in(sessions()[1..].into(), "/w").unwrap_err(), "Several programs run live here. Ask in the folder of one: `game`, `tool`.");
    }
}
