// `place = new`, and the drop of what was there panics: the place has the new
// value all the same, and whoever has the place drops that one.

use std::cell::RefCell;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Waker};

struct Told(&'static str, bool);

impl Drop for Told {
    fn drop(&mut self) {
        println!("  drops {}", self.0);
        // Once: a second drop of the same value would show.
        if std::mem::take(&mut self.1) {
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

fn told(name: &str, work: impl FnOnce()) {
    println!("{name}");
    let why = catch_unwind(AssertUnwindSafe(work)).err();
    println!("  = {:?}", why.and_then(|why| why.downcast_ref::<String>().cloned()));
}

fn put<T>(to: &mut T, new: T) {
    let _outer = quiet("outer");
    *to = new;
}

struct Page<'a> {
    at: &'a mut Told,
    own: Told,
}

fn behind_a_field(page: Page<'_>) {
    *page.at = quiet("new");
    println!("  not here, {}", page.own.0);
}

fn of_a_local() {
    let _first = quiet("first");
    let mut one = breaks("old");
    let _last = quiet("last");
    one = quiet("new");
    println!("  not here, {}", one.0);
}

fn of_a_field(again: bool) {
    let _first = quiet("first");
    let mut all = ((quiet("a"), quiet("b")), breaks("old"), quiet("c"));
    all.1 = quiet("new");
    let moved = all.0.0;
    if again {
        all.0.0 = moved;
    }
}

/// `all.0` is a value that something was moved out of.
fn of_what_is_left(moves: bool) {
    let mut all = ((quiet("a"), breaks("b")), quiet("c"));
    if moves {
        drop(all.0.0);
    }
    all.0 = (quiet("new a"), quiet("new b"));
}

fn of_an_item(at: usize) {
    let mut list = [quiet("0"), breaks("1"), quiet("2")];
    list[at] = quiet("new");
}

fn of_a_box() {
    let _first = quiet("first");
    let mut one = Box::new((breaks("old"), quiet("other")));
    one.0 = quiet("new");
}

fn of_a_boxed_slice(at: usize) {
    let mut list: Box<[Told]> = Box::new([quiet("0"), breaks("1"), quiet("2")]);
    list[at] = quiet("new");
}

struct Owner {
    one: Told,
    two: Told,
}

impl Drop for Owner {
    fn drop(&mut self) {
        println!("  drops an owner of {} and {}", self.one.0, self.two.0);
    }
}

fn of_an_owner() {
    let mut owner = Owner { one: breaks("old"), two: quiet("two") };
    owner.one = quiet("new");
}

const NEW: Told = Told("constant", false);

fn a_constant() {
    let mut one = breaks("old");
    one = NEW;
    println!("  not here, {}", one.0);
}

fn a_constant_behind(to: &mut Told) {
    *to = NEW;
}

fn in_a_loop(count: u32) {
    let mut one: Option<Rc<Told>> = None;
    for turn in 0..count {
        println!("  turn {turn}");
        one = Some(Rc::new(if turn == 2 { breaks("turn 2") } else { quiet("turn") }));
    }
    println!("  not here, {}", one.is_some());
}

fn of_parts() {
    let (mut one, mut two) = (breaks("old one"), quiet("old two"));
    (one, two) = (quiet("new one"), quiet("new two"));
    println!("  not here, {} {}", one.0, two.0);
}

async fn in_a_future(to: &mut Told) {
    let mut own = quiet("own");
    std::future::ready(()).await;
    own = quiet("own again");
    std::future::ready(()).await;
    *to = quiet("new");
    println!("  not here, {}", own.0);
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut one = breaks("old");
    told("reference", || put(&mut one, quiet("new")));
    told("same type again", || put(&mut one, quiet("newer")));
    let mut pair = (3, breaks("old"));
    told("pair", || put(&mut pair, (4, quiet("new"))));
    let mut maybe = Some(Box::new(breaks("old")));
    told("option", || put(&mut maybe, None));
    println!("{} {} {}", one.0, pair.0, maybe.is_none());
    let mut number = 5;
    told("number", || put(&mut number, 6));
    let mut two = breaks("old");
    told("captured", || two = quiet("new"));
    let mut three = breaks("old");
    told("field", || behind_a_field(Page { at: &mut three, own: quiet("own") }));
    let cell = RefCell::new(breaks("old"));
    told("cell", || *cell.borrow_mut() = quiet("new"));
    println!("{} {number}", cell.try_borrow_mut().is_ok());
    let mut list = vec![quiet("0"), breaks("1")];
    told("vec", || list[1] = quiet("new"));
    told("local", of_a_local);
    told("field", || of_a_field(false));
    told("item", || of_an_item(std::hint::black_box(1)));
    told("box", of_a_box);
    told("boxed slice", || of_a_boxed_slice(std::hint::black_box(1)));
    told("owner", of_an_owner);
    told("left", || of_what_is_left(false));
    told("left", || of_what_is_left(true));
    told("constant", a_constant);
    let mut four = breaks("old");
    told("constant behind", || a_constant_behind(&mut four));
    told("loop", || in_a_loop(5));
    told("parts", of_parts);
    let mut five = breaks("old");
    told("future", || {
        let polled = pin!(in_a_future(&mut five)).poll(&mut Context::from_waker(Waker::noop()));
        println!("  not here, {}", polled.is_ready());
    });
    println!("{} {} {} {} {}", two.0, three.0, list[1].0, four.0, five.0);
}
