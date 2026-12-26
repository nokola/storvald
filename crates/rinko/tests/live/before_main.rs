//! What a system runs before `main`, where a linker made the program: so a `#[ctor]`
//! runs, and so what `inventory::submit!` has comes into its list.

use super::once::at_next_start;
use super::*;

/// A list that other crates put names into before `main`, as `inventory` has it.
const NAMES: &str = r#"
use std::fmt::Display;
use std::sync::atomic::{AtomicPtr, Ordering};

pub struct Node {
    pub name: &'static (dyn Display + Sync),
    pub next: AtomicPtr<Node>,
}

static FIRST: AtomicPtr<Node> = AtomicPtr::new(std::ptr::null_mut());

pub fn add(node: &'static Node) {
    node.next.store(FIRST.swap(&raw const *node as *mut Node, Ordering::Relaxed), Ordering::Relaxed);
}

pub fn names() -> String {
    let next = |node: &AtomicPtr<Node>| unsafe { node.load(Ordering::Relaxed).as_ref() };
    let mut names: Vec<String> = std::iter::successors(next(&FIRST), |node| next(&node.next)).map(|node| node.name.to_string()).collect();
    names.sort();
    names.join(", ")
}

#[macro_export]
macro_rules! submit {
    ($name:expr) => {
        const _: () = {
            static NODE: $crate::Node = $crate::Node { name: &$name, next: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) };
            extern "C" fn add() {
                $crate::add(&NODE);
            }
            #[used]
            #[cfg_attr(windows, unsafe(link_section = concat!(".CRT$X", "CU")))]
            #[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func,mod_init_funcs"))]
            #[cfg_attr(all(unix, not(target_os = "macos")), unsafe(link_section = concat!(".init_array.", 500)))]
            static ADD: extern "C" fn() = add;
        };
    };
}

submit!("compiled");
"#;

const DEPENDENCIES: &str = "names = { path = \"names\" }\n\n[package.metadata.rinko]\ncompiled = [\"names\"]\n";

fn write_names(project: &str) {
    write_all(&folder_of(project), &[("names/Cargo.toml", &package("names")), ("names/src/lib.rs", NAMES)]);
}

#[test]
fn it_runs_once_before_main_and_again_with_each_start() {
    const PROGRAM: &str = r#"
mod parts {
    names::submit!("a module");
}

names::submit!("main");

const NAMED: () = {
    names::submit!("a constant");
};

#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCB"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(all(unix, not(target_os = "macos")), unsafe(link_section = ".init_array"))]
static BY_HAND: extern "C" fn() -> i32 = by_hand;

extern "C" fn by_hand() -> i32 {
    _ = THREAD.set(std::thread::current().name().unwrap_or("none").to_string());
    0
}

static THREAD: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn main() {
    more::more();
    loop {
        println!("names = {} by {}", names::names(), THREAD.get().unwrap());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;
    write_names("live-before-main");
    let more: String = package("more") + "\n[dependencies]\nnames = { path = \"../names\" }\n";
    write_all(&folder_of("live-before-main"), &[("more/Cargo.toml", &more), ("more/src/lib.rs", "names::submit!(\"another crate\");\npub fn more() {}\n")]);
    let mut live = Live::start_with("live-before-main", PROGRAM, &format!("more = {{ path = \"more\" }}\n{DEPENDENCIES}"));
    let first: String = live.until_printed("names =");
    assert_eq!(first, "names = a constant, a module, another crate, compiled, main by main");

    for (edits, says, line) in [
        (("submit!(\"main\")", "submit!(\"home\")"), "your change in `submit!` shows only at a start", "compiled, home by main"),
        (("fn main() {\n", "names::submit!(\"zebra\");\n\nfn main() {\n"), "your change in `submit!` shows only at a start", "compiled, home, zebra by main"),
        (("(std::thread::current().name().unwrap_or(\"none\").to_string())", "(\"nobody\".to_string())"), "your change in `by_hand` shows only at a start", "compiled, home, zebra by nobody"),
        (("names::submit!(\"zebra\");\n", ""), "`main` changed while it ran", "compiled, home by nobody"),
        // rustc has all statics in the program, those in functions too.
        (("    more::more();\n", "    more::more();\n    names::submit!(\"inner\");\n"), "`main` changed while it ran", "compiled, home, inner by nobody"),
    ] {
        let News::StartsAgain { changed, why } = live.edit_all(&[edits]) else { panic!("{says}") };
        assert_eq!((changed.len(), why.as_str()), (0, says));
        assert!(live.until_printed(line).ends_with(line), "{line}");
    }
}

/// Red when an edit gives a part of the list its first value again: that has no next one,
/// and the list ends there.
#[test]
fn a_program_with_a_window_keeps_its_list_until_the_next_start() {
    const GAME: &str = r#"
struct Kind(&'static str, u32);

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.0, self.1)
    }
}

names::submit!(Kind("old", 1));

struct Game;

impl window::App for Game {
    fn frame(&mut self) {
        println!("names = {}", names::names());
    }
}

fn main() {
    window::start(Game);
}
"#;
    write_names("live-before-main-window");
    let mut live = Live::start_with("live-before-main-window", GAME, &(with_window() + DEPENDENCIES));
    let first: &str = "names = compiled, old 1";
    assert_eq!(live.until_printed("names ="), first);
    assert_eq!(at_next_start(&mut live, ("\"old\", 1", "\"old\", 2")), ["submit!"]);
    assert!(matches!(live.edit_all(&[("struct Game;\n", "names::submit!(Kind(\"new\", 3));\n\nstruct Game;\n")]), News::Changed { .. }));
    assert_eq!(live.until_printed("names ="), first);

    // The new code would read the old values as others.
    let News::StartsAgain { why, .. } = live.edit_all(&[("str, u32", "str, u64")]) else { panic!("it goes on") };
    assert_eq!(why, "what ran before `main` holds a value that changed");
    assert_eq!(live.until_printed("new"), "names = compiled, new 3, old 2");
}
