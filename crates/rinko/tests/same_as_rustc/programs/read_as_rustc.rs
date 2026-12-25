//! What rust-analyzer understood in another way than rustc.

use std::fmt::Debug;
use std::pin::{Pin, pin};

struct Flat<I, E>
where
    I: Iterator<Item = Result<u32, E>>,
{
    all: I,
}

/// Only the bound says what `E` is.
fn flat<I, E>(all: I) -> Flat<I, E>
where
    I: Iterator<Item = Result<u32, E>>,
{
    Flat { all }
}

fn count<E>(all: Vec<Result<u32, E>>) -> usize {
    let flat = Flat { all: all.into_iter() };
    flat.all.filter(Result::is_ok).count()
}

trait Between: Iterator + Sized {
    /// The standard library has one of this name that nobody can use yet.
    fn intersperse(self, between: Self::Item) -> Vec<Self::Item>
    where
        Self::Item: Clone,
    {
        let mut all = Vec::new();
        for one in self {
            if !all.is_empty() {
                all.push(between.clone());
            }
            all.push(one);
        }
        all
    }
}

impl<I: Iterator> Between for I {}

fn show(it: Pin<&mut dyn Debug>) {
    println!("{it:?}");
}

/// An `impl` in a function, for a pointer to a type of the function.
fn count_down() -> Vec<u32> {
    struct Down(u32);
    impl Iterator for &mut Down {
        type Item = u32;
        fn next(&mut self) -> Option<u32> {
            self.0 = self.0.checked_sub(1)?;
            Some(self.0)
        }
    }
    impl PartialEq<u32> for Box<Down> {
        fn eq(&self, other: &u32) -> bool {
            self.0 == *other
        }
    }
    let mut down = Down(4);
    let mut all: Vec<u32> = (&mut down).take(3).collect();
    all.push(u32::from(Box::new(down) == 1));
    all
}

type Text = Either<String>;

#[derive(Debug)]
enum Either<T> {
    One(T),
    None,
}

/// A closure that uses a variable after a variant of an alias.
fn after_a_variant(told: String) -> usize {
    let run = || {
        let all = [Text::One(told.clone()), Text::None];
        println!("{all:?}");
        drop(told);
        all.len()
    };
    run()
}

const FIRST: u32 = u32::from_be_bytes([0, 0, 1, 2]);

/// Its number is worked out with the order of bytes, bits and `black_box`.
struct Numbered<const N: u32 = { FIRST.swap_bytes() ^ std::hint::black_box(1u32).reverse_bits() }>;

trait Number {
    fn number(&self) -> u32;
}

impl<const N: u32> Number for Numbered<N> {
    fn number(&self) -> u32 {
        N
    }
}

fn main() {
    println!("{}", after_a_variant("a".to_owned()));
    let numbered: Numbered = Numbered;
    println!("{} {}", numbered.number(), Numbered::<FIRST>.number());
    println!("{:?}", count_down());
    println!("{:?}", flat(vec![Ok(1), Err("no")].into_iter()).all.collect::<Vec<_>>());
    println!("{}", count(vec![Ok(1), Err('x'), Ok(2)]));
    println!("{:?}", ["a", "b", "c"].iter().copied().intersperse("-"));
    println!("{:?}", [1, 2].into_iter().map(|one| one * 2).intersperse(0));
    let pinned: Pin<&mut dyn Debug> = pin!([1, 2]);
    show(pinned);
}
