//! Types that rustc and Rinko have to lay out alike.
//!
//! rustc builds this file as a program, which prints how the types lie in
//! memory. Rinko reads the types out of the same file and compares
//! (`layouts.rs`): it takes them from the functions' parameters, in the order
//! they are printed.

// Only how they lie counts: most fields are never read.
#![allow(dead_code)]

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, Ref, RefCell, UnsafeCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::error::Error;
use std::fmt::Debug;
use std::mem::{ManuallyDrop, MaybeUninit, align_of, offset_of, size_of};
use std::net::{IpAddr, SocketAddr};
use std::num::{NonZeroI16, NonZeroU8};
use std::ops::{ControlFlow, Range, RangeInclusive};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime};

/// Whose size and alignment are compared.
macro_rules! sizes {
    ($($ty:ty,)*) => {
        fn sizes($(_: &$ty),*) {}

        fn print_sizes() {
            $(println!("size\t{}\t{} {}", stringify!($ty), size_of::<$ty>(), align_of::<$ty>());)*
        }
    };
}

/// With the places of their fields.
macro_rules! fields {
    ($($ty:ty { $($field:tt)* })*) => {
        fn fields($(_: &$ty),*) {}

        fn print_fields() {
            $(println!("fields\t{}\t{}", stringify!($ty), [$(format!("{}={}", stringify!($field), offset_of!($ty, $field))),*].join(" "));)*
        }
    };
}

/// With the bytes that say which variant a value has.
macro_rules! variants {
    ($($ty:ty: $variant:ident $value:expr;)*) => {
        fn variants($(_: &$ty),*) {}

        fn print_variants() {
            $(println!("variant\t{}\t{} {} {}\t{}", stringify!($ty), size_of::<$ty>(), align_of::<$ty>(), stringify!($variant), bytes_of::<$ty>($value));)*
        }
    };
}

sizes! {
    Tail<u64>, Tail<u8>, Sized_<u8>, Nested<u8>, Tuple<u8>, InC, Packed, Tight, Wide, Only, Mixed, WithZero,
    Plain, Holds, Niche, Deep, Numbered, InCEnum, Huge, Never, Half, Both,
    Option<Holds>, Option<Niche>, Option<Deep>, Option<Numbered>, Option<Half>, Option<Never>,
    Option<Tail<bool>>, Option<Wide>, Option<Only>, Option<u8>, Option<Option<bool>>, Option<String>, Option<Vec<u8>>,
    Result<String, u8>, Result<u32, std::io::Error>, Result<(), Box<dyn Error>>, Result<u64, char>,
    &'static u8, &'static str, &'static [u8], &'static dyn Debug, &'static Tail<[u8]>, *const Tail<dyn Debug>, Box<Tail<u8>>, Box<Nested<[u8]>>,
    Cell<u8>, Option<Cell<bool>>, RefCell<u8>, RefCell<String>, RefCell<Vec<u64>>, UnsafeCell<bool>, Option<UnsafeCell<bool>>,
    Mutex<u8>, Mutex<Vec<u64>>, Mutex<Option<String>>, RwLock<u8>, RwLock<String>, AtomicU32, Option<Mutex<bool>>,
    Rc<u8>, Rc<str>, Arc<Mutex<String>>, HashMap<String, u8>, BTreeMap<u8, u8>, VecDeque<u16>, String, Vec<Wide>,
    std::array::IntoIter<u8, 4>, std::array::IntoIter<&'static [u8], 3>, std::vec::IntoIter<String>, std::slice::Iter<'static, u8>,
    Range<usize>, RangeInclusive<u8>, Duration, Instant, Option<Duration>, Option<SystemTime>,
    Ref<'static, u8>, Ref<'static, [u8]>, OnceCell<u32>, OnceLock<u32>,
    std::iter::Peekable<std::str::Chars<'static>>, std::iter::Enumerate<std::array::IntoIter<u16, 3>>,
    std::path::PathBuf, std::thread::JoinHandle<u8>, ControlFlow<String, u8>,
    [u32; 3], [Mixed; 2], [Option<u16>; 5], [(); 7], (), (u8,), (u8, u64), (u64, u8), (u8, u8, u32), ((u8, u32), u8),
    std::ffi::c_char, std::ffi::c_short, std::ffi::c_int, std::ffi::c_long, std::ffi::c_longlong, std::ffi::c_float, std::ffi::c_double,
    MaybeUninit<String>, Option<MaybeUninit<bool>>, ManuallyDrop<String>, Option<ManuallyDrop<bool>>, u128, (u8, u128), f64,
}

