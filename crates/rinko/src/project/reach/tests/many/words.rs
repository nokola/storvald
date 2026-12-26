//! What the crates of many programs are made with, as gogo-ui is.

use std::fmt::Debug;

/// A type and a list of all it has.
#[macro_export]
macro_rules! word_type {
    ($name:ident: $($word:ident),+) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum $name {
            $($word),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$word),+];
        }
    };
}

word_type!(Side: Left, Right);

pub mod marks {
    pub const COUNT: usize = 3;
    pub const WIDTH: u32 = 20;

    pub const fn wide(of: u32) -> u32 {
        of * WIDTH + 1
    }
}

pub static NAMES: [&str; marks::COUNT] = ["one", "two", "three"];
pub const TEXT: &str = include_str!("words.txt");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i64,
}

pub trait Shown {
    type Part: Debug;
    const KIND: u32;

    fn part(&self) -> Self::Part;

    fn shown(&self) -> String {
        format!("{} {:?}", Self::KIND, self.part())
    }

    fn twice(&self) -> String {
        self.shown() + &self.shown()
    }
}

impl Shown for Place {
    type Part = i64;
    const KIND: u32 = marks::wide(2);

    fn part(&self) -> i64 {
        self.y + 1
    }
}

impl Shown for Side {
    type Part = usize;
    const KIND: u32 = 5;

    fn part(&self) -> usize {
        Side::ALL.len()
    }

    fn shown(&self) -> String {
        name_of(self.part()).to_string()
    }
}

/// Says something as it goes.
pub struct Noted {
    pub place: Place,
    pub times: u8,
}

impl Drop for Noted {
    fn drop(&mut self) {
        println!("{} {}", self.times, self.place.shown());
    }
}

#[inline(never)]
pub fn name_of(at: usize) -> &'static str {
    NAMES.get(at).copied().unwrap_or(TEXT)
}

pub fn sum_of<T: Copy + Into<u64>>(all: &[T]) -> u64 {
    all.iter().map(|one| (*one).into()).sum()
}

pub fn longest<'a, T: Shown>(all: &'a [T]) -> Option<&'a T> {
    all.iter().max_by_key(|one| one.shown().len())
}
