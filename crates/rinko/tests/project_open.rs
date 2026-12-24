//! Opens a project of your own twice, and says how long each part takes.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use rinko::project::{Options, Project};

/// Returns when each file beside the player was written.
fn open(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let options = Options { folder: folder.to_path_buf(), ..Options::default() };
    let begun: Instant = Instant::now();
    let steps: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let on_step = |step: &str| steps.lock().unwrap().push(format!("{:.2} s: {step}", begun.elapsed().as_secs_f32()));
    let project: Project = Project::open(&options, Some(Path::new(env!("CARGO_BIN_EXE_rinko"))), &on_step).unwrap();
    println!("{}\n{:.2} s: open, watches {:?}", steps.into_inner().unwrap().join("\n"), begun.elapsed().as_secs_f32(), project.watched());
    let mut files: Vec<(PathBuf, SystemTime)> = std::fs::read_dir(project.player().parent().unwrap()).unwrap().map(|entry| entry.unwrap().path()).map(|path| (path.clone(), path.metadata().unwrap().modified().unwrap())).collect();
    files.sort();
    files
}

/// `RINKO_TEST_PROJECT`: its folder.
#[test]
#[ignore = "compiles a whole project's crates: minutes"]
fn a_second_start_builds_nothing() {
    let folder: PathBuf = std::env::var("RINKO_TEST_PROJECT").unwrap().into();
    assert_eq!(open(&folder), open(&folder));
}
