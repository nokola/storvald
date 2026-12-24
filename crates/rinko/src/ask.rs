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

use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rinko_player::message::{Asked, Panic};
use rustc_hash::FxHashMap;
use serde_json::{Value, json};

use crate::player::secret_word;
use crate::project::Mistake;
use crate::session::{Ask, News};

/// The files of the sessions, in cargo's target folder: `<port>.json`.
///
/// One each, because several projects can have one target folder: the packages
/// of a workspace, and all projects of who sets `CARGO_TARGET_DIR`.
const SESSIONS: &str = "rinko/sessions";

/// The program gets this long for one command. What it does in answer to one
/// takes a few frames.
const TIME_TO_ANSWER: Duration = Duration::from_secs(10);

/// Somebody saves a file and asks at once: the system tells of the save a
/// moment later. The answer is about the saved code.
const TIME_TO_HEAR_OF_A_SAVE: Duration = Duration::from_millis(50);

/// A session says at once that it heard. Another program that has the port of
/// one that crashed does not.
const TIME_TO_HEAR: Duration = Duration::from_secs(2);

const MOST_WAIT_SECS: f32 = 60.0;

/// The most bytes of one line: a long text to type is the longest.
const MOST_BYTES: u64 = 1 << 20;

/// What there is to say to words, and whether what they asked for is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub is_done: bool,
}

// ---- who asks

/// Asks the session that runs `folder`'s project, from `folder` or one above it.
///
/// `words`: as a shell gives them. A comma at the end of one starts the next
/// command.
///
/// Returns why nothing was asked when no session runs there.
pub fn ask(folder: &Path, words: &[String]) -> Result<Answer, String> {
    let written: PathBuf = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let is_status: bool = commands_in(words).iter().any(|command| command == &["status"]);
    let line = |word: &str| json!({ "word": word, "words": words, "folder": written.display().to_string() });
    let folder: PathBuf = whole_path(folder);
    // First without cargo, which takes longer than the answer does.
    for above in folder.ancestors() {
        if let Some(answer) = ask_in(&above.join("target").join(SESSIONS), &folder, is_status, &line)? {
            return Ok(answer);
        }
    }
    let answer: Option<Answer> = match target_folder(&folder) {
        Ok(target) => ask_in(&target.join(SESSIONS), &folder, is_status, &line)?,
        Err(_) => None,
    };
    answer.ok_or_else(|| "Nothing runs live here. Start it with `rinko run`, or with \"Run live\" in Storvald.".to_string())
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
/// say that the project runs live more than once.
fn ask_in(sessions: &Path, folder: &Path, tells_others: bool, line: &dyn Fn(&str) -> Value) -> Result<Option<Answer>, String> {
    while let Some(Session { file, port, word, folder: of }) = nearest(sessions_in(sessions), folder)? {
        let Ok(mut from) = say_to_session(port, &line(&word)) else {
            if fs::remove_file(file).is_err() {
                return Ok(None);
            }
            continue;
        };
        let answer: Value = read_line(&mut from).ok_or("The session ended before it answered.")?;
        let mut text: String = answer["text"].as_str().unwrap_or_default().to_string();
        let runs = |other: &Session| TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, other.port)), TIME_TO_HEAR).is_ok();
        if tells_others && sessions_in(sessions).iter().any(|other| other.port != port && other.folder == of && runs(other)) {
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

/// Sends `line`, and waits until the session says that it heard it.
fn say_to_session(port: u16, line: &Value) -> io::Result<BufReader<TcpStream>> {
    let mut stream: TcpStream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), TIME_TO_HEAR)?;
    stream.set_nodelay(true)?;
    write_line(&mut stream, line)?;
    stream.set_read_timeout(Some(TIME_TO_HEAR))?;
    let mut from: BufReader<TcpStream> = BufReader::new(stream);
    if read_line(&mut from).is_none_or(|heard| heard["heard"] != true) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Its commands may wait.
    from.get_ref().set_read_timeout(None)?;
    Ok(from)
}

/// Where cargo builds the project of `folder`.
fn target_folder(folder: &Path) -> Result<PathBuf, String> {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.args(["metadata", "--no-deps", "--format-version", "1"]).current_dir(folder).stdin(Stdio::null());
    let output = command.output().map_err(|why| format!("cargo did not start: {why}"))?;
    let described: Value = serde_json::from_slice(&output.stdout).map_err(|_| String::from_utf8_lossy(&output.stderr).trim().to_string())?;
    described["target_directory"].as_str().map(PathBuf::from).ok_or_else(|| "cargo names no target folder".to_string())
}

