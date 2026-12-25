// Loops that Rinko writes out four times, with one question for four turns.
// Each is one where a part of that would go wrong.

use std::hint::black_box;

/// The last turn is near the largest number.
#[inline(never)]
fn down_near_the_top(mut at: u8, until: u8) -> (u8, u32) {
    let mut turns: u32 = 0;
    while at > until {
        at -= 3;
        turns += 1;
    }
    (at, turns)
}

/// Two turns bring it closer to the end, one does not.
#[inline(never)]
fn wraps_far(mut at: u8, end: u8) -> (u8, u32) {
    let mut turns: u32 = 0;
    while at < end {
        at = at.wrapping_add(156);
        turns += 1;
    }
    (at, turns)
}

/// A pointer to numbers that are as far apart as it moves.
#[inline(never)]
fn fill_with_counts(list: &mut [usize], first: usize) -> usize {
    let mut at: *mut usize = list.as_mut_ptr();
    let end: *mut usize = unsafe { at.add(list.len()) };
    let mut count: usize = first;
    while at != end {
        unsafe { *at = count };
        count += 1;
        at = unsafe { at.add(1) };
    }
    count
}

/// Another panic comes after the sum that is too large.
#[inline(never)]
fn sum_and_divide(list: &[u8], by: &[u8], until: usize) -> (u8, u8) {
    let (mut at, mut sum, mut mixed): (usize, u8, u8) = (0, 0, 0);
    while at < until {
        sum += list[at];
        mixed ^= 100 / by[at];
        at += 1;
    }
    (sum, mixed)
}

/// Two sums in each turn: a panic names one of them.
#[inline(never)]
fn two_places(list: &[u8], until: usize) -> u8 {
    let (mut at, mut sum): (usize, u8) = (0, 0);
    while at < until {
        sum += list[at];
        sum += 1;
        at += 1;
    }
    sum
}

/// Two of these are too large for the type twice.
#[inline(never)]
fn sum_large(list: &[u64], until: usize) -> u64 {
    let (mut at, mut sum): (usize, u64) = (0, 0);
    while at < until {
        sum += list[at];
        at += 1;
    }
    sum
}

/// A number below 0 is one of the largest there.
#[inline(never)]
fn sum_signed(list: &[i32], until: usize) -> u64 {
    let (mut at, mut sum): (usize, u64) = (0, 5);
    while at < until {
        sum += list[at] as u64;
        at += 1;
    }
    sum
}

/// Each number is small until its address is used.
#[inline(never)]
fn grown_by_address(list: &[u32], more: u64, until: usize) -> u64 {
    let mut one: u64 = 0;
    let by: *mut u64 = black_box(&raw mut one);
    let (mut at, mut sum): (usize, u64) = (0, 0);
    while at < until {
        one = u64::from(list[at]);
        unsafe { *by = (*by).wrapping_mul(more) };
        sum += one;
        at += 1;
    }
    sum
}

/// Where the sum is too large, there is nothing to read.
#[inline(never)]
fn far_outside(list: &[u32], until: usize) -> (usize, u32) {
    let near: [u32; 64] = [7; 64];
    let middle: *const u32 = black_box(&raw const near[32]);
    let (mut at, mut sum, mut mixed): (usize, usize, u32) = (0, usize::MAX - 9, 0);
    while at < until {
        sum += list[at] as usize;
        mixed ^= unsafe { *middle.wrapping_add(sum) };
        at += 1;
    }
    (sum, mixed)
}

/// Both ways lead right into the loop, each with a list of its own.
#[inline(never)]
fn two_ways_in(list: &[u32], other: &[u32], is_other: bool, until: usize) -> u32 {
    let mut sum: u32 = 0;
    let (from, mut at): (&[u32], usize);
    if is_other {
        from = other;
        at = 1;
    } else {
        from = list;
        at = 0;
    }
    loop {
        let near: &[u32] = &*from;
        sum = sum.wrapping_mul(3).wrapping_add(near[at]).wrapping_add(near[at + 1]);
        at += 1;
        if at >= until {
            break;
        }
    }
    sum
}

