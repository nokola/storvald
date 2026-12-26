//! Runs each program of `programs` twice, built by rustc and in Rinko, and
//! compares what it prints and its exit code.
//!
//! All of them run in one open project: each is only a new text of its
//! `main.rs`. A first line `//@ edition: 2021` asks for that edition, and
//! `//@ rust: 1.101` leaves the program out with an older Rust. Each line
//! `//@ then: old => new` runs the program once more after that edit, so that
//! what an edit reaches, and no more, is made again.
//!
//! `RINKO_PROGRAMS`: another folder, and `RINKO_ONLY`: a part of a file's
//! name. `RINKO_SHOW=1` prints everything both printed.
//!
//! A few more are made up. `RINKO_RANDOM=200`: how many, and `RINKO_SEED`: the
//! first one's number.

#[path = "../project/mod.rs"]
mod project;
#[path = "../random/mod.rs"]
mod random;

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rinko::player::{self, Player, Said};
use rinko::project::{Mistake, Project, Update};
use rinko_player::message::{Change, FromPlayer, ToPlayer};

use project::{folder_of, manifest, options_of, write_all};

/// A program that prints this long has a loop that never ends.
const TIME_TO_END: Duration = Duration::from_secs(20);

/// Files beside each program, for its `include_bytes!`.
const INCLUDED: [(&str, &str); 2] = [("short.bin", "!0123456789\n"), ("long.bin", "0123456789 0123456789 0123456789\n")];

/// How many made-up programs run.
const RANDOM: u32 = 4;

struct Program {
    name: String,
    text: String,
    edition: &'static str,
}

/// How a run went.
#[derive(Debug, Default, PartialEq, Eq)]
struct Outcome {
    printed: String,
    /// `None`: it crashed, or was ended.
    code: Option<i32>,
}

