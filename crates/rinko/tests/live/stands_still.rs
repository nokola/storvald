//! A program that stands still while a change is on its way to it, as with the
//! PC asleep, and one whose connection with Rinko is cut.

use super::*;

/// Each line has the program's id behind it.
const COUNTER: &str = r#"
fn say(at: u32) {
    println!("counted = {at} in = {}", std::process::id());
}

fn main() {
    let mut at = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
"#;

/// Has every thread of the program `id` stand still, or go on.
#[cfg(windows)]
fn hold(id: u32, is_held: bool) {
    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherits: i32, id: u32) -> isize;
        fn CloseHandle(handle: isize) -> i32;
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(process: isize) -> i32;
        fn NtResumeProcess(process: isize) -> i32;
    }
    // SAFETY: the program is this test's own, and the handle is open for the
    // call.
    let status: i32 = unsafe {
        let process: isize = OpenProcess(PROCESS_SUSPEND_RESUME, 0, id);
        let status: i32 = if is_held { NtSuspendProcess(process) } else { NtResumeProcess(process) };
        CloseHandle(process);
        status
    };
    assert_eq!(status, 0, "{id}");
}

#[cfg(unix)]
fn hold(id: u32, is_held: bool) {
    let signal: &str = if is_held { "-STOP" } else { "-CONT" };
    assert!(std::process::Command::new("kill").args([signal, &id.to_string()]).status().unwrap().success());
}

/// Red when nobody says that a change is not in the program, when Rinko waits
/// for the program and hears nothing else, or when the program starts anew.
#[test]
fn a_program_that_stood_still_goes_on_with_what_changed() {
    let mut live = Live::start("stands-still", COUNTER);
    let line: String = live.until_printed("counted =");
    let id: u32 = number_in(line.split_once("in").unwrap().1);
    hold(id, true);
    // More than the system keeps for a program that reads nothing.
    let long: String = "many letters ".repeat(200_000);
    live.edit("counted = {at}", "held = {at}");
    live.until_changed();
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::IsBehind(true)));
    for (old, new) in [("fn say(at: u32) {", &*format!("const LONG: &str = \"{long}\";\n\nfn say(at: u32) {{\n    std::hint::black_box(LONG);")), ("many letters \";", "many letters! \";"), ("held = {at}", "went on = {at}")] {
        live.edit(old, new);
        live.until_changed();
    }
    hold(id, false);
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::IsBehind(false)));
    let line: String = live.until_printed("went on =");
    assert!(number_in(&line) > 1 && line.ends_with(&format!(" {id}")), "it did not start again: {line}");
    live.edit("went on = {at}", "saved = {at}");
    live.until_printed("saved =");
}

/// Rinko ends the program, and the next change starts it.
///
/// Red when Rinko goes on with a program it no longer reaches.
#[test]
fn a_cut_connection_ends_the_program_and_a_change_starts_it() {
    let cut: &str = if cfg!(windows) {
        "#[link(name = \"ws2_32\")]\nunsafe extern \"system\" {\n    fn shutdown(socket: usize, how: i32) -> i32;\n}\n"
    } else {
        "unsafe extern \"C\" {\n    fn shutdown(socket: i32, how: i32) -> i32;\n}\n"
    };
    let mut live = Live::start("cut", &format!("{cut}{COUNTER}"));
    let line: String = live.until_printed("counted =");
    // Every socket the program has. Another handle is none, and nothing happens
    // to it.
    live.edit("    println!(\"counted", "    (3..4000).for_each(|handle| _ = unsafe { shutdown(handle, 2) });\n    println!(\"counted");
    // On Linux and macOS the program notices, and ends by itself. On Windows it
    // doesn't, so Rinko says `LostConnection` and ends it.
    let mut is_told: bool = false;
    live.until(TIME_TO_CHANGE, |news| {
        is_told |= matches!(news, News::LostConnection);
        matches!(news, News::Ended { .. })
    });
    assert!(is_told || cfg!(unix), "nobody says why");
    live.edit("    (3..4000).for_each(|handle| _ = unsafe { shutdown(handle, 2) });\n", "");
    live.edit("counted =", "started =");
    let now: String = live.until_printed("started =");
    assert_ne!(line.split_once("in"), now.split_once("in"), "another program");
}
