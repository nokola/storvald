//! How large types are, and where their fields lie: live code and code that
//! rustc compiled hand each other values of these.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Debug;
use std::mem::{ManuallyDrop, MaybeUninit, align_of, align_of_val, offset_of, size_of, size_of_val};
use std::num::NonZeroU8;
use std::rc::Rc;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex, RwLock};

struct Tail<T: ?Sized> { small: u8, big: u32, value: T }
struct Sized_<T> { small: u8, big: u32, value: T }
struct Nested<T: ?Sized> { flag: bool, tail: Tail<T> }
struct Bounded<T: Copy + ?Sized> { a: u8, b: u64, c: T }
struct Tuple<T: ?Sized>(u8, u16, T);
struct EndsWithSlice { a: u8, b: u32, c: [u16] }
struct ThroughTrait<T: Pick> { a: u8, b: u32, c: T::Out }

trait Pick { type Out: ?Sized; }
impl Pick for u8 { type Out = [u64; 2]; }

#[repr(C)]
struct InC { a: u8, b: u32, c: u16, d: u64 }
#[repr(C, packed(2))]
struct Packed { a: u8, b: u32, c: u16 }
#[repr(packed)]
struct Tight { a: u8, b: u64 }
#[repr(align(32))]
struct Wide { a: u8, b: u16 }
#[repr(transparent)]
struct Only(f32);
struct Mixed { a: u8, b: u64, c: u8, d: u16, e: u32, f: [u8; 3], g: () }
struct WithZero { a: [u64; 0], b: u8 }

enum Plain { A, B, C }
enum Holds { A(u8, u32), B { x: u64, y: u8 }, C }
enum Niche { None, Some(Box<u8>), Text(String) }
enum Deep { One(Option<Option<bool>>), Two(char), Three(NonZeroU8) }
#[repr(u16)]
enum Numbered { A = 1, B(u8) = 700, C { z: u32 } = 3 }
#[repr(C)]
enum InCEnum { A(u8), B(u64) }
enum Large { A = 1 << 40, B = -1 }
enum Never { }
enum Half { Left(Never), Right(u16) }
union Both { a: u8, b: [u16; 3], c: f32 }

// Numbers and not names: `stringify!` spaces them in another way here.
macro_rules! sizes {
    ($($ty:ty),* $(,)?) => {
        let sizes = [$((size_of::<$ty>(), align_of::<$ty>())),*];
        for (number, (size, align)) in sizes.into_iter().enumerate() {
            println!("size {number}: {size} {align}");
        }
    };
}
macro_rules! offsets {
    ($($ty:ty: $($field:tt),*;)*) => {
        let mut number = 0;
        $(println!("offsets {number}: {:?}", [$(offset_of!($ty, $field)),*]); number += 1;)*
    };
}

