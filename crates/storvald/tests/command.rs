//! The `storvald` command, run as a program.
//!
//! Needed because a script sees the exit code and the two output streams of
//! the built program, and a call of a function inside it shows neither.
//!
//! A bare `storvald` is not run here: it opens a window, and a test machine
//! may have no screen. `call.rs` checks that a bare call asks for the
//! window, and `pages.rs` runs the pages with no window.

use std::process::{Command, Output};

/// Runs the built `storvald` with `args` and returns what it left behind.
fn storvald(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_storvald")).args(args).output().expect("the built command runs")
}

/// A call for help or for the version says what this version is and
/// succeeds.
#[test]
fn a_call_for_help_or_the_version_says_what_this_version_is() {
    let calls: [&[&str]; 4] = [&["--version"], &["-V"], &["--help"], &["-h"]];
    for args in calls {
        let out: Output = storvald(args);
        assert!(out.status.success(), "{args:?}");
        let said: String = String::from_utf8(out.stdout).expect("text");
        assert!(said.starts_with(concat!("storvald ", env!("CARGO_PKG_VERSION"))), "{args:?}: {said}");
        assert!(said.contains("in development"), "{args:?}: {said}");
    }
}

/// A command this version does not have fails, and says which one was asked
/// for, so a script that calls it does not take a call that did nothing for
/// a pass.
#[test]
fn a_command_that_does_not_exist_yet_fails() {
    let out: Output = storvald(&["go"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty(), "nothing on the stream a script reads results from");
    let said: String = String::from_utf8(out.stderr).expect("text");
    assert!(said.contains("`go` is not a command yet"), "{said}");
}

/// Red when Storvald does not start its Rinko for the word `rinko`.
#[cfg(feature = "rinko")]
#[test]
fn rinko_is_a_command() {
    let out: Output = storvald(&["rinko"]);
    assert_eq!(out.status.code(), Some(2));
    let said: String = String::from_utf8(out.stderr).expect("text");
    assert!(said.contains("rinko run [folder]"), "{said}");
}

/// Red when `storvald live` finds no Rinko where nothing but Storvald is.
#[cfg(feature = "rinko")]
#[test]
fn storvald_asks_with_its_own_rinko() {
    let folder: std::path::PathBuf = std::env::temp_dir().join(format!("storvald-command-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a new folder");
    let command = |words: &[&str]| Command::new(env!("CARGO_BIN_EXE_storvald")).args(words).current_dir(&folder).env_remove("STORVALD_RINKO").output().expect("the built command runs");
    let out: Output = command(&["live", "status"]);
    std::fs::remove_dir_all(&folder).expect("the folder goes");
    let said: String = String::from_utf8(out.stderr).expect("text");
    assert!(said.contains("Nothing runs live here"), "{said}");
}

/// Cargo starts Storvald in rustc's place, once for each crate. Red when
/// `main` looks at its arguments before it asks for that: `no-such-rustc`
/// would be a command Storvald does not have.
#[cfg(feature = "rinko")]
#[test]
fn cargo_can_start_storvald_in_rustcs_place() {
    let in_rustcs_place = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_storvald")).args(args).env("RINKO_SKIPS_CHECKS", "1").output().expect("the built command runs");
    let version: Output = in_rustcs_place(&["rustc", "-vV"]);
    assert!(version.status.success());
    assert!(version.stdout.starts_with(b"rustc "), "{version:?}");
    // A crate that is only to be checked: rustc is not asked at all.
    assert!(in_rustcs_place(&["no-such-rustc", "--emit=dep-info,metadata"]).status.success());
}

/// Red when a Storvald built without Rinko says that it knows no such command:
/// who asked for it learns what to build.
#[cfg(not(feature = "rinko"))]
#[test]
fn a_storvald_without_rinko_says_how_to_build_one_with_it() {
    let out: Output = storvald(&["rinko", "run"]);
    assert_eq!(out.status.code(), Some(2));
    let said: String = String::from_utf8(out.stderr).expect("text");
    assert_eq!(said.trim_end(), storvald::live_program::no_rinko("run your app live"));
}

/// The Windows program carries the manifest line that tells Windows to give
/// it no console of its own.
///
/// Needed because `storvald` is a console program, so that a terminal
/// waits for it and reads its exit code, and Windows opens a console
/// window beside the app's window for a console program started by a
/// double click. With the line, a start from a terminal still uses that
/// terminal, and a double click opens the app's window alone.
///
/// The line works on Windows 11 24H2 and later; an older Windows does not
/// read it and opens the console as before. Whether a console opens is
/// checked by hand (docs/todo-ai-dev.md/AD30): this test reads the built
/// program's bytes, which hold the manifest as plain text.
#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn the_windows_program_asks_for_no_console_of_its_own() {
    let program: Vec<u8> = std::fs::read(env!("CARGO_BIN_EXE_storvald")).expect("the built command");
    let has = |text: &str| program.windows(text.len()).any(|bytes| bytes == text.as_bytes());
    assert!(has("consoleAllocationPolicy"), "the program carries no console allocation policy");
    assert!(has(">detached</"), "the policy is not `detached`");
}

/// Red when each call of `storvald` takes 56 ms longer again: Windows needs that
/// to end a program that has `opengl32.dll` loaded (`turbodot::build`).
#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn windows_loads_no_opengl_with_the_program() {
    let file = std::path::Path::new(env!("CARGO_BIN_EXE_storvald"));
    // The one that `rinko test` makes is linked by Rinko, and nobody gets it.
    if file.with_extension("").ends_with("rinko/programs/storvald/storvald") {
        return;
    }
    let program: Vec<u8> = std::fs::read(file).expect("the built command");
    let names: Vec<String> = loaded_with(&program);
    assert!(names.iter().any(|name| name == "kernel32.dll"), "{names:?}");
    assert!(!names.iter().any(|name| name == "opengl32.dll"), "{names:?}");
}

/// The libraries Windows loads as it starts `program`, the bytes of a 64-bit
/// one, from the import table of its file (Microsoft's "PE Format").
#[cfg(all(windows, target_env = "msvc"))]
fn loaded_with(program: &[u8]) -> Vec<String> {
    let number = |at: usize| u32::from_le_bytes(program[at..at + 4].try_into().expect("four bytes")) as usize;
    let head: usize = number(0x3c);
    let sections: usize = head + 24 + (number(head + 20) & 0xffff);
    // Where in the file lies what the program has at `place` in memory.
    let in_file = |place: usize| -> usize {
        let section: usize = (0..).map(|index| sections + 40 * index).find(|at| (number(at + 12)..number(at + 12) + number(at + 16)).contains(&place)).expect("a section has it");
        place - number(section + 12) + number(section + 20)
    };
    let table: usize = in_file(number(head + 24 + 120));
    let names = (0..).map(|index| number(table + 20 * index + 12)).take_while(|name| *name != 0).map(in_file);
    names.map(|at| program[at..].iter().take_while(|byte| **byte != 0).map(|byte| byte.to_ascii_lowercase() as char).collect()).collect()
}
