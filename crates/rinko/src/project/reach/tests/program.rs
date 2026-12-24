//! A bit of everything that makes one part of a program depend on another.

use std::collections::HashMap;
use std::fmt::{Debug, Write};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll, Waker};

mod sizes {
    pub const STEP: u32 = 3;
    pub const TWICE: u32 = STEP * 2;
    pub const COUNT: usize = 4;

    pub const fn wide(of: u32) -> u32 {
        of * TWICE + 1
    }

    pub fn narrow(of: u32) -> u32 {
        of / 2
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Pad {
        pub left: u16,
        pub right: u32,
    }

    pub const PAD: Pad = Pad { left: 7, right: 21 };
}

mod far {
    /// Has the name of another type, and nothing else in common with it.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Pad {
        pub deep: u64,
        pub thin: u8,
    }

    pub fn deepest() -> u64 {
        let pad = Pad { deep: 4, thin: 5 };
        pad.deep.max(u64::from(pad.thin))
    }
}

/// As a build script's file is.
mod tables {
    include!("tables.rs");
}

use sizes::{Pad, narrow as thin};

#[derive(Clone, Debug, Default, PartialEq)]
struct Place {
    x: i32,
    y: i64,
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Empty,
    Named(String),
    At { place: Place, speed: f32 },
}

#[derive(Clone, Debug, PartialEq)]
struct Enemy {
    health: u32,
    kind: Kind,
    path: Vec<Place>,
    next: Option<Box<Enemy>>,
}

struct Game {
    frame: u32,
    enemies: Vec<Enemy>,
    named: HashMap<String, Place>,
    rules: Vec<Box<dyn Fn(u32) -> u32>>,
    cells: [u8; sizes::COUNT],
    pad: Pad,
}

struct Pair<T> {
    first: T,
    second: T,
}

struct Meters(f32, u8);

type Spot = Place;

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
enum Level {
    Low = 3,
    High = 9,
}

trait Shape {
    type Part: Debug;
    const SIDES: u32;

    fn part(&self) -> Self::Part;

    fn describe(&self) -> String {
        format!("{} {:?}", Self::SIDES, self.part())
    }
}

trait Says {
    fn says(&self) -> String;

    fn twice(&self) -> String {
        self.says() + &self.says()
    }
}

impl Shape for Place {
    type Part = Spot;
    const SIDES: u32 = 5;

    fn part(&self) -> Spot {
        Spot { x: self.x + 1, y: self.y }
    }
}

impl Shape for Enemy {
    type Part = (u32, Kind);
    const SIDES: u32 = sizes::STEP + 1;

    fn part(&self) -> (u32, Kind) {
        (self.health, self.kind.clone())
    }
}

impl Says for Enemy {
    fn says(&self) -> String {
        format!("I have {}. ", self.health)
    }
}

impl Says for Pad {
    fn says(&self) -> String {
        format!("{} and {}. ", self.left, self.right)
    }

    fn twice(&self) -> String {
        "twice ".to_string() + &self.says()
    }
}

struct Guard<'a> {
    log: &'a Mutex<String>,
    what: u32,
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        _ = write!(self.log.lock().unwrap(), "gone {} ", self.what);
    }
}

static LOG: Mutex<String> = Mutex::new(String::new());
static START: Place = Place { x: 11, y: 12 };

thread_local! {
    static LAST: std::cell::RefCell<Place> = const { std::cell::RefCell::new(Place { x: 1, y: 2 }) };
}

macro_rules! health_of {
    ($of:expr) => {
        $of.health.wrapping_mul(sizes::STEP)
    };
}

macro_rules! numbers {
    ($($name:ident = $value:expr;)*) => {
        $(fn $name() -> u32 { $value })*
    };
}

numbers! {
    ten = 10;
    twelve = 12;
}

impl Enemy {
    const START_HEALTH: u32 = 40;

    fn new(name: &str) -> Enemy {
        Enemy { health: Enemy::START_HEALTH, kind: Kind::Named(name.to_string()), path: vec![Place { x: 1, y: 2 }], next: None }
    }

    fn hit(&mut self, by: u32) -> bool {
        self.health = self.health.saturating_sub(by);
        self.health == 0
    }

    fn steps(&self) -> impl Iterator<Item = i64> + '_ {
        self.path.iter().map(|place| place.y + i64::from(place.x))
    }

    fn chain(&self) -> u32 {
        self.health + self.next.as_ref().map_or(0, |next| next.chain())
    }
}

impl Game {
    fn new() -> Game {
        let mut far = Enemy::new("far");
        far.kind = Kind::At { place: START.clone(), speed: 1.5 };
        far.next = Some(Box::new(Enemy::new("behind")));
        let by: u32 = thin(9);
        Game {
            frame: 0,
            enemies: vec![Enemy::new("near"), far],
            named: HashMap::from([("home".to_string(), Place { x: 5, y: 6 })]),
            rules: vec![Box::new(double), Box::new(move |x| x + by), Box::new(adder(4))],
            cells: [2; sizes::COUNT],
            pad: sizes::PAD,
        }
    }

