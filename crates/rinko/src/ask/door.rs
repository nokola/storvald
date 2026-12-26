//! Where a session is asked: takes the words in, does what Rinko knows itself,
//! and hands all others to the program.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rinko_player::message::Asked;
use rustc_hash::FxHashMap;
use serde_json::{Value, json};

use super::status::{Status, told_panic};
use super::words::commands_in;
use super::{Answer, SESSIONS, TIME_TO_HEAR, living, read_line, sessions_in, target_folder, whole_path, write_line};
use crate::player::secret_word;
use crate::project::MistakeKind;
use crate::session::{AnyAsk, News};

/// The program gets this long for one command. What it does in answer to one
/// takes a few frames.
const TIME_TO_ANSWER: Duration = Duration::from_secs(10);

/// Somebody saves a file and asks at once: the system tells of the save a
/// moment later. The answer is about the saved code.
const TIME_TO_HEAR_OF_A_SAVE: Duration = Duration::from_millis(50);

const MOST_WAIT_SECS: f32 = 60.0;

/// Where a session is asked. It closes with this value.
pub struct Door {
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    /// Hands the session something to do.
    tell: Box<dyn Fn(AnyAsk) + Send + Sync>,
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
    pub fn open(folder: &Path, tell: impl Fn(AnyAsk) + Send + Sync + 'static) -> Door {
        let shared: Arc<Shared> = Arc::new(Shared { state: Mutex::new(State::default()), tell: Box::new(tell) });
        let (opener, folder): (Arc<Shared>, PathBuf) = (shared.clone(), whole_path(folder));
        thread::spawn(move || {
            if let Some(target) = target_folder(&folder) {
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

    /// The program runs as cargo builds it: no save changes it.
    pub fn runs_as_built(&self) {
        self.shared.state().status.runs_as_built = true;
    }

    /// The answer to an ask the session was told (`AnyAsk::ToProgram`,
    /// `AnyAsk::Echo`).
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
        let sessions: PathBuf = sessions.to_path_buf();
        thread::spawn(move || living(sessions_in(&sessions)));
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
        let Some(asked) = read_line(&mut BufReader::new(&stream)).ok().filter(|asked| asked["word"] == word) else { return Ok(()) };
        write_line(&stream, &json!({ "heard": true }))?;
        let words: Vec<String> = asked["words"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        let Answer { text, is_done } = self.carry_out(&words, Path::new(asked["folder"].as_str().unwrap_or_default()));
        write_line(&stream, &json!({ "text": text, "is_done": is_done }))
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
            return Answer { text: format!("The program does not run yet: Rinko is {step}."), is_done: words == ["status"] };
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
                (self.tell)(AnyAsk::StartAgain);
                self.wait_for_session();
                self.state().status.started_again = None;
                done("Started again.".to_string())
            }
            ["stop"] => {
                (self.tell)(AnyAsk::Stop);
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
        let answer: Answer = self.round_trip(TIME_TO_ANSWER, |number| AnyAsk::ToProgram(Asked { number, words, folder: folder.display().to_string() }));
        let status = &mut self.state().status;
        let mut text: String = answer.text;
        let has_panicked: bool = status.panic_count != panics_before;
        if let Some(panic) = status.panic.as_ref().filter(|_| has_panicked) {
            _ = write!(text, "\n{}", told_panic(panic, folder));
        }
        if let Some(step) = &status.changes_wait {
            _ = match status.is_read {
                true => write!(text, "\nThis is without your last change: Rinko is {step} first."),
                false => write!(text, "\nThis is the code of its last run: Rinko is {step}, and your changes come after that."),
            };
        }
        // What Rinko can't run stays so, and `status` tells of it.
        if status.is_held || status.failed.is_some() || status.mistakes.iter().any(|mistake| mistake.kind == MistakeKind::Waits) {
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
        self.round_trip(Duration::from_secs(60), AnyAsk::Echo);
    }

    /// Tells the session `ask` of the number it gets, and waits for its answer.
    fn round_trip(&self, longest: Duration, ask: impl FnOnce(u32) -> AnyAsk) -> Answer {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a person who opened the folder over a project hears that nothing
    /// runs there.
    #[test]
    fn a_project_is_asked_from_the_folder_over_it() {
        let over: PathBuf = std::env::temp_dir().join(format!("rinko-over-{}", std::process::id()));
        for (file, text) in [("app/Cargo.toml", "[package]\nname = \"app\"\n"), ("app/src/main.rs", "fn main() {}\n"), ("web/index.html", "")] {
            fs::create_dir_all(over.join(file).parent().unwrap()).unwrap();
            fs::write(over.join(file), text).unwrap();
        }
        let ask = |folder: &str| super::super::ask(&over.join(folder), &["wait".to_string(), "0".to_string()]);
        let door: Door = Door::open(&over.join("app"), |_| {});
        let started = std::time::Instant::now();
        while ask("app").is_err() {
            assert!(started.elapsed() < Duration::from_secs(60), "{:?}", ask("app"));
            thread::sleep(Duration::from_millis(20));
        }
        assert!(ask("").is_ok(), "{:?}", ask(""));
        assert!(ask("web").is_err(), "that is another part of the app");
        drop(door);
        fs::remove_dir_all(&over).unwrap();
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
                if let AnyAsk::ToProgram(Asked { number, .. }) = ask {
                    program.answered(number, "Pressed.".to_string(), true);
                }
            }
        });
        let ask = || door.shared.carry_out(&["press save".to_string()], Path::new("")).text;
        let hear = door.listening(|_| {});
        let change = || News::Changed { functions: 1, milliseconds: 3.0 };
        let starts_again = |changed: &[&str], why: &str| News::StartsAgain { changed: changed.iter().map(ToString::to_string).collect(), why: why.to_string() };

        hear(starts_again(&["app::Game"], "`Instant` has no `Default`"));
        hear(change());
        assert_eq!([ask(), ask()], ["Pressed.\nThe program started again, because `app::Game` changed and Rinko couldn't keep the program's values: `Instant` has no `Default`.", "Pressed."]);
        // The values were lost after the change was told of.
        hear(change());
        hear(starts_again(&[], "your code changed since the last run"));
        let told = || door.shared.state().status.told(Path::new(""));
        assert!(told().contains("\nThe program started again, because your code changed since the last run."), "{}", told());
        assert_eq!(ask(), "Pressed.", "told already");
        hear(change());
        assert!(!told().contains("started again"), "{}", told());
    }
}
