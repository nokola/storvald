//! Constants, statics, and borrowed constant expressions.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const COUNT: usize = 3;
const DOUBLE: usize = twice(COUNT);
const NAMES: [&str; COUNT] = ["a", "b", "c"];
const TABLE: [u32; 8] = table();
const EMPTY: Option<String> = None;
const LIST: Vec<i32> = Vec::new();
const RULES: &[Rule] = &[Rule { name: "one", run: one, limits: &[1, 2] }, Rule { name: "two", run: |n| n * 2, limits: &[] }];
const FRESH: Cell<i32> = Cell::new(5);

static GREETING: &str = "hello";
static COUNTER: AtomicUsize = AtomicUsize::new(DOUBLE);
static LOCKED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static mut CHANGED: [i32; 3] = [1, 2, 3];
static NESTED: &[&[&str]] = &[&["x", "y"], &["z"], &[]];
static POINTS: &'static [Point; 2] = &[Point::new(1), Point { x: 5, ..Point::new(2) }];
static OTHER: &Point = &POINTS[1];

struct Rule {
    name: &'static str,
    run: fn(i32) -> i32,
    limits: &'static [i32],
}

struct Point {
    x: i32,
    y: i32,
}

impl Point {
    const ZERO: Point = Point::new(0);
    const ALL: &'static [Point] = &[Self::ZERO, Point::new(7)];

    const fn new(n: i32) -> Point {
        Point { x: n, y: n + 1 }
    }
}

trait Named {
    const NAME: &'static str;
    const LENGTH: usize = Self::NAME.len();
}

impl Named for Point {
    const NAME: &'static str = "point";
}

impl Named for i32 {
    const NAME: &'static str = "number";
    const LENGTH: usize = 100;
}

struct Buffer<const N: usize> {
    bytes: [u8; N],
}

impl<const N: usize> Buffer<N> {
    const HALF: usize = N / 2;

    fn new() -> Self {
        const { assert!(N > 1) };
        Buffer { bytes: [N as u8; N] }
    }
}

const fn twice(n: usize) -> usize {
    n * 2
}

const fn table() -> [u32; 8] {
    let mut all = [0; 8];
    let mut i = 0;
    while i < all.len() {
        all[i] = (i * i) as u32;
        i += 1;
    }
    all
}

fn one(n: i32) -> i32 {
    n + 1
}

fn main() {
    println!("{COUNT} {DOUBLE} {NAMES:?} {TABLE:?} {EMPTY:?} {LIST:?}");
    for rule in RULES {
        println!("{} {} {:?}", rule.name, (rule.run)(10), rule.limits);
    }
    println!("{GREETING} {}", COUNTER.fetch_add(1, Ordering::Relaxed) + COUNTER.load(Ordering::Relaxed));
    LOCKED.lock().unwrap().push("kept".into());
    LOCKED.lock().unwrap().push(GREETING.to_uppercase());
    println!("{:?}", LOCKED.lock().unwrap());
    println!("{}", change());
    println!("{} {}", NESTED.iter().map(|all| all.len()).sum::<usize>(), NESTED[0][1]);
    println!("{} {} {} {}", POINTS[0].y, POINTS[1].x, POINTS[1].y, OTHER.x);
    println!("{} {}", Point::ALL.len(), Point::ALL[1].y);
    println!("{} {}", describe::<Point>(), describe::<i32>());
    println!("{} {}", Buffer::<4>::new().bytes.len(), Buffer::<9>::HALF + Buffer::<9>::new().bytes[8] as usize);
    fresh_each_time();
    println!("{:?} {:?}", borrowed(1), borrowed(7));
    println!("{} {}", kept().0, kept().1.len());
    println!("{}", counted() + counted() + counted());
    println!("{}", const { twice(21) + NAMES.len() });
    println!("{:?}", lists());
    println!("{:?}", generic_borrow::<u8>());
}

fn change() -> i32 {
    unsafe {
        CHANGED[1] = 20;
        let all = &raw mut CHANGED;
        (*all)[2] += CHANGED[1];
        CHANGED[0] + (*all)[2]
    }
}

fn describe<T: Named>() -> String {
    format!("{} {}", T::NAME, T::LENGTH + <T as Named>::NAME.len())
}

fn fresh_each_time() {
    FRESH.set(6);
    let mine = FRESH;
    mine.set(7);
    println!("{} {}", FRESH.get(), mine.get());
    let mut list = LIST;
    list.push(1);
    println!("{} {}", LIST.len(), list.len());
}

fn borrowed(n: usize) -> (&'static [i32], &'static str, &'static Option<String>, &'static (i32, f32)) {
    let list: &'static [i32] = if n > 3 { &[1, 2, 3 + 4] } else { &[] };
    (list, NAMES[n % 3], &None, &(-1, 2.0))
}

fn kept() -> (&'static i32, &'static [Option<&'static str>]) {
    (&(COUNT as i32 * 2), &[Some("x"), None])
}

fn counted() -> u32 {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    const STEP: usize = 2;
    CALLS.fetch_add(STEP, Ordering::SeqCst) as u32
}

fn lists() -> (Vec<Option<String>>, [Vec<u8>; 2], [[i32; 2]; 3]) {
    let mut all = [const { Vec::new() }; 2];
    all[1].push(3);
    (vec![None; 2], all, [[COUNT as i32; 2]; 3])
}

fn generic_borrow<T: Default + std::fmt::Debug + 'static>() -> (&'static Option<T>, &'static [T; 0], usize) {
    (&None, &[], size_of::<[T; COUNT]>())
}
