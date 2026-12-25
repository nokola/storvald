// A function may write over what it was given. What was read of that before the
// call stays as it was.

use std::hint::black_box;
use std::ptr;

struct Big {
    numbers: [u64; 5],
    count: u64,
}

#[inline(never)]
fn spoil(mut big: Big) -> u64 {
    big.count = black_box(big.count + 100);
    big.numbers.iter_mut().for_each(|one| *one = black_box(*one + 100));
    big.numbers.iter().sum::<u64>() + big.count
}

#[inline(never)]
fn field_before(big: Big) -> (u64, u64) {
    let count: u64 = big.count;
    let sum: u64 = spoil(big);
    (sum, count)
}

#[inline(never)]
fn list_before(big: Big) -> (u64, [u64; 5]) {
    let numbers: [u64; 5] = big.numbers;
    let sum: u64 = spoil(big);
    (sum, numbers)
}

#[inline(never)]
fn sum_before(big: Big) -> (u64, u64) {
    let more: u64 = big.count + 5;
    let sum: u64 = spoil(big);
    (sum, more - 2)
}

#[inline(never)]
fn asked_before(big: Big) -> (u64, bool) {
    let is_small: bool = big.count < 50;
    let sum: u64 = spoil(big);
    (sum, is_small && sum > 0)
}

#[inline(never)]
fn in_turns(count: u64) -> (u64, u64) {
    let (mut sum, mut counts): (u64, u64) = (0, 0);
    for turn in 0..count {
        let big = Big { numbers: [turn; 5], count: black_box(turn) };
        let count: u64 = big.count;
        sum += spoil(big);
        counts += count;
    }
    (sum, counts)
}

/// With `ptr::read` one value is there twice.
#[inline(never)]
fn read_before(big: Big) -> (u64, u64) {
    let early: Big = unsafe { ptr::read(&big) };
    let sum: u64 = spoil(big);
    (sum, early.count)
}

#[inline(never)]
fn read_before_and_moved(big: Big) -> (u64, u64) {
    let early: Big = unsafe { ptr::read(&big) };
    let one: Big = big;
    let sum: u64 = spoil(one);
    (sum, early.numbers[1])
}

#[inline(never)]
fn read_again(big: Big) -> u64 {
    let one: Big = big;
    let mut sum: u64 = 0;
    for _ in 0..3 {
        sum += spoil(unsafe { ptr::read(&one) });
    }
    sum
}

#[inline(never)]
fn read_part(both: (Big, u64)) -> (u64, u64) {
    let early: Big = unsafe { ptr::read(&both.0) };
    let sum: u64 = spoil(both.0);
    (sum, early.count + both.1)
}

#[inline(never)]
fn spoil_list(mut list: [u64; 6]) -> u64 {
    list.iter_mut().for_each(|one| *one = black_box(*one + 100));
    list.iter().sum()
}

#[inline(never)]
fn mapped(big: [u64; 6]) -> u64 {
    let mut sum: u64 = 0;
    for _ in 0..3 {
        sum += Some(big).map(spoil_list).unwrap_or(0);
    }
    sum
}

#[inline(never)]
fn mapped_twice(big: [u64; 6]) -> (u64, u64, u64) {
    let first: u64 = Some(big).map(spoil_list).unwrap_or(0);
    let second: u64 = std::convert::identity(spoil_list)(std::convert::identity(big));
    (first, second, big[0])
}

/// Each turn gets the list as it was.
#[inline(never)]
fn taken_from_behind(from: &[u64; 6]) -> u64 {
    let list: [u64; 6] = std::convert::identity(*from);
    let mut sum: u64 = 0;
    for _ in 0..3 {
        sum += spoil_list(list);
    }
    sum
}

struct Pair(u32, u32);

/// Reads the value and leaves it where it is.
#[inline(never)]
fn read_and_set(pair: Pair, other: Pair) -> (u32, u32) {
    let mut pair: Pair = black_box(pair);
    let at: *mut Pair = black_box(&raw mut pair);
    let old: Pair = unsafe { ptr::read(&pair) };
    unsafe { ptr::write(at, other) };
    (old.0, unsafe { ptr::read(at) }.0)
}

fn main() {
    let new = || Big { numbers: [1, 2, 3, 4, 5], count: 6 };
    println!("{:?}", field_before(new()));
    println!("{:?}", list_before(new()));
    println!("{:?}", sum_before(new()));
    println!("{:?}", asked_before(new()));
    println!("{:?}", in_turns(4));
    println!("{:?}", read_before(new()));
    println!("{:?}", read_before_and_moved(new()));
    println!("{:?}", read_again(new()));
    println!("{:?}", read_part((new(), 7)));
    println!("{:?}", mapped([1, 2, 3, 4, 5, 6]));
    println!("{:?}", mapped_twice([1, 2, 3, 4, 5, 6]));
    println!("{}", taken_from_behind(&[1, 2, 3, 4, 5, 6]));
    println!("{:?}", read_and_set(Pair(1, 2), Pair(3, 4)));
}
