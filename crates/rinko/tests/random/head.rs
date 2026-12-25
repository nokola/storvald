//! What every made-up program starts with.

pub const HEAD: &str = r#"
// An index that is always outside of its list is a panic like any other.
#![allow(unconditional_panic, arithmetic_overflow)]

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    left: u32,
    both: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Nothing,
    One(u32),
    Two { a: u32, pair: Pair },
}

impl Kind {
    fn number(&self) -> u32 {
        match self {
            Kind::Nothing => 7,
            Kind::One(one) => one.wrapping_mul(3),
            Kind::Two { a, pair } => a ^ pair.sum(),
        }
    }
}

impl Pair {
    fn sum(self) -> u32 {
        self.left.wrapping_add(self.both.0).wrapping_sub(self.both.1)
    }

    fn turn(&mut self) {
        *self = Pair { left: self.both.0, both: (self.both.1, self.left) };
    }
}

#[derive(Clone, Copy)]
struct Ring {
    next: &'static Ring,
    value: u32,
}

impl std::fmt::Debug for Ring {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{}", self.value)
    }
}

static ONE: Ring = Ring { next: &TWO, value: 1 };
static TWO: Ring = Ring { next: &THREE, value: 22 };
static THREE: Ring = Ring { next: &ONE, value: 333 };

/// Runs it from many places to many others.
fn show_loop(run: fn(&[u8], usize, usize, &mut [u8; 9]) -> String) {
    let list: [u8; 14] = [3, 1, 4, 1, 5, 9, 2, 60, 5, 3, 5, 80, 9, 7];
    for (from, until) in [(0, 0), (1, 2), (1, 5), (0, 9), (2, 8), (1, 13), (3, 14), (5, 15), (9, 4), (12, 40)] {
        for length in [14, 6] {
            let mut to: [u8; 9] = [0; 9];
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&list[..length], from, until, &mut to)));
            println!("{from} {until} {length}: {:?} {to:?}", result.ok());
        }
    }
}

/// A small number that nothing knows before the program runs.
#[inline(never)]
fn fresh() -> u32 {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(3);
    COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed).wrapping_mul(7) % 11
}

fn add_to(to: &mut u32, more: u32) -> u32 {
    let old: u32 = *to;
    *to = to.wrapping_add(more);
    old
}

/// Prints itself as it is when it is dropped, or when a panic does that.
struct Watch {
    count: u32,
    pair: Pair,
    maybe: Option<u32>,
    more: ([u32; 2], bool),
}

impl Drop for Watch {
    fn drop(&mut self) {
        print!("<{} {:?} {:?} {:?}> ", self.count, self.pair, self.maybe, self.more);
    }
}

const SMALL: [u32; 5] = [9, 1, 77, 4, 30];

/// Says when it is dropped. Some panic then, but only once and never on the
/// way of another panic: that would end the program.
struct Loud {
    number: u32,
    breaks: bool,
}

impl Drop for Loud {
    fn drop(&mut self) {
        print!("<{}> ", self.number);
        if std::mem::take(&mut self.breaks) && !std::thread::panicking() {
            panic!("dropped");
        }
    }
}

fn loud(number: u32) -> Loud {
    Loud { number: number % 1000, breaks: number % 11 == 5 }
}

enum Held {
    Nothing,
    One(Loud),
    Two(Loud, Loud),
    Boxed(Box<(Loud, Loud)>, Loud),
}

fn held(number: u32) -> Held {
    match number % 4 {
        0 => Held::Nothing,
        1 => Held::One(loud(number)),
        2 => Held::Two(loud(number), loud(number / 2)),
        _ => Held::Boxed(Box::new((loud(number), loud(number / 2))), loud(number / 3)),
    }
}

struct Case {
    one: Loud,
    two: (Loud, Loud),
    three: Held,
}

fn case(number: u32) -> Case {
    Case { one: loud(number), two: (loud(number / 2), loud(number / 3)), three: held(number / 5) }
}

struct Grid {
    cells: Vec<u8>,
    more: Vec<u8>,
}

// One of the program's own stays a call in a loop.
use std::convert::identity as through;
use std::hint::black_box;

fn put<T>(to: &mut T, new: T) {
    *to = new;
}

/// Moves, and has nothing to drop. Too large for registers: a function that
/// gets one may have the caller's own.
#[derive(Clone, Debug, PartialEq)]
struct Token {
    number: u32,
    pair: Pair,
    more: [u32; 3],
}

fn token(number: u32, more: u32) -> Token {
    Token { number, pair: Pair { left: more, both: (number / 2, 3) }, more: [4, number, 6] }
}

impl Token {
    fn add(&mut self, more: u32) {
        self.number = self.number.wrapping_add(more);
        self.more[1] ^= more;
        self.pair.turn();
    }

    fn turned(mut self, more: u32) -> Token {
        self.pair.both.0 = self.number;
        self.add(more);
        self
    }

    fn both(&self) -> u32 {
        self.number ^ self.pair.sum() ^ self.more[1]
    }
}

/// Looks at a value by its address.
#[inline(never)]
fn show<T: std::fmt::Debug>(one: &T) {
    print!("{one:?} ");
}

/// Sets a value by its address.
#[inline(never)]
fn change<T>(to: &mut T, new: T) {
    *to = new;
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Last {
    maybe: Option<u32>,
    count: u32,
}

const WORDS: [&str; 4] = ["", "a", "bc", "def"];

fn show_kept(run: fn(&[u32]) -> String) {
    for list in [&[1, 2, 2, 3][..], &[], &[5], &[5, 5, 5], &[0, 3, 3, 0, 7, 7, 7, 1, 2, 1, 2], &[4, 4, 6, 6, 4, 9, 9, 9, 8, 0, 0]] {
        println!("{} {}", list.len(), run(list));
    }
}

fn show_moves(run: fn(u32)) {
    for x in 0..12 {
        let result = std::panic::catch_unwind(|| run(x * x));
        println!("{x} {}", result.is_ok());
    }
}

fn rows_of(count: u32) -> Vec<[u32; 3]> {
    (0..count).map(|one| [one, one * 7 + 1, 5]).collect()
}

/// Gets the list, and drops it.
fn last_of(mut rows: Vec<[u32; 3]>) -> u32 {
    rows.pop().map_or(9, |last| last[1] % 100)
}

fn show_items(run: fn(usize, usize) -> u32) {
    for at in 0..4 {
        for near in [0, 1, 2, 4] {
            let result = std::panic::catch_unwind(|| run(at, near));
            println!("{at} {near} {:?}", result.ok());
        }
    }
}

fn show_numbers(run: fn(i64) -> String) {
    for x in [0, 1, 2, 3, 5, 8, 9, 20, 31, 40, 64, 100, 126, 127, 128, 200, 255, 256, 32767, 65535, 1 << 31, (1 << 32) - 2, i64::MAX, -1, -2, -5, -9, -100, -128, -129, -32768, i64::MIN] {
        println!("{x} {:?}", std::panic::catch_unwind(|| run(x)).ok());
    }
}

fn larger<'a>(one: &'a u32, other: &'a u32) -> &'a u32 {
    if one > other { one } else { other }
}
"#;
