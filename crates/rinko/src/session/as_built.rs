//! `rinko run --no-reload`: the project's program as cargo builds it, which no
//! save changes. For a program that Rinko can't run live.
//!
//! Nothing here reads the project's source, so what stops a live start does not
//! stop this one. A program that runs Rinko hears the same news from it, with
//! rustc's mistakes in the place of rust-analyzer's.

use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use rinko_talk::run::Answer;
use rinko_talk::{BUILDS_THE_CRATES, Mistake};
use serde_json::Value;

use super::printed::Printed;
use super::{AnyAsk, Ask, News, Settings, TIME_TO_SAVE, news_of};
use crate::ask::Door;
use crate::children::{self, Family};
use crate::player;
use crate::project::{CargoNews, Opening, mistakes_of_cargo};
use crate::tools;

/// What `cargo run` ends with when there is a mistake, and a program that
/// panicked.
const NOT_BUILT: i32 = 101;

/// What the program says when it is asked something.
const ANSWERS_NOTHING: &str = "The program runs without hot reload, and answers nothing.";

enum Event {
    Ask(AnyAsk),
    /// The build is over, with these mistakes. An error: cargo did not start.
    Built(Result<Vec<Mistake>, String>),
    /// The program with this number is over. `None`: nobody knows how.
    Ended(u32, Option<ExitStatus>),
}

/// Builds the program and runs it until it ends, or `asks` says `Quit`. Returns
/// its exit code.
///
/// Ends too when the program can't be built, once it told why: nothing but a
/// person can have it tried again.
///
/// Gotcha: after a `Quit` in the middle of a build, the build goes on. It ends
/// with this process, if `children::hold` was called.
pub(super) fn run(settings: &Settings, asks: Option<Receiver<Ask>>, on_news: impl Fn(News) + Send + Sync + Clone + 'static) -> Result<i32, String> {
    if !settings.reads_output {
        // For a person in a terminal it is the same.
        let mut cargo: Command = cargo(settings, "run");
        let status = cargo.arg("--").args(&settings.program_args).status().map_err(|why| format!("can't start cargo: {why}"))?;
        return Ok(status.code().unwrap_or(NOT_BUILT));
    }
    let (events, waiting) = mpsc::channel();
    let to_run: Sender<Event> = events.clone();
    let door = Door::open(&settings.options.folder, move |ask| _ = to_run.send(Event::Ask(ask)));
    door.runs_as_built();
    let on_news = door.listening(on_news);
    if let Some(asks) = asks {
        let events: Sender<Event> = events.clone();
        std::thread::spawn(move || asks.into_iter().all(|ask| events.send(Event::Ask(ask.into())).is_ok()));
    }
    let mut run = Run { settings, events, on_news, door, program: None, count: 0, ends_until: None, build_began: None, is_outdated: false };
    run.build();
    let ended: Result<i32, String> = loop {
        let event: Option<Event> = match run.ends_until {
            None => waiting.recv().ok(),
            Some(until) => waiting.recv_timeout(until.saturating_duration_since(Instant::now())).ok(),
        };
        match event.map(|event| run.hear(event)) {
            Some(Ok(None)) => {}
            Some(Ok(Some(code))) => break Ok(code),
            Some(Err(why)) => break Err(why),
            None => run.insist_on_end(),
        }
    };
    if run.build_began.is_none() {
        children::let_go();
    }
    ended
}

fn cargo(settings: &Settings, name: &str) -> Command {
    let options = &settings.options;
    let mut cargo: Command = tools::cargo(name, &options.folder);
    cargo.args(&options.cargo_args);
    if let Some(program) = &options.program {
        cargo.args(["--bin", program]);
    }
    if !options.features.is_empty() {
        cargo.args(["--features", &options.features.join(",")]);
    }
    cargo
}

