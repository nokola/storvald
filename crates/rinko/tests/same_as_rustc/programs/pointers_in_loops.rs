// Loops of one block that make the same pointer in each turn, or nearly.
use std::hint::black_box;

#[inline(never)]
fn show<T: std::fmt::Debug>(one: &T) {
    print!("{one:?} ");
}

type Nine = [u32; 9];

#[inline(never)]
fn pick<'a>(one: &'a Nine, other: &'a Nine, n: u32) -> &'a Nine {
    if n % 2 == 0 { one } else { other }
}

#[inline(never)]
fn same(near: &Nine) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        let all: &[u32] = near;
        sum = sum.wrapping_mul(3) + all[at];
        at += 1;
    }
    sum
}

#[inline(never)]
fn two_ways_in(near: &Nine, n: usize) -> u32 {
    let mut sum: u32;
    if n > 3 {
        show(&n);
        sum = 7;
    } else {
        show(&"few");
        sum = 9;
    }
    let mut at = 0;
    loop {
        let all: &[u32] = near;
        sum = sum.wrapping_mul(3) + all[at];
        at += 1;
        if at >= 5 {
            return sum;
        }
    }
}

#[inline(never)]
fn after_a_call(one: &Nine, other: &Nine, n: u32) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    let near = pick(one, other, n);
    loop {
        let all: &[u32] = near;
        sum = sum.wrapping_mul(3) + all[at];
        at += 1;
        if at >= 9 {
            return sum;
        }
    }
}

#[inline(never)]
fn swapped(one: &Nine, other: &Nine) -> u32 {
    let (mut near, mut far) = (one, other);
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        let all: &[u32] = near;
        sum = sum.wrapping_mul(3) + all[at];
        (near, far) = (far, near);
        at += 1;
    }
    sum
}

#[inline(never)]
fn other_next(one: &Nine, other: &Nine) -> u32 {
    let mut all: &[u32] = one;
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        sum = sum.wrapping_mul(3) + all[at];
        all = other;
        at += 1;
    }
    sum
}

struct Two<'a> {
    near: &'a Nine,
    far: &'a Nine,
}

#[inline(never)]
fn swapped_in_memory(two: &mut Two<'_>) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        let all: &[u32] = two.near;
        sum = sum.wrapping_mul(3) + all[at];
        (two.near, two.far) = (two.far, two.near);
        at += 1;
    }
    sum
}

#[inline(never)]
fn changed_by_address(one: &Nine, other: &Nine) -> u32 {
    let mut near: &Nine = one;
    let (mut at, mut sum) = (0, 0u32);
    let far = black_box(&raw mut near);
    while at < 9 {
        let all: &[u32] = near;
        sum = sum.wrapping_mul(3) + all[at];
        unsafe { std::ptr::write_volatile(far, other) };
        at += 1;
    }
    sum
}

#[inline(never)]
fn all_changed_by_address(one: &Nine, other: &Nine) -> u32 {
    let mut all: &[u32];
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        all = one;
        sum = sum.wrapping_mul(3) + all[at];
        unsafe { std::ptr::write_volatile(&raw mut all, other) };
        sum = sum.wrapping_mul(5) + all[at];
        at += 1;
    }
    sum
}

#[inline(never)]
fn item_of_each(near: &Nine, from: usize, to: &mut u32) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        *to += 1;
        let one: &u32 = &near[from];
        sum = sum.wrapping_mul(3) + *one + at;
        at += 1;
    }
    sum
}

#[inline(never)]
fn next_item(near: &mut Nine, wide: &mut [usize; 3]) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    while at < 9 {
        let one: &u32 = &near[wide[1]];
        sum = sum.wrapping_mul(3) + *one;
        wide[1] = (wide[1] + 2) % 9;
        at += 1;
    }
    sum
}

#[inline(never)]
fn cleared(near: &mut Nine, by: u32) -> u32 {
    let (mut at, mut sum) = (0, 0u32);
    let first: &mut u32 = &mut near[0];
    while at < 9 {
        *first = by;
        *first += at;
        sum = sum.wrapping_mul(3) + *first;
        at += 1;
    }
    sum
}

