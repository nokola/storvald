// Loops that are one block, and what may not be moved in front of them or be
// asked once for many turns.
use std::hint::black_box;

#[inline(never)]
fn show<T: std::fmt::Debug>(one: &T) {
    print!("{one:?} ");
}
#[inline(never)]
fn made(n: u32) -> Vec<u32> {
    (0..9).map(|x| x * 3 + n).collect()
}

fn fails<T: std::fmt::Debug>(name: &str, run: impl FnOnce() -> T) {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(one) => println!("{name} {one:?}"),
        Err(_) => println!("{name} fails"),
    }
}

#[inline(never)]
fn two_ways_in(list: &Vec<u32>, n: usize) -> u32 {
    let mut sum;
    if n > 3 {
        sum = 7;
        show(&n);
    } else {
        sum = 9;
        show(&"few");
    }
    let mut at = 0;
    loop {
        sum += list[at];
        at += 1;
        if at >= 5 {
            return sum;
        }
    }
}

#[inline(never)]
fn after_a_call(n: u32) -> u32 {
    let (mut at, mut sum) = (0, 0);
    let list = made(n);
    loop {
        sum = sum * 3 + list[at];
        at += 1;
        if at >= 9 {
            return sum;
        }
    }
}

#[inline(never)]
fn set_each_turn(list: &[u32], to: &mut u32) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    let until = list.len();
    while at < until {
        *to = 5;
        *to += list[at];
        sum = sum.wrapping_mul(7) + *to;
        at += 1;
    }
    sum
}

#[inline(never)]
fn other_list_next(list: &[u32], other: &[u32]) -> u32 {
    let mut near = list;
    let (mut at, mut sum) = (0, 0u32);
    while at < 4 {
        sum = sum.wrapping_mul(7) + near[at];
        near = other;
        at += 1;
    }
    sum
}

struct Both<'a> {
    near: &'a [u32],
    other: &'a [u32],
}

#[inline(never)]
fn swapped_in_memory(both: &mut Both<'_>) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    while at < 4 {
        sum = sum.wrapping_mul(7) + both.near[at];
        (both.near, both.other) = (both.other, both.near);
        at += 1;
    }
    sum
}

#[inline(never)]
fn changed_by_address(list: &[u32]) -> u32 {
    let mut near: &[u32] = list;
    let (mut at, mut sum) = (0, 0u32);
    while at < 4 {
        near = if black_box(false) { list } else { near };
        sum = sum.wrapping_mul(7) + near[0];
        unsafe { std::ptr::write_volatile(&mut near, &list[at..]) };
        at += 1;
    }
    sum
}

#[inline(never)]
fn counted_by_address(list: &[u32]) -> u32 {
    let mut at: usize = 0;
    let mut sum = 0u32;
    while at < 6 {
        sum = sum.wrapping_mul(7) + list[at] + list[at + 1] + list[at + 2];
        unsafe { std::ptr::write_volatile(&mut at, at + 3) };
    }
    sum
}

#[inline(never)]
fn counted_behind_two(list: &[u32]) -> u32 {
    let mut at: usize = 0;
    let (one, other) = (&raw mut at, black_box(&raw mut at));
    let mut sum = 0u32;
    unsafe {
        while *one < 6 {
            sum = sum.wrapping_mul(7) + list[*other] + list[*other + 1] + list[*other + 2];
            *other += 1;
        }
    }
    sum
}

#[inline(never)]
fn by_the_list(list: &[u32], next: &[usize]) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    let until = next.len();
    while at < until {
        let from = next[at];
        sum = sum.wrapping_mul(7) + list[from] + list[from + 1] + list[from + 2];
        at += 1;
    }
    sum
}

#[inline(never)]
fn around(until: u8) -> (u8, u32) {
    let (mut at, mut turns) = (0u8, 0u32);
    while at < until {
        at = at.wrapping_add(130);
        turns += 1;
    }
    (at, turns)
}

#[inline(never)]
fn around_signed(until: i8, step: i8) -> (i8, u32) {
    let (mut at, mut turns) = (-100i8, 0u32);
    while at < until && turns < 500 {
        at = at.wrapping_add(step);
        turns += 1;
    }
    (at, turns)
}

#[inline(never)]
fn steps_of_90(until: i8) -> (i8, u32) {
    let (mut at, mut turns) = (-100i8, 0u32);
    while at < until {
        at = at.wrapping_add(90);
        turns += 1;
    }
    (at, turns)
}

