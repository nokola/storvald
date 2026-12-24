//! A program that starts its own file again, as Storvald does with its keeper.

use super::Live;

const PARENT: &str = r#"
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static ROUNDS: AtomicU32 = AtomicU32::new(10);

fn size() -> u32 {
    4
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["as a child"] {
        println!("size {} round {} {:?}", size(), ROUNDS.load(Ordering::Relaxed), std::env::var("RINKO_LISTENS"));
        std::process::exit(3);
    }
    loop {
        ROUNDS.fetch_add(1, Ordering::Relaxed);
        let child = Command::new(std::env::current_exe().unwrap()).arg("as a child").output().unwrap();
        println!("the child ended with {:?} and said: {}", child.status.code(), String::from_utf8_lossy(&child.stdout).trim());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
"#;

#[test]
fn a_program_that_starts_itself_runs_the_code_as_it_is_then() {
    let mut live = Live::start("starts_itself", PARENT);
    // Its statics are new, and it is not tied to Rinko.
    let said = |size: u32| format!("the child ended with Some(3) and said: size {size} round 10 Err(NotPresent)");
    live.until_printed(&said(4));
    live.edit("    4\n", "    twice(4)\n");
    live.edit("fn main() {", "fn twice(number: u32) -> u32 {\n    number * 2\n}\n\nfn main() {");
    live.until_printed(&said(8));
}
