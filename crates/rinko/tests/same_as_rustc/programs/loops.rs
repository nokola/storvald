// Short loops around every edge: few turns, an end near the type's largest
// number, a sum that gets too large and an index outside of its list at each
// turn. What is done before a panic has to be there after it.

use std::cell::Cell;
use std::fmt::Debug;
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn show(name: &str, work: impl FnOnce() -> String) {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(result) => println!("{name}: {result}"),
        Err(_) => println!("{name}: panicked"),
    }
}

macro_rules! sums {
    ($($name:ident $ty:ty),*) => {
        $(
            #[inline(never)]
            fn $name(list: &[u8], first: $ty) -> $ty {
                let mut sum: $ty = first;
                for one in list {
                    sum += *one as $ty;
                }
                sum
            }
        )*
    };
}

sums!(sum_u8 u8, sum_u16 u16, sum_u32 u32, sum_u64 u64, sum_usize usize, sum_i8 i8, sum_i32 i32, sum_i64 i64, sum_u128 u128);

#[inline(never)]
fn sum_same(list: &[u32]) -> u32 {
    let mut sum: u32 = 0;
    for one in list {
        sum += one;
    }
    sum
}

/// Doubles: both sides of the sum are the last result.
#[inline(never)]
fn double(times: usize) -> u16 {
    let mut number: u16 = 1;
    for _ in 0..times {
        number += number;
    }
    number
}

/// The sum so far says where the next number is.
#[inline(never)]
fn jumps(list: &[u8], times: usize) -> u8 {
    let mut at: u8 = 0;
    for _ in 0..times {
        at += list[at as usize];
    }
    at
}

/// The caller sees each number that was reached.
#[inline(never)]
fn into_place(list: &[u8], sum: &mut u8) {
    for one in list {
        *sum += one;
    }
}

struct Left<'a>(&'a Cell<u32>, u32);

impl Drop for Left<'_> {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

/// `drop` sees how many turns were done.
#[inline(never)]
fn with_drop(list: &[u8], left: &Cell<u32>) -> u8 {
    let mut done = Left(left, 0);
    let mut sum: u8 = 0;
    for one in list {
        sum += one;
        done.1 += 1;
    }
    sum
}

#[inline(never)]
fn neighbours(list: &[u32], from: usize, until: usize) -> u32 {
    let mut found: u32 = 0;
    for at in from..until {
        if list[at - 1] < list[at] {
            found += 1;
        }
        found += (list[at] > list[at + 1]) as u32;
    }
    found
}

#[inline(never)]
fn smooth(from: &[i32], to: &mut [i32]) {
    for at in 1..to.len() {
        to[at] = from[at - 1] + from[at] * 2 + from[at + 1];
    }
}

#[inline(never)]
fn backwards(list: &[u32], mut at: usize) -> u32 {
    let mut found: u32 = 0;
    while at > 0 {
        at -= 1;
        found = found.wrapping_mul(31).wrapping_add(list[at]);
    }
    found
}

#[inline(never)]
fn by_step(list: &[u32], step: usize, until: usize) -> u32 {
    let (mut at, mut found): (usize, u32) = (0, 0);
    while at < until {
        found = found.wrapping_mul(31) ^ list[at];
        at += step;
    }
    found
}

macro_rules! counts {
    ($($name:ident $ty:ty),*) => {
        $(
            mod $name {
                /// To the end and not past it.
                #[inline(never)]
                pub fn below(mut at: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    while at < end {
                        turns = turns.wrapping_mul(3).wrapping_add(at as u32);
                        at += 1;
                    }
                    turns
                }

                /// Too large before it is there.
                #[inline(never)]
                pub fn by_three(mut at: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    while at < end {
                        turns += 1;
                        at += 3;
                    }
                    turns
                }

                #[inline(never)]
                pub fn down(mut at: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    while end < at {
                        turns += 1;
                        at -= 1;
                    }
                    turns
                }

                /// All the way around.
                #[inline(never)]
                pub fn until_same(mut at: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    while at != end && turns < 1000 {
                        turns += 1;
                        at = at.wrapping_add(1);
                    }
                    turns
                }

                #[inline(never)]
                pub fn until_same_down(mut at: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    loop {
                        if at == end {
                            return turns;
                        }
                        turns ^= at as u32;
                        at = at.wrapping_sub(1);
                    }
                }

                #[inline(never)]
                pub fn range(from: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    for at in from..end {
                        turns = turns.wrapping_mul(5).wrapping_add(at as u32);
                    }
                    turns
                }

                #[inline(never)]
                pub fn with_end(from: $ty, end: $ty) -> u32 {
                    let mut turns: u32 = 0;
                    for at in from..=end {
                        turns = turns.wrapping_mul(5).wrapping_add(at as u32);
                    }
                    turns
                }
            }
        )*
    };
}

counts!(count_u8 u8, count_i8 i8, count_u16 u16, count_i32 i32, count_u64 u64, count_i64 i64, count_usize usize);

