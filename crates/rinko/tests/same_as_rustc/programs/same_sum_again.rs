// The same sum twice, with something else in between, and locals that get
// another value after a loop is over.
#[inline(never)]
fn change<T>(to: &mut T, new: T) {
    *to = new;
}

fn in_turns(n: u32, m: u32) -> u32 {
    let (mut a, b) = (n, m);
    let mut all = 0u32;
    for turn in 0..5 {
        let first = a * 3 + b;
        a = first % 17 + turn;
        let second = a * 3 + b;
        all = all.wrapping_mul(31) ^ first ^ (second << 7);
    }
    all
}

fn by_address(n: u32) -> u32 {
    let mut a = n;
    let first = a + 1;
    change(&mut a, n * 5);
    let second = a + 1;
    first * 1000 + second
}

fn in_a_field(n: u32) -> u32 {
    let mut both = (n, 5);
    let near = &mut both;
    let first = near.0 + near.1;
    near.0 = 9;
    first * 100 + near.0 + near.1
}

fn one_way(n: u32, m: u32) -> u32 {
    let mut all = 0;
    if n > 2 {
        all = n * m;
    }
    let after = n * m;
    if m > 3 {
        all += n - 3;
    }
    all + after + n.saturating_sub(3)
}

fn one_way_fails(n: u32, m: u32) -> u32 {
    std::panic::catch_unwind(|| {
        let mut all = 1;
        if n > 2 {
            all += n - 3;
        }
        if m > 2 {
            all += n - 3;
        }
        all
    })
    .unwrap_or(77)
}

fn there_and_back(n: i32, m: i32) -> [i32; 6] {
    let fails = |run: &dyn Fn() -> i32| std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or(-7);
    [fails(&|| (n + 5) - 3), fails(&|| (n - 5) + 3), fails(&|| (n + 3) - 5), fails(&|| (n + 5) + 3), fails(&|| n.wrapping_add(5) - 3), fails(&|| (m + 5).wrapping_sub(6))]
}

fn below(n: i32) -> [i32; 3] {
    let fails = |run: &dyn Fn() -> i32| std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or(-7);
    [fails(&|| (n + 5) - -3), fails(&|| (n - -5) + 3), fails(&|| (n + -5) - -7)]
}

fn after_a_loop(list: &[u32]) -> u32 {
    let mut last: Option<u32> = None;
    let mut sum = 1u32;
    for &one in list {
        let old = last;
        last = Some(one);
        if let Some(x) = old {
            sum = sum.wrapping_mul(31) ^ x;
        }
    }
    last = if sum % 2 == 0 { Some(sum % 7) } else { None };
    if let Some(x) = last {
        sum += x;
    }
    for &one in list {
        let old = last;
        if one % 2 == 0 {
            last = Some(one + 1);
        }
        if let Some(x) = old {
            sum = sum.wrapping_mul(31) ^ x;
        }
    }
    sum
}

fn anew(list: &[u32]) -> u32 {
    let mut last: Option<u32> = None;
    let mut sum = 1u32;
    for &one in list {
        let old = last;
        last = Some(one);
        if let Some(x) = old {
            sum = sum.wrapping_mul(31) ^ x;
        }
    }
    last = Some(sum % 7);
    if let Some(x) = last {
        sum = sum.wrapping_add(x + list.len() as u32);
    }
    sum
}

fn result_in_turns(list: &[u32]) -> Option<u32> {
    let mut last = None;
    for &one in list {
        let old: Option<u32> = last;
        last = Some(one);
        if old == Some(one) {
            return old;
        }
    }
    last
}

fn length(mut list: &[u32], n: usize) -> usize {
    let mut all = 0;
    for turn in 0..4 {
        let before = list.len();
        list = if turn % 2 == n % 2 { &list[1..] } else { list };
        all = all * 10 + before + list.len();
    }
    all
}

/// The number is below 0, and the sum of both is not `x - 255`.
#[inline(never)]
fn lowest_added(x: i8) -> i8 {
    (x + i8::MIN) - 127
}

#[inline(never)]
fn lowest_taken(x: i8) -> i8 {
    (x - i8::MIN) + -128
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for n in 0..7u32 {
        let m = n * n % 11;
        println!("{} {} {} {} {}", in_turns(n, m), by_address(n), in_a_field(n), one_way(n + 3, m), one_way_fails(n, m));
    }
    for n in [0, 5, -5, i32::MAX, i32::MAX - 2, i32::MAX - 4, i32::MIN, i32::MIN + 2, i32::MIN + 4] {
        println!("{:?} {:?}", there_and_back(n, n / 2), below(n));
    }
    for list in [&[][..], &[1], &[2, 2], &[4, 4, 5, 6], &[1, 2, 3, 4, 5, 6], &[9, 9, 9, 1, 1]] {
        println!("{} {} {:?}", after_a_loop(list), anew(list), result_in_turns(list));
    }
    println!("{} {}", length(&[1, 2, 3, 4, 5, 6], 0), length(&[1, 2, 3, 4, 5, 6], 1));
    for x in [-128, -127, -1, 0, 1, 100, 127] {
        println!("{:?} {:?}", std::panic::catch_unwind(|| lowest_added(x)).ok(), std::panic::catch_unwind(|| lowest_taken(x)).ok());
    }
}
