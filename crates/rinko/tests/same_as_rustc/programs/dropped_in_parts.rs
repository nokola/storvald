// A value that something was moved out of, and a panic: in the drop of one of
// the parts that are left, or somewhere else. The others are dropped then.

use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

struct Told(&'static str, bool);

impl Drop for Told {
    fn drop(&mut self) {
        println!("  drops {}", self.0);
        if self.1 {
            panic!("{} breaks", self.0);
        }
    }
}

fn quiet(name: &'static str) -> Told {
    Told(name, false)
}

fn breaks(name: &'static str) -> Told {
    Told(name, true)
}

struct Four {
    one: Told,
    two: Told,
    three: (Told, Told),
    four: [Told; 2],
}

fn four(first: Told) -> Four {
    Four { one: first, two: quiet("two"), three: (quiet("three.0"), quiet("three.1")), four: [quiet("four[0]"), quiet("four[1]")] }
}

fn of_a_struct() {
    let _outer = quiet("outer");
    let value = four(breaks("one"));
    let _two = value.two;
    let _inner = value.three.0;
}

fn of_a_tuple() {
    let all = (breaks("0"), quiet("1"), quiet("2"), quiet("3"));
    let (_, _, moved, _) = all;
    println!("  has {}", moved.0);
}

fn of_an_array(from: usize) {
    let all = [quiet("a"), quiet("b"), breaks("c"), quiet("d"), quiet("e"), quiet("f")];
    println!("  {from}");
    match from {
        0 => _ = {
            let [_, moved, ..] = all;
            moved.0
        },
        1 => {
            let [.., moved, _] = all;
            println!("  has {}", moved.0);
        }
        _ => {
            let [first, .., last] = all;
            println!("  has {} and {}", first.0, last.0);
        }
    }
}

/// Moved only on some ways.
fn sometimes(moves: bool) {
    let all = (breaks("x"), quiet("y"), [quiet("z0"), quiet("z1"), quiet("z2")]);
    if moves {
        drop(all.1);
        let [_, z1, _] = all.2;
        println!("  has {}", z1.0);
    }
    println!("  end");
}

enum Either {
    Both(Told, Told),
    Nothing,
}

fn of_a_variant(value: Either) {
    match value {
        Either::Both(one, _) => println!("  has {}", one.0),
        Either::Nothing => println!("  nothing"),
    }
}

enum Shape {
    Empty,
    One(Told),
    Two(Told, Told),
    Deep(Option<(Told, Told)>, Told),
}

fn shape(number: u32) -> Shape {
    match number {
        0 => Shape::Empty,
        1 => Shape::One(quiet("one")),
        2 => Shape::Two(quiet("two.0"), quiet("two.1")),
        3 => Shape::Deep(None, quiet("deep.1")),
        _ => Shape::Deep(Some((quiet("deep.0.0"), quiet("deep.0.1"))), quiet("deep.1")),
    }
}

fn fails(why: &str) {
    if std::hint::black_box(true) {
        panic!("{why}");
    }
}

/// Which variant is there is known where it panics.
fn inside_a_match(value: Shape) {
    let _outer = quiet("outer");
    match value {
        Shape::Empty => fails("empty"),
        Shape::One(_) => fails("one"),
        Shape::Two(_, one) => fails(one.0),
        Shape::Deep(Some((one, _)), _) => fails(one.0),
        Shape::Deep(None, _) => fails("deep"),
    }
}

/// And here it is not.
fn after_a_match(value: Shape, moves: bool) {
    let _outer = quiet("outer");
    if moves {
        match value {
            Shape::Two(one, _) => println!("  has {}", one.0),
            Shape::Deep(Some((_, one)), _) => println!("  has {}", one.0),
            _ => println!("  has none"),
        }
    }
    fails("after");
}

fn after_all_moved(value: Shape, moves: bool) {
    if moves && let Shape::Two(one, _) = value {
        println!("  has {}", one.0);
        return fails("inside");
    } else if !moves {
        drop(value);
    }
    fails("after");
}

fn of_a_box(from: u32) {
    let all = Box::new((quiet("first"), quiet("second"), (quiet("a"), quiet("b"), quiet("c"))));
    match from {
        0 => fails(all.0.0),
        1 => {
            let second = all.1;
            fails(second.0);
        }
        2 => {
            let (_, _, last) = all.2;
            fails(last.0);
        }
        _ => {
            let whole = *all;
            fails(whole.1.0);
        }
    }
}

fn of_a_closure() {
    let (one, two) = (breaks("caught one"), quiet("caught two"));
    let run = move || {
        let _one = &one;
        let two = two;
        println!("  has {}", two.0);
    };
    run();
}

struct Later(bool);

impl Future for Later {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) { Poll::Ready(()) } else { Poll::Pending }
    }
}

async fn waits(moves: bool) {
    let all = (breaks("p"), quiet("q"), quiet("r"), [quiet("s0"), quiet("s1"), quiet("s2")]);
    let moved = if moves { Some(all.1) } else { None };
    Later(false).await;
    let [_, s1, _] = all.3;
    Later(false).await;
    println!("  has {} {}", moved.is_some(), s1.0);
}

fn asked(moves: bool, times: usize) {
    let mut future = pin!(waits(moves));
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..times {
        println!("  {:?}", future.as_mut().poll(&mut context));
    }
}

fn told(name: &str, work: impl FnOnce()) {
    println!("{name}");
    let why = catch_unwind(AssertUnwindSafe(work)).err();
    println!("  = {:?}", why.and_then(|why| why.downcast_ref::<String>().cloned()));
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    told("struct", of_a_struct);
    told("tuple", of_a_tuple);
    for from in 0..3 {
        told("array", || of_an_array(from));
    }
    told("moved", || sometimes(true));
    told("stays", || sometimes(false));
    told("variant", || of_a_variant(Either::Both(quiet("left"), breaks("right"))));
    told("no variant", || of_a_variant(Either::Nothing));
    for number in 0..5 {
        println!("shape {number}");
        told("inside", || inside_a_match(shape(number)));
        for moves in [false, true] {
            told("after", || after_a_match(shape(number), moves));
            told("all moved", || after_all_moved(shape(number), moves));
        }
    }
    for from in 0..4 {
        told("box", || of_a_box(from));
    }
    told("closure", of_a_closure);
    for moves in [false, true] {
        for times in 0..4 {
            told("future", || asked(moves, times));
        }
    }
}
