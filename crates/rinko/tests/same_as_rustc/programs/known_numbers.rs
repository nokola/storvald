// Numbers that are known on some ways, or nearly.
use std::hint::black_box;

#[inline(never)]
fn change<T>(to: &mut T, new: T) {
    *to = new;
}
#[inline(never)]
fn more(n: u8) -> u8 {
    n.wrapping_mul(3).wrapping_add(40)
}

fn fails<T: std::fmt::Debug>(name: &str, run: impl FnOnce() -> T) {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(one) => print!("{name} {one:?}, "),
        Err(_) => print!("{name} fails, "),
    }
}

// ---- between which numbers one is: only looked for where a sum has a check

#[inline(never)]
fn by_address(x: u8) -> u8 {
    let mut a = 5u8;
    change(&mut a, x);
    if a < 6 {
        return 1;
    }
    a + 10
}

#[inline(never)]
fn asked_before(mut a: u8, x: u8) -> u8 {
    let is_small = a < 10;
    a = x;
    if is_small { a + 200 } else { a }
}

#[inline(never)]
fn asked_before_in_a_loop(turns: u32) -> u8 {
    let (mut a, mut sum) = (1u8, 0u8);
    for _ in 0..turns {
        let is_small = a < 10;
        a = a.wrapping_mul(7).wrapping_add(50);
        if is_small {
            sum = sum.wrapping_add(a + 200);
        }
    }
    sum
}

#[inline(never)]
fn turned_around(mut is: bool, turns: u32) -> u32 {
    let mut sum = 0;
    for turn in 0..turns {
        is = is == false;
        if is {
            sum = sum * 3 + turn;
        } else {
            sum += 1;
        }
    }
    sum
}

#[inline(never)]
fn turned_around_sum(mut is: bool, turns: u32) -> u8 {
    let mut sum = 0u8;
    for _ in 0..turns {
        is = is == false;
        let a = if is { 100u8 } else { 1 };
        sum ^= a + 200;
    }
    sum
}

#[inline(never)]
fn on_both_sides_of_zero(is: bool) -> [bool; 7] {
    let a: i32 = if is { -10 } else { 10 };
    let b: i32 = if is { 4 } else { 7 };
    [a % b < 0, a / b < -1, (a & 0xff) > 100, (a | b) < 0, (a ^ b) < 0, (a >> 1) < 0, a + b < 0]
}

#[inline(never)]
fn cut(is: bool) -> (u8, bool, u32) {
    let a: u32 = if is { 300 } else { 511 };
    let b = a as u8;
    (b, b < 100, a + 1)
}

#[inline(never)]
fn cut_sign(is: bool) -> (i8, bool, i32) {
    let a: i32 = if is { 100 } else { 200 };
    let b = a as i8;
    (b, b > 0, a + 1)
}

#[inline(never)]
fn below_zero(is: bool) -> [bool; 7] {
    let a: i32 = if is { -10 } else { -3 };
    let b: i32 = if is { 4 } else { 7 };
    [a % b < 0, a / b > -2, (a & 0xff) > 100, (a | b) < 0, (a ^ b) < 0, (a >> 1) < -1, a + b < 0]
}

#[inline(never)]
fn shifted(x: u8, by: u32) -> (u8, bool, u8, u32) {
    let by = if by > 3 { 9 } else { 12 };
    let a = x.wrapping_shl(by);
    let b = (x | 1).wrapping_shr(by);
    (a, a > 100, b, by + 1)
}

#[inline(never)]
fn shifted_out(x: u32) -> (u32, bool, u32) {
    let a = (x & 0xff) | 1;
    let b = (a & 0xfe) << 28;
    let c = a << 28;
    (b, c < 1 << 28, a + 1)
}

#[inline(never)]
fn pushed_out(x: u32) -> bool {
    let b = (x % 40 + 1) << 28;
    b >= 1 << 28
}

#[inline(never)]
fn length_of_raw(all: *const [u16]) -> usize {
    all.len() * 2
}

#[inline(never)]
fn call_in_a_loop(turns: u32) -> u8 {
    let mut n = 1u8;
    let mut sum = 0u8;
    for _ in 0..turns {
        sum = sum.wrapping_add(n + 100);
        n = more(n);
    }
    sum
}

