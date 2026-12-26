//! Statics: those inside the functions of a crate that rustc compiled, and those
//! that are made with another one.

use super::*;

/// One static each, whatever the types it is called with: rustc's, which the
/// crate itself uses too.
const COUNTS: &str = r#"
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

macro_rules! count {
    () => {{
        static COUNT: AtomicU32 = AtomicU32::new(0);
        COUNT.fetch_add(1, Relaxed) + 1
    }};
}

/// The macros' statics come after the one that stands here.
pub fn four<T>(_: T) -> [u32; 4] {
    let first = count!();
    let second = count!() + count!();
    let written = {
        static COUNT: AtomicU32 = AtomicU32::new(100);
        COUNT.fetch_add(1, Relaxed)
    };
    [first, second, written, count!()]
}

macro_rules! count_in_closure {
    () => {
        (|| count!())()
    };
}

/// So do the macros' closures.
pub fn in_closures<T: Copy>(_: T) -> [u32; 3] {
    let written = count_in_closure!();
    let two = || {
        count!();
        count!()
    };
    [(|| count!())(), two() + two(), written]
}

pub struct Kept<T, const N: usize>(pub [T; N]);

impl<T: Copy, const N: usize> Kept<T, N> {
    pub fn count(&self) -> u32 {
        count!()
    }
}

pub trait Counts<U> {
    fn count_all(&self, _: U) -> u32 {
        count!()
    }
}

impl<T, U, const N: usize> Counts<U> for Kept<T, N> {}

pub trait Says {
    fn say(&self) -> u32;
}

impl<T> Says for Vec<T> {
    fn say(&self) -> u32 {
        count!()
    }
}

pub fn from_here() -> String {
    let kept = Kept([1u8; 3]);
    format!("{:?} {:?} {:?}", four(1u8), in_closures(1u8), [kept.count(), kept.count_all(1u8), vec![1u8].say()])
}
"#;

const PROGRAM: &str = r#"
use counts::{Counts, Kept, Says, four, in_closures};

#[derive(Clone, Copy)]
struct Own(u16);

fn from_live() -> String {
    let kept = Kept([Own(7); 2]);
    format!("{:?} {:?} {:?}", four(Own(1)), in_closures(Own(1)), [kept.count(), kept.count_all(Own(1)), vec![Own(1)].say()])
}

fn main() {
    println!("counts = {}", counts::from_here());
    println!("counts = {}", from_live());
    println!("counts = {}", counts::from_here());
}
"#;

/// Red when live code has a second copy of a static, takes one for another, or
/// does not find it.
#[test]
fn live_and_compiled_code_share_the_statics_in_generic_functions() {
    write_all(&folder_of("live-statics/counts"), &[("Cargo.toml", &package("counts")), ("src/lib.rs", COUNTS)]);
    // Not `start_with`: the program of this test's last run has printed all it
    // prints before the project is read.
    let live = Live::begin("live-statics", PROGRAM, "counts = { path = \"counts\" }\n\n[package.metadata.rinko]\ncompiled = [\"counts\"]");
    for counts in ["[1, 2, 100, 1] [1, 3, 1] [1, 1, 1]", "[2, 4, 101, 2] [2, 7, 2] [2, 2, 2]", "[3, 6, 102, 3] [3, 11, 3] [3, 3, 3]"] {
        let printed: News = live.until(TIME_TO_START, |news| matches!(news, News::Printed { .. }));
        assert!(matches!(&printed, News::Printed { line, .. } if *line == format!("counts = {counts}")), "{printed:?}");
    }
}

/// Red when a static that is made with the value of another goes on with the one
/// from before the change.
#[test]
fn a_static_follows_the_ones_it_is_made_with() {
    const SOURCE: &str = r#"
struct Page {
    names: &'static [&'static str],
    first: &'static str,
}

struct Book {
    page: Page,
    names: &'static &'static [&'static str],
}

static BOOK: Book = Book { page: Page { names: PAGE.names, first: PAGE.first }, names: &NAMES };
static PAGE: Page = Page { names: NAMES, first: NAMES[0] };
static NAMES: &[&str] = &["sea"];

fn main() {
    loop {
        println!("names = {:?} {} {:?}", BOOK.page.names, BOOK.page.first, BOOK.names);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;
    let mut live = Live::start("live-static-of-another", SOURCE);
    live.until_printed(r#"names = ["sea"] sea ["sea"]"#);
    live.edit(r#"&["sea"]"#, r#"&["lake", "sea"]"#);
    live.until_printed(r#"names = ["lake", "sea"] lake ["lake", "sea"]"#);
    live.edit(r#"&["lake", "sea"]"#, r#"&["pond"]"#);
    live.until_printed(r#"names = ["pond"] pond ["pond"]"#);
}
