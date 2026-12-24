//! Opens a project of your own twice, and says how long each part takes.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use rinko::project::{Last, Opening, Options, Project, Start};
use rinko_player::message::Change;
use rinko_player::name::Name;

/// As in the program people run.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Returns what its program starts with, and when each file beside the player
/// was written.
fn open(folder: &Path) -> (Start, Vec<(PathBuf, SystemTime)>) {
    let options = Options { folder: folder.to_path_buf(), ..Options::default() };
    let (started, before): (Instant, f32) = (Instant::now(), processor_seconds());
    let steps: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let on_step = |step: &str| steps.lock().unwrap().push(format!("{:6.2} s, {:6.2} s of the processors: {step}", started.elapsed().as_secs_f32(), processor_seconds() - before));
    let on_opening = |opening: Opening<'_>| if let Opening::Step(step) = opening { on_step(step) };
    let mut project: Project = Project::open(&options, Some(Path::new(env!("CARGO_BIN_EXE_rinko"))), &on_opening).unwrap();
    on_step("makes the code");
    let made: usize = project.update().made_count;
    on_step(&format!("done, {made} functions"));
    println!("{}", steps.into_inner().unwrap().join("\n"));

    let time = |what: &str, started: Instant| println!("{:8.1} ms: {what}", started.elapsed().as_secs_f32() * 1000.0);
    let started: Instant = Instant::now();
    project.keep().unwrap();
    time("keeps the program", started);
    let started: Instant = Instant::now();
    let last: Last = Last::find(&options).expect("the program was kept");
    time("finds it", started);
    let start: Start = project.start().unwrap();
    assert!(last.start.lacks_of(&start).is_some_and(|lacks| is_empty(&lacks)));

    let mut files: Vec<(PathBuf, SystemTime)> = std::fs::read_dir(start.player().parent().unwrap()).unwrap().map(|entry| entry.unwrap().path()).map(|path| (path.clone(), path.metadata().unwrap().modified().unwrap())).collect();
    files.sort();
    (start, files)
}

fn is_empty(change: &Change) -> bool {
    change.functions.is_empty() && change.data.is_empty()
}

/// `RINKO_TEST_PROJECT`: its folder.
#[test]
#[ignore = "compiles a whole project's crates: minutes"]
fn a_second_start_builds_nothing_and_makes_the_same_code() {
    let folder: PathBuf = std::env::var("RINKO_TEST_PROJECT").unwrap().into();
    let ((first, files), (second, files_then)) = (open(&folder), open(&folder));
    assert_eq!(files, files_then);
    let lacks: Change = first.lacks_of(&second).unwrap();
    let names: Vec<&Name> = lacks.functions.iter().map(|one| &one.name).chain(lacks.data.iter().map(|one| &one.name)).take(20).collect();
    assert!(is_empty(&lacks), "{} functions and {} pieces of data are not the same: {names:#?}", lacks.functions.len(), lacks.data.len());
}

/// How long this process has kept processors busy.
#[cfg(windows)]
fn processor_seconds() -> f32 {
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(process: isize, made: *mut u64, ended: *mut u64, system: *mut u64, own: *mut u64) -> i32;
    }
    let (mut made, mut ended, mut system, mut own) = (0, 0, 0, 0);
    // SAFETY: each place has room for a `FILETIME`, 8 bytes.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut made, &mut ended, &mut system, &mut own) };
    (system + own) as f32 / 10_000_000.0
}

/// Not known here.
#[cfg(not(windows))]
fn processor_seconds() -> f32 {
    0.0
}
