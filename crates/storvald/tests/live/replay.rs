//! The last commits of this repository, saved file by file into a Storvald that
//! runs live in the pane: days of a person's work, in an hour or two.
//!
//! ```text
//! REPLAY_COMMITS=20 cargo test -p storvald --no-default-features --test live -- replay --include-ignored --nocapture
//! ```
//!
//! Needed because Rinko's own tests make the edits that somebody thought of.
//! GitHub runs it once a week.

use std::collections::BTreeMap;
use std::process::Stdio;

use rinko_talk::Panic;
use similar::{Algorithm, DiffOp, DiffTag, capture_diff_slices};

use super::*;
use storvald::live_run::Said;

/// How long the program may take for one save. One in a crate that rustc
/// compiles takes minutes on a computer with four cores.
const TIME_TO_SETTLE: Duration = Duration::from_secs(1800);
const TIME_TO_ANSWER: Duration = Duration::from_secs(60);
/// The system may tell Rinko of a save this late while cargo has all cores. Until
/// then its status is of the code before.
const TIME_TO_HEAR: Duration = Duration::from_secs(1);

/// Before the answer of an ask that failed.
const NOT_DONE: &str = "NOT DONE";

/// A file with changes in many places is saved so often, as a person or Claude
/// changes one place after the other. All but the last can have mistakes.
const SAVES_OF_ONE_FILE: usize = 3;

/// The source of Storvald. Only commits that change some of it count.
const STORVALD: [&str; 2] = ["crates/storvald/src/", "crates/storvald/ui/"];
/// The source of the crates that it uses, which rustc compiles. After the first save in
/// one the program starts again, and has that one live from then on.
const COMPILED: [&str; 7] = ["crates/gogo-edit/src/", "crates/gogo-text/src/", "crates/gogo-ui/src/", "crates/gogo-wgpu/src/", "crates/rinko-player/src/", "crates/rinko-talk/src/", "crates/turbodot/src/"];

fn is_in(path: &str, folders: &[&str]) -> bool {
    folders.iter().any(|folder| path.starts_with(folder))
}

fn git(args: &[&str]) -> Vec<u8> {
    let output = Command::new("git").args(args).current_dir(REPOSITORY).stderr(Stdio::inherit()).output().expect("git starts");
    assert!(output.status.success(), "git {args:?}: is the whole history here?");
    output.stdout
}

/// The repository as it was at this commit, without its history.
fn copy_of_commit(commit: &str) -> PathBuf {
    let folder: PathBuf = std::path::absolute(Path::new(REPOSITORY).join("target/replay/repository")).expect("it is a path");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    // `-m`: cargo tells by a file's time whether it changed since the last run.
    let mut tar = Command::new("tar").args(["-x", "-m", "-f", "-"]).current_dir(&folder).stdin(Stdio::piped()).spawn().expect("tar starts");
    tar.stdin.take().expect("it is piped").write_all(&git(&["archive", commit])).expect("tar reads it");
    assert!(tar.wait().expect("it ends").success(), "tar");
    folder
}

/// Files that are saved together.
struct Save {
    what: String,
    /// With what each has then. `None`: it is deleted.
    files: Vec<(String, Option<Vec<u8>>)>,
}