fields! {
    Tail<[u64; 2]> { small big value }
    Tail<u8> { small big value }
    Tail<()> { small big value }
    Sized_<[u64; 2]> { small big value }
    Sized_<u8> { small big value }
    Nested<u64> { flag tail }
    Nested<u8> { flag tail }
    Bounded<u8> { a b c }
    Bounded<[u16; 5]> { a b c }
    Tuple<u64> { 0 1 2 }
    Tuple<u8> { 0 1 2 }
    EndsWithSlice { a b }
    ThroughTrait<u8> { a b c }
    InC { a b c d }
    Packed { a b c }
    Tight { a b }
    Wide { a b }
    Mixed { a b c d e f g }
    WithZero { a b }
    (u8, u32, u16) { 0 1 2 }
    (u8, u32, u16, u64) { 0 1 2 3 }
    (u64, u8) { 0 1 }
    Both { a b c }
}

variants! {
    Option<Plain>: None None;
    Option<Small>: None None;
    Option<Middle>: None None;
    Option<Large>: None None;
    Option<Lists>: None None;
    Option<Boxes>: None None;
    Option<ListOrNumber>: None None;
    Option<Four>: None None;
    Option<Far>: None None;
    Option<Around>: None None;
    Option<Three>: None None;
    Option<High>: None None;
    Option<InTwo>: None None;
    Option<InFour>: None None;
    Option<LikeC>: None None;
    Option<Two>: None None;
    Option<Flags>: None None;
    Option<bool>: None None;
    Option<char>: None None;
    Option<&'static str>: None None;
    Option<NonZeroU8>: None None;
    Option<NonZeroI16>: None None;
    Option<NonNull<u8>>: None None;
    Option<Rc<u8>>: None None;
    Option<Cell<bool>>: None None;
    Option<fn()>: None None;
    Option<Box<dyn Fn()>>: None None;
    Option<Cow<'static, str>>: None None;
    Option<IpAddr>: None None;
    Option<SocketAddr>: None None;
    Option<std::io::Error>: None None;
    Option<std::env::VarError>: None None;
    Option<Option<Large>>: None None;
    Option<Option<Option<Lists>>>: None None;
    Option<Option<Option<bool>>>: None None;
    Option<Result<Large, Plain>>: None None;
    Option<Option<Large>>: Some Some(None);
    Option<Option<bool>>: Some Some(None);
    Option<Lists>: Some Some(Lists::B(vec![1]));
    Option<High>: Some Some(High::B);
    Option<u64>: Some Some(5);
    Result<Large, Plain>: Err Err(Plain::B);
    Result<Large, Plain>: Ok Ok(Large::B(5));
    Cow<'static, str>: Borrowed Cow::Borrowed("text");
    Cow<'static, str>: Owned Cow::Owned(String::from("text"));
    Lists: B Lists::B(vec![1]);
    ListOrNumber: A ListOrNumber::A(vec![1]);
    ListOrNumber: B ListOrNumber::B(5);
    Four: C Four::C(vec![1]);
    Four: D Four::D;
    Deep: One Deep::One(None);
    Deep: Three Deep::Three(NonZeroU8::MIN);
    Niche: None Niche::None;
    Niche: Text Niche::Text(String::from("text"));
    Half: Right Half::Right(7);
    Far: B Far::B;
    Around: A Around::A;
    High: C High::C;
    Huge: B Huge::B;
    InTwo: B InTwo::B;
    InFour: B InFour::B(9);
    InCEnum: B InCEnum::B(9);
    Numbered: B Numbered::B(9);
}

