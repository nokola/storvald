// Values that a panic drops, on their way through other locals, into functions
// and out of them. A panic comes at each step once.

use std::panic::catch_unwind;

struct Loud([u64; 4]);

impl Drop for Loud {
    fn drop(&mut self) {
        print!("<{} {}> ", self.0[0], self.0[3]);
        self.0 = [77; 4];
    }
}

fn loud(number: u64) -> Loud {
    Loud([number, 0, 0, number * 2])
}

#[inline(never)]
fn step(number: u32, fails_at: u32) {
    print!("{number} ");
    if number == fails_at {
        panic!("here");
    }
}

#[inline(never)]
fn made(fails_at: u32) -> Loud {
    let one: Loud = loud(1);
    step(1, fails_at);
    let mut other: Loud = one;
    step(2, fails_at);
    other.0[3] = 5;
    step(3, fails_at);
    other
}

fn read(loud: Loud, fails_at: u32) -> u64 {
    step(3, fails_at);
    loud.0[0] + loud.0[3]
}

fn changed(mut loud: Loud, fails_at: u32) -> Loud {
    loud.0[0] += 100;
    step(2, fails_at);
    loud.0[3] += 100;
    loud
}

#[inline(never)]
fn given(fails_at: u32) -> u64 {
    let one: Loud = loud(2);
    step(1, fails_at);
    let other: Loud = changed(one, fails_at);
    let sum: u64 = read(other, fails_at);
    step(4, fails_at);
    sum
}

#[inline(never)]
fn on_one_way(is_moved: bool, fails_at: u32) -> u64 {
    let one: Loud = loud(3);
    step(1, fails_at);
    let mut sum: u64 = 0;
    if is_moved {
        let other: Loud = one;
        step(2, fails_at);
        sum += read(other, fails_at);
    } else {
        step(2, fails_at);
        sum += one.0[3];
        step(3, fails_at);
    }
    step(4, fails_at);
    sum
}

#[inline(never)]
fn in_turns(fails_at: u32) -> Loud {
    let mut last: Loud = loud(4);
    for turn in 0..3 {
        let one: Loud = loud(10 + u64::from(turn));
        step(turn * 2, fails_at);
        let other: Loud = one;
        step(turn * 2 + 1, fails_at);
        if turn != 1 {
            last = other;
        }
    }
    step(6, fails_at);
    last
}

#[inline(never)]
fn wrapped(fails_at: u32) -> Option<Loud> {
    let one: Box<Loud> = Box::new(loud(5));
    step(1, fails_at);
    let maybe: Option<Loud> = Some(*one);
    step(2, fails_at);
    let both: (Option<Loud>, Loud) = (maybe, loud(6));
    step(3, fails_at);
    let (first, second): (Option<Loud>, Loud) = both;
    step(4, fails_at);
    drop(second);
    step(5, fails_at);
    first
}

/// `zip` and `xor` drop what they do not hand on, and are copied into the loop.
#[inline(never)]
fn into_std(fails_at: u32) -> u64 {
    let mut sum: u64 = 0;
    for turn in 0..7 {
        let one: Option<Loud> = (turn % 2 == 0).then(|| loud(u64::from(turn)));
        let two: Option<Loud> = (turn % 3 == 0).then(|| loud(20 + u64::from(turn)));
        let three: Option<Loud> = (turn % 3 == 1).then(|| loud(30 + u64::from(turn)));
        let both: Option<(Loud, Loud)> = one.zip(two);
        step(turn, fails_at);
        let first: Option<Loud> = both.map(|both| both.1).xor(three);
        sum = sum * 3 + first.filter(|one| one.0[0] != 26).map_or(1, |one| one.0[0]);
    }
    sum
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for fails_at in 0..8 {
        println!("{:?}", catch_unwind(|| made(fails_at).0[0]).ok());
        println!("{:?}", catch_unwind(|| given(fails_at)).ok());
        println!("{:?}", catch_unwind(|| on_one_way(true, fails_at)).ok());
        println!("{:?}", catch_unwind(|| on_one_way(false, fails_at)).ok());
        println!("{:?}", catch_unwind(|| in_turns(fails_at).0[0]).ok());
        println!("{:?}", catch_unwind(|| into_std(fails_at)).ok());
        println!("{:?}", catch_unwind(|| wrapped(fails_at).map(|one| one.0[0])).ok());
    }
}
