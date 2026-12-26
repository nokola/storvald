//! Runs rustc's own small programs with Rinko, many at once, and says which
//! of them do what they should.
//!
//! ```text
//! rinko-check <folder with tests> [words in the name] [options]
//!     --jobs 8        how many at once
//!     --checked       checks what goes into Cranelift
//!     --no-stop       leaves out what lets a loop be stopped
//!     --target <name> makes the code for another computer, such as
//!                     aarch64-apple-darwin, and runs nothing
//!     --show          prints the steps, and what the program prints
//!     --list <file>   writes each program with what became of it
//! ```
//!
//! rust-analyzer is loaded once, with each program as a crate of its own.
//! What programs share, such as `Vec<u32>::push`, each thread makes once.
//!
//! For another computer Rust's compiled crates have to be here (`rustup target
//! add`), and Rinko needs its feature `other-computers`.

mod load;
mod programs;
mod run;
mod table;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ide_db::RootDatabase;
use rinko::build_folder::BuildFolder;
use rinko::code::{Options, Target};
use rinko::player_build::{self, PlayerBuilt, PlayerPlan};
use rinko::project::{ProgramMaker, ProgramSource};
use rinko::symbols::{self, Compiled, Rlib};
use rustc_hash::FxHashSet;
use target_lexicon::Triple;

use load::Loaded;
use programs::Program;
use run::Verdict;

/// How deep the reader of types and the makers of code may go.
const STACK_BYTES: usize = 64 << 20;

pub struct Args {
    folder: PathBuf,
    words: Vec<String>,
    jobs: usize,
    options: Options,
    /// `None`: this computer.
    target: Option<Triple>,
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
    let Some(args) = args_of(std::env::args().skip(1).collect()) else {
        eprintln!("rinko-check <folder with tests> [words in the name] [--jobs 8] [--checked] [--no-stop] [--target <name>] [--show] [--list <file>]");
        return ExitCode::from(2);
    };
    match check(&args) {
        // Not by returning: a stuck thread would keep the process.
        Ok(is_right) => std::process::exit(i32::from(!is_right)),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn args_of(words: Vec<String>) -> Option<Args> {
    let mut words = words.into_iter();
    let mut args = Args {
        folder: words.next()?.into(),
        words: Vec::new(),
        jobs: std::thread::available_parallelism().map_or(4, |count| count.get()).saturating_sub(4).max(1),
        options: Options { is_checked: false, has_stop_checks: true },
        target: None,
        is_shown: false,
        list: None,
    };
    while let Some(word) = words.next() {
        match word.as_str() {
            "--jobs" => args.jobs = words.next()?.parse().ok()?,
            "--checked" => args.options.is_checked = true,
            "--no-stop" => args.options.has_stop_checks = false,
            "--target" => args.target = Some(words.next()?.parse().ok()?),
            "--show" => args.is_shown = true,
            "--list" => args.list = Some(words.next()?.into()),
            word if !word.starts_with('-') => args.words.push(word.replace('\\', "/")),
            _ => return None,
        }
    }
    Some(args)
}

/// Whether every program did what it should.
fn check(args: &Args) -> Result<bool, String> {
    let target: PathBuf = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"), PathBuf::from);
    let own: PathBuf = std::path::absolute(target.join("rinko-check")).map_err(|why| why.to_string())?;
    let folder: PathBuf = std::path::absolute(&args.folder).map_err(|why| why.to_string())?;
    let programs: Vec<Program> = programs::find(&folder, &args.words, args.target.as_ref().unwrap_or(&Triple::host()))?;
    let (left_out, programs): (Vec<Program>, Vec<Program>) = programs.into_iter().partition(|program| program.left_out.is_some());
    eprintln!("{} programs, {} left out", programs.len(), left_out.len());

    let (player, compiled, target): (Option<PathBuf>, Compiled, Target) = match &args.target {
        None => {
            let player: PlayerBuilt = player_build::build(&PlayerPlan { program: own.join("player/player").with_extension(std::env::consts::EXE_EXTENSION), folder: own.join("player"), ..PlayerPlan::default() }, &BuildFolder::at(own.join("build"), &|_| ()))?;
            (Some(player.program), Compiled::read(&player.names).map_err(|why| why.to_string())?, Target::host(args.options)?)
        }
        Some(target) => (None, compiled_for(target, &own)?, Target::of(target.clone(), args.options)?),
    };
    let started: Instant = Instant::now();
    let Loaded { db, crates } = load::load(&own.join("empty"), &programs, args.target.as_ref())?;
    eprintln!("loaded in {:.1?}", started.elapsed());

    let all = All { programs, crates, compiled, player, folder: own.join("run"), target, is_shown: args.is_shown };
    // Never freed: a thread that is stuck still has it when the rest is over.
    let all: &'static All = Box::leak(Box::new(all));
    let started: Instant = Instant::now();
    let mut outcomes: Vec<Outcome> = run_all(all, &db, args.jobs);
    outcomes.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(list) = &args.list {
        std::fs::write(list, table::list(&outcomes)).map_err(|why| format!("{}: {why}", list.display()))?;
    }
    println!("{}", table::table(&outcomes, &left_out, started.elapsed()));
    Ok(outcomes.iter().all(|one| one.verdict == Verdict::Passed))
}

/// What a player for `target` would hold compiled: Rust's own crates.
fn compiled_for(target: &Triple, own: &Path) -> Result<Compiled, String> {
    let rust = Command::new("rustc").args(["--print", "sysroot"]).output().map_err(|why| format!("rustc: {why}"))?;
    let folder: PathBuf = Path::new(String::from_utf8_lossy(&rust.stdout).trim()).join("lib/rustlib").join(target.to_string()).join("lib");
    let files = std::fs::read_dir(&folder).map_err(|why| format!("`rustup target add {target}`: {}: {why}", folder.display()))?;
    let rlibs = files.flatten().map(|file| file.path()).filter(|file| file.extension().is_some_and(|end| end == "rlib"));
    let crates: Vec<Rlib> = rlibs.map(|file| Rlib::read(&file, None)).collect::<Result<_, _>>()?;
    let names: PathBuf = own.join(format!("{target}.names"));
    std::fs::create_dir_all(own).and_then(|()| symbols::write_names(&crates, &names)).and_then(|()| Compiled::read(&names)).map_err(|why| format!("{}: {why}", names.display()))
}

/// Everything the threads share.
struct All {
    programs: Vec<Program>,
    crates: Vec<(String, base_db::Crate)>,
    compiled: Compiled,
    /// `None`: nothing runs.
    player: Option<PathBuf>,
    folder: PathBuf,
    target: Target,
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
            let mut makers: [ProgramMaker; 2] = Default::default();
            while let Some(program) = all.programs.get(NEXT.fetch_add(1, Ordering::Relaxed)) {
                let Some((_, krate)) = all.crates.iter().find(|(name, _)| *name == program.name) else { continue };
                let source = ProgramSource { db: &db, krate: *krate, compiled: &all.compiled, target: &all.target };
                let maker: &mut ProgramMaker = &mut makers[usize::from(program.has_debug_assertions)];
                _ = to.send(run::check(program, maker, &source, all.player.as_deref(), &all.folder, all.is_shown));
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