fn write_line(to: &mut TcpStream, line: &Value) -> io::Result<()> {
    to.write_all(format!("{line}\n").as_bytes())
}

fn read_line(from: &mut BufReader<TcpStream>) -> Option<Value> {
    let mut line: String = String::new();
    from.take(MOST_BYTES).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

// ---- who answers

/// Where a session is asked. It closes with this value.
pub struct Door {
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    /// Hands the session something to do.
    tell: Box<dyn Fn(Ask) + Send + Sync>,
}

#[derive(Default)]
struct State {
    status: Status,
    /// Who waits for the answer to an ask, by its number.
    waiting: FxHashMap<u32, Sender<Answer>>,
    /// Those the program was handed.
    at_program: Vec<u32>,
    last_number: u32,
    /// The file that says where the door is, and its port.
    open_at: Option<(PathBuf, u16)>,
    is_closed: bool,
}

impl Door {
    /// Opens a door for the project in `folder`. `tell`: hands the session
    /// something to do.
    ///
    /// Nobody can ask when it can't be opened; the program runs all the same.
    pub fn open(folder: &Path, tell: impl Fn(Ask) + Send + Sync + 'static) -> Door {
        let shared: Arc<Shared> = Arc::new(Shared { state: Mutex::new(State::default()), tell: Box::new(tell) });
        let (opener, folder): (Arc<Shared>, PathBuf) = (shared.clone(), whole_path(folder));
        thread::spawn(move || {
            if let Ok(target) = target_folder(&folder) {
                _ = opener.listen(&target.join(SESSIONS), &folder);
            }
        });
        Door { shared }
    }

    /// `on_news`, and the door hears the news too: `status` tells of them.
    pub fn listening<N: Fn(News) + Send + Sync + Clone + 'static>(&self, on_news: N) -> impl Fn(News) + Send + Sync + Clone + 'static {
        let shared: Arc<Shared> = self.shared.clone();
        move |news: News| {
            shared.state().status.hear(&news);
            on_news(news);
        }
    }

    /// The answer to an ask the session was told (`Ask::ToProgram`,
    /// `Ask::Echo`).
    pub fn answered(&self, number: u32, text: String, is_done: bool) {
        let mut state = self.shared.state();
        state.at_program.retain(|one| *one != number);
        if let Some(to) = state.waiting.remove(&number) {
            _ = to.send(Answer { text, is_done });
        }
    }

    /// The program was handed the ask with this number.
    pub fn is_at_program(&self, number: u32) {
        self.shared.state().at_program.push(number);
    }

    /// The program is gone, with what it was asked. `is_new_one_there`: another
    /// one runs in its place.
    pub fn program_changed(&self, is_new_one_there: bool) {
        let mut state = self.shared.state();
        state.status.runs = is_new_one_there;
        if is_new_one_there {
            (state.status.panic, state.status.ended) = (None, None);
        }
        let text: &str = if is_new_one_there { "The program started again before it answered." } else { "The program ended before it answered." };
        for number in std::mem::take(&mut state.at_program) {
            if let Some(to) = state.waiting.remove(&number) {
                _ = to.send(Answer { text: text.to_string(), is_done: false });
            }
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        let (file, port): (PathBuf, u16) = {
            let mut state = self.shared.state();
            state.is_closed = true;
            // Whoever still waits hears that nobody answers.
            state.waiting.clear();
            let Some(open_at) = state.open_at.take() else { return };
            open_at
        };
        _ = fs::remove_file(&file);
        // Wakes the thread that listens, which then ends.
        _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers whoever asks, until the door closes. `folder`: the project's.
    fn listen(self: Arc<Shared>, sessions: &Path, folder: &Path) -> io::Result<()> {
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port: u16 = listener.local_addr()?.port();
        let word: String = secret_word();
        {
            let mut state = self.state();
            if state.is_closed {
                return Ok(());
            }
            let file: PathBuf = sessions.join(format!("{port}.json"));
            write_for_me(&file, &json!({ "port": port, "word": word, "folder": folder.display().to_string() }).to_string())?;
            state.open_at = Some((file, port));
        }
        for stream in listener.incoming() {
            if self.state().is_closed {
                return Ok(());
            }
            let (own, word): (Arc<Shared>, String) = (self.clone(), word.clone());
            if let Ok(stream) = stream {
                thread::spawn(move || own.serve(stream, &word));
            }
        }
        Ok(())
    }

    fn serve(&self, stream: TcpStream, word: &str) -> io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(TIME_TO_HEAR))?;
        let mut to: TcpStream = stream.try_clone()?;
        let Some(asked) = read_line(&mut BufReader::new(stream)).filter(|asked| asked["word"] == word) else { return Ok(()) };
        write_line(&mut to, &json!({ "heard": true }))?;
        let words: Vec<String> = asked["words"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        let Answer { text, is_done } = self.carry_out(&words, Path::new(asked["folder"].as_str().unwrap_or_default()));
        write_line(&mut to, &json!({ "text": text, "is_done": is_done }))
    }

    /// Does what `words` ask for, one command after the other.
    fn carry_out(&self, words: &[String], folder: &Path) -> Answer {
        let commands: Vec<Vec<String>> = commands_in(words);
        if commands.is_empty() {
            return Answer { text: "Ask for something: `status`, `page`, …".to_string(), is_done: false };
        }
        let mut said: Vec<String> = Vec::new();
        let mut is_done: bool = true;
        thread::sleep(TIME_TO_HEAR_OF_A_SAVE);
        for command in commands {
            let answer: Answer = self.do_one(command, folder);
            said.extend(Some(answer.text).filter(|text| !text.is_empty()));
            is_done = answer.is_done;
            if !is_done {
                break;
            }
        }
        Answer { text: said.join("\n"), is_done }
    }

    fn do_one(&self, command: Vec<String>, folder: &Path) -> Answer {
        let done = |text: String| Answer { text, is_done: true };
        let words: Vec<&str> = command.iter().map(String::as_str).collect();
        if let Some(step) = self.state().status.step.clone() {
            // Its session still opens the project, and hears nothing.
            return Answer { text: format!("The program does not run yet: Rinko {step}."), is_done: words == ["status"] };
        }
        match words.as_slice() {
            ["status"] => {
                // Until the project is read nothing comes in, and it is known.
                if self.state().status.changes_wait.is_none() {
                    self.wait_for_session();
                }
                done(self.state().status.told(folder))
            }
            ["start", "again"] => {
                (self.tell)(Ask::StartAgain);
                self.wait_for_session();
                self.state().status.started_again = None;
                done("Started again.".to_string())
            }
            ["stop"] => {
                (self.tell)(Ask::Stop);
                self.wait_for_session();
                done("Asked the function that runs to stop.".to_string())
            }
            ["wait", seconds] => match seconds.trim_end_matches('s').parse::<f32>().ok().filter(|seconds| (0.0..=MOST_WAIT_SECS).contains(seconds)) {
                Some(seconds) => {
                    thread::sleep(Duration::from_secs_f32(seconds));
                    done(String::new())
                }
                None => Answer { text: format!("`wait {seconds}`: name the seconds, {MOST_WAIT_SECS} at most."), is_done: false },
            },
            _ => self.ask_program(command, folder),
        }
    }

    fn ask_program(&self, words: Vec<String>, folder: &Path) -> Answer {
        let panics_before: usize = self.state().status.panic_count;
        let answer: Answer = self.round_trip(TIME_TO_ANSWER, |number| Ask::ToProgram(Asked { number, words, folder: folder.display().to_string() }));
        let status = &mut self.state().status;
        let mut text: String = answer.text;
        let has_panicked: bool = status.panic_count != panics_before;
        if let Some(panic) = status.panic.as_ref().filter(|_| has_panicked) {
            _ = write!(text, "\n{}", told_panic(panic, folder));
        }
        if let Some(step) = &status.changes_wait {
            _ = match status.is_read {
                true => write!(text, "\nThis is without what changed in `Cargo.toml` or a build script: Rinko {step} for it."),
                false => write!(text, "\nThis is the code of its last run: Rinko {step}, and your changes come after that."),
            };
        }
        // What Rinko can't run stays so, and `status` tells of it.
        if status.is_held || status.failed.is_some() || status.mistakes.iter().any(|mistake| !mistake.is_limit) {
            text.push_str("\nYour last change has a mistake, and is not all in the program: see `status`.");
        }
        // Once: what was done in the program before is gone.
        if let Some(again) = status.started_again.as_mut().filter(|again| !again.is_told) {
            _ = write!(text, "\n{}", again.told());
        }
        Answer { text, is_done: answer.is_done && !has_panicked }
    }

    /// Until the session has done all it was told before, and has taken in what
    /// was saved.
    fn wait_for_session(&self) {
        // A change that reaches far takes the session seconds.
        self.round_trip(Duration::from_secs(60), Ask::Echo);
    }

    /// Tells the session `ask` of the number it gets, and waits for its answer.
    fn round_trip(&self, longest: Duration, ask: impl FnOnce(u32) -> Ask) -> Answer {
        let (to, from) = mpsc::channel();
        let number: u32 = {
            let mut state = self.state();
            state.last_number += 1;
            let number: u32 = state.last_number;
            state.waiting.insert(number, to);
            number
        };
        (self.tell)(ask(number));
        let no_answer = |text: String| Answer { text, is_done: false };
        from.recv_timeout(longest).unwrap_or_else(|why| match why {
            RecvTimeoutError::Timeout => {
                self.state().waiting.remove(&number);
                no_answer(format!("The program did not answer for {} seconds. Either it has no window that answers, or a function of it does not end: `stop` ends that one.", longest.as_secs()))
            }
            RecvTimeoutError::Disconnected => no_answer("The session ended.".to_string()),
        })
    }
}

/// Writes a file no other person on this computer can read.
fn write_for_me(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    // Made anew: an old one keeps the rights it had.
    _ = fs::remove_file(file);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(text.as_bytes())
}

/// The commands in the words a shell gave: a comma at the end of a word, or by
/// itself, ends one. A comma inside a word, or at the end of the last one, is
/// part of it: `type "Milk, eggs"`.
///
/// One word with spaces in it is a line of its own: `"press save, page"`.
/// Quotes in that hold a text together.
fn commands_in(words: &[String]) -> Vec<Vec<String>> {
    if let [line] = words
        && line.contains(char::is_whitespace)
    {
        let words: Vec<(String, bool)> = words_of_line(line);
        return split(words);
    }
    let last: usize = words.len().saturating_sub(1);
    split(words.iter().enumerate().map(|(at, word)| match word.strip_suffix(',') {
        // A text with spaces was quoted: its comma too.
        Some(before) if at < last && !before.contains(char::is_whitespace) => (before.to_string(), true),
        _ => (word.clone(), false),
    }))
}

/// Words, each with whether a command ends behind it.
fn split(words: impl IntoIterator<Item = (String, bool)>) -> Vec<Vec<String>> {
    let mut commands: Vec<Vec<String>> = vec![Vec::new()];
    for (word, is_last) in words {
        if let Some(command) = commands.last_mut().filter(|_| !(word.is_empty() && is_last)) {
            command.push(word);
        }
        if is_last {
            commands.push(Vec::new());
        }
    }
    commands.retain(|command| !command.is_empty());
    commands
}

fn words_of_line(line: &str) -> Vec<(String, bool)> {
    let mut words: Vec<(String, bool)> = Vec::new();
    let mut word: String = String::new();
    let (mut is_quoted, mut has_quotes): (bool, bool) = (false, false);
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        let is_at_end: bool = letters.peek().is_none_or(|next| next.is_whitespace());
        match letter {
            '"' => (is_quoted, has_quotes) = (!is_quoted, true),
            ',' if !is_quoted && is_at_end => {
                words.push((std::mem::take(&mut word), true));
                has_quotes = false;
            }
            letter if letter.is_whitespace() && !is_quoted => {
                if !word.is_empty() || has_quotes {
                    words.push((std::mem::take(&mut word), false));
                }
                has_quotes = false;
            }
            letter => word.push(letter),
        }
    }
    if !word.is_empty() || has_quotes {
        words.push((word, false));
    }
    words
}

// ---- what there is to say of the session

/// Why the program started again, with what it held forgotten.
#[derive(Debug)]
struct StartedAgain {
    /// The types that changed, and why it couldn't keep its values.
    changed: Vec<String>,
    why: String,
    /// The change it started again for is told of next. Otherwise it was told
    /// of before.
    is_change_due: bool,
    /// Whoever asks has heard of it.
    is_told: bool,
}

impl StartedAgain {
    fn told(&mut self) -> String {
        self.is_told = true;
        let names: Vec<String> = self.changed.iter().map(|name| format!("`{name}`")).collect();
        let types: String = if names.is_empty() { String::new() } else { format!("{} changed and ", names.join(", ")) };
        format!("The program started again, because {types}it couldn't keep its values: {}.", self.why)
    }
}

/// What the session's news come to.
#[derive(Debug, Default)]
struct Status {
    /// What it is at while it opens the project.
    step: Option<String>,
    /// What it is at while the program runs already, with the code it had when
    /// it ran last: a change waits until that is done.
    changes_wait: Option<String>,
    /// The project is read. What waits after that waits for its crates.
    is_read: bool,
    runs: bool,
    /// The last program ended, with this code.
    ended: Option<Option<i32>>,
    /// How many functions the last change had, and when it came.
    changed: Option<(usize, Instant)>,
    /// The program started again for the last change.
    started_again: Option<StartedAgain>,
    mistakes: Vec<Mistake>,
    is_held: bool,
    /// What the program said last, until the next change.
    panic: Option<Panic>,
    panic_count: usize,
    failed: Option<String>,
}

impl Status {
    fn hear(&mut self, news: &News) {
        match news {
            News::Step(step) => self.step = Some(step.clone()),
            // Without a step before it, it is the program of last time.
            News::Started { .. } => self.is_read |= self.step.take().is_some(),
            News::ChangesWait(step) => {
                self.is_read |= step.is_none();
                self.changes_wait = step.clone();
            }
            News::Changed { functions, .. } => {
                (self.changed, self.panic, self.failed) = (Some((*functions, Instant::now())), None, None);
                if !self.started_again.as_mut().is_some_and(|again| std::mem::take(&mut again.is_change_due)) {
                    self.started_again = None;
                }
            }
            News::StartsAgain { changed, why } => {
                self.started_again = Some(StartedAgain { changed: changed.clone(), why: why.clone(), is_change_due: !changed.is_empty(), is_told: false });
            }
            News::Mistakes { mistakes, is_held } => (self.mistakes, self.is_held, self.failed) = (mistakes.clone(), *is_held, None),
            News::Panicked(panic) => {
                self.panic_count += 1;
                self.panic = Some(panic.clone());
            }
            News::Ended { code } => self.ended = Some(*code),
            News::Failed(why) => self.failed = Some(why.clone()),
            News::Printed { .. } => {}
        }
    }

    /// In a few lines, for who works in `folder`.
    fn told(&mut self, folder: &Path) -> String {
        let mut out: String = match (self.runs, self.ended) {
            (true, _) => "It runs".to_string(),
            (false, Some(Some(code))) => format!("It ended with {code}. Save a change or ask `start again`"),
            (false, _) => "It crashed. Save a change or ask `start again`".to_string(),
        };
        match self.changed {
            Some((functions, at)) => _ = writeln!(out, ". Last change {} s ago, {functions} functions.", at.elapsed().as_secs()),
            None => out.push_str(". No change since the start.\n"),
        }
        if let Some(again) = &mut self.started_again {
            _ = writeln!(out, "{}", again.told());
        }
        if let Some(step) = &self.changes_wait {
            _ = match self.is_read {
                true => writeln!(out, "`Cargo.toml`, a build script or a crate changed: Rinko {step}. What comes of it is not in the program yet."),
                false => writeln!(out, "It has the code of its last run: Rinko {step}. Your changes come after that."),
            };
        }
        for Mistake { file, line, column, text, is_limit, .. } in &self.mistakes {
            let place: String = if *line == 0 { String::new() } else { format!("{}:{line}:{column}: ", from_folder(file, folder)) };
            let _ = writeln!(out, "{place}{}{text}", if *is_limit { "Rinko can't run " } else { "" });
        }
        if self.is_held {
            out.push_str("Your last change is not in the program: it waits until these are fixed.\n");
        } else if self.mistakes.iter().any(|mistake| mistake.function.is_some()) {
            out.push_str("A function with a mistake runs on as it was.\n");
        } else if !self.mistakes.is_empty() {
            out.push_str("The program runs on as it was before that.\n");
        } else if self.failed.is_none() && self.changes_wait.is_none() {
            out.push_str("No mistakes.\n");
        }
        if let Some(panic) = &self.panic {
            _ = writeln!(out, "{}", told_panic(panic, folder));
        }
        if let Some(why) = &self.failed {
            // A path in it is one of a file in the project, as a rule.
            let in_folder: String = format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR);
            _ = writeln!(out, "Not in the program: {}", why.replace(&in_folder, ""));
        }
        out.truncate(out.trim_end().len());
        out
    }
}