/// What changed from one commit to the other, in the order of a person: all that
/// is not Storvald's own source at once, then new files, edits, and what is deleted.
///
/// At once: each save in a crate that rustc compiles takes minutes.
fn saves_between(before: &str, commit: &str) -> Vec<Save> {
    let bytes = |commit: &str, path: &str| git(&["cat-file", "blob", &format!("{commit}:{path}")]);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("it is text");
    let changed: String = text(git(&["diff", "--no-renames", "--name-status", "-z", before, commit]));
    let (mut others, mut new, mut edits, mut deleted): (Vec<_>, Vec<Save>, Vec<Save>, Vec<Save>) = Default::default();
    let mut words = changed.split_terminator('\0');
    while let (Some(kind), Some(path)) = (words.next(), words.next()) {
        let now: Option<Vec<u8>> = (kind != "D").then(|| bytes(commit, path));
        let one = |now: Option<Vec<u8>>, what: String| Save { what, files: vec![(path.to_string(), now)] };
        match now {
            now if !is_in(path, &STORVALD) => others.push((path.to_string(), now)),
            None => deleted.push(one(None, format!("{path} (deleted)"))),
            now if kind == "A" => new.push(one(now, format!("{path} (new)"))),
            Some(now) => {
                let parts: Vec<String> = parts_of(&text(bytes(before, path)), &text(now));
                let count: usize = parts.len();
                edits.extend(parts.into_iter().zip(1..).map(|(text, number)| one(Some(text.into_bytes()), format!("{path} ({number} of {count})"))));
            }
        }
    }
    let others: Option<Save> = (!others.is_empty()).then(|| Save { what: format!("{} files that are not Storvald's own source", others.len()), files: others });
    others.into_iter().chain(new).chain(edits).chain(deleted).collect()
}

/// `old` with the first changes of `new`, then with more. The last one is `new`.
fn parts_of(old: &str, new: &str) -> Vec<String> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.split_inclusive('\n').collect(), new.split_inclusive('\n').collect());
    let ops: Vec<DiffOp> = capture_diff_slices(Algorithm::Myers, &old, &new);
    let change_count: usize = ops.iter().filter(|op| op.tag() != DiffTag::Equal).count();
    let save_count: usize = change_count.clamp(1, SAVES_OF_ONE_FILE);
    (1..=save_count).map(|number| {
        let mut left: usize = change_count * number / save_count;
        ops.iter().flat_map(|op| {
            let is_in: bool = op.tag() != DiffTag::Equal && left > 0;
            left -= usize::from(is_in);
            if is_in { &new[op.new_range()] } else { &old[op.old_range()] }
        }).copied().collect()
    }).collect()
}

struct Replay {
    own: OwnStorvald,
    folder: PathBuf,
    /// When the pane heard something last, and how much that was.
    heard: Instant,
    version: u64,
    message_count: u32,
    save_count: usize,
    /// How long each save took that changed the program, in milliseconds.
    took: Vec<(u128, String)>,
    /// Why the program started again, and how often: with a change in a crate that
    /// rustc compiles, where it has to, and without.
    restarts: [BTreeMap<String, u32>; 2],
    /// A saved change of such a crate is not in the program yet.
    has_compiled: bool,
    memory_mb: u64,
    /// The panic, and the fault of Rinko, that were noted last.
    panic: Option<Panic>,
    fault: Option<String>,
    wrong: Vec<String>,
}

impl Replay {
    fn start(folder: PathBuf) -> Replay {
        let begun: Instant = Instant::now();
        let target: PathBuf = folder.with_file_name("build");
        // SAFETY: as in `LiveTemplate::start`.
        unsafe { std::env::set_var("CARGO_TARGET_DIR", &target) };
        let own: OwnStorvald = OwnStorvald::run_in(folder.join("crates/storvald"), &target);
        let mut replay = Replay { own, folder, heard: Instant::now(), version: 0, message_count: 0, save_count: 0, took: Vec::new(), restarts: Default::default(), has_compiled: false, memory_mb: 0, panic: None, fault: None, wrong: Vec::new() };
        println!("replay: runs after {:.0} s", begun.elapsed().as_secs_f32());
        replay.open_chat();
        assert!(replay.answers(), "no answer before the first commit: {}", replay.ask("page"));
        replay
    }

    /// Opens the test's project in the program, and a chat with its stand-in for
    /// Claude Code.
    fn open_chat(&mut self) {
        self.ask("press Moon");
        self.ask("press + New session");
    }

    fn said(&self) -> Said {
        self.own.live.drawn.program.app().live_run(&self.own.live.folder).expect("it runs").borrow().said().clone()
    }

