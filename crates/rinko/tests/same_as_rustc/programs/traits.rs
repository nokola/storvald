//! Which `impl` a call gets: specialized ones of `core`, and trait functions
//! that return an `impl Trait`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::{Debug, Display};
use std::iter::{self, FusedIterator};
use std::rc::Rc;

fn zips() {
    let (a, b, c) = (vec![1i32, 2, 3], vec!["x", "y", "z"], vec![1.5f64, 2.5, 3.5]);
    println!("{:?}", a.clone().into_iter().zip(b.clone()).zip(c.clone()).collect::<Vec<_>>());
    println!("{:?}", a.iter().zip(&b).zip(&c).zip(0u8..).map(|(((a, b), c), d)| format!("{a}{b}{c}{d}")).collect::<Vec<_>>());
    println!("{}", a.iter().zip(&c).map(|(a, c)| f64::from(*a) * c).sum::<f64>());
    println!("{:?}", a.iter().zip(&b).rev().nth(1));
    println!("{:?}", a.iter().zip(b.iter().skip(1)).fold(String::new(), |all, (a, b)| all + &format!("{a}{b}")));
    println!("{:?}", a.chunks(2).zip(b.windows(2)).zip(c.iter().copied().cycle()).last());
    println!("{:?}", iter::zip([1, 2], [String::from("p"), String::from("q")]).size_hint());
}

fn others() {
    let numbers: Vec<u32> = (0..10).collect();
    println!("{:?}", numbers.iter().copied().chain(20..22).step_by(3).collect::<VecDeque<_>>());
    println!("{:?}", numbers.iter().fuse().filter(|n| **n % 3 == 0).max());
    println!("{:?}", numbers.iter().eq([0u32, 1].iter()));
    println!("{:?}", numbers.iter().rev().skip_while(|n| **n > 4).take(2).collect::<Rc<[_]>>());
    println!("{:?}", iter::repeat_n("a", 3).collect::<String>());
    println!("{:?}", numbers.into_iter().map(|n| n * 2).filter(|n| n % 4 == 0).collect::<Vec<_>>());
    let mut list = vec![0u8; 5];
    list[1..4].fill(7);
    list.extend_from_slice(&[1, 2]);
    list.extend([9u8; 2].iter());
    list.splice(0..2, [5, 5, 5]);
    println!("{list:?} {} {}", 'c'.to_string() + &"text".to_string(), String::from("a") == "a");
    let map: BTreeMap<_, _> = ["b", "a"].into_iter().zip(1..).collect();
    let back: HashMap<i32, &str> = map.iter().map(|(name, number)| (*number, *name)).collect();
    println!("{map:?} {:?}", back.get(&2));
}

struct Down(u32);

impl Iterator for Down {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        self.0 = self.0.checked_sub(1)?;
        Some(self.0)
    }
}

impl FusedIterator for Down {}

trait Shape {
    fn points(&self) -> impl Iterator<Item = u32>;

    fn labels(&self) -> impl Iterator<Item = impl Display + Clone> + Debug {
        ["one", "two"].into_iter()
    }

    fn both(self) -> (Option<impl Fn(u32) -> u32>, Box<impl Debug>)
    where
        Self: Sized;

    fn show(&self) -> String {
        let points: Vec<String> = self.points().map(|point| point.to_string()).collect();
        let labels: Vec<String> = self.labels().map(|label| format!("{label}{}", label.clone())).collect();
        format!("{} {}", points.join(","), labels.join(","))
    }
}

struct Square(u32);

impl Shape for Square {
    fn points(&self) -> impl Iterator<Item = u32> {
        (0..self.0).map(|at| at * 2).chain(Down(2))
    }

    fn both(self) -> (Option<impl Fn(u32) -> u32>, Box<impl Debug>) {
        (Some(move |by| by * self.0), Box::new(vec![self.0]))
    }
}

struct Line<T>(Vec<T>);

impl<T: Display + Clone + Debug> Shape for Line<T> {
    fn points(&self) -> impl Iterator<Item = u32> {
        iter::once(self.0.len() as u32)
    }

    fn labels(&self) -> impl Iterator<Item = impl Display + Clone> + Debug {
        self.0.clone().into_iter().rev()
    }

    fn both(self) -> (Option<impl Fn(u32) -> u32>, Box<impl Debug>) {
        (None::<fn(u32) -> u32>, Box::new(self.0))
    }
}

fn describe(shape: impl Shape) {
    println!("{} {}", shape.show(), shape.points().zip(shape.labels()).count());
    let (scale, rest) = shape.both();
    println!("{:?} {rest:?}", scale.map(|scale| scale(5)));
}

fn main() {
    zips();
    others();
    describe(Square(3));
    describe(Line(vec![1.5, 2.5]));
    describe(Line(vec!["left".to_string()]));
}