fn told_panic(panic: &Panic, folder: &Path) -> String {
    let mut out: String = format!("It panicked at {}:{}: {}", from_folder(Path::new(&panic.file), folder), panic.line, panic.message);
    for (name, file, line) in panic.calls.iter().take(6) {
        _ = write!(out, "\n  in {name}, {}:{line}", from_folder(Path::new(file), folder));
    }
    out
}

fn from_folder(file: &Path, folder: &Path) -> String {
    let inside: Option<PathBuf> = file.strip_prefix(folder).map(Path::to_path_buf).ok().or_else(|| whole_path(file).strip_prefix(whole_path(folder)).map(Path::to_path_buf).ok());
    inside.unwrap_or_else(|| file.to_path_buf()).display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A comma ends a command where a shell and a person mean it to, and is a
    /// letter of a text that was quoted.
    #[test]
    fn commas_part_commands_and_stay_in_texts() {
        let commands = |words: &[&str]| -> Vec<String> { commands_in(&words.iter().map(|word| word.to_string()).collect::<Vec<String>>()).iter().map(|command| command.join("|")).collect() };
        assert_eq!(commands(&["press", "save,", "wait", "0.5,", "page"]), ["press|save", "wait|0.5", "page"]);
        assert_eq!(commands(&["type", "Milk, eggs,", ",", "press", "120,300"]), ["type|Milk, eggs,", "press|120,300"]);
        assert_eq!(commands(&["type", "Hi,"]), ["type|Hi,"]);
        assert_eq!(commands(&["press save, type \"Milk, eggs\", page"]), ["press|save", "type|Milk, eggs", "page"]);
        assert_eq!(commands(&["press 120,300 , page"]), ["press|120,300", "page"]);
        assert_eq!(commands(&[",", ""]), [""]);
        assert_eq!(commands(&["page"]), ["page"]);
    }

    /// What was done in the program is gone when it starts again: the next
    /// answer says so and why, and the one after it is short again.
    #[test]
    fn one_answer_tells_of_a_new_start() {
        let (to, asks) = mpsc::channel();
        let door: Arc<Door> = Arc::new(Door { shared: Arc::new(Shared { state: Mutex::default(), tell: Box::new(move |ask| _ = to.send(ask)) }) });
        let program: Arc<Door> = door.clone();
        thread::spawn(move || {
            for ask in asks {
                if let Ask::ToProgram(Asked { number, .. }) = ask {
                    program.answered(number, "Pressed.".to_string(), true);
                }
            }
        });
        let ask = || door.shared.carry_out(&["press save".to_string()], Path::new("")).text;
        let hear = door.listening(|_| {});
        let change = || News::Changed { functions: 1, milliseconds: 3.0 };
        let starts_again = |changed: &[&str]| News::StartsAgain { changed: changed.iter().map(ToString::to_string).collect(), why: "`Instant` has no `Default`".to_string() };

        hear(starts_again(&["app::Game"]));
        hear(change());
        assert_eq!([ask(), ask()], ["Pressed.\nThe program started again, because `app::Game` changed and it couldn't keep its values: `Instant` has no `Default`.", "Pressed."]);
        // The values were lost after the change was told of.
        hear(change());
        hear(starts_again(&[]));
        let told = || door.shared.state().status.told(Path::new(""));
        assert!(told().contains("\nThe program started again, because it couldn't keep its values: "), "{}", told());
        assert_eq!(ask(), "Pressed.", "told already");
        hear(change());
        assert!(!told().contains("started again"), "{}", told());
    }

    /// The code of before the last save is not taken for the new one.
    #[test]
    fn a_change_that_waits_is_told_of() {
        let mut status = Status { runs: true, changes_wait: Some("reads the source".to_string()), ..Status::default() };
        assert_eq!(status.told(Path::new("")), "It runs. No change since the start.\nIt has the code of its last run: Rinko reads the source. Your changes come after that.");
        status.hear(&News::ChangesWait(None));
        assert_eq!(status.told(Path::new("")), "It runs. No change since the start.\nNo mistakes.");
        status.hear(&News::ChangesWait(Some("asks cargo".into())));
        assert!(status.told(Path::new("")).contains("a crate changed: Rinko asks cargo. What comes of it is not in the program yet."));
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