    fn frame(&mut self) {
        let drawn: &mut Drawn = &mut self.own.live.drawn;
        frame(&mut drawn.program);
        let begun: Instant = Instant::now();
        // An error is no fault of the program: a software adapter that cargo leaves no
        // core is too late.
        _ = drawn.gpu.draw_program(&mut drawn.program);
        let took: Duration = begun.elapsed();
        let run = drawn.program.app().live_run(&self.own.live.folder).expect("it runs");
        let (version, place): (u64, Option<GuestPlace>) = (run.borrow().said().version, run.borrow().place());
        assert_ne!(place, Some(GuestPlace::InOwnWindow), "TurboDot of that commit can't show in this Storvald: take fewer commits");
        if version != self.version {
            (self.version, self.heard) = (version, Instant::now());
        }
        // A software adapter draws with the cores that Rinko works with.
        std::thread::sleep(took * 2);
    }

    /// `LiveTemplate::ask`, for a program that may have ended, or that Rinko still
    /// makes code for.
    fn ask(&mut self, words: &str) -> String {
        let rinko: PathBuf = self.own.live.place.programs.rinko.lock().unwrap().clone().expect("the pane runs it");
        let mut asks = Command::new(rinko).args([RINKO, "ask", words]).current_dir(&self.own.live.folder).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("Rinko starts");
        while asks.try_wait().expect("it can be asked").is_none() {
            self.frame();
        }
        let output = asks.wait_with_output().expect("it said something");
        let answer: String = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        if output.status.success() { answer } else { format!("{NOT_DONE}: {answer}") }
    }

    /// Frames until all that is saved is in the program, or waits for a mistake to
    /// be fixed. Returns what `rinko ask status` says then.
    fn settle(&mut self) -> String {
        let begun: Instant = Instant::now();
        loop {
            let status: String = self.ask("status");
            let waits: bool = [NOT_DONE, "is not in the program yet", "come after that", "does not answer"].iter().any(|words| status.contains(words));
            let is_done: bool = !waits && begun.elapsed() > TIME_TO_HEAR && self.heard.elapsed() > Duration::from_millis(120);
            if is_done || self.said().stage == Stage::Over || begun.elapsed() > TIME_TO_SETTLE {
                return status;
            }
        }
    }

    fn note_wrong(&mut self, place: &str, what: String) {
        println!("WRONG, {place}: {what}");
        let in_one_line: String = what.split_whitespace().collect::<Vec<&str>>().join(" ");
        self.wrong.push(format!("{place}: {}", in_one_line.chars().take(300).collect::<String>()));
    }

    /// The first things that were wrong, a line each: of a run on GitHub a person sees
    /// the last lines.
    fn told_wrong(&self) -> String {
        const MOST_LINES: usize = 15;
        format!("{} things were wrong, the first of them:\n{}", self.wrong.len(), self.wrong.iter().take(MOST_LINES).cloned().collect::<Vec<String>>().join("\n"))
    }

    fn save(&mut self, place: &str, save: Save) -> String {
        let (before, saved): (Said, Instant) = (self.said(), Instant::now());
        // The save has Rinko start it again.
        if before.stage != Stage::Runs {
            self.note_wrong(place, format!("the program ended before this save: {:?}", before.stage));
        }
        for (file, now) in &save.files {
            let file: PathBuf = self.folder.join(file);
            match now {
                Some(bytes) => {
                    std::fs::create_dir_all(file.parent().expect("it is in a folder")).expect("the folder can be made");
                    std::fs::write(file, bytes).expect("the file can be written");
                }
                None => std::fs::remove_file(file).expect("it is there"),
            }
        }
        let status: String = self.settle();
        self.save_count += 1;
        let (said, took): (Said, u128) = (self.said(), self.heard.saturating_duration_since(saved).as_millis());
        let has_changed: bool = (said.change_ms, &said.started_again) != (before.change_ms, &before.started_again);
        let has_restarted: bool = has_changed && said.started_again.is_some();
        let result: &str = if has_restarted { "started again" } else if has_changed { "changed" } else if said.is_held { "waits for more" } else { "the same" };
        println!("    {:5.1} s, {result}: {place}", saved.elapsed().as_secs_f32());
        self.has_compiled |= save.files.iter().any(|(file, _)| is_in(file, &COMPILED) || file.ends_with("Cargo.toml"));
        if let Some(again) = said.started_again.filter(|_| has_restarted) {
            println!("             {}: {}", again.why, again.changed.join(", "));
            *self.restarts[usize::from(!self.has_compiled)].entry(again.why).or_default() += 1;
        }
        if has_changed {
            self.took.push((took, place.to_string()));
            self.has_compiled = false;
        }
        self.look_for_panic(place);
        if saved.elapsed() > TIME_TO_SETTLE {
            self.note_wrong(place, format!("Rinko is not done with it: {status}"));
        }
        // Rinko tells of its last fault until the next change is in the program.
        let fault: Option<String> = status.lines().find(|line| line.contains("Rinko has a fault")).map(str::to_string);
        if let Some(fault) = fault.clone().filter(|_| fault != self.fault) {
            self.note_wrong(place, fault);
        }
        self.fault = fault;
        if said.stage != Stage::Runs {
            self.note_wrong(place, format!("the program does not run: {:?}, {status}", said.stage));
            self.bring_back();
        }
        status
    }

