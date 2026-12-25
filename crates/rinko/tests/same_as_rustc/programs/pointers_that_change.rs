// Pointers that point at something else after a while, and pointers into arrays.
use std::hint::black_box;
#[inline(never)]
fn show<T: std::fmt::Debug>(one: &T) {
    print!("{one:?} ");
}

fn far<'a>(far: &mut &'a u32, other: &'a u32) -> u32 {
    let before: &u32 = &**far;
    *far = other;
    *before * 31 + **far
}

struct Holder<'a> {
    near: &'a mut [u32; 4],
    at: usize,
}

fn held(holder: &mut Holder<'_>) -> u32 {
    let first = holder.near[holder.at];
    holder.near[holder.at] = 50;
    holder.at = (holder.at + 1) % 4;
    first * 31 + holder.near[holder.at]
}

fn slices(n: u32) -> u32 {
    let one = [n, 2, 3];
    let other = [4, n, 6];
    let mut near: &[u32; 3] = &one;
    let mut sum = 0;
    for turn in 0..5 {
        let all: &[u32] = near;
        near = if (turn + n) % 2 == 0 { &other } else { &one };
        for x in all {
            sum = sum * 3 + x;
        }
    }
    sum
}

fn raw(n: u32) -> u32 {
    let one = [n, 2, 3];
    let other = [4, n, 6];
    let mut near: *const u32 = one.as_ptr();
    let mut sum = 0;
    for turn in 0..5 {
        let all = near as *const [u32; 2];
        near = if (turn + n) % 2 == 0 { other.as_ptr() } else { unsafe { one.as_ptr().add(1) } };
        sum = unsafe { sum * 3 + (*all)[1] };
    }
    sum
}

fn bytes(n: u32) -> u32 {
    let one: [u32; 4] = [n, 0x01020304, 0x05060708, 0x090a0b0c];
    let near = &one[1] as *const u32 as *const u8;
    let (low, next, over) = unsafe { (*near, *near.add(1), *near.add(5)) };
    let words = &one as *const [u32; 4] as *const u16;
    let (word, last) = unsafe { (*words.add(3), *words.add(7)) };
    let long = unsafe { (one.as_ptr().add(2) as *const u64).read_unaligned() };
    let end = unsafe { one.as_ptr().add(4) };
    let count = unsafe { end.offset_from(one.as_ptr()) } as u32;
    u32::from(low) + u32::from(next) * 3 + u32::from(over) * 5 + u32::from(word) * 7 + u32::from(last) * 11 + (long >> 40) as u32 + count
}

fn items(n: u32) -> u32 {
    let list = [n, n + 1, n + 2, n + 3];
    let all: &[u32] = &list;
    let third = &all[2];
    let (before, after) = all.split_at(1);
    let copy: [u32; 4] = list;
    let near = &copy;
    show(&near.len());
    *third * 31 + before[0] * 3 + after[2] + all.len() as u32 + near[(n % 4) as usize] + all[1..3].len() as u32
}

fn walk(n: u32) -> u32 {
    let list = [n, n + 1, 5, 9];
    let mut at = (n % 4) as usize;
    let mut sum = 0;
    for _ in 0..6 {
        let x = list[at];
        at = (at + 3) % 4;
        sum = sum * 5 + x;
    }
    sum
}

fn walk_near(n: u32) -> u32 {
    let list = [n, n + 1, 5, 9];
    let mut at = (n % 4) as usize;
    let mut sum = 0;
    for _ in 0..6 {
        let x = &list[at];
        at = (at + 3) % 4;
        sum = sum * 5 + *x;
    }
    sum
}

fn walk_and_set(n: u32) -> u32 {
    let mut list = [n, n + 1, 5, 9];
    let mut at = (n % 4) as usize;
    for turn in 0..6 {
        let x = list[at];
        list[at] = turn;
        at = (at + 1) % 4;
        list[at] += x;
    }
    list[0] + list[1] * 100 + list[2] * 1000 + list[3] * 10000
}

fn over(n: usize) -> u32 {
    let list = [1, 2, 3];
    let at = if n > 100 { n } else { 7 };
    std::panic::catch_unwind(|| list[at]).unwrap_or(99)
}

fn over_known() -> u32 {
    let list = [1, 2, 3];
    std::panic::catch_unwind(|| {
        let all: &[u32] = &list;
        let at = 3;
        all[at]
    })
    .unwrap_or(98)
}

/// Another pointer in each turn, cast to another type.
#[inline(never)]
fn cast_in_turns(list: &[u32; 5]) -> u32 {
    let mut at: *const u32 = list.as_ptr();
    let mut sum: u32 = 0;
    for turn in 0..5 {
        let low: *const u8 = at as *const u8;
        if turn < 4 {
            at = unsafe { at.add(1) };
        }
        sum = sum * 3 + u32::from(unsafe { *low });
    }
    sum
}

/// A pointer that something changes by its address.
#[inline(never)]
fn cast_by_address(list: &[u32; 5]) -> (u8, u8) {
    let mut at: *const u32 = list.as_ptr();
    let low: *const u8 = at as *const u8;
    *black_box(&mut at) = &raw const list[3];
    let high: *const u8 = at as *const u8;
    unsafe { (*low, *high) }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for n in 0..7 {
        let (one, other) = (n, n + 10);
        let mut near = &one;
        print!("{} {near} ", far(&mut near, &other));
        let mut list = [n, 1, 2, 3];
        let mut holder = Holder { near: &mut list, at: 0 };
        print!("{} {} ", held(&mut holder), held(&mut holder));
        println!("{} {} {} {} {} {} {} {} {}", slices(n), raw(n), bytes(n), items(n), walk(n), walk_near(n), walk_and_set(n), over(n as usize), over_known());
    }
    println!("{} {:?}", cast_in_turns(&[1, 2, 3, 4, 5]), cast_by_address(&[1, 2, 3, 4, 5]));
}