#[inline(never)]
fn answer_is_read(list: &[u32]) -> u32 {
    let (mut at, mut sum) = (0, 1u32);
    loop {
        let goes_on = at < list.len();
        sum = sum.wrapping_mul(7) + goes_on as u32;
        at += 1;
        if !goes_on {
            return sum;
        }
    }
}

#[inline(never)]
fn below_zero(list: &[i8], start: i32) -> i32 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at] as i32;
        at += 1;
    }
    sum
}

#[inline(never)]
fn large_ones(list: &[u64], start: u64) -> u64 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at];
        at += 1;
    }
    sum
}

#[inline(never)]
fn of_bytes(list: &[u8], start: u8) -> u8 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at];
        at += 1;
    }
    sum
}

struct Told(u8);
impl Drop for Told {
    fn drop(&mut self) {
        print!("<{}> ", self.0);
    }
}

#[inline(never)]
fn told(list: &[u8], start: u8) -> u8 {
    let (mut at, mut sum) = (0, Told(start));
    let until = list.len();
    while at < until {
        sum.0 += list[at];
        at += 1;
    }
    sum.0
}

/// Looks at a number when it is dropped, by its address.
struct Look(*const u8);
impl Drop for Look {
    fn drop(&mut self) {
        print!("<{}> ", unsafe { *self.0 });
    }
}

#[inline(never)]
fn looked_at(list: &[u8], start: u8) -> u8 {
    let (mut at, mut sum) = (0, start);
    let _look = Look(&raw const sum);
    let until = list.len();
    while at < until {
        sum += list[at];
        at += 1;
    }
    sum
}

#[inline(never)]
fn told_so_far(list: &[u8], start: u8, to: &mut [u8]) {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at];
        to[at] = sum;
        at += 1;
    }
}

#[inline(never)]
fn set_between(list: &[u8], start: u8) -> u8 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at];
        sum = 7;
        sum += 1;
        at += 1;
    }
    sum
}

#[inline(never)]
fn casts(list: &[i32], start: u64) -> u64 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        sum += list[at] as u64;
        at += 1;
    }
    sum
}

#[inline(never)]
fn small_then_large(list: &[u32], other: u64, start: u64) -> u64 {
    let (mut at, mut sum) = (0, start);
    let until = list.len();
    while at < until {
        let mut one = list[at] as u64;
        one = one.wrapping_mul(other);
        sum += one;
        at += 1;
    }
    sum
}

#[inline(never)]
fn next_list(list: &[u32], other: &[u32]) -> u32 {
    let (mut near, mut far) = (list, other);
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        sum = sum.wrapping_mul(7) + near[at];
        (near, far) = (far, near);
        at += 1;
    }
    sum
}

#[inline(never)]
fn before_the_first(list: &[u32], from: usize) -> u32 {
    let (mut at, mut sum) = (from, 0u32);
    while at < 7 {
        sum = sum.wrapping_mul(7) + list[at] + list[at.wrapping_sub(1)] + list[at.wrapping_sub(2)];
        at += 1;
    }
    sum
}

#[inline(never)]
fn downwards(list: &[u32], from: usize) -> u32 {
    let (mut at, mut sum) = (from, 0u32);
    while at > 2 {
        sum = sum.wrapping_mul(7) + list[at.wrapping_sub(4)];
        at -= 1;
    }
    sum
}

#[inline(never)]
fn from_a_shorter_one(list: &[u32], other: &[u32]) -> u32 {
    let mut near = list;
    let far = black_box(&raw mut near);
    let (mut at, mut sum) = (0, 0u32);
    while at < 5 {
        sum = sum.wrapping_mul(7) + near[at] + near[at + 1] + near[at + 2];
        unsafe { std::ptr::write_volatile(far, other) };
        at += 1;
    }
    sum
}

/// The numbers of `at` are far apart.
#[inline(never)]
fn near_the_end(until: usize) -> (usize, u32) {
    let (mut at, mut turns) = (usize::MAX - 9, 0u32);
    while at < until {
        at = at.wrapping_add(4);
        turns += 1;
    }
    (at, turns)
}

#[inline(never)]
fn down_signed(until: i8) -> (i8, u32) {
    let (mut at, mut turns) = (100i8, 0u32);
    while at > until {
        at = at.wrapping_sub(3);
        turns += 1;
    }
    (at, turns)
}