    fn look_for_panic(&mut self, place: &str) {
        let now: Option<Panic> = self.said().panic;
        if let Some(panic) = now.as_ref().filter(|_| now != self.panic) {
            self.note_wrong(place, format!("the program panicked at {}:{}: {}", panic.file.display(), panic.line, panic.message));
        }
        self.panic = now;
    }

    fn bring_back(&mut self) {
        if self.said().stage == Stage::Over {
            press(&mut self.own.live.drawn.program, LIVE.run_or_stop);
        } else {
            self.ask("start again");
        }
        self.wait_until_it_runs();
    }

    fn wait_until_it_runs(&mut self) {
        let begun: Instant = Instant::now();
        while self.said().stage != Stage::Runs {
            assert!(begun.elapsed() < TIME_TO_SETTLE, "the program does not run again. {}", self.told_wrong());
            self.frame();
        }
        self.settle();
    }

    fn commit(&mut self, before: &str, commit: &str) {
        let title: String = String::from_utf8_lossy(&git(&["log", "-1", "--format=%s", commit])).trim().to_string();
        let (begun, saves): (Instant, Vec<Save>) = (Instant::now(), saves_between(before, commit));
        let mut status: String = String::new();
        let count: usize = saves.len();
        for save in saves {
            let place: String = format!("{commit}, {}", save.what);
            status = self.save(&place, save);
        }
        if !status.contains("No mistakes.") && self.compiles() {
            self.note_wrong(commit, format!("rustc compiles it, and Rinko says: {status}"));
        }
        if !self.answers() {
            let page: String = self.ask("page");
            self.note_wrong(commit, format!("a message in the chat gets no answer. The page: {page}"));
            // A program that crashed has none open.
            self.open_chat();
        }
        self.look_for_panic(commit);
        self.memory_mb = self.memory_mb.max(memory_of_children_mb());
        println!("replay: {commit} {title}: {count} saves in {:.0} s", begun.elapsed().as_secs_f32());
    }

    /// Whether cargo builds the source as it is now.
    fn compiles(&self) -> bool {
        let checked = Command::new("cargo").args(["check", "--no-default-features"]).current_dir(&self.own.live.folder).env("CARGO_TARGET_DIR", self.folder.with_file_name("check")).output().expect("cargo starts");
        if !checked.status.success() {
            println!("{}", String::from_utf8_lossy(&checked.stderr));
        }
        checked.status.success()
    }

    /// Whether the program answers a message in its chat, as a person writes one.
    fn answers(&mut self) -> bool {
        self.message_count += 1;
        let (begun, message): (Instant, String) = (Instant::now(), format!("Message {}", self.message_count));
        self.ask(&format!("press prompt, type {message}, press send"));
        while begun.elapsed() < TIME_TO_ANSWER {
            if self.ask("page talk").contains(&format!("I heard {message}")) {
                return true;
            }
        }
        false
    }

