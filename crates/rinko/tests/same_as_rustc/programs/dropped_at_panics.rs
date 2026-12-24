// What a panic drops, while its fields change in a loop: each `drop` has to
// see them as they are when the panic comes.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local!(static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

fn see(text: String) {
    SEEN.with_borrow_mut(|seen| seen.push(text));
}

struct Counter<'a> {
    left: &'a Cell<usize>,
    count: usize,
    last: Option<u32>,
}

impl Drop for Counter<'_> {
    fn drop(&mut self) {
        self.left.set(self.count);
        see(format!("counter {} {:?}", self.count, self.last));
    }
}

fn index(items: &[u32], until: usize, left: &Cell<usize>) -> u32 {
    let mut counter = Counter { left, count: 0, last: None };
    let mut sum: u32 = 0;
    while counter.count < until {
        sum += items[counter.count];
        counter.last = Some(sum);
        counter.count += 1;
    }
    sum
}

fn overflow(items: &[u8], left: &Cell<usize>) -> u8 {
    let mut counter = Counter { left, count: 100, last: Some(7) };
    let mut sum: u8 = 0;
    for item in items {
        counter.count += 1;
        sum += *item;
        counter.last = None;
    }
    sum
}

/// Two of them, one in the other's list.
fn two(numbers: &[i32], left: &Cell<usize>, right: &Cell<usize>) -> i32 {
    let mut first = Counter { left, count: 0, last: None };
    let mut sum: i32 = 0;
    for number in numbers {
        first.count += 2;
        let mut second = Counter { left: right, count: first.count * 10, last: Some(first.count as u32) };
        sum += 100 / *number;
        second.count += 1;
        first.last = second.last;
    }
    sum
}

struct Pair<'a> {
    number: u64,
    inner: (Counter<'a>, [u16; 2]),
}

/// A field of a field.
fn nested(numbers: &[u64], left: &Cell<usize>) -> u64 {
    let mut pair = Pair { number: 1, inner: (Counter { left, count: 0, last: None }, [1, 2]) };
    for (at, number) in numbers.iter().enumerate() {
        pair.inner.0.count = at;
        pair.inner.1[at % 2] += 1;
        pair.number *= *number;
        pair.inner.0.last = Some(u32::from(pair.inner.1[0]));
    }
    pair.number
}

/// Set again in the loop, and there only on some ways.
fn sometimes(numbers: &[u32], left: &Cell<usize>) -> u32 {
    let mut kept: Counter;
    let mut sum: u32 = 0;
    let mut at: usize = 0;
    loop {
        let number: u32 = numbers[at];
        if number > 2 {
            kept = Counter { left, count: at, last: Some(number) };
            if number > 4 {
                drop(kept);
            } else {
                sum += 6 / (number - 3);
                kept.count += 1;
            }
        }
        at += 1;
    }
}

struct Length<'a> {
    of: &'a mut usize,
    now: usize,
}

impl Length<'_> {
    fn next(&mut self) -> usize {
        self.now += 1;
        self.now - 1
    }
}

impl Drop for Length<'_> {
    fn drop(&mut self) {
        *self.of = self.now;
    }
}

/// As `Vec::extend` has it.
fn fill(into: &mut [u32], length: &mut usize, items: impl Iterator<Item = u32>) {
    let mut now = Length { now: *length, of: length };
    items.for_each(move |item| into[now.next()] = item);
}

fn caught<T: std::fmt::Debug>(what: impl FnOnce() -> T) -> String {
    match catch_unwind(AssertUnwindSafe(what)) {
        Ok(value) => format!("{value:?}"),
        Err(why) => why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|text| text.to_string())).unwrap_or_default(),
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let (left, right) = (Cell::new(0), Cell::new(0));
    println!("{} {}", caught(|| index(&[1, 2, 3], 3, &left)), left.get());
    println!("{} {}", caught(|| index(&[1, 2, 3], 9, &left)), left.get());
    println!("{} {}", caught(|| overflow(&[100, 100], &left)), left.get());
    println!("{} {}", caught(|| overflow(&[100, 100, 100], &left)), left.get());
    println!("{} {} {}", caught(|| two(&[1, 5, 0, 7], &left, &right)), left.get(), right.get());
    println!("{} {}", caught(|| nested(&[3, 5, u64::MAX, 1], &left)), left.get());
    println!("{} {}", caught(|| sometimes(&[1, 5, 4, 2, 3, 1], &left)), left.get());
    println!("{} {}", caught(|| sometimes(&[1, 5, 4, 2], &left)), left.get());
    let (mut into, mut length): ([u32; 4], usize) = ([0; 4], 1);
    println!("{} {length} {into:?}", caught(|| fill(&mut into, &mut length, (0..2).map(|at| at * 3 + 1))));
    println!("{} {length} {into:?}", caught(|| fill(&mut into, &mut length, (0..2).map(|at| at * 3 + 1))));
    let mut list: Vec<u32> = Vec::with_capacity(9);
    println!("{} {list:?}", caught(|| list.extend((0..9).map(|at| 60 / (5 - at)))));
    SEEN.with_borrow(|seen| seen.iter().for_each(|line| println!("{line}")));
}
