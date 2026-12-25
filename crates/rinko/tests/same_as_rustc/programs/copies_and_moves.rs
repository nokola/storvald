// A value, a copy of it, and what is done to one of them by its address.
// A function of the program itself stays a call in a loop.
use std::convert::identity as through;
use std::hint::black_box;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    left: u32,
    both: (u32, u32),
}
#[derive(Clone, Copy, Debug)]
enum Kind {
    Nothing,
    One(u32),
    Two(u32, Pair),
}
#[derive(Debug)]
struct Token {
    number: u32,
    pair: Pair,
}

fn pair(n: u32) -> Pair {
    Pair { left: n, both: (n + 1, n + 2) }
}

#[inline(never)]
fn show<T: std::fmt::Debug>(one: &T) {
    print!("{one:?} ");
}
#[inline(never)]
fn change<T>(to: &mut T, new: T) {
    *to = new;
}

fn copy_changes(n: u32) {
    let one: Pair = pair(n);
    let near = &one;
    let mut copy = one;
    change(&mut copy, pair(n * 7));
    show(near);
    show(&copy);
}

fn copy_alone_changes(n: u32) {
    let one: Pair = pair(n);
    let near = &one;
    let mut copy = one;
    change(&mut copy, pair(n * 7));
    show(near);
}

fn first_changes(n: u32) {
    let mut one: Pair = pair(n);
    let copy = one;
    change(&mut one, pair(n * 7));
    show(&copy);
}

fn first_changes_by_field(n: u32) -> u32 {
    let mut one: Pair = pair(n);
    let near = &mut one;
    let copy = *near;
    near.both.0 = 100;
    change(&mut near.left, 50);
    copy.left + copy.both.0
}

/// Writes over what it got.
#[inline(never)]
fn used_up(mut one: Kind, n: u32) -> u32 {
    let had: u32 = match one {
        Kind::Nothing => 7,
        Kind::One(x) => x,
        Kind::Two(x, pair) => x ^ pair.both.1,
    };
    one = if n > 3 { Kind::One(n * 2) } else { Kind::Two(n, pair(n)) };
    show(&one);
    had
}

fn kind(n: u32) -> Kind {
    if n % 3 == 0 {
        Kind::Nothing
    } else if n % 3 == 1 {
        Kind::One(n)
    } else {
        Kind::Two(n, pair(n * 2))
    }
}

fn again(n: u32) -> u32 {
    let one = kind(n);
    let mut sum = 0;
    for turn in 0..3 {
        sum = sum * 31 + used_up(one, turn);
    }
    sum
}

#[inline(never)]
fn again_by_copy(one: Kind) -> u32 {
    let mut sum = 0;
    for turn in 0..3 {
        let other = one;
        sum = sum * 31 + used_up(other, turn);
    }
    sum
}

#[inline(never)]
fn again_through(one: Kind) -> u32 {
    let mut sum = 0;
    for turn in 0..3 {
        sum = sum * 31 + used_up(through(one), turn);
    }
    sum
}

#[inline(never)]
fn plain_kind(n: u32) -> Kind {
    kind(n)
}

fn again_moved_in(n: u32) -> u32 {
    let one = through(plain_kind(n));
    let mut sum = 0;
    for turn in 0..3 {
        sum = sum * 31 + used_up(one, turn);
    }
    sum
}

/// Moves in here, whatever the type is.
fn made<T>(make: fn(u32) -> T, n: u32) -> T {
    let new = make(n);
    new
}

#[inline(never)]
fn used_up_alone(one: Kind) -> u32 {
    used_up(one, 5)
}

#[inline(never)]
fn written_over(mut one: Kind) -> u32 {
    let had = used_up(one, 7);
    one = Kind::One(had + 100);
    show(&one);
    had
}

#[inline(never)]
fn again_in_generic(one: Kind) -> u32 {
    let mut sum = 0;
    for _ in 0..3 {
        sum = sum * 31 + Some(one).map(written_over).unwrap();
    }
    sum
}