/// The two ways of the inner question go on in different places.
#[inline(never)]
fn goes_on_elsewhere(list: &[u32; 16], wanted: u32) -> (bool, u32) {
    let mut is_found: bool;
    let (mut at, mut sum): (u32, u32) = (0, 0);
    loop {
        if at % 3 == 0 {
            at += 1;
            is_found = at > 5;
        } else {
            if list[at as usize & 15] == wanted {
                is_found = true;
                break;
            }
            is_found = false;
        }
        at += 1;
        sum = sum * 2 % 1000 + u32::from(is_found);
        if at > 40 {
            break;
        }
    }
    (is_found, sum)
}

/// The answer of each turn is a number too.
#[inline(never)]
fn answer_is_kept(end: u32) -> (u32, u32) {
    let (mut at, mut kept): (u32, u32) = (0, 0);
    loop {
        at += 1;
        let is_below: bool = at < end;
        kept = kept * 2 + is_below as u32;
        if !is_below {
            break;
        }
    }
    (at, kept)
}

/// The list is another one after the first turn.
#[inline(never)]
fn list_by_address(one: &[u32], other: &[u32], until: usize) -> u32 {
    let mut list: &[u32] = one;
    let by: *mut &[u32] = black_box(&raw mut list);
    let (mut sum, mut at): (u32, usize) = (0, 0);
    while at < until {
        sum = sum.wrapping_add(list[at]).wrapping_add(list[at + 1] * 3);
        unsafe { *by = other };
        at += 1;
    }
    sum
}

/// Each index is set by its address before it is used.
#[inline(never)]
fn index_by_address(list: &[u32], until: usize) -> u32 {
    let mut index: usize = 0;
    let by: *mut usize = black_box(&raw mut index);
    let (mut sum, mut at): (u32, usize) = (0, 0);
    while at < until {
        index = at;
        unsafe { *by = at * 2 };
        sum = sum.wrapping_mul(3).wrapping_add(list[index]);
        at += 1;
    }
    sum
}

/// The sum starts again in each turn.
#[inline(never)]
fn starts_again(list: &[u8], other: &[u8], until: usize) -> (u8, u32) {
    let (mut at, mut sum, mut all): (usize, u8, u32) = (0, 0, 0);
    while at < until {
        sum = other[at];
        sum += list[at];
        all += u32::from(sum);
        at += 1;
    }
    (sum, all)
}

fn tried<T: std::fmt::Debug>(name: &str, run: impl FnOnce() -> T) {
    print!("{name} ");
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(value) => println!("{value:?}"),
        Err(_) => println!("panicked"),
    }
}

/// What is counted is set by its address.
#[inline(never)]
fn count_by_address(end: u32) -> (u32, u32) {
    let mut at: u32 = 0;
    let by: *mut u32 = black_box(&raw mut at);
    let mut turns: u32 = 0;
    while at < end {
        turns += 1;
        unsafe { *by = at * 3 + 2 };
        at += 1;
    }
    (at, turns)
}

#[derive(Clone, Copy)]
struct Way {
    at: u32,
    end: u32,
    steps: [u32; 3],
}

/// The end is a field that the loop sets.
#[inline(never)]
fn end_moves(mut way: Way) -> (u32, u32) {
    let mut turns: u32 = 0;
    while way.at < way.end {
        way.at += 1;
        way.end = way.steps[way.at as usize % 3];
        turns += 1;
    }
    black_box(&way);
    (way.at, turns)
}

#[inline(never)]
fn end_is_field(mut way: Way) -> (u32, u32) {
    let mut at: u32 = way.at;
    while at < way.end {
        at += 1;
        way.end -= 1;
    }
    (at, way.end)
}