#[inline(never)]
fn pointers(near: &mut [&'static str; 3], by: &'static str) -> usize {
    let (mut at, mut sum) = (0, 0);
    let first: &mut &'static str = &mut near[1];
    while at < 9 {
        *first = by;
        sum = sum * 3 + first.len();
        *first = "abcdef";
        sum = sum * 3 + first.len();
        at += 1;
    }
    sum
}

/// As the ones above, with a list that is put together in each turn.
mod put_together {
    use super::show;
    use std::cell::Cell;
    use std::ptr::slice_from_raw_parts;

    #[inline(never)]
    fn pick(one: *const u32, other: *const u32, n: u32) -> *const u32 {
        if n % 2 == 0 { one } else { other }
    }

    #[inline(never)]
    pub fn two_ways_in(near: *const u32, count: usize, n: usize) -> u32 {
        let (mut at, mut sum) = (0, 9u32);
        if n > 3 {
            show(&n);
            sum = 7;
        } else {
            show(&"few");
            sum += 1;
        }
        loop {
            let all = unsafe { &*slice_from_raw_parts(near, count) };
            sum = sum.wrapping_mul(3) + all[at];
            at += 1;
            if at >= 5 {
                return sum;
            }
        }
    }

    #[inline(never)]
    pub fn after_a_call(one: *const u32, other: *const u32, n: u32) -> u32 {
        let (mut at, mut sum) = (0, 0u32);
        let near = pick(one, other, n);
        loop {
            let all = unsafe { &*slice_from_raw_parts(near, 9) };
            sum = sum.wrapping_mul(3) + all[at];
            at += 1;
            if at >= 9 {
                return sum;
            }
        }
    }

    #[inline(never)]
    pub fn swapped(one: *const u32, other: *const u32) -> u32 {
        let (mut near, mut far) = (one, other);
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            let all = unsafe { &*slice_from_raw_parts(near, 9) };
            sum = sum.wrapping_mul(3) + all[at];
            (near, far) = (far, near);
            at += 1;
        }
        sum
    }

    #[inline(never)]
    pub fn from_memory(two: &mut (*const u32, *const u32)) -> u32 {
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            let all = unsafe { &*slice_from_raw_parts(two.0, 9) };
            sum = sum.wrapping_mul(3) + all[at];
            *two = (two.1, two.0);
            at += 1;
        }
        sum
    }

    #[inline(never)]
    pub fn changed_by_address(one: *const u32, other: *const u32) -> u32 {
        let mut near = one;
        let far = std::hint::black_box(&raw mut near);
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            let all = unsafe { &*slice_from_raw_parts(near, 9) };
            sum = sum.wrapping_mul(3) + all[at];
            unsafe { std::ptr::write_volatile(far, other) };
            at += 1;
        }
        sum
    }

    /// Both can be the same one.
    #[inline(never)]
    pub fn from_a_cell(near: &Cell<*const u32>, far: &Cell<*const u32>, other: *const u32) -> u32 {
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            let all = unsafe { &*slice_from_raw_parts(near.get(), 9) };
            sum = sum.wrapping_mul(3) + all[at];
            far.set(other);
            at += 1;
        }
        sum
    }

    #[inline(never)]
    pub fn from_a_list(list: &[*const u32; 2]) -> u32 {
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            let all = unsafe { &*slice_from_raw_parts(list[at % 2], 9) };
            sum = sum.wrapping_mul(3) + all[at];
            at += 1;
        }
        sum
    }

    #[inline(never)]
    pub fn from_one_place(list: [*const u32; 2], which: usize, to: &mut u32) -> u32 {
        let (mut at, mut sum) = (0, 0u32);
        while at < 9 {
            *to += 1;
            let all = unsafe { &*slice_from_raw_parts(list[which], 9) };
            sum = sum.wrapping_mul(3) + all[at];
            at += 1;
        }
        sum
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let one: Nine = std::array::from_fn(|at| at as u32 * 3 + 1);
    let other: Nine = std::array::from_fn(|at| 90 - at as u32);
    println!("{} {} {}", same(&one), two_ways_in(&one, 2), two_ways_in(&other, 5));
    println!("{} {}", after_a_call(&one, &other, 2), after_a_call(&one, &other, 3));
    println!("{} {}", swapped(&one, &other), other_next(&one, &other));
    println!("{} {} {}", swapped_in_memory(&mut Two { near: &one, far: &other }), changed_by_address(&one, &other), all_changed_by_address(&one, &other));
    for from in [0, 8, black_box(9)] {
        let mut to = 0;
        println!("{:?} {to}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| item_of_each(&one, from, &mut to))).ok());
        println!("{to}");
    }
    {
        use put_together::*;
        use std::cell::Cell;
        let (near, far) = (one.as_ptr(), other.as_ptr());
        println!("{} {}", two_ways_in(near, 9, 2), two_ways_in(far, 9, 5));
        println!("{} {} {}", after_a_call(near, far, 2), after_a_call(near, far, 3), swapped(near, far));
        println!("{} {} {}", from_memory(&mut (near, far)), changed_by_address(near, far), from_a_list(&[near, far]));
        let (cell, other_cell) = (Cell::new(near), Cell::new(near));
        println!("{}", from_a_cell(&cell, &other_cell, far) + from_a_cell(&cell, &cell, far));
        for which in [0, 1, black_box(2)] {
            let mut to = 0;
            println!("{:?}", std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| from_one_place([near, far], which, &mut to))).ok());
            println!("{to}");
        }
    }
    let mut third = one;
    println!("{} {}", next_item(&mut third, &mut [0, 1, 5]), cleared(&mut third, 40));
    println!("{}", pointers(&mut ["", "a", "bc"], "xyz"));
}