    /// Stops the program and runs it once more. It starts with the code that it had,
    /// and Rinko reads all of the source: code that is new to it then, for which it
    /// starts again, should have gone in before. Lines that only moved are sent too.
    fn look_for_old_code(&mut self) {
        press_stop(&mut self.own.live.drawn.program);
        while tool(&self.own.live.drawn.program) != "Run" {
            self.frame();
        }
        press(&mut self.own.live.drawn.program, LIVE.run_or_stop);
        self.wait_until_it_runs();
        if self.said().started_again.is_some() {
            let status: String = self.ask("status");
            self.note_wrong("at the end", format!("the program had old code: {status}"));
        }
    }

    fn tell(&mut self) {
        self.took.sort_unstable();
        let took = |at: usize| self.took.get(at).map_or("no change".to_string(), |(ms, place)| format!("{:.1} s ({place})", *ms as f64 / 1000.0));
        println!("\nreplay: {} saves, {} of them changed the program", self.save_count, self.took.len());
        println!("from a save to the changed program: {} in the middle, {} at most", took(self.took.len() / 2), took(self.took.len().saturating_sub(1)));
        for (reasons, what) in self.restarts.iter().zip(["with a change in a crate that rustc compiles, or in a `Cargo.toml`", "with other changes"]) {
            println!("the program started again {} times {what}", reasons.values().sum::<u32>());
            reasons.iter().for_each(|(why, count)| println!("    {count} x {why}"));
        }
        println!("memory of Rinko: {} MB at most", self.memory_mb);
    }
}

/// Of the largest program that this one has started: Rinko.
fn memory_of_children_mb() -> u64 {
    let id: u32 = std::process::id();
    let output = if cfg!(windows) {
        Command::new("powershell").args(["-NoProfile", "-Command", &format!("Get-CimInstance Win32_Process -Filter 'ParentProcessId={id}' | ForEach-Object {{ \"{id} $([long]($_.WorkingSetSize / 1KB))\" }}")]).output()
    } else {
        Command::new("ps").args(["-A", "-o", "ppid=,rss="]).output()
    };
    let lines: String = String::from_utf8_lossy(&output.expect("the system can tell").stdout).into_owned();
    let kb = |line: &str| -> Option<u64> {
        let (parent, kb): (&str, &str) = line.trim().split_once(' ')?;
        (parent == id.to_string()).then(|| kb.trim().parse().ok())?
    };
    lines.lines().filter_map(kb).max().unwrap_or_default() / 1024
}

/// Red when the program crashes or panics, still has old code or a mistake at the
/// end of a commit that rustc compiles, or answers no more.
///
/// Does nothing without `REPLAY_COMMITS`: a run of all ignored tests is not to take
/// hours longer.
#[test]
#[ignore = "needs REPLAY_COMMITS, a GPU adapter, all commits, and an hour or two"]
fn the_last_commits_go_into_a_storvald_that_runs() {
    let Ok(count) = std::env::var("REPLAY_COMMITS") else {
        println!("REPLAY_COMMITS is not set: nothing was replayed");
        return;
    };
    let count: usize = count.parse().expect("a number of commits");
    let args: [&str; 6] = ["log", "--first-parent", "--reverse", "--format=%h", &format!("-{count}"), "--"];
    let commits: String = String::from_utf8(git(&[&args, &STORVALD[..]].concat())).expect("text");
    let first: String = format!("{}^", commits.lines().next().expect("it has commits"));
    if std::env::var_os("STORVALD_RINKO").is_none() {
        let built = Command::new("cargo").args(["build", "--release", "-p", "rinko"]).current_dir(REPOSITORY).env_remove("CARGO_TARGET_DIR").status().expect("cargo starts");
        assert!(built.success(), "Rinko builds");
    }
    let mut replay: Replay = Replay::start(copy_of_commit(&first));
    let mut before: &str = &first;
    for commit in commits.lines() {
        replay.commit(before, commit);
        before = commit;
    }
    replay.look_for_old_code();
    replay.tell();
    assert!(replay.wrong.is_empty(), "{}", replay.told_wrong());
}
