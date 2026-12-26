//! What runs a program and holds its values, as TurboDot is.

use std::fmt::Debug;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use words::{Noted, Place, Shown, Side, marks, name_of, sum_of};

/// A static with a table in it, for a program.
#[macro_export]
macro_rules! door {
    ($name:ident = $width:expr) => {
        pub static $name: $crate::Table = $crate::Table { width: $width, place: words::Place { x: 1, y: 2 } };
    };
}

door!(OWN = marks::wide(1));

pub struct Table {
    pub width: u32,
    pub place: Place,
}

pub trait App: 'static {
    type Key: Debug + Copy + 'static;
    const TABLE: &'static Table;

    fn frame(&mut self, host: &mut Host) -> Option<Self::Key>;

    fn name(&self) -> String {
        name_of(1).to_string()
    }
}

#[derive(Default)]
pub struct Host {
    pub count: u32,
    pub places: Vec<Place>,
    rules: Vec<Box<dyn Fn(u32) -> u32>>,
}

impl Host {
    pub fn add_rule(&mut self, rule: impl Fn(u32) -> u32 + 'static) {
        self.rules.push(Box::new(rule));
    }

    #[inline(never)]
    fn next_count(&mut self) {
        self.count = self.rules.iter().fold(self.count + 1, |count, rule| rule(count));
    }
}

/// Which app it is, nobody knows any more.
trait Held {
    fn frame(&mut self, host: &mut Host) -> String;
    fn width(&self) -> u32;
}

struct Plain<A: App> {
    app: A,
    keys: Vec<A::Key>,
    noted: Noted,
}

impl<A: App> Held for Plain<A> {
    fn frame(&mut self, host: &mut Host) -> String {
        self.keys.extend(self.app.frame(host));
        self.noted.times += 1;
        format!("{} {:?} {}", self.app.name(), self.keys, self.noted.place.twice())
    }

    fn width(&self) -> u32 {
        A::TABLE.width + size_of::<A>() as u32
    }
}

#[derive(Default)]
pub struct Stack {
    pages: Vec<Box<dyn Held>>,
    pub host: Host,
}

impl Stack {
    pub fn push<A: App>(&mut self, app: A) {
        self.pages.push(Box::new(Plain { app, keys: Vec::new(), noted: Noted { place: Place::default(), times: 0 } }));
    }

    pub fn run(&mut self) -> String {
        self.host.next_count();
        let frames: Vec<String> = self.pages.iter_mut().map(|page| page.frame(&mut self.host)).collect();
        let widths: Vec<u32> = self.pages.iter().map(|page| page.width()).collect();
        format!("{frames:?} {} {} {}", sum_of(&widths), Side::Left.twice(), OWN.place.twice())
    }
}

/// Of a value that is there at once.
pub fn wait_for<T>(work: impl Future<Output = T>) -> Option<T> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

pub async fn width_of(place: &Place) -> i64 {
    place.y + i64::from(place.x)
}
