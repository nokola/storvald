// The answer to a question, where something sets it by its address before it is
// read again.

use std::hint::black_box;

#[inline(never)]
fn asked_before(a: u8, x: bool) -> bool {
    let mut is: bool = a < 10;
    *black_box(&mut is) = x;
    let sum: u8 = a / 2 + 1;
    if is { a > 9 && sum > 0 } else { a < 10 }
}

#[inline(never)]
fn too_large(a: u8, x: bool) -> u8 {
    let mut is: bool = a < 10;
    *black_box(&mut is) = x;
    if is {
        return a + 200;
    }
    a / 2 + 1
}

/// Keeps its fields for a panic.
struct Flagged {
    is: bool,
    n: u8,
}

impl Drop for Flagged {
    fn drop(&mut self) {
        print!("<{} {}> ", self.is, self.n);
    }
}

#[inline(never)]
fn kept_for_a_panic(a: u8, x: bool) -> bool {
    let mut one = Flagged { is: false, n: 1 };
    one.is = a < 10;
    one.n = a + 100;
    one.is = x;
    let sum: u8 = a / 2 + 1;
    if one.is { a > 9 && sum > 0 } else { a < 10 }
}

#[inline(never)]
fn sides_kept_for_a_panic(a: u8, b: u8) -> u8 {
    let mut one = Flagged { is: false, n: a };
    let is: bool = one.n < 10;
    let sum: u8 = a + 100;
    one.n = b;
    if is { one.n + 200 } else { sum }
}

#[inline(never)]
fn turned(x: bool, turns: u32) -> u8 {
    let mut one = Flagged { is: x, n: 0 };
    for _ in 0..turns {
        one.is = one.is < true;
        let a: u8 = if one.is { 100 } else { 1 };
        one.n ^= a + 200;
    }
    one.n
}

#[inline(never)]
fn turned_alone(mut is: bool, turns: u32) -> u8 {
    let mut n: u8 = 0;
    for _ in 0..turns {
        is = is < true;
        let a: u8 = if is { 100 } else { 1 };
        n ^= a + 200;
    }
    n
}

/// The answer takes the place of what was asked about.
#[inline(never)]
fn asked_again(mut is: bool, other: bool, turns: u32) -> u8 {
    let mut n: u8 = 0;
    for _ in 0..turns {
        is = is == other;
        if !is {
            let a: u8 = if other { 1 } else { 200 };
            n ^= a + 100;
        }
    }
    n
}

/// The loop ends when `list` says so.
#[inline(never)]
fn ends_early(list: &[bool; 20], until: usize) -> usize {
    let mut goes_on: bool = true;
    let by: *mut bool = black_box(&raw mut goes_on);
    let mut at: usize = 0;
    loop {
        at += 1;
        goes_on = at < until;
        unsafe { *by &= list[at] };
        if !goes_on {
            return at;
        }
    }
}

/// Each number is small until its address is used.
#[inline(never)]
fn grown(list: &[u32], more: u64) -> u64 {
    let (mut at, mut sum): (usize, u64) = (0, 1);
    let until: usize = list.len();
    while at < until {
        let mut one: u64 = u64::from(list[at]);
        *black_box(&mut one) *= more;
        sum += one;
        at += 1;
    }
    sum
}

fn show<T: std::fmt::Debug>(run: impl FnOnce() -> T) {
    println!("{:?}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).ok());
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for a in [3, 20, 100] {
        for x in [false, true] {
            show(|| asked_before(a, x));
            show(|| too_large(a, x));
        }
    }
    for a in [3, 20, 200] {
        for x in [false, true] {
            show(|| kept_for_a_panic(a, x));
        }
        for b in [0, 50, 100] {
            show(|| sides_kept_for_a_panic(a, b));
        }
    }
    for turns in 0..3 {
        for x in [false, true] {
            show(|| turned(x, turns));
            show(|| turned_alone(x, turns));
            show(|| asked_again(x, true, turns));
            show(|| asked_again(x, false, turns));
        }
    }
    for early in [3, 4, 5, 6, 7, 19] {
        let mut list: [bool; 20] = [true; 20];
        list[early] = false;
        println!("{} {}", ends_early(&list, 15), ends_early(&list, 2));
    }
    for more in [1, 1 << 40, 1 << 62, 1 << 63] {
        show(|| grown(&[2, 2, 2, 2, 2, 2, 2, 2], more));
        show(|| grown(&[1, 3, 1, 3, 1], more));
    }
}