fn main() {
    offsets! {
        Tail<[u64; 2]>: small, big, value;
        Tail<u8>: small, big, value;
        Tail<()>: small, big, value;
        Sized_<[u64; 2]>: small, big, value;
        Sized_<u8>: small, big, value;
        Nested<u64>: flag, tail;
        Nested<u8>: flag, tail;
        Bounded<u8>: a, b, c;
        Bounded<[u16; 5]>: a, b, c;
        Tuple<u64>: 0, 1, 2;
        Tuple<u8>: 0, 1, 2;
        EndsWithSlice: a, b;
        ThroughTrait<u8>: a, b, c;
        InC: a, b, c, d;
        Packed: a, b, c;
        Tight: a, b;
        Wide: a, b;
        Mixed: a, b, c, d, e, f, g;
        WithZero: a, b;
        (u8, u32, u16): 0, 1, 2;
        (u8, u32, u16, u64): 0, 1, 2, 3;
        (u64, u8): 0, 1;
        Both: a, b, c;
    }
    sizes! {
        Tail<u64>, Tail<u8>, Sized_<u8>, Nested<u8>, Tuple<u8>, InC, Packed, Tight, Wide, Only, Mixed, WithZero,
        Plain, Holds, Niche, Deep, Numbered, InCEnum, Large, Never, Half, Both,
        Option<Plain>, Option<Holds>, Option<Niche>, Option<Deep>, Option<Numbered>, Option<Half>, Option<Never>,
        Option<Tail<bool>>, Option<Wide>, Option<Only>, Option<char>, Option<Option<bool>>, Option<NonZeroU8>, Option<u8>,
        Option<Box<u8>>, Option<&[u8]>, Option<Box<dyn Debug>>, Option<fn()>, Option<String>, Option<Vec<u8>>,
        Result<String, u8>, Result<u32, std::io::Error>, Result<(), Box<dyn std::error::Error>>, Result<u64, char>,
        &u8, &str, &[u8], &dyn Debug, &Tail<[u8]>, *const Tail<dyn Debug>, Box<Tail<u8>>, Box<Nested<[u8]>>,
        Cell<u8>, Option<Cell<bool>>, RefCell<u8>, RefCell<String>, RefCell<Vec<u64>>, UnsafeCell<bool>, Option<UnsafeCell<bool>>,
        Mutex<u8>, Mutex<Vec<u64>>, Mutex<Option<String>>, RwLock<u8>, RwLock<String>, AtomicU32, Option<Mutex<bool>>,
        Rc<u8>, Rc<str>, Arc<Mutex<String>>, HashMap<String, u8>, BTreeMap<u8, u8>, VecDeque<u16>, String, Vec<Wide>,
        std::array::IntoIter<u8, 4>, std::array::IntoIter<&[u8], 3>, std::vec::IntoIter<String>, std::slice::Iter<'static, u8>,
        std::ops::Range<usize>, std::ops::RangeInclusive<u8>, std::time::Duration, std::time::Instant, Option<std::time::Duration>,
        std::cell::Ref<'static, u8>, std::cell::Ref<'static, [u8]>, std::cell::OnceCell<u32>, std::sync::OnceLock<u32>,
        std::iter::Peekable<std::str::Chars<'static>>, std::iter::Enumerate<std::array::IntoIter<u16, 3>>,
        std::borrow::Cow<'static, str>, std::path::PathBuf, std::thread::JoinHandle<u8>, std::ops::ControlFlow<String, u8>,
        [u32; 3], [Mixed; 2], [Option<u16>; 5], [(); 7], (), (u8,), (u8, u64), (u64, u8), (u8, u8, u32), ((u8, u32), u8), !,
        MaybeUninit<String>, Option<MaybeUninit<bool>>, ManuallyDrop<String>, Option<ManuallyDrop<bool>>, u128, (u8, u128), f64,
    }
    closures();
    unsized_values();
    inside();
}

fn closures() {
    let (a, b, c, text) = (1u8, 2u64, 3u16, String::from("text"));
    let by_reference = || (a, b);
    let small_last = move || (b, c, a);
    let one = move || a;
    let with_text = move || (a, text.len(), c);
    let none = || 5;
    println!("{} {} {}", size_of_val(&by_reference), size_of_val(&small_last), align_of_val(&small_last));
    println!("{} {} {} {}", size_of_val(&one), size_of_val(&with_text), size_of_val(&none), size_of_val(&Some(one)));
    println!("{:?} {:?} {:?} {}", by_reference(), small_last(), with_text(), none());
}

fn unsized_values() {
    let tail: &Tail<[u64]> = &Tail { small: 1, big: 2, value: [3u64, 4] };
    println!("{} {} {:?} {} {}", tail.small, tail.big, &tail.value, size_of_val(tail), align_of_val(tail));
    let nested: Box<Nested<[u8]>> = Box::new(Nested { flag: true, tail: Tail { small: 5, big: 6, value: [7, 8, 9] } });
    println!("{} {} {} {:?} {}", nested.flag, nested.tail.small, nested.tail.big, &nested.tail.value, size_of_val(&*nested));
    let shown: &Tail<dyn Debug> = &Tail { small: 1, big: 2, value: "shown" };
    println!("{} {} {:?} {} {}", shown.small, shown.big, &shown.value, size_of_val(shown), align_of_val(shown));
    let locked: &Mutex<[u8]> = &Mutex::new([1u8, 2, 3]);
    locked.lock().unwrap()[1] = 20;
    println!("{:?} {}", locked.lock().unwrap(), size_of_val(locked));
    let cell: &RefCell<[u16]> = &RefCell::new([1u16, 2]);
    cell.borrow_mut()[0] = 9;
    println!("{:?} {}", cell.borrow(), size_of_val(cell));
}

fn inside() {
    for n in [1usize, 2, 3, 4] {
        print!("{n} ");
    }
    for bytes in [&b"GET /"[..], b"PUT", b"", b"P"] {
        print!("{} ", bytes.len());
    }
    for text in [String::from("a"), String::from("bc")] {
        print!("{text} ");
    }
    println!();
    let shared: Rc<[u8]> = Rc::from(vec![1, 2, 3]);
    let text: Arc<str> = Arc::from("shared");
    println!("{shared:?} {text} {}", Rc::strong_count(&shared));
    let locked = Mutex::new(vec![Some(1u8), None]);
    locked.lock().unwrap().push(Some(3));
    println!("{:?}", locked.into_inner().unwrap());
}