#[inline(never)]
fn bits_in_a_loop(turns: u32) -> u8 {
    let mut n = 1u8;
    let mut sum = 0u8;
    for _ in 0..turns {
        sum = sum.wrapping_add(n + 100);
        n = n.rotate_left(3);
    }
    sum
}

#[inline(never)]
fn the_rest(a: u8) -> u8 {
    match a {
        5 => 1,
        0 => 2,
        255 => 3,
        _ => (a - 1) + 2,
    }
}

#[inline(never)]
fn the_rest_is_small(a: u8) -> bool {
    match a {
        5 => true,
        _ => a < 5,
    }
}

// ---- known on one way

#[inline(never)]
fn known_until_changed(x: u32) -> u32 {
    let mut a = 5;
    change(&mut a, x);
    match a {
        5 => 1,
        6 => 2,
        _ => a,
    }
}

#[inline(never)]
fn two_answers(n: u32) -> u32 {
    match n {
        3 | 4 => n * 10,
        7 => n * 100,
        _ => n,
    }
}

#[inline(never)]
fn an_answer_and_the_rest(n: u32) -> u32 {
    match n {
        4 => 1,
        3 | _ => n * 10,
    }
}

#[inline(never)]
fn zeros(x: f64) -> [f64; 4] {
    [x + 0.0, x - 0.0, 0.0 + x, x * 1.0]
}

#[inline(never)]
fn many_turns_known(n: u32) -> u32 {
    let mut sum = n;
    for axis in 0..12 {
        sum = sum * 2 + axis;
    }
    for axis in 0..3 {
        sum = sum * 2 + axis;
    }
    sum
}

// ---- the same sum again

#[inline(never)]
fn behind(p: &mut (u32, u32), n: u32) -> u32 {
    let a = p.0 + 1;
    p.0 = n;
    let b = p.0 + 1;
    a * 100 + b
}

#[inline(never)]
fn by_index(list: [u32; 4], turns: u32) -> u32 {
    let (mut at, mut sum) = (0, 0);
    for _ in 0..turns {
        let a = list[at] + 1;
        at = (at + 1) % 4;
        let b = list[at] + 1;
        sum = sum * 3 + a * 10 + b;
    }
    sum
}

// ---- a question worked out

#[inline(never)]
fn one_of_two(c: bool) -> (bool, bool) {
    let (mut a, mut b) = (false, false);
    if c {
        a = true;
    } else {
        b = true;
    }
    (a, b)
}

#[inline(never)]
fn goes_elsewhere(list: &[u32], n: u32) -> (bool, u32) {
    let (mut ok, mut count) = (false, 0);
    for one in list {
        if *one == n {
            ok = true;
            break;
        } else {
            ok = false;
        }
        count += 1;
    }
    (ok, count)
}

#[inline(never)]
fn with_a_hole(n: u32) -> [bool; 3] {
    [matches!(n, 1 | 2 | 5), matches!(n, 1..=3 | 6 | 7), !matches!(n, 0 | 2 | 3 | 4 | 9)]
}

#[inline(never)]
fn with_a_hole_signed(n: i32) -> [bool; 3] {
    [matches!(n, -2 | -1 | 0), matches!(n, -1 | 1), matches!(n, 0 | 1 | 2)]
}

#[inline(never)]
fn asked_on_one_way(c: bool, x: u32, a: u32, b: u32) -> (bool, bool) {
    let mut t = x > 3;
    let ok;
    if c {
        t = a < b;
        ok = t;
    } else {
        ok = false;
    }
    (t, ok)
}

#[inline(never)]
fn may_fail(n: u32, list: &[u32], p: Option<&u32>) -> [bool; 4] {
    [n > 0 && 10 / n > 3, list.len() > 2 && list[2] > 3, p.is_some_and(|p| *p > 3), n < 5 && n + 0xffff_fff9 > 7]
}

// ---- what std's functions do to what they get

#[inline(never)]
fn powers(x: u32, by: u32) -> u32 {
    let mut sum = 0u32;
    for _ in 0..3 {
        sum = sum.wrapping_mul(31) + x.wrapping_pow(by);
    }
    sum
}

struct Told(u32);
impl Drop for Told {
    fn drop(&mut self) {
        print!("<{}> ", self.0);
    }
}

