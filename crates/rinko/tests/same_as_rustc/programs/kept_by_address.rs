// Values that a loop asks for by the address that the turn before has taken.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    left: u32,
    both: (u32, u32),
}
#[derive(Debug, Clone)]
struct Token {
    number: u32,
    pair: Pair,
}

fn turned(one: &Pair) -> Pair {
    let mut new = Pair { left: 0, both: (0, 0) };
    new.left = one.both.0;
    new.both = (one.both.1, one.left);
    new
}

fn turned_at_once(one: &Pair) -> Pair {
    Pair { left: one.both.0, both: (one.both.1, one.left + 1) }
}

fn more(one: &Token) -> Token {
    let mut new = Token { number: one.pair.left, pair: Pair { left: 5, both: (2, 3) } };
    new.pair.both.0 += one.number;
    new.pair.left = one.pair.both.0 + 1;
    new
}

fn made_before(turns: u32) {
    let mut kept: Pair;
    let mut near: Option<&Pair> = None;
    for x in 0..turns {
        let fresh = Pair { left: x, both: (x + 1, x + 2) };
        if let Some(one) = near {
            print!("{one:?} ");
        }
        kept = fresh;
        near = Some(&kept);
    }
    println!();
}

fn made_of_last(turns: u32) {
    let start = Pair { left: 1, both: (2, 3) };
    let mut kept: Pair;
    let mut near: &Pair = &start;
    for _ in 0..turns {
        kept = turned(near);
        near = &kept;
        print!("{near:?} ");
    }
    println!();
}

fn made_of_last_at_once(turns: u32) {
    let start = Pair { left: 1, both: (2, 3) };
    let mut kept: Pair;
    let mut near: &Pair = &start;
    for _ in 0..turns {
        kept = turned_at_once(near);
        near = &kept;
        print!("{near:?} ");
    }
    println!();
}

fn moved(turns: u32) {
    let start = Token { number: 7, pair: Pair { left: 1, both: (2, 3) } };
    let mut kept: Token;
    let mut near: &Token = &start;
    for _ in 0..turns {
        let new = more(near);
        print!("{} ", near.number);
        kept = new;
        near = &kept;
    }
    println!("{near:?}");
}

fn moved_at_once(turns: u32) {
    let start = Token { number: 7, pair: Pair { left: 1, both: (2, 3) } };
    let mut kept: Token;
    let mut near: &Token = &start;
    for _ in 0..turns {
        kept = more(near);
        near = &kept;
    }
    println!("{near:?}");
}

fn numbers(list: &[u32]) {
    let mut kept: u32;
    let mut near: Option<&u32> = None;
    let mut sum = 0;
    for one in list {
        let fresh = one * 2;
        if let Some(before) = near {
            sum = sum * 3 + before;
        }
        kept = fresh;
        near = Some(&kept);
    }
    println!("{sum}");
}

#[inline(never)]
fn change<T>(to: &mut T, new: T) {
    *to = new;
}

/// The list is another one, by its address.
#[inline(never)]
fn lengths_by_address(mut list: &[u32]) -> (bool, bool, bool) {
    let is_long: bool = matches!(list, [_, _, _, ..]);
    change(&mut list, &[1]);
    let is_long_now: bool = matches!(list, [_, _, _, ..]);
    change(&mut list, &[1, 2, 3]);
    (is_long, is_long_now, matches!(list, [_, _, _, ..]))
}

fn main() {
    made_before(4);
    made_of_last(5);
    made_of_last_at_once(5);
    moved(4);
    moved_at_once(4);
    numbers(&[1, 2, 3, 4]);
    println!("{:?}", lengths_by_address(&[1, 2, 3, 4]));
}
