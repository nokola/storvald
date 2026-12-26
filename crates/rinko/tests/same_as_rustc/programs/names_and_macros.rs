//! Names and macros that rust-analyzer found in another way than rustc.

use std::any::TypeId;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The constructor of `Counter` is for `aes` alone, and the type for `aead`.
mod aead {
    pub mod aes {
        pub(super) use ffi::Counter;

        mod ffi {
            pub(in super::super) struct Counter(pub(super) [u8; 2]);

            impl Counter {
                pub fn sum(&self) -> u8 {
                    self.0[0] + self.0[1]
                }
            }
        }

        pub(super) fn made(from: u8) -> Counter {
            Counter([from, 1])
        }
    }

    pub fn sum(from: u8) -> u8 {
        let made: aes::Counter = aes::made(from);
        made.sum()
    }
}

/// `sync` takes `Condvar` from `shim`, and `shim` has one of its own beside the one
/// of `std`.
mod sync {
    pub use shim::*;

    pub mod shim {
        pub use std::sync::*;

        pub struct Condvar(pub u8);

        impl Condvar {
            pub fn wait(&self, more: u8) -> u8 {
                self.0 + more
            }
        }
    }
}

mod waiting {
    use crate::sync::{Condvar, Mutex};

    pub fn all() -> u8 {
        Condvar(1).wait(*Mutex::new(4).lock().unwrap())
    }
}

trait Shown {
    type Of: Debug;
    fn shown(&self) -> Self::Of;
}

struct First;
struct Second;

macro_rules! shows {
    ($of:ident, $ty:ty, $value:expr) => {
        impl Shown for $of {
            type Of = $ty;
            fn shown(&self) -> $ty {
                $value
            }
        }
    };
}

const _: () = {
    #[cfg(any())]
    shows!(First, u8, 1);
    #[cfg(not(any()))]
    shows!(First, u16, 2);
    #[cfg(any())]
    shows!(Missing, u8, 3);
};

/// As `serde`'s macros wrote it before 1.0.119.
const _IMPL_SHOWN_FOR_SECOND: () = {
    impl Shown for Second {
        type Of = &'static str;
        fn shown(&self) -> &'static str {
            "second"
        }
    }

    impl Second {
        fn own(&self) -> u8 {
            7
        }
    }
};

const NUMBERS: &[TypeId] = &[TypeId::of::<u8>(), TypeId::of::<u16>()];
const TWICE: [TypeId; NUMBERS.len() * 2] = [NUMBERS[0], NUMBERS[1], NUMBERS[0], NUMBERS[1]];

fn sign(of: f64) -> i32 {
    match of % 2.0 {
        1.0 => 1,
        -1.0 => -1,
        _ => 0,
    }
}

fn part(one: u32) -> impl Iterator<Item = u32> {
    std::iter::once(one)
}

/// More types in each other than rust-analyzer's own limit, and fewer than rustc's.
fn sum_of_many() -> u32 {
    let all = part(1).chain(part(2)).chain(part(3)).chain(part(4)).chain(part(5)).chain(part(6)).chain(part(7)).chain(part(8));
    let all = all.chain(part(9)).chain(part(10)).chain(part(11)).chain(part(12)).chain(part(13)).chain(part(14)).chain(part(15));
    let all = all.chain(part(16)).chain(part(17)).chain(part(18)).chain(part(19)).chain(part(20)).chain(part(21)).chain(part(22));
    let all = all.chain(part(23)).chain(part(24)).chain(part(25)).chain(part(26)).chain(part(27)).chain(part(28)).chain(part(29));
    all.map(|one| one * 2).sum()
}

trait Shape {
    type Key;
}

impl Shape for First {
    type Key = u8;
}

struct Cache<T: Shape, K = <T as Shape>::Key>(PhantomData<(T, K)>);
struct Index<T, K>(PhantomData<(T, K)>);

/// Another `HITS` and another `step` than those of `Index`.
impl<T: Shape> Cache<T> {
    fn hits() -> u32 {
        static HITS: AtomicU32 = AtomicU32::new(10);
        fn step() -> u32 {
            1
        }
        HITS.fetch_add(step(), Relaxed)
    }
}

impl<T: Shape> Index<T, T::Key> {
    fn hits() -> u32 {
        static HITS: AtomicU32 = AtomicU32::new(100);
        fn step() -> u32 {
            7
        }
        HITS.fetch_add(step(), Relaxed)
    }
}

fn main() {
    println!("{} {}", aead::sum(4), waiting::all());
    println!("{} {}", Cache::<First>::hits() + Cache::<First>::hits(), Index::<First, u8>::hits() + Index::<First, u8>::hits());
    println!("{:?} {:?} {}", First.shown(), Second.shown(), Second.own());
    println!("{} {} {}", TWICE.len(), TWICE[0] == TWICE[2], TWICE[0] == TWICE[1]);
    println!("{} {} {}", sign(3.0), sign(-3.0), sign(2.0));
    println!("{}", sum_of_many());
}