fn small(n: usize) -> u32 {
    [1, 2, 3][n]
}

#[inline(never)]
fn told(n: usize) -> u32 {
    let _one = Told(1);
    let sum = small(n);
    let _two = Told(sum);
    sum + small(n + 1)
}

/// A loop with two ways into it: `n` is a small number on only one of them.
#[inline(never)]
fn two_states(n: u8, turns: u8) -> u32 {
    let mut is_low: bool = n < 100;
    let (mut all, mut left): (u32, u8) = (0, turns);
    loop {
        if is_low {
            all += u32::from(n + 100);
            is_low = false;
        } else {
            if left == 0 {
                return all;
            }
            left -= 1;
            all = all * 3 + 1;
            is_low = true;
        }
    }
}

/// `one < one` is never so: nothing is left that `one` can be there.
#[inline(never)]
fn below_itself(x: u32) -> u32 {
    let one: u32 = (x > 3) as u32;
    if one < one { x / one } else { x + one }
}

#[inline(never)]
fn above_itself(x: u8) -> u32 {
    let few: u32 = x as u32 % 2;
    if few > few { 1 << (few - 1) } else { few }
}

#[inline(never)]
fn unlike_itself(x: u8) -> u32 {
    let few: u32 = x as u32 & 1;
    if few != few { 100 % few } else { few }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for x in [0, 5, 20, 100, 250] {
        fails("by address", || by_address(x));
        fails("asked before", || asked_before(3, x));
        fails("the rest", || the_rest(x));
        println!("{} {}", the_rest_is_small(x), the_rest(x));
    }
    for turns in 0..5 {
        fails("call in a loop", || call_in_a_loop(turns));
        fails("bits in a loop", || bits_in_a_loop(turns));
        fails("asked before", || asked_before_in_a_loop(turns));
        fails("turned around", || turned_around_sum(false, turns));
        println!("{} {}", turned_around(false, turns), turned_around(true, turns));
    }
    for is in [false, true] {
        println!("{:?} {:?} {:?} {:?} {:?}", on_both_sides_of_zero(is), cut(is), cut_sign(is), below_zero(is), one_of_two(is));
    }
    for x in [1, 3, 15, 16, 17, 31, 32, 200] {
        println!("{:?} {:?} {:?} {}", shifted(x, 2), shifted(x, 5), shifted_out(x.into()), pushed_out(x.into()));
    }
    fails("length of a raw one", || length_of_raw(std::ptr::slice_from_raw_parts(std::ptr::null(), black_box(9))));
    fails("length of a raw one", || length_of_raw(std::ptr::slice_from_raw_parts(std::ptr::null(), black_box(usize::MAX - 3))));
    println!();
    for n in 0..10 {
        println!("{} {} {} {} {:?} {:?}", known_until_changed(n), two_answers(n), an_answer_and_the_rest(n), many_turns_known(n), with_a_hole(n), with_a_hole_signed(n as i32 - 4));
    }
    println!("{:?} {:?} {:?}", zeros(-0.0), zeros(1.5), zeros(f64::INFINITY));
    println!("{} {}", behind(&mut (4, 5), 70), by_index([1, 2, 30, 4], 6));
    println!("{:?} {:?} {:?}", goes_elsewhere(&[1, 2, 3], 2), goes_elsewhere(&[1, 2, 3], 7), goes_elsewhere(&[], 7));
    for c in [false, true] {
        println!("{:?} {:?}", asked_on_one_way(c, 2, 1, 2), asked_on_one_way(c, 9, 3, 2));
    }
    println!("{:?} {:?} {:?}", may_fail(0, &[], None), may_fail(2, &[1, 2], Some(&9)), may_fail(9, &[1, 2, 7], Some(&1)));
    println!("{} {}", powers(3, 5), powers(2, 6));
    for n in 0..4 {
        fails("told", || told(n));
    }
    println!();
    for x in 3..5 {
        println!("{} {} {}", below_itself(x), above_itself(x as u8), unlike_itself(x as u8));
    }
    for (n, turns) in [(5, 3), (99, 4), (100, 3), (200, 0), (200, 2), (150, 5), (156, 1)] {
        println!("{:?}", std::panic::catch_unwind(|| two_states(n, turns)).ok());
    }
}
