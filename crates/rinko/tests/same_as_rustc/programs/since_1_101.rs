//@ rust: 1.101
//! What Rust 1.101 takes and an older one does not.

use std::num::NonZero;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// The C ABI passes it by its address, and returns it the same way.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Big {
    parts: [u64; 3],
    last: u8,
}

/// And this one in a register, on some systems.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
struct Small(i16, f32);

struct Told(&'static str);

impl Drop for Told {
    fn drop(&mut self) {
        println!("{} is gone", self.0);
    }
}

extern "C" fn grow(it: Big) -> Big {
    Big { parts: it.parts.map(|part| part + 1), last: it.last * 2 }
}

extern "C" fn turn(it: Small, by: i16) -> Small {
    Small(by - it.0, -it.1)
}

extern "system" fn add(a: u8, b: f64, c: i64, d: f32, e: u16) -> f64 {
    f64::from(a) + b + c as f64 + f64::from(d) + f64::from(e)
}

extern "C" fn first<T: Copy>(all: &[T]) -> T {
    all[0]
}

extern "C" fn longer<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() < b.len() { b } else { a }
}

extern "C" fn take(it: Told) -> usize {
    it.0.len()
}

extern "C" fn later(it: u8) -> std::future::Ready<u8> {
    std::future::ready(it + 1)
}

fn call<A, R>(it: impl Fn(A) -> R, with: A) -> R {
    it(with)
}

fn call_mut<R>(it: &mut dyn FnMut(Big) -> R, with: Big) -> R {
    it(with)
}

fn turned(it: impl FnOnce(Small, i16) -> Small) -> Small {
    let turned = it(Small(1, 2.5), 7);
    println!("{turned:?}");
    turned
}

/// Its caller has a reference of any lifetime.
fn longest(by: impl Fn(&str, &str) -> bool, or: for<'a> extern "C" fn(&'a str, &'a str) -> &'a str) -> String {
    let own = String::from("moonlight");
    match by(&own, "sun") {
        true => or(&own, "sun").to_string(),
        false => String::new(),
    }
}

async fn twice(it: impl AsyncFn(u8) -> u8) -> u8 {
    it(1).await + it(10).await
}

fn functions() {
    let big = Big { parts: [1, 2, 3], last: 4 };
    let pointer: extern "C" fn(Big) -> Big = grow;
    println!("{:?}", Some(big).map(grow).map(pointer).map(&pointer));
    println!("{:?} {:?}", call(grow, big), call_mut(&mut { pointer }, big));
    let all: Vec<Box<dyn Fn(Big) -> Big>> = vec![Box::new(grow), Box::new(pointer), Box::new(|it| it)];
    println!("{:?}", all.iter().fold(big, |it, one| one(it)));
    println!("{:?}", turned(turn) == turned(&(turn as extern "C" fn(_, _) -> _)));
    println!("{}", (|it: &dyn Fn(u8, f64, i64, f32, u16) -> f64| it(1, 2.5, -30, 0.25, 9))(&add));
    println!("{:?}", [&[1, 2][..], &[3]].map(first));
    println!("{:?}", [[1u8, 2], [3, 4]].iter().map(|all| &all[..]).map(first::<u8>).collect::<Vec<_>>());
    println!("{}", longest(|a, b| longer(a, b) == a, longer));
    println!("{:?}", ["one", "seven"].map(Told).map(take));
    println!("{}", std::thread::spawn(|| [5, 6].map(add_one)).join().unwrap()[1]);
    let mut future = pin!(twice(later));
    println!("{:?}", future.as_mut().poll(&mut Context::from_waker(Waker::noop())));
    let mut future = pin!(twice(later as extern "C" fn(u8) -> _));
    let Poll::Ready(sum) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) else { panic!() };
    println!("{sum}");
}

extern "C" fn add_one(it: i32) -> i32 {
    it + 1
}

#[derive(Clone, Copy)]
struct Length(i32);

impl Default for Length {
    fn default() -> Length {
        Length(8)
    }
}

impl std::ops::Neg for Length {
    type Output = String;
    fn neg(self) -> String {
        format!("{} the other way", self.0)
    }
}

/// The type of what `-` and `!` get stands in a later line.
fn operands() {
    let a = Default::default();
    let b = -a;
    let c: i32 = a;
    println!("{b} {c}");

    let a = "5".parse().unwrap();
    let b = !a;
    let c: u8 = a;
    println!("{b} {c}");

    let a = "5".parse().unwrap();
    let b = -a;
    let c: f32 = a;
    println!("{b} {c}");

    let mut all = Vec::new();
    let is_off = |all: &Vec<_>| !all[0];
    all.push(true);
    println!("{}", is_off(&all));

    let a = Default::default();
    let b = -a;
    let c: Length = a;
    println!("{b} {}", c.0);
}

fn arrays() {
    let numbers: [NonZero<u8>; 2] = [1, 2].try_into().unwrap();
    let back: [u8; 2] = numbers.into();
    println!("{back:?} {:?}", <[NonZero<u8>; 2]>::try_from([1, 0]).is_err());
}

fn main() {
    functions();
    operands();
    arrays();
}
