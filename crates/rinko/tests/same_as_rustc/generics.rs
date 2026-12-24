//! Generic functions, traits and trait objects, iterators, and errors.

use std::borrow::Cow;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Debug, Display};
use std::rc::{Rc, Weak};

trait Animal {
    fn name(&self) -> String;
    fn legs(&self) -> u32 {
        4
    }
    fn describe(&self) -> String {
        format!("{} has {} legs", self.name(), self.legs())
    }
}

struct Dog;
struct Bird {
    name: &'static str,
}

impl Animal for Dog {
    fn name(&self) -> String {
        "dog".into()
    }
}

impl Animal for Bird {
    fn name(&self) -> String {
        self.name.to_string()
    }
    fn legs(&self) -> u32 {
        2
    }
}

impl Drop for Bird {
    fn drop(&mut self) {
        println!("{} flies away", self.name);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Record<T> {
    id: u32,
    value: Option<T>,
    tags: Vec<&'static str>,
}

struct Countdown(u32);

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        self.0 = self.0.checked_sub(1)?;
        Some(self.0)
    }
}

#[derive(Debug)]
enum Failure {
    Empty,
    Bad { text: String, at: usize },
    Other(Box<dyn Error>),
}

impl Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Empty => f.write_str("empty"),
            Failure::Bad { text, at } => write!(f, "{text:?} at {at}"),
            Failure::Other(why) => write!(f, "other: {why}"),
        }
    }
}

impl Error for Failure {}

impl From<std::num::ParseIntError> for Failure {
    fn from(why: std::num::ParseIntError) -> Self {
        Failure::Other(why.into())
    }
}

struct Node {
    name: &'static str,
    parent: Weak<Node>,
    children: std::cell::RefCell<Vec<Rc<Node>>>,
}

impl Drop for Node {
    fn drop(&mut self) {
        println!("node {} is gone", self.name);
    }
}

fn main() {
    let animals: Vec<Box<dyn Animal>> = vec![Box::new(Dog), Box::new(Bird { name: "crow" })];
    for animal in &animals {
        println!("{}", animal.describe());
    }
    drop(animals);
    println!("{}", largest(&[3, 9, 2]).unwrap() + largest::<i32>(&[]).copied().unwrap_or(1));
    println!("{:?}", largest(&["b", "c", "a"]));
    let record = Record { id: 1, value: Some("x".to_string()), tags: vec!["t"] };
    println!("{record:?} {} {:?}", record == record.clone(), Record::<u8>::default());
    println!("{:?}", record.cmp(&Record { value: None, ..record.clone() }));
    println!("{:?}", Countdown(5).filter(|n| n % 2 == 0).zip("xyz".chars()).collect::<Vec<_>>());
    println!("{}", Countdown(4).chain(Countdown(3)).map(|n| n.to_string()).collect::<Vec<_>>().join("-"));
    for text in ["1,2,3", "", "1,x", "4,,5"] {
        match sum(text) {
            Ok(sum) => println!("{sum}"),
            Err(why) => println!("{why} ({why:?})"),
        }
    }
    println!("{:?}", boxed_error(true).map_err(|why| why.to_string()));
    println!("{:?}", boxed_error(false).map_err(|why| why.to_string()));
    tree();
    println!("{} {}", shorten("short"), shorten("much too long"));
    let mut counts: HashMap<char, usize> = HashMap::new();
    for letter in "hello world".chars().filter(|letter| letter.is_alphabetic()) {
        *counts.entry(letter).or_insert(0) += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|&(letter, count)| (std::cmp::Reverse(count), letter));
    println!("{counts:?}");
    println!("{}", show_all(&[&1, &"two", &3.5, &Some('4')]));
    println!("{:?}", pairs(vec![1, 2, 3], |n| n * n));
    println!("{}", swap_first(&mut [1, 2, 3], 9) + swap_first(&mut [], 5));
    println!("{:?}", (0..20).step_by(6).rev().collect::<Vec<i32>>());
    println!("{:?}", split("a=1;b=2;c"));
}

fn largest<T: PartialOrd>(all: &[T]) -> Option<&T> {
    let mut best = all.first()?;
    for one in all {
        if one > best {
            best = one;
        }
    }
    Some(best)
}

fn sum(text: &str) -> Result<i32, Failure> {
    if text.is_empty() {
        return Err(Failure::Empty);
    }
    let mut sum = 0;
    for (at, part) in text.split(',').enumerate() {
        if part.is_empty() {
            return Err(Failure::Bad { text: text.to_string(), at });
        }
        sum += part.parse::<i32>()?;
    }
    Ok(sum)
}

fn boxed_error(fails: bool) -> Result<u32, Box<dyn Error>> {
    if fails {
        return Err("just text".into());
    }
    let number: u32 = "12".parse()?;
    Err(Box::new(Failure::Bad { text: "x".into(), at: number as usize }))
}

fn tree() {
    let root = Rc::new_cyclic(|root| Node {
        name: "root",
        parent: Weak::new(),
        children: vec![Rc::new(Node { name: "child", parent: root.clone(), children: Default::default() })].into(),
    });
    let child = root.children.borrow()[0].clone();
    println!("{} {}", child.parent.upgrade().map_or("none", |parent| parent.name), Rc::strong_count(&child));
    drop(root);
    println!("{} {}", child.parent.upgrade().is_none(), Rc::strong_count(&child));
}

fn shorten(text: &str) -> Cow<'_, str> {
    if text.len() > 6 { Cow::Owned(format!("{}…", &text[..6])) } else { text.into() }
}

fn show_all(all: &[&dyn Debug]) -> String {
    all.iter().map(|one| format!("{one:?}")).collect::<Vec<_>>().join(", ")
}

fn pairs<T: Copy, U>(all: Vec<T>, run: impl Fn(T) -> U) -> Vec<(T, U)> {
    all.into_iter().map(|one| (one, run(one))).collect()
}

fn swap_first<T>(all: &mut [T], new: T) -> T {
    match all {
        [first, ..] => std::mem::replace(first, new),
        [] => new,
    }
}

fn split(text: &str) -> Vec<(&str, Option<u8>)> {
    text.split(';')
        .map(|part| part.split_once('=').map_or((part, None), |(name, value)| (name, value.parse().ok())))
        .collect()
}