    fn score(&self) -> u32 {
        let Game { frame, pad, .. } = self;
        frame + pad.right + self.rules.iter().fold(1, |sum, rule| rule(sum)) + self.cells.iter().map(|cell| u32::from(*cell)).sum::<u32>()
    }

    fn weakest(&self) -> Option<&Enemy> {
        self.enemies.iter().min_by_key(|enemy| (enemy.health, enemy.path.len()))
    }

    fn places(&self) -> Vec<Place> {
        let mut all: Vec<Place> = self.enemies.iter().flat_map(|enemy| enemy.path.iter().cloned()).collect();
        all.extend(self.named.values().cloned());
        all.sort_by_key(|place| (place.y, place.x));
        all
    }
}

fn kinds(names: &[&str]) -> Vec<Kind> {
    use Kind::*;
    names.iter().map(|name| name.to_string()).map(Named).chain([Empty]).collect()
}

fn double(x: u32) -> u32 {
    x * 2
}

fn adder(by: u32) -> impl Fn(u32) -> u32 {
    let step: u32 = sizes::wide(by);
    move |x| x + step
}

fn swap<T: Clone>(pair: &Pair<T>) -> Pair<T> {
    Pair { first: pair.second.clone(), second: pair.first.clone() }
}

fn largest<'a, T: Debug>(all: &'a [T], size: impl Fn(&T) -> i64) -> Option<&'a T> {
    let mut found: Option<&T> = None;
    for one in all {
        if found.is_none_or(|before| size(before) < size(one)) {
            found = Some(one);
        }
    }
    found
}

fn weigh(kind: &Kind) -> u32 {
    const PER_SPEED: f32 = 10.0;
    const LONGER: u32 = sizes::wide(1) + 5;
    static WEIGHED: AtomicU32 = AtomicU32::new(4);

    fn of_name(name: &str) -> u32 {
        name.len() as u32 + ten() + LONGER
    }

    match kind {
        Kind::Empty => WEIGHED.fetch_add(1, Ordering::Relaxed),
        Kind::Named(name) => of_name(name),
        Kind::At { place: Place { x, .. }, speed } => (*speed * PER_SPEED) as u32 + *x as u32 + twelve(),
    }
}

async fn later(enemy: &Enemy) -> u32 {
    let before: Place = enemy.path[0].clone();
    let more: u32 = soon(enemy.health).await;
    more + before.x as u32
}

async fn soon(health: u32) -> u32 {
    let guard = Guard { log: &LOG, what: health };
    std::future::ready(()).await;
    guard.what + 1
}

fn run<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return value;
        }
    }
}

fn table_sum() -> u32 {
    let texts: u32 = tables::PAGE.texts.iter().map(|text| text.len() as u32).sum();
    let kind: u32 = match texts / 3 {
        sizes::STEP => 1,
        sizes::TWICE => 2,
        _ => 3,
    };
    kind + texts + tables::PAGES[0].1.wide + tables::COPY.wide + tables::WIDEST + tables::weight(&tables::PAGE)
}

/// Has to do with types that no expression in it has.
fn of_types_alone() -> String {
    let bytes = [1_u8; size_of::<Place>()];
    let count: usize = ["a", "b"].iter().map(|name| name.to_string()).map(Kind::Named).count();
    format!("{} {count} {} {}", bytes.len(), std::mem::offset_of!(Place, y), align_of::<Meters>())
}

fn say_all(all: &[&dyn Says]) -> String {
    all.iter().map(|one| one.twice()).collect()
}

fn main() {
    let mut game = Game::new();
    game.frame += 1;
    println!("{} {:?}", game.score(), game.places());
    println!("{:?} {}", game.weakest(), health_of!(game.enemies[0]));
    let is_gone: bool = game.enemies[0].hit(15);
    println!("{is_gone} {} {}", game.enemies[1].chain(), game.enemies[0].steps().sum::<i64>());
    let pair = swap(&Pair { first: Kind::Empty, second: game.enemies[1].kind.clone() });
    println!("{} {} {:?}", weigh(&pair.first), weigh(&pair.second), largest(&game.enemies[1].path, |place| place.y));
    println!("{} {}", game.enemies[0].describe(), START.describe());
    println!("{}", say_all(&[&game.enemies[0], &game.pad]));
    println!("{} {}", run(later(&game.enemies[0])), LOG.lock().unwrap());
    println!("{:?} {} {}", Level::High, Level::Low as u8, size_of::<Pair<Option<Place>>>());
    let Meters(long, times) = Meters(2.5, 4);
    println!("{} {:?}", long * f32::from(times), LAST.with_borrow_mut(|last| std::mem::replace(last, Place { x: 8, y: 9 })));
    println!("{:?} {:?}", game.enemies == game.enemies.clone(), kinds(&["a", "b"]));
    println!("{} {:?}", table_sum(), tables::KEYS);
    println!("{} {}", far::deepest(), of_types_alone());
}