fn by_reference<'a>(a: &'a u8, b: &'a u64) -> impl Fn() -> (u8, u64) {
    || (*a, *b)
}

fn small_last(a: u8, b: u64, c: u16) -> impl Fn() -> (u64, u16, u8) {
    move || (b, c, a)
}

fn with_text(a: u8, text: String, c: u16) -> impl Fn() -> (u8, usize, u16) {
    move || (a, text.len(), c)
}

fn of_nothing() -> impl Fn() -> u8 {
    || 5
}

fn print_closure<T>(name: &str, _: T) {
    println!("closure\t{name}\t{} {}", size_of::<T>(), align_of::<T>());
}

fn main() {
    print_sizes();
    print_fields();
    print_variants();
    print_closure("by_reference", by_reference(&1, &2));
    print_closure("small_last", small_last(1, 2, 3));
    print_closure("with_text", with_text(1, String::new(), 3));
    print_closure("of_nothing", of_nothing());
}

/// The bytes of a value that was put on zeros. What it leaves open can be
/// anything, and nobody compares it.
fn bytes_of<T>(value: T) -> String {
    let mut place: MaybeUninit<T> = MaybeUninit::zeroed();
    place.write(value);
    // SAFETY: as long as the value is.
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(place.as_ptr().cast(), size_of::<T>()) };
    bytes.iter().map(|byte| format!("{byte} ")).collect()
}

struct Tail<T: ?Sized> { small: u8, big: u32, value: T }
struct Sized_<T> { small: u8, big: u32, value: T }
struct Nested<T: ?Sized> { flag: bool, tail: Tail<T> }
struct Bounded<T: Copy + ?Sized> { a: u8, b: u64, c: T }
struct Tuple<T: ?Sized>(u8, u16, T);
struct EndsWithSlice { a: u8, b: u32, c: [u16] }
struct ThroughTrait<T: Pick> { a: u8, b: u32, c: T::Out }
struct Two { one: Vec<u8>, other: Vec<u8> }
struct Flags { one: bool, wide: u32, other: bool }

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
union Both { a: u8, b: [u16; 3], c: f32 }

enum Plain { A, B }
enum Holds { A(u8, u32), B { x: u64, y: u8 }, C }
enum Niche { None, Some(Box<u8>), Text(String) }
enum Deep { One(Option<Option<bool>>), Two(char), Three(NonZeroU8) }
enum Small { A(u8), B(u8) }
enum Middle { A(u16), B(u16) }
enum Large { A(u64), B(u64) }
enum Lists { A(Vec<u8>), B(Vec<u16>) }
enum Boxes { A(Box<u8>), B(Box<u16>) }
enum ListOrNumber { A(Vec<u8>), B(u64) }
enum Four { A(Vec<u8>), B(Vec<u8>), C(Vec<u8>), D }
enum Far { A = 0, B = 200 }
enum Around { A = -5, B = 5 }
enum Three { A = 1, B = 2, C = 100 }
enum High { A = 250, B = 255, C = 0 }
enum Huge { A = 1 << 40, B = -1 }
enum Never {}
enum Half { Left(Never), Right(u16) }
#[repr(u16)]
enum Numbered { A = 1, B(u8) = 700, C { z: u32 } = 3 }
#[repr(u16)]
enum InTwo { A = 7, B = 60000 }
#[repr(i32)]
enum InFour { A(u8) = -1, B(u8) = 1 }
#[repr(C)]
enum InCEnum { A(u8), B(u64) }
#[repr(C)]
enum LikeC { A, B }
