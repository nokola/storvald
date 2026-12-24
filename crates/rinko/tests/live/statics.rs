//! Statics inside the functions of a crate that rustc compiled.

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

pub fn in_closures<T: Copy>(_: T) -> [u32; 2] {
    let two = || {
        count!();
        count!()
    };
    [(|| count!())(), two() + two()]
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
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-statics/counts");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"counts\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
    std::fs::write(folder.join("src/lib.rs"), COUNTS).unwrap();
    let live = Live::start_with("live-statics", PROGRAM, "counts = { path = \"counts\" }\n\n[package.metadata.rinko]\ncompiled = [\"counts\"]");
    for counts in ["[1, 2, 100, 1] [1, 3] [1, 1, 1]", "[2, 4, 101, 2] [2, 7] [2, 2, 2]", "[3, 6, 102, 3] [3, 11] [3, 3, 3]"] {
        let printed: String = live.until_printed("counts =");
        assert_eq!(printed, format!("counts = {counts}"));
    }
}