#[test]
fn programs_do_the_same_as_with_rustc() {
    let programs: Vec<Program> = programs();
    assert!(!programs.is_empty(), "no programs");
    // Once: rustc reads them for one program while another one is written.
    write_all(&folder_of("with-rustc"), &INCLUDED);
    let expected: Vec<Result<Outcome, String>> = std::thread::scope(|scope| {
        let runs: Vec<_> = programs.iter().map(|program| scope.spawn(|| with_rustc(program))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let mut differ: Vec<String> = Vec::new();
    for edition in ["2024", "2021", "2018", "2015"] {
        let mut project: Option<Project> = None;
        for (program, expected) in programs.iter().zip(&expected).filter(|(program, _)| program.edition == edition) {
            let expected: &Outcome = expected.as_ref().unwrap_or_else(|why| panic!("{}: rustc: {why}", program.name));
            let project: &mut Project = project.get_or_insert_with(|| open(edition));
            let started = Instant::now();
            // One that breaks Rinko itself must not hide the others.
            let got = catch_unwind(AssertUnwindSafe(|| in_rinko(project, program)));
            let took: Duration = started.elapsed();
            match got.unwrap_or_else(|_| Err("Rinko itself panicked".into())) {
                Ok(got) if got == *expected => println!("same    {} ({took:.1?})", program.name),
                Ok(got) => {
                    differ.push(format!("{}\n{}", program.name, difference(expected, &got)));
                }
                Err(why) => {
                    differ.push(format!("{}\n{why}", program.name));
                }
            }
        }
    }
    assert!(differ.is_empty(), "{} of {} are not the same:\n{}", differ.len(), programs.len(), differ.join("\n"));
}

fn programs() -> Vec<Program> {
    let folder: PathBuf = std::env::var_os("RINKO_PROGRAMS").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/same_as_rustc/programs"), PathBuf::from);
    let only: String = std::env::var("RINKO_ONLY").unwrap_or_default();
    let version: Vec<u8> = Command::new("rustc").arg("--version").output().unwrap().stdout;
    let minor: u32 = number_at(String::from_utf8_lossy(&version).trim_start_matches("rustc 1."));
    let mut found: Vec<Program> = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path: PathBuf = entry.unwrap().path();
        let name: String = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|it| it == "rs") && name.contains(&only) {
            let text: String = std::fs::read_to_string(&path).unwrap();
            if text.strip_prefix("//@ rust: 1.").is_some_and(|since| number_at(since) > minor) {
                continue;
            }
            let edition: &str = ["2015", "2018", "2021"].into_iter().find(|older| text.starts_with(&format!("//@ edition: {older}"))).unwrap_or("2024");
            found.push(Program { name, text, edition });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    let number = |name: &str, or: u32| std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(or);
    let first: u32 = number("RINKO_SEED", 1);
    found.extend((first..first + number("RINKO_RANDOM", RANDOM)).map(|seed| Program { name: format!("random-{seed}"), text: random::random_program(seed), edition: "2024" }).filter(|program| program.name.contains(&only)));
    found.into_iter().flat_map(with_its_edits).collect()
}

/// `101` of `101.0 (…)`.
fn number_at(text: &str) -> u32 {
    let digits: &str = &text[..text.find(|one: char| !one.is_ascii_digit()).unwrap_or(text.len())];
    digits.parse().unwrap_or_else(|_| panic!("no version: `{text}`"))
}

/// The program, and what it is after each of its edits.
fn with_its_edits(program: Program) -> Vec<Program> {
    let edits: Vec<(String, String)> = program.text.lines().filter_map(|line| line.strip_prefix("//@ then: ")?.split_once(" => ")).map(|(old, new)| (old.to_string(), new.to_string())).collect();
    let (code_at, edition) = (program.text.rfind("//@").map_or(0, |at| at + program.text[at..].find('\n').unwrap()), program.edition);
    let mut all: Vec<Program> = vec![program];
    for (index, (old, new)) in edits.iter().enumerate() {
        let (head, code) = all[index].text.split_at(code_at);
        assert_eq!(code.matches(old).count(), 1, "{}: `{old}`", all[0].name);
        let text: String = head.to_string() + &code.replace(old, new);
        all.push(Program { name: format!("{}_{}", all[0].name, index + 1), text, edition });
    }
    all
}

fn with_rustc(program: &Program) -> Result<Outcome, String> {
    let folder: PathBuf = folder_of("with-rustc");
    let source: PathBuf = folder.join(format!("{}.rs", program.name));
    std::fs::write(&source, &program.text).unwrap();
    let built: PathBuf = folder.join(format!("{}{}", program.name, std::env::consts::EXE_SUFFIX));
    let rustc = Command::new("rustc").args(["--edition", program.edition, "-A", "warnings", "-o"]).arg(&built).arg(&source).output().unwrap();
    if !rustc.status.success() {
        return Err(String::from_utf8_lossy(&rustc.stderr).into_owned());
    }
    let ran = Command::new(&built).output().unwrap();
    Ok(Outcome { printed: String::from_utf8_lossy(&ran.stdout).into_owned(), code: ran.status.code() })
}

fn project_folder(edition: &str) -> PathBuf {
    folder_of(&format!("same-as-rustc-{edition}"))
}

fn open(edition: &str) -> Project {
    let folder: PathBuf = project_folder(edition);
    write_all(&folder, &[("Cargo.toml", &manifest(&format!("same-{edition}"), "").replace("2024", edition)), ("src/main.rs", "fn main() {}\n")]);
    write_all(&folder.join("src"), &INCLUDED);
    let options = options_of(&folder);
    Project::open(&options, Some(Path::new(env!("CARGO_BIN_EXE_rinko"))), &|_| {}).unwrap()
}

/// `Err`: Rinko could not make all of it, or it never ended.
fn in_rinko(project: &mut Project, program: &Program) -> Result<Outcome, String> {
    let folder: PathBuf = project_folder(program.edition);
    project.set_text(&folder.join("src/main.rs"), program.text.clone());
    let update: Update = project.update();
    if !update.mistakes.is_empty() {
        let mistakes = update.mistakes.iter().map(|Mistake { line, column, text, function, .. }| {
            format!("    {line}:{column}: {text} (in `{}`)", function.as_deref().unwrap_or("?"))
        });
        return Err(mistakes.collect::<Vec<_>>().join("\n"));
    }
    let main: String = project.main().ok_or("no `main`")?;
    let everything: Change = project.everything();
    run(project.player(), &folder, everything, main)
}

fn run(program: &Path, folder: &Path, everything: Change, main: String) -> Result<Outcome, String> {
    let mut command: Command = player::command(program, folder, &[]);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (to, said) = mpsc::channel();
    let mut player: Player = Player::start(command, move |one| _ = to.send(one)).map_err(|why| why.to_string())?;
    let (out, errors) = player.take_output();
    let printed = std::thread::spawn(move || text_of(out));
    let errors = std::thread::spawn(move || text_of(errors));
    player.change(everything).and_then(|()| player.send(&ToPlayer::Run { name: main })).map_err(|why| why.to_string())?;

    let started = Instant::now();
    let mut ended: Result<Option<i32>, String> = Err("it never ended".into());
    while let Some(left) = TIME_TO_END.checked_sub(started.elapsed()) {
        match said.recv_timeout(left) {
            Ok(Said::Message(FromPlayer::Finished { code, .. })) => {
                ended = Ok(Some(code));
                break;
            }
            Ok(Said::Ended(status)) => {
                ended = Ok(status.code().filter(|code| (0..=255).contains(code)));
                break;
            }
            Ok(Said::Message(FromPlayer::Applied { why_not: Some(why), .. })) => {
                ended = Err(format!("the player did not take the code: {why}"));
                break;
            }
            Ok(Said::Message(_) | Said::Cut) => {}
            Err(_) => break,
        }
    }
    player.end();
    let (printed, errors) = (printed.join().unwrap(), errors.join().unwrap());
    if std::env::var_os("RINKO_SHOW").is_some() || ended.as_ref().is_ok_and(Option::is_none) {
        println!("{printed}{errors}");
    }
    let code: Option<i32> = ended.map_err(|why| format!("{why}. It printed:\n{printed}{errors}"))?;
    Ok(Outcome { printed, code })
}

fn text_of(from: Option<impl Read>) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    if let Some(mut from) = from {
        _ = from.read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The first line that differs, with a few before it.
fn difference(expected: &Outcome, got: &Outcome) -> String {
    let (wanted, had) = (expected.printed.lines().collect::<Vec<_>>(), got.printed.lines().collect::<Vec<_>>());
    let same: usize = wanted.iter().zip(&had).take_while(|(a, b)| a == b).count();
    let mut text: Vec<String> = wanted[same.saturating_sub(4)..same].iter().map(|line| format!("          {line}")).collect();
    text.push(format!("    rustc {}", wanted.get(same).unwrap_or(&"(the end)")));
    text.push(format!("    rinko {}", had.get(same).unwrap_or(&"(the end)")));
    if expected.code != got.code {
        text.push(format!("    exit code: rustc {:?}, rinko {:?}", expected.code, got.code));
    }
    text.join("\n")
}