struct Run<'a, N> {
    settings: &'a Settings,
    events: Sender<Event>,
    on_news: N,
    /// Where `rinko ask` comes in.
    door: Door,
    program: Option<Program>,
    /// How many programs were started: the number of the last one.
    count: u32,
    /// The program is to end by itself until then, and starts again after that.
    ends_until: Option<Instant>,
    /// `None`: nothing is built now.
    build_began: Option<Instant>,
    /// The person asked for a start since the build began, and may have saved
    /// before: it is built once more.
    is_outdated: bool,
}

impl<N: Fn(News) + Send + Sync + Clone + 'static> Run<'_, N> {
    fn build(&mut self) {
        (self.on_news)(News::Step(BUILDS_THE_CRATES.to_string()));
        (self.build_began, self.is_outdated) = (Some(Instant::now()), false);
        let (folder, events, on_news): (PathBuf, Sender<Event>, N) = (self.settings.options.folder.clone(), self.events.clone(), self.on_news.clone());
        let mut cargo: Command = cargo(self.settings, "build");
        cargo.arg("--message-format=json");
        std::thread::spawn(move || {
            let tell = |news: CargoNews<'_>| on_news(news_of(Opening::Cargo(news), false));
            let built = tools::run_telling(&mut cargo, &tell).map(|output| mistakes_in(&output, &folder));
            _ = events.send(Event::Built(built));
        });
    }

    /// Returns the exit code when everything is over.
    fn hear(&mut self, event: Event) -> Result<Option<i32>, String> {
        match event {
            Event::Built(_) if self.is_outdated => self.build(),
            Event::Built(built) => {
                let began: Option<Instant> = self.build_began.take();
                let mistakes: Vec<Mistake> = built?;
                if !mistakes.is_empty() {
                    (self.on_news)(News::Mistakes { mistakes, is_held: false });
                    return Ok(Some(NOT_BUILT));
                }
                self.count += 1;
                self.program = Some(self.start(began.unwrap_or_else(Instant::now)).map_err(|why| format!("can't start cargo: {why}"))?);
                self.door.program_changed(true);
            }
            Event::Ended(number, status) if number == self.count && let Some(program) = self.program.take() => {
                self.door.program_changed(false);
                if self.ends_until.take().is_some() {
                    self.build();
                    return Ok(None);
                }
                program.printed.wait_for_rest();
                (self.on_news)(News::Ended { code: status.and_then(player::code_of).filter(|code| *code != NOT_BUILT) });
                if !self.settings.outlives_program {
                    return Ok(Some(status.and_then(|status| status.code()).unwrap_or(NOT_BUILT)));
                }
            }
            Event::Ended(..) => {}
            // It ends first, because Windows lets nobody write over a program that
            // runs. Who shows it told it to, and it saves what its user made.
            Event::Ask(AnyAsk::StartAgain) => match (&self.program, self.build_began) {
                (Some(program), _) => {
                    program.printed.stop();
                    self.ends_until = Some(Instant::now() + TIME_TO_SAVE);
                }
                (None, Some(_)) => self.is_outdated = true,
                (None, None) => self.build(),
            },
            Event::Ask(AnyAsk::Stop) => {
                if let Some(program) = &self.program {
                    program.kill();
                }
            }
            Event::Ask(AnyAsk::Quit) => {
                if let Some(program) = self.program.take() {
                    program.end_within(TIME_TO_SAVE);
                }
                return Ok(Some(0));
            }
            Event::Ask(AnyAsk::Question(asked)) => (self.on_news)(News::Answered(Answer { number: asked.number, text: ANSWERS_NOTHING.to_string(), is_done: false })),
            Event::Ask(AnyAsk::ToProgram(asked)) => self.door.answered(asked.number, ANSWERS_NOTHING.to_string(), false),
            Event::Ask(AnyAsk::Echo(number)) => self.door.answered(number, String::new(), true),
            Event::Ask(AnyAsk::SetText { .. } | AnyAsk::ForgetText { .. }) => {}
        }
        Ok(None)
    }

