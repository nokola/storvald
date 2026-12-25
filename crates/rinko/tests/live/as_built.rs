//! `rinko run --no-reload`: a program as cargo builds it.

use std::process::Command;

use rinko::ask::Answer;

use super::*;

fn begin(name: &str, source: &str) -> Live {
    Live::begin_with(name, source, "", |settings| {
        settings.runs_as_built = true;
        settings.program_args = vec!["moon".to_string()];
    })
}

fn ask(folder: &Path, word: &str) -> Answer {
    rinko::ask::ask(folder, &[word.to_string()]).expect("the session answers")
}

/// How often the program has written to its file, once that stands still.
fn beats(folder: &Path) -> usize {
    let count = || std::fs::read(folder.join("beats.txt")).map_or(0, |beats| beats.len());
    let before: usize = count();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(count(), before, "the program goes on");
    before
}

/// Rinko has no code for `asm!`. The program has the environment that `cargo run`
/// gives it.
#[test]
fn a_program_that_rinko_cannot_run_runs_as_cargo_builds_it() {
    const MAIN: &str = r#"
use std::io::Write;

fn main() {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut beats = std::fs::File::create(std::path::Path::new(&folder).join("beats.txt")).unwrap();
    beats.write_all(b".").unwrap();
    println!("first {:?}", std::env::args().nth(1));
    loop {
        // SAFETY: it does nothing.
        unsafe { std::arch::asm!("nop") };
        beats.write_all(b".").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;
    let live: Live = begin("live-as-built", MAIN);
    live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
    live.until_printed("first Some(\"moon\")");
    // Red when cargo keeps its folder to itself while the program runs.
    let built = Command::new(env!("CARGO")).args(["build", "--quiet"]).current_dir(&live.folder).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    // Red when Claude asks it and hears nothing, or that a save changes it.
    let status: Answer = ask(&live.folder, "status");
    assert!(status.is_done && status.text.contains("without hot reload") && status.text.contains("`start again`"), "{status:?}");
    assert!(!ask(&live.folder, "page").is_done);

    // A save changes nothing before a start.
    write(&live.folder.join("src/main.rs"), &MAIN.replace("\"first", "\"second"));
    live.asks.send(Ask::StartAgain).unwrap();
    live.until(TIME_TO_START, |news| match news {
        News::Printed { line, .. } => line.starts_with("second"),
        News::Ended { .. } | News::Mistakes { .. } => panic!("{news:?}"),
        _ => false,
    });

    // Red when a cargo ends and its program goes on.
    live.asks.send(Ask::Stop).unwrap();
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::Ended { .. }));
    assert!(beats(&live.folder) > 0);

    write(&live.folder.join("src/main.rs"), "fn main() {\n    std::process::exit(3);\n}\n");
    live.asks.send(Ask::StartAgain).unwrap();
    live.until(TIME_TO_START, |news| matches!(news, News::Ended { code: Some(3) }));

    // Red when a person reads a number for a crash.
    write(&live.folder.join("src/main.rs"), "fn main() {\n    std::process::abort();\n}\n");
    live.asks.send(Ask::StartAgain).unwrap();
    live.until(TIME_TO_START, |news| matches!(news, News::Ended { code: None }));
}

#[test]
fn a_mistake_is_told_with_its_place_and_nothing_runs() {
    let live: Live = begin("live-as-built-mistake", "fn main() {\n    std::process::exit(\"3\");\n}\n");
    let News::Mistakes { mistakes, .. } = live.until(TIME_TO_START, |news| matches!(news, News::Mistakes { .. })) else { unreachable!() };
    let [mistake] = mistakes.as_slice() else { panic!("{mistakes:?}") };
    assert_eq!((mistake.file.as_path(), mistake.line, mistake.column, mistake.text.as_str()), (live.folder.join("src").join("main.rs").as_path(), 2, 24, "mismatched types: expected `i32`, found `&str`"));
    assert_eq!(live.code(), Ok(101));
}
