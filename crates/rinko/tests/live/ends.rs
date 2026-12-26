//! How a program ends, and what a person learns of it.

use std::fs::File;
use std::process::{Child, Command, ExitStatus};
use std::time::Instant;

use super::*;

/// Much of what it prints is on its way as it ends.
const MAIN: &str = r#"
fn main() {
    for at in 0..2000 {
        println!("line {at}");
    }
    eprintln!("over");
    match std::env::args().nth(1).as_deref() {
        Some("abort") => std::process::abort(),
        Some(code) => std::process::exit(code.parse().unwrap()),
        None => {}
    }
}
"#;

fn begin(name: &str, how: &str, outlives_program: bool) -> Live {
    Live::begin_with(name, MAIN, "", |settings| (settings.program_args, settings.outlives_program) = (vec![how.to_string()], outlives_program))
}

/// Everything a run says up to the program's end. Returns the code.
#[track_caller]
fn ended_with(live: &Live) -> Option<i32> {
    let (mut lines, mut errors): (usize, usize) = (0, 0);
    let end: News = live.until(TIME_TO_START, |news| {
        match news {
            News::Printed { line, is_error: false } if line.starts_with("line ") => lines += 1,
            News::Printed { line, is_error: true } if line == "over" => errors += 1,
            _ => {}
        }
        matches!(news, News::Ended { .. })
    });
    assert_eq!((lines, errors), (2000, 1), "all of it, before the end");
    let News::Ended { code } = end else { unreachable!() };
    code
}

/// Red when the run goes on after such an end, or loses what was printed last.
#[test]
fn a_program_that_ends_itself_ends_the_run() {
    for code in [0, 3] {
        let live: Live = begin("live-ends", &code.to_string(), false);
        assert_eq!(ended_with(&live), Some(code));
        // Where the program ran at once, its source may still be read.
        let rest: Vec<News> = live.until_over();
        assert!(rest.iter().all(|news| matches!(news, News::ChangesWait(Some(_)))), "{rest:#?}");
        assert_eq!(live.code(), Ok(code));
    }
    // An editor shows that it ended, and starts it again after a change.
    let mut live: Live = begin("live-ends", "3", true);
    assert_eq!(ended_with(&live), Some(3));
    live.edit("    eprintln!(\"over\");\n", "    eprintln!(\"over\");\n    println!(\"changed\");\n");
    // The source may still be read, as above.
    live.until(TIME_TO_START, |news| matches!(news, News::Printed { line, .. } if line == "changed"));
}

/// As a panic does. Red when the run ends instead, or tells of a code that
/// nobody gave it.
#[test]
fn a_crash_waits_for_the_change_that_fixes_it() {
    let mut live: Live = begin("live-crashes", "abort", false);
    assert_eq!(ended_with(&live), None);
    live.edit("std::process::abort()", "println!(\"fixed\")");
    let news: Vec<News> = live.until_over();
    assert!(news.iter().any(|news| matches!(news, News::Printed { line, .. } if line == "fixed")), "{news:#?}");
    assert!(matches!(news.last(), Some(News::Ended { code: Some(0) })), "{news:#?}");
    assert_eq!(live.code(), Ok(0));
}

/// Red when a script that calls `rinko run` hears of another end than one that
/// calls `cargo run`.
#[test]
fn rinko_ends_with_the_code_of_the_program() {
    let folder: PathBuf = folder_of("live-ends-too");
    write_all(&folder, &[("Cargo.toml", &manifest("live-ends-too", "")), ("src/main.rs", MAIN)]);
    let [out, errors]: [PathBuf; 2] = ["live-ends-out.txt", "live-ends-errors.txt"].map(folder_of);
    // Windows has codes that are larger than a byte.
    for code in if cfg!(windows) { [0, 3, 1000, -1].as_slice() } else { &[0, 3] } {
        let mut rinko = Command::new(env!("CARGO_BIN_EXE_rinko"));
        rinko.arg("run").arg(&folder).arg("--").arg(code.to_string()).env("RINKO_BUILD", project::build_folder());
        rinko.stdout(File::create(&out).unwrap()).stderr(File::create(&errors).unwrap());
        let status: ExitStatus = end_of(rinko.spawn().unwrap());
        let [printed, errors]: [String; 2] = [&out, &errors].map(|file| std::fs::read_to_string(file).unwrap());
        assert_eq!((status.code(), printed.lines().count()), (Some(*code), 2000), "{errors}");
        assert_eq!(errors.contains(&format!("rinko: your app ended with code {code}")), *code != 0, "{errors}");
    }
}

fn end_of(mut run: Child) -> ExitStatus {
    let started: Instant = Instant::now();
    loop {
        if let Some(status) = run.try_wait().unwrap() {
            return status;
        }
        if started.elapsed() > TIME_TO_START {
            _ = run.kill();
            panic!("it goes on");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Red when nobody takes what a program prints while it saves: its next
/// `println!` panics, and nothing is saved.
#[test]
fn a_program_may_print_while_it_saves() {
    const NOTES: &str = r#"
struct Notes;

impl window::App for Notes {
    fn frame(&mut self) {}
}

fn main() {
    println!("kept = {}", std::fs::read_to_string("kept.txt").unwrap_or_default());
    let _ = std::fs::remove_file("kept.txt");
    window::start(Notes);
    for at in 0..5 {
        println!("saves {at}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::fs::write("kept.txt", "a note").unwrap();
    println!("saved");
}
"#;
    let live: Live = Live::start_with("live-prints-and-saves", NOTES, &with_window());
    live.until_printed("kept =");
    live.asks.send(Ask::StartAgain).unwrap();
    live.until_printed("kept = a note");
    // At the end of the session its last words are told.
    live.asks.send(Ask::Quit).unwrap();
    let news: Vec<News> = live.until_over();
    assert!(news.iter().any(|news| matches!(news, News::Printed { line, .. } if line == "saved")), "{news:#?}");
}
