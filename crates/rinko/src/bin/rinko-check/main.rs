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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ide_db::RootDatabase;
use rinko::build_folder::BuildFolder;
use rinko::code::{Options, Speed, Target};
use rinko::player_build::{self, PlayerBuilt, PlayerPlan};
use rinko::symbols::Compiled;
use rustc_hash::FxHashSet;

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
        // Not by returning: a stuck thread would keep the process.
        Ok(is_right) => std::process::exit(i32::from(!is_right)),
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

    let player: PlayerBuilt = player_build::build(&PlayerPlan { name: "player".to_string(), folder: own.join("player"), ..PlayerPlan::default() }, &BuildFolder::at(own.join("build"), &|| {}))?;
    let compiled: Compiled = Compiled::read(&player.names).map_err(|why| why.to_string())?;
    let started: Instant = Instant::now();
    let Loaded { db, crates } = load::load(&own.join("empty"), &programs)?;
    eprintln!("loaded in {:.1?}", started.elapsed());

    let all = All { programs, crates, compiled, player: player.program, folder: own.join("run"), target: Target::host(asked.options)?, shared: Shared::default(), is_shown: asked.is_shown };
    // Never freed: a thread that is stuck still has it when the rest is over.
    let all: &'static All = Box::leak(Box::new(all));
    let started: Instant = Instant::now();
    let mut outcomes: Vec<Outcome> = run_all(all, &db, asked.jobs);
    outcomes.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(list) = &asked.list {
        std::fs::write(list, table::list(&outcomes)).map_err(|why| format!("{}: {why}", list.display()))?;
    }
    println!("{}", table::table(&outcomes, &left_out, started.elapsed(), &all.shared));
    Ok(outcomes.iter().all(|one| one.verdict == Verdict::Passed))
}

/// Everything the threads share.
struct All {
    programs: Vec<Program>,
    crates: Vec<(String, base_db::Crate)>,
    compiled: Compiled,
    player: PathBuf,
    folder: PathBuf,
    target: Target,
    shared: Shared,
    is_shown: bool,
}

/// No program takes this long. When none ends for so long, the ones that are
/// left never will.
const PATIENCE: Duration = Duration::from_secs(45);

fn run_all(all: &'static All, db: &RootDatabase, jobs: usize) -> Vec<Outcome> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let (to, done) = mpsc::channel::<Outcome>();
    for _ in 0..jobs.min(all.programs.len()) {
        let to = to.clone();
        // Made here: one for each thread, and no two at once.
        let db: RootDatabase = db.clone();
        let work = move || {
            while let Some(program) = all.programs.get(NEXT.fetch_add(1, Ordering::Relaxed)) {
                let Some((_, krate)) = all.crates.iter().find(|(name, _)| *name == program.name) else { continue };
                let makings = Makings { db: &db, krate: *krate, compiled: &all.compiled, target: &all.target, shared: &all.shared, is_shown: all.is_shown };
                _ = to.send(run::check(program, &makings, &all.player, &all.folder));
            }
        };
        if let Err(why) = std::thread::Builder::new().stack_size(STACK_BYTES).spawn(work) {
            eprintln!("no thread: {why}");
        }
    }
    drop(to);
    let started: Instant = Instant::now();
    let mut outcomes: Vec<Outcome> = Vec::with_capacity(all.programs.len());
    while let Ok(outcome) = done.recv_timeout(PATIENCE) {
        if all.is_shown {
            eprintln!("{}: {:?}", outcome.name, outcome.verdict);
        }
        outcomes.push(outcome);
        if outcomes.len().is_multiple_of(500) {
            eprintln!("{} of {} after {:.1?}", outcomes.len(), all.programs.len(), started.elapsed());
        }
    }
    let ended: FxHashSet<String> = outcomes.iter().map(|one| one.name.clone()).collect();
    for program in all.programs.iter().filter(|program| !ended.contains(&program.name)) {
        outcomes.push(Outcome { name: program.name.clone(), verdict: Verdict::Broken("Rinko itself never ends".into()), functions: 0, making: PATIENCE, running: Duration::ZERO });
    }
    outcomes
}