    /// `began`: when the build did.
    fn start(&self, began: Instant) -> io::Result<Program> {
        let mut cargo: Command = cargo(self.settings, "run");
        // `ProgramErrors` reads what it says.
        cargo.args(["--config", "term.quiet=false", "--color=never", "--"]).args(&self.settings.program_args);
        // The build told of the mistakes. What rustc warns of comes back at each
        // start, among what the program prints.
        cargo.env("CARGO_BUILD_WARNINGS", "allow");
        cargo.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let (mut child, family) = Family::start(&mut cargo)?;
        let mut printed = Printed::new();
        // Two threads read what cargo says and what the program prints, and its
        // first line can be read before cargo's word that it starts.
        let (on_news, is_heard, once) = (self.on_news.clone(), printed.is_heard(), Once::new());
        let starts = Arc::new(move || once.call_once(|| if is_heard() { on_news(News::Started { seconds: began.elapsed().as_secs_f32() }) }));
        let (on_news, has_started) = (self.on_news.clone(), starts.clone());
        printed.read(child.stdout.take(), false, move |news| {
            has_started();
            on_news(news);
        });
        let errors = child.stderr.take().map(|from| ProgramErrors { from: BufReader::new(from), waiting: Vec::new(), starts: Some(move || starts()) });
        printed.read(errors, true, self.on_news.clone());
        let program = Program { child: Arc::new(Mutex::new(child)), family, printed };
        let (number, events, child): (u32, Sender<Event>, Arc<Mutex<Child>>) = (self.count, self.events.clone(), program.child.clone());
        std::thread::spawn(move || {
            let status: Option<ExitStatus> = loop {
                match child.lock().unwrap().try_wait() {
                    Ok(None) => {}
                    Ok(Some(status)) => break Some(status),
                    Err(_) => break None,
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            _ = events.send(Event::Ended(number, status));
        });
        Ok(program)
    }

    /// The program did not end by itself in time.
    fn insist_on_end(&mut self) {
        self.program.iter().for_each(Program::kill);
        self.ends_until = Some(Instant::now() + TIME_TO_SAVE);
    }
}

/// The program, in the cargo that started it.
struct Program {
    /// Shared with the thread that waits for its end.
    child: Arc<Mutex<Child>>,
    family: Family,
    printed: Printed,
}

impl Program {
    fn runs(&self) -> bool {
        matches!(self.child.lock().unwrap().try_wait(), Ok(None))
    }

    fn kill(&self) {
        self.family.end();
        _ = self.child.lock().unwrap().kill();
    }

    /// Ends the program, unless it does so by itself within `longest`.
    fn end_within(self, longest: Duration) {
        self.printed.stop();
        let asked: Instant = Instant::now();
        while self.runs() && asked.elapsed() < longest {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.kill();
    }
}

/// What a program writes as errors, out of what the `cargo run` around it does.
///
/// Needed to know when the program starts: cargo looks through a large project
/// for seconds before that.
struct ProgramErrors<S> {
    from: BufReader<ChildStderr>,
    /// What was read and is not handed on yet.
    waiting: Vec<u8>,
    /// Called as the program starts. `None`: it has.
    starts: Option<S>,
}

impl<S: FnOnce()> Read for ProgramErrors<S> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        while self.waiting.is_empty() {
            let mut line: Vec<u8> = Vec::new();
            if self.from.read_until(b'\n', &mut line)? == 0 {
                return Ok(0);
            }
            let is_cargos: bool = match String::from_utf8_lossy(&line).trim_start() {
                line if line.starts_with("Running `") && self.starts.is_some() => {
                    self.starts.take().into_iter().for_each(|starts| starts());
                    true
                }
                line if self.starts.is_some() => ["Blocking ", "Compiling ", "Finished "].iter().any(|start| line.starts_with(start)),
                // The last word of a cargo whose program did not end well.
                line => line.starts_with("error: process didn't exit successfully: `"),
            };
            if !is_cargos {
                self.waiting = line;
            }
        }
        let count: usize = self.waiting.len().min(to.len());
        to[..count].copy_from_slice(&self.waiting[..count]);
        self.waiting.drain(..count);
        Ok(count)
    }
}

/// What is wrong, by what a cargo said that has ended. None: it has built
/// everything.
fn mistakes_in(output: &Output, folder: &Path) -> Vec<Mistake> {
    if output.status.success() {
        return Vec::new();
    }
    let said: String = String::from_utf8_lossy(&output.stdout).into_owned();
    let mistakes: Vec<Mistake> = tools::messages(&said).filter_map(|message| mistake_of(&message)).collect();
    // A build script, the linker, or cargo itself.
    if mistakes.is_empty() { mistakes_of_cargo(&String::from_utf8_lossy(&output.stderr), folder, &folder.join("Cargo.toml")) } else { mistakes }
}

/// The mistake in a message of cargo's. `None`: it is a warning, or only counts
/// the mistakes.
fn mistake_of(message: &Value) -> Option<Mistake> {
    let said: &Value = &message["message"];
    let is_mistake: bool = message["reason"] == "compiler-message" && said["level"].as_str()?.starts_with("error");
    let text: &str = said["message"].as_str().filter(|_| is_mistake)?;
    let manifest: &Path = Path::new(message["manifest_path"].as_str()?);
    let Some(span) = said["spans"].as_array()?.iter().find(|span| span["is_primary"] == true) else {
        return (!text.starts_with("aborting due to")).then(|| Mistake::of_file(manifest, text.to_string()));
    };
    let (file, span): (PathBuf, &Value) = place_of(span, manifest)?;
    let number = |name: &str| span[name].as_u64().map_or(1, |number| number as u32);
    let text: String = match span["label"].as_str() {
        Some(label) if !text.contains(label) => format!("{text}: {label}"),
        _ => text.to_string(),
    };
    Some(Mistake { line: number("line_start"), column: number("column_start"), ..Mistake::of_file(&file, text) })
}

/// The file of a place that rustc names, and the place. In a macro of another
/// crate: where the project calls it.
fn place_of<'a>(span: &'a Value, manifest: &Path) -> Option<(PathBuf, &'a Value)> {
    let name: &Path = Path::new(span["file_name"].as_str()?);
    // From the folder that cargo started rustc in: the workspace's, or the
    // package's own.
    let found: Option<PathBuf> = manifest.ancestors().skip(1).map(|folder| folder.join(name)).find(|file| file.is_file());
    match (found.filter(|_| name.is_relative()), &span["expansion"]) {
        (Some(file), _) => Some((file, span)),
        (None, Value::Null) => Some((name.to_path_buf(), span)),
        (None, expansion) => place_of(&expansion["span"], manifest),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Red when a mistake in a macro of another crate, as `println!` has one, is
    /// told of a file that is not the project's, or the same thing is said twice.
    #[test]
    fn a_mistake_of_rustc_has_the_place_where_the_project_wrote_it() {
        let manifest: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let place = |file: &str, line: u32, expansion: Value| json!({ "file_name": file, "line_start": line, "column_start": 5, "is_primary": true, "label": "expected `u32`", "expansion": expansion });
        let says = |level: &str, text: &str, spans: Vec<Value>| mistake_of(&json!({ "reason": "compiler-message", "manifest_path": manifest, "message": { "level": level, "message": text, "spans": spans } }));
        let own = |line: u32| place("src/lib.rs", line, Value::Null);
        let mistake: Mistake = says("error", "mismatched types", vec![own(7)]).unwrap();
        assert_eq!((mistake.file, mistake.line, mistake.column, mistake.text.as_str()), (manifest.with_file_name("src").join("lib.rs"), 7, 5, "mismatched types: expected `u32`"));
        let in_macro: Mistake = says("error", "expected `u32`", vec![place("/rustc/3acc/library/std/src/macros.rs", 143, json!({ "span": own(9) }))]).unwrap();
        assert_eq!((in_macro.line, in_macro.text.as_str()), (9, "expected `u32`"));
        assert!(says("warning", "unused variable", vec![own(7)]).is_none() && says("error", "aborting due to 1 previous error", Vec::new()).is_none());
        assert_eq!(says("error", "`main` function not found", Vec::new()).unwrap().file, manifest);
    }
}