fn again_made(n: u32) -> u32 {
    let one = made(plain_kind, n);
    let mut sum = 0;
    for turn in 0..3 {
        sum = sum * 31 + used_up(one, turn);
    }
    sum
}

fn twice_in_generic(n: u32) -> u32 {
    let one = made(plain_kind, n);
    let sum = Some(one).map(written_over).unwrap();
    sum * 31 + Some(one).map(written_over).unwrap() + used_up_alone(one)
}

fn twice(n: u32) -> u32 {
    let one = kind(n);
    let other = one;
    used_up(other, 1) * 31 + used_up(one, 5)
}

fn thrice(n: u32) -> u32 {
    let one = kind(n);
    let other = one;
    let third = other;
    let sum = used_up(third, 9);
    sum * 31 + used_up(other, 2)
}

fn grown(mut token: Token, more: u32) -> Token {
    token.number += more;
    let near = &mut token.pair;
    near.left += token.number;
    change(&mut near.both.1, more);
    token
}

fn moved_on(n: u32) -> u32 {
    let mut one = Token { number: n, pair: pair(n) };
    show(&one);
    change(&mut one.number, n + 1);
    let mut two = one;
    show(&two);
    two.pair.left = 9;
    let mut three = grown(two, 4);
    show(&three);
    change(&mut three.pair, pair(3));
    let four = grown(three, 5);
    show(&four);
    four.number
}

fn moved_in_turns(n: u32) -> Token {
    let mut token = Token { number: n, pair: pair(n) };
    for turn in 0..4 {
        let old = token;
        token = grown(old, turn);
        show(&token);
    }
    token
}

/// Two moves one after the other, of locals that something looks at.
#[inline(never)]
fn handed_on_twice(token: Two) -> (u32, u32, u32, u32) {
    let one: Two = black_box(token);
    let first: u32 = black_box(&one).0;
    let two: Two = one;
    let second: u32 = black_box(&two).1;
    let three: Two = two;
    let third: u32 = black_box(&three).0;
    let four: Two = three;
    (first, second, third, black_box(&four).1)
}

struct Two(u32, u32);

/// Says what it holds when it is dropped.
struct Watch {
    maybe: Option<u32>,
    count: u32,
}

impl Drop for Watch {
    fn drop(&mut self) {
        print!("<{:?} {}> ", self.maybe, self.count);
    }
}

/// The one that is there at a panic comes from an earlier turn.
#[inline(never)]
fn set_in_a_turn(numbers: &[u32], others: &[u32]) -> u32 {
    let mut watch = Watch { maybe: None, count: 1 };
    for (at, one) in numbers.iter().enumerate() {
        let number: u32 = one * 3;
        if number > 9 {
            watch.maybe = Some(number);
        }
        watch.count += others[at];
    }
    watch.count
}

/// The first number of a turn is asked for in that turn, the second one in the
/// next.
#[inline(never)]
fn last_of_two(list: &[u32]) -> u32 {
    let mut last: Option<u32> = None;
    let mut sum: u32 = 1;
    for &one in list {
        let new: u32 = one * 3;
        if let Some(old) = last {
            sum = sum * 5 + old;
        }
        last = Some(one + 1);
        if let Some(now) = last {
            sum ^= now;
        }
        last = Some(new);
    }
    sum
}

fn main() {
    for n in 0..6 {
        copy_changes(n);
        copy_alone_changes(n);
        first_changes(n);
        println!("{} {} {}", again_in_generic(kind(n)), again_made(n), twice_in_generic(n));
        println!("{} {} {}", again_by_copy(kind(n)), again_through(kind(n)), again_moved_in(n));
        println!("{} {} {} {} {} {:?}", first_changes_by_field(n), again(n), twice(n), thrice(n), moved_on(n), moved_in_turns(n));
    }
    println!("{:?} {}", handed_on_twice(Two(1, 2)), last_of_two(&[1, 2, 3, 4, 5]));
    std::panic::set_hook(Box::new(|_| {}));
    for length in 0..=4 {
        println!("{:?}", std::panic::catch_unwind(|| set_in_a_turn(&[5, 1, 7, 2], &[1, 2, 3, 4][..length])).ok());
    }
}
