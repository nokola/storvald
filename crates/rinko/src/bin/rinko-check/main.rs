//! Runs rustc's own small programs with Rinko, many at once, and says which
//! of them do what they should.
//!
//! ```text
//! rinko-check <folder with tests> [words in the name] [options]
//!     --jobs 8        how many at once
//!     --checked       checks what goes into Cranelift
//!     --best          makes the code that runs fastest
//!     --no-stop       leaves out what lets a loop be stopped
//!     --show          prints the steps, and what the program prints
//!     --list <file>   writes each program with what became of it
//! ```
//!
//! rust-analyzer is loaded once, with each program as a crate of its own.
//! What programs share, such as `Vec<u32>::push`, is made once.

mod load;
mod make;
mod programs;
mod run;
mod table;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rinko::code::{Options, Speed, Target};
use rinko::player_build::{self, PlayerBuilt, PlayerPlan};
use rinko::symbols::Compiled;

use load::Loaded;
use make::{Makings, Shared};
use programs::Program;
use run::Verdict;

/// How deep the reader of types and the makers of code may go.
const STACK_BYTES: usize = 64 << 20;

pub struct Asked {
    folder: PathBuf,
    words: Vec<String>,
    jobs: usize,
    options: Options,
    is_shown: bool,
    list: Option<PathBuf>,
}

/// What became of one program.
pub struct Outcome {
    pub name: String,
    pub verdict: Verdict,
    pub functions: usize,
    pub making: Duration,
    pub running: Duration,
}

fn main() -> ExitCode {
    let Some(asked) = asked(std::env::args().skip(1).collect()) else {
        eprintln!("rinko-check <folder with tests> [words in the name] [--jobs 8] [--checked] [--best] [--no-stop] [--show] [--list <file>]");
        return ExitCode::from(2);
    };
    match check(&asked) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn asked(args: Vec<String>) -> Option<Asked> {
    let mut args = args.into_iter();
    let mut asked = Asked {
        folder: args.next()?.into(),
        words: Vec::new(),
        jobs: std::thread::available_parallelism().map_or(4, |count| count.get()).saturating_sub(4).max(1),
        options: Options { speed: Speed::Quick, is_checked: false, has_stop_checks: true },
        is_shown: false,
        list: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--jobs" => asked.jobs = args.next()?.parse().ok()?,
            "--checked" => asked.options.is_checked = true,
            "--best" => asked.options.speed = Speed::Best,
            "--no-stop" => asked.options.has_stop_checks = false,
            "--show" => asked.is_shown = true,
            "--list" => asked.list = Some(args.next()?.into()),
            word if !word.starts_with('-') => asked.words.push(word.replace('\\', "/")),
            _ => return None,
        }
    }
    Some(asked)
}

/// Whether every program did what it should.
fn check(asked: &Asked) -> Result<bool, String> {
    let own: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/check");
    let own: PathBuf = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).map_or(own, |target| target.join("check"));
    let programs: Vec<Program> = programs::find(&std::path::absolute(&asked.folder).map_err(|why| why.to_string())?, &asked.words)?;
    let (left_out, programs): (Vec<Program>, Vec<Program>) = programs.into_iter().partition(|program| program.left_out.is_some());
    eprintln!("{} programs, {} left out", programs.len(), left_out.len());

    let player: PlayerBuilt = player_build::build(&PlayerPlan { folder: own.join("player"), target_dir: own.join("build"), ..PlayerPlan::default() })?;
    let compiled: Compiled = Compiled::read(&player.names).map_err(|why| why.to_string())?;
    let started: Instant = Instant::now();
    let loaded: Loaded = load::load(&own.join("empty"), &programs)?;
    eprintln!("loaded in {:.1?}", started.elapsed());

    let target: Target = Target::host(asked.options)?;
    let shared = Shared::default();
    let next = AtomicUsize::new(0);
    let outcomes: Mutex<Vec<Outcome>> = Mutex::default();
    let started: Instant = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..asked.jobs.min(programs.len()) {
            let db = loaded.db.clone();
            let work = || {
                let db = db;
                while let Some(program) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let index: usize = loaded.crates.iter().position(|(name, _)| *name == program.name).unwrap_or(0);
                    let makings = Makings { db: &db, krate: loaded.crates[index].1, compiled: &compiled, target: &target, shared: &shared, is_shown: asked.is_shown };
                    let outcome: Outcome = run::check(program, &makings, &player.program, &own.join("run"));
                    if asked.is_shown {
                        eprintln!("{}: {:?}", outcome.name, outcome.verdict);
                    }
                    let mut outcomes = outcomes.lock().unwrap();
                    outcomes.push(outcome);
                    if outcomes.len() % 200 == 0 {
                        eprintln!("{} of {} after {:.1?}", outcomes.len(), programs.len(), started.elapsed());
                    }
                }
            };
            if let Err(why) = std::thread::Builder::new().stack_size(STACK_BYTES).spawn_scoped(scope, work) {
                eprintln!("no thread: {why}");
            }
        }
    });
    let mut outcomes: Vec<Outcome> = outcomes.into_inner().unwrap();
    outcomes.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(list) = &asked.list {
        std::fs::write(list, table::list(&outcomes)).map_err(|why| format!("{}: {why}", list.display()))?;
    }
    println!("{}", table::table(&outcomes, &left_out, started.elapsed(), &shared));
    Ok(outcomes.iter().all(|one| one.verdict == Verdict::Passed))
}