macro_rules! show_counts {
    ($($name:ident $ty:ty),*) => {
        $(
            for far in 0..11 {
                let (low, high): ($ty, $ty) = (black_box(<$ty>::MIN), black_box(<$ty>::MAX));
                let name: String = format!("{} {far}", stringify!($name));
                show(&name, || {
                    let turns: [u32; 11] = [
                        $name::below(high - far, high),
                        $name::below(low, low + far),
                        $name::down(high, high - far),
                        $name::down(low + far, low),
                        $name::until_same(high - far, high),
                        $name::until_same(high - far, low + 2),
                        $name::until_same_down(low + far, high - 2),
                        $name::range(high - far, high),
                        $name::range(low + far, low),
                        $name::with_end(high - far, high),
                        $name::with_end(low + far, low + 3),
                    ];
                    format!("{turns:?}")
                });
                show(&name, || $name::by_three(high - far, high).to_string());
            }
        )*
    };
}

/// Works an answer out in each way of a question, with no jump.
#[inline(never)]
fn alive(cell: u8, near: u8) -> bool {
    matches!((cell, near), (1, 2 | 3) | (0, 3))
}

#[inline(never)]
fn both(left: i32, right: i32, is_open: bool) -> (bool, bool, bool) {
    let inside: bool = if is_open { left < right } else { left <= right };
    let outside: bool = match left {
        0 => right > 7,
        1 => right == 3 || right == 5,
        2 => true,
        _ => right != left,
    };
    (inside, outside, !is_open && left > 1 && right < 5)
}

fn widths<T: Debug>(name: &str, sum: impl Fn(&[u8], u8) -> T) {
    for count in 0..10usize {
        for large in 0..count.max(1) {
            // The last ones are too much from `large` on, one turn after the
            // other.
            let list: Vec<u8> = (0..count).map(|at| if at == large { 9 } else { 0 }).collect();
            show(&format!("{name} {count} {large}"), || format!("{:?}", sum(black_box(&list), 8)));
        }
    }
}

fn main() {
    // Without the file, whose name is another one for Rinko than for rustc.
    std::panic::set_hook(Box::new(|info| {
        let at = info.location().unwrap();
        println!("{}:{} {}", at.line(), at.column(), info.payload_as_str().unwrap());
    }));
    widths("u8", |list, room| sum_u8(list, u8::MAX - room));
    widths("u16", |list, room| sum_u16(list, u16::MAX - u16::from(room)));
    widths("u32", |list, room| sum_u32(list, u32::MAX - u32::from(room)));
    widths("u64", |list, room| sum_u64(list, u64::MAX - u64::from(room)));
    widths("usize", |list, room| sum_usize(list, usize::MAX - usize::from(room)));
    widths("i8", |list, room| sum_i8(list, i8::MAX - room as i8));
    widths("i32", |list, room| sum_i32(list, i32::MAX - i32::from(room)));
    widths("i64", |list, room| sum_i64(list, i64::MAX - i64::from(room)));
    widths("u128", |list, room| sum_u128(list, u128::MAX - u128::from(room)));
    for count in 0..20 {
        show("double", || double(black_box(count)).to_string());
    }
    for list in [&[1u32, 2, 3][..], &[u32::MAX, 1], &[1, 1, 1, u32::MAX, 5, 6], &[u32::MAX / 4; 5], &[u32::MAX / 4; 4]] {
        show("same type", || sum_same(black_box(list)).to_string());
    }
    let steps: Vec<u8> = (0..60).map(|at| if at < 50 { at % 7 + 1 } else { 250 }).collect();
    for times in 0..30 {
        show("jumps", || jumps(black_box(&steps), times).to_string());
    }
    for count in 0..12 {
        let mut sum: u8 = 200;
        show("into place", || {
            into_place(black_box(&vec![9; count]), &mut sum);
            String::new()
        });
        let left = Cell::new(99);
        show("with drop", || with_drop(black_box(&vec![40; count]), &left).to_string());
        println!("{sum} {}", left.get());
    }
    let numbers: Vec<u32> = (0..14u32).map(|at| at * 7 % 11).collect();
    for from in 0..5 {
        for until in 0..16 {
            show(&format!("neighbours {from} {until}"), || neighbours(black_box(&numbers), from, until).to_string());
        }
    }
    let from: Vec<i32> = (0..9).map(|at| if at == 6 { i32::MAX / 2 } else { at }).collect();
    for count in 0..12 {
        for length in 0..from.len() {
            let mut to: Vec<i32> = vec![-1; count];
            show("smooth", || {
                smooth(black_box(&from[..length]), &mut to);
                String::new()
            });
            println!("{to:?}");
        }
    }
    for at in 0..18 {
        show("backwards", || backwards(black_box(&numbers), at).to_string());
    }
    for step in 1..7 {
        for until in [0, 1, 3, 5, 13, 14, 15, 20] {
            show(&format!("by step {step} {until}"), || by_step(black_box(&numbers), step, until).to_string());
        }
    }
    show("huge step", || by_step(black_box(&numbers), usize::MAX / 2 + 1, usize::MAX).to_string());
    show_counts!(count_u8 u8, count_i8 i8, count_u16 u16, count_i32 i32, count_u64 u64, count_i64 i64, count_usize usize);
    for cell in 0..3 {
        println!("{:?}", (0..9).map(|near| alive(black_box(cell), near)).collect::<Vec<bool>>());
    }
    for left in -1..5 {
        println!("{:?}", (-1..9).map(|right| both(black_box(left), right, right % 2 == 0)).collect::<Vec<_>>());
    }
}