/// The bits of a sum of floats are not the sum of their bits.
#[inline(never)]
fn bits_of_a_float(end: u32) -> (u32, u32) {
    let mut sum: f32 = 0.0;
    let mut count: u32 = 0;
    while sum.to_bits() < end {
        sum = sum - f32::from_bits(0xFFFF_FFFE);
        count += 1;
    }
    (sum.is_nan() as u32, count)
}

fn main() {
    std::panic::set_hook(Box::new(|info| print!("{} {}: ", info.location().map_or(0, |at| at.line()), info.payload_as_str().unwrap_or("?"))));
    for (at, until) in [(255, 250), (255, 240), (30, 9), (254, 253), (250, 251)] {
        tried("down_near_the_top", || down_near_the_top(at, until));
    }
    for (at, end) in [(50, 200), (160, 200), (10, 200), (0, 157), (100, 255), (7, 8)] {
        tried("wraps_far", || wraps_far(at, end));
    }
    let mut counts: [usize; 16] = [0; 16];
    tried("fill_with_counts", || fill_with_counts(&mut counts[..11], 5));
    println!("{counts:?}");
    let ones: [u8; 16] = [1; 16];
    let mut large: [u8; 16] = [100; 16];
    let mut by: [u8; 16] = ones;
    by[2] = 0;
    tried("sum_and_divide", || sum_and_divide(&large, &by, 9));
    tried("sum_and_divide", || sum_and_divide(&ones, &by, 9));
    tried("sum_and_divide", || sum_and_divide(&ones, &ones, 9));
    tried("two_places", || two_places(&large, 9));
    tried("two_places", || two_places(&ones, 9));
    large[2] = 55;
    tried("two_places", || two_places(&large, 9));
    let mut wide: [u64; 16] = [1 << 63; 16];
    wide[2..].fill(5);
    tried("sum_large", || sum_large(&wide, 9));
    tried("sum_large", || sum_large(&[5; 16], 9));
    tried("sum_signed", || sum_signed(&[1, -2, 3, 1, 1, 1, 1, 1, 1], 9));
    tried("sum_signed", || sum_signed(&[1; 9], 9));
    for more in [1, 1 << 62, 1 << 63] {
        tried("grown_by_address", || grown_by_address(&[2; 16], more, 8));
        tried("grown_by_address", || grown_by_address(&[1; 16], more, 8));
    }
    let mut far: [u32; 16] = [2; 16];
    tried("far_outside", || far_outside(&far, 3));
    far[2] = 4_000_000_000;
    tried("far_outside", || far_outside(&far, 8));
    let (list, other): (Vec<u32>, Vec<u32>) = ((0..13).collect(), (20..29).collect());
    for until in [3, 8, 12] {
        tried("list_by_address", || list_by_address(&list, &other, until));
        tried("list_by_address", || list_by_address(&list, &other[..2], until));
        tried("index_by_address", || index_by_address(&list, until));
        tried("starts_again", || starts_again(&ones, &by, until));
        tried("starts_again", || starts_again(&large, &[100; 16], until));
    }
    tried("two_ways_in", || two_ways_in(&list, &other, true, 8));
    tried("two_ways_in", || two_ways_in(&list, &other, false, 8));
    let mut all: [u32; 16] = [3; 16];
    all[9] = 60;
    all[10] = 8;
    for wanted in [3, 8, 60, 5] {
        tried("goes_on_elsewhere", || goes_on_elsewhere(&all, wanted));
    }
    for end in [0, 1, 2, 5, 9] {
        tried("answer_is_kept", || answer_is_kept(end));
    }
    for end in [0, 1, 2, 3, 4, 5, 6, 11] {
        tried("count_by_address", || count_by_address(end));
    }
    tried("end_moves", || end_moves(Way { at: 0, end: 9, steps: [20, 9, 3] }));
    for end in [5, 8, 19] {
        tried("end_is_field", || end_is_field(Way { at: 0, end, steps: [0; 3] }));
    }
    for end in [100, 5000, 0x7000_0000] {
        tried("bits_of_a_float", || bits_of_a_float(end));
    }
}