#[inline(never)]
fn until_they_meet(mut from: *const u8, until: *const u8) -> (usize, u32) {
    let mut turns = 0u32;
    while from != until {
        from = from.wrapping_add(1);
        turns += 1;
    }
    (0, turns)
}

fn main() {
    std::panic::set_hook(Box::new(|info| print!("{}:{} ", info.location().unwrap().line(), info.location().unwrap().column())));
    let list: Vec<u32> = made(2);
    let other: Vec<u32> = made(50);
    for n in [0, 5] {
        fails("two ways in", || two_ways_in(&list, n));
        fails("after a call", || after_a_call(n as u32));
    }
    let mut to = 1;
    fails("set each turn", || set_each_turn(&list, &mut to));
    println!("{to}");
    fails("other list next", || other_list_next(&list, &other));
    fails("swapped in memory", || swapped_in_memory(&mut Both { near: &list, other: &other }));
    fails("changed by address", || changed_by_address(&list));
    fails("counted by address", || counted_by_address(&list));
    fails("counted behind two", || counted_behind_two(&list));
    fails("by the list", || by_the_list(&list, &[0, 5, 2, 6, 1, 3, 4, 0]));
    fails("by the list", || by_the_list(&list, &[0, 5, 2, 6, 1, 3, 7, 0]));
    fails("next list", || next_list(&list, &other));
    fails("next list", || next_list(&list, &other[..5]));
    for from in 0..4 {
        fails("before the first", || before_the_first(&list, from));
    }
    for from in [1, 3, 8] {
        fails("downwards", || downwards(&list, from));
    }
    fails("from a shorter one", || from_a_shorter_one(&list, &other[..2]));
    fails("from a shorter one", || from_a_shorter_one(&list, &other));
    for until in [0, 3, usize::MAX - 9, usize::MAX - 2, usize::MAX - 1] {
        println!("{:?}", near_the_end(until));
    }
    for until in [100, 99, 0, -100, -126, -127] {
        println!("{:?}", down_signed(until));
    }
    let bytes = [0u8; 20];
    for count in [0, 1, 3, 4, 5, 17] {
        println!("{:?}", until_they_meet(bytes.as_ptr(), bytes[count..].as_ptr()));
    }
    for until in [0, 1, 5, 131, 135, 200, 250] {
        println!("{:?}", around(until));
    }
    for until in [-100, -5, 0, 20, 100, 120] {
        println!("{:?} {:?} {:?} {:?}", around_signed(until, 60), around_signed(until, 3), around_signed(until, -100), steps_of_90(until));
    }
    for count in 0..9 {
        println!("{}", answer_is_read(&list[..count]));
    }
    for start in [0, i32::MAX - 1, i32::MIN + 2] {
        fails("below zero", || below_zero(&[1, 2, -5, 1, 0, 3, -100, 100], start));
        fails("below zero", || below_zero(&[-1, -2, 5, -1, 0, -3, 100, -100], start));
    }
    let half = u64::MAX / 2 + 1;
    fails("large ones", || large_ones(&[half, half, 3, 4, 5, 6, 7, 8], 1));
    fails("large ones", || large_ones(&[1, 2, 3, half, 5, half, half, half], 1));
    fails("large ones", || large_ones(&[1, 2, 3, 4, 5, 6, 7, 8], 1));
    for start in [0, 100, 200, 240, 250] {
        fails("bytes", || of_bytes(&[9, 8, 7, 6, 5, 4, 3, 2, 1], start));
        fails("told", || told(&[9, 8, 7, 6, 5, 4, 3, 2, 1], start));
        fails("looked at", || looked_at(&[9, 8, 7, 6, 5, 4, 3, 2, 1], start));
        let mut to = [0; 7];
        fails("told so far", || told_so_far(&[9, 8, 7, 6, 5, 4, 3, 2, 1], start, &mut to));
        println!("{to:?}");
        fails("set between", || set_between(&[9, 8, 7, 6, 5, 4, 3, 2, 1], start));
    }
    fails("casts", || casts(&[1, 2, 3, 4, 5], 9));
    fails("casts", || casts(&[1, -2, 3, 4, 5, -6], 9));
    fails("small, then large", || small_then_large(&[1, 2, 3, 4, 5, 6], 1 << 62, 9));
    fails("small, then large", || small_then_large(&[1, 2, 3, 4, 5, 6], 1 << 40, 9));
}
