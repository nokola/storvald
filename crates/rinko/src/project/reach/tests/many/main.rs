//! A program made with others' crates that are live too.

use std::cell::Cell;
use std::sync::Mutex;

use engine::{App, Host, Stack, Table, door, wait_for, width_of};
use words::{Place, Shown, Side, longest, word_type};

// Nobody can tell what a macro outside of functions makes of a name.
const WIDTH: u32 = 7;
door!(FRONT = WIDTH);
word_type!(Key: First, Second);

struct Page {
    place: Place,
    score: u32,
    side: Side,
    keys: Vec<Key>,
}

impl App for Page {
    type Key = Key;
    const TABLE: &'static Table = &FRONT;

    fn frame(&mut self, host: &mut Host) -> Option<Key> {
        self.score += host.count;
        host.places.push(self.place.clone());
        self.keys.extend(Key::ALL.iter().copied().filter(|key| self.score % 2 == *key as u32));
        self.keys.last().copied()
    }
}

struct Small(u8);

impl App for Small {
    type Key = u8;
    const TABLE: &'static Table = &engine::OWN;

    fn frame(&mut self, _: &mut Host) -> Option<u8> {
        self.0 = self.0.wrapping_add(1);
        Some(self.0)
    }

    fn name(&self) -> String {
        "small".to_string()
    }
}

#[derive(Clone, Debug)]
struct Row {
    at: u32,
    place: Place,
}

impl Shown for Row {
    type Part = (u32, Place);
    const KIND: u32 = WIDTH + 1;

    fn part(&self) -> (u32, Place) {
        (self.at, self.place.clone())
    }
}

struct Marked(Place);

impl Marked {
    const fn new(x: i32) -> Marked {
        Marked(Place { x, y: x as i64 })
    }
}

thread_local! {
    static COUNTED: Cell<u32> = const { Cell::new(3) };
}

fn marked() -> &'static Place {
    static MARKED: Marked = Marked::new(3);
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    COUNTED.set(COUNTED.get() + 1);
    &MARKED.0
}

#[inline(never)]
fn longest_row(rows: &[Row]) -> String {
    longest(rows).map(Shown::twice).unwrap_or_default()
}

fn main() {
    let mut stack = Stack::default();
    let by: u32 = std::env::args().count() as u32;
    stack.host.add_rule(move |count| count + by);
    stack.push(Page { place: Place { x: 1, y: 2 }, score: 0, side: Side::Left, keys: Vec::new() });
    stack.push(Small(3));
    let rows = [Row { at: 1, place: Place::default() }, Row { at: 20, place: Place { x: 3, y: 4 } }];
    println!("{:?} {} {} {:?}", marked(), stack.run(), longest_row(&rows), wait_for(async { width_of(&rows[1].place).await + 1 }));
}
