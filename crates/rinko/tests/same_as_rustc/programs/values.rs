//! Operators, casts, and what is worked out before what.

use std::fmt::Write as _;
use std::ops::{Add, AddAssign, Deref, DerefMut, Index, IndexMut, Neg, Not};

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Point {
    x: f32,
    y: f32,
}

impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point {
        Point { x: self.x + other.x, y: self.y + other.y }
    }
}

impl Add<f32> for &Point {
    type Output = Point;
    fn add(self, other: f32) -> Point {
        Point { x: self.x + other, y: self.y + other }
    }
}

impl AddAssign<f32> for Point {
    fn add_assign(&mut self, other: f32) {
        self.x += other;
        self.y += other;
    }
}

impl Neg for Point {
    type Output = Point;
    fn neg(self) -> Point {
        Point { x: -self.x, y: -self.y }
    }
}

impl Not for Point {
    type Output = bool;
    fn not(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

struct Grid {
    cells: Vec<i32>,
    width: usize,
}

impl Index<(usize, usize)> for Grid {
    type Output = i32;
    fn index(&self, (x, y): (usize, usize)) -> &i32 {
        println!("read {x} {y}");
        &self.cells[y * self.width + x]
    }
}

impl IndexMut<(usize, usize)> for Grid {
    fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut i32 {
        println!("write {x} {y}");
        &mut self.cells[y * self.width + x]
    }
}

struct Wrapper<T> {
    inner: T,
}

impl<T> Deref for Wrapper<T> {
    type Target = T;
    fn deref(&self) -> &T {
        println!("deref");
        &self.inner
    }
}

impl<T> DerefMut for Wrapper<T> {
    fn deref_mut(&mut self) -> &mut T {
        println!("deref_mut");
        &mut self.inner
    }
}

#[repr(u8)]
#[derive(Clone, Copy)]
enum Key {
    A = b'a',
    B,
    Z = b'z',
}

#[repr(i16)]
#[derive(Clone, Copy)]
enum Signed {
    Less = -3,
    More = 300,
}

union Bits {
    float: f32,
    number: u32,
    bytes: [u8; 4],
}

fn main() {
    order();
    println!("{:?}", numbers(17, 5));
    println!("{:?}", casts(-1, 300.7, 'x'));
    println!("{:?}", shifts());
    println!("{:?}", system_math(3.0, 3.0));
    println!("{:?}", comparisons());
    overloaded();
    indexes();
    derefs();
    println!("{:?}", logic(3));
    println!("{:?}", unions());
    println!("{:?}", pointers());
    println!("{}", strings());
    println!("{:?}", tuples());
    println!("{:?}", blocks(4));
    println!("{:?}", assign_operations());
    println!("{:?}", floats());
}

fn order() {
    fn show(a: i32, b: i32, c: i32) -> i32 {
        println!("show {a} {b} {c}");
        a + b + c
    }
    let mut x = 1;
    let sum = show(x, { x = 5; x }, { x += 1; x });
    println!("{x} {sum}");
    let pair = (x, { x = 50; x }, x);
    println!("{pair:?}");
    let sum = x + { x = 100; x } + x;
    println!("{sum}");
    let mut list = vec![1, 2, 3];
    list.push(list.len());
    let at = 1;
    list[at] += { list.push(9); 10 };
    println!("{list:?}");
    let mut array = [1, 2, 3];
    let mut i = 0;
    array[i] = { i = 2; 7 };
    array[{ i -= 1; i }] = array[i] + 10;
    println!("{array:?} {i}");
    let point = Point { y: { println!("y first"); 2.0 }, x: { println!("then x"); 1.0 } };
    println!("{point:?}");
    let mut a = [0; 3];
    let mut index = 0;
    let old = a[index] + { index = 1; a[1] = 5; a[index] };
    println!("{old} {a:?}");
}

fn numbers(a: i32, b: i32) -> (i32, i32, i32, i32, i32, i32, i32, i32, bool, i32) {
    (a + b, a - b, a * b, a / b, a % b, a & b, a | b, a ^ b, a > b, -a / b + !b)
}

fn casts(number: i32, float: f64, letter: char) -> (u8, u64, i64, u8, i32, f32, u32, char, usize, i16, u8, bool) {
    (
        number as u8,
        number as u64,
        number as i64,
        float as u8,
        float as i32,
        number as f32,
        letter as u32,
        b'q' as char,
        (letter > 'a') as usize,
        Signed::Less as i16 + Signed::More as i16,
        Key::A as u8 + (Key::Z as u8 - Key::B as u8),
        f64::NAN as i32 == 0 && -5.5 as u32 == 0,
    )
}

fn shifts() -> (u32, i32, u8, i64, u128, i8) {
    let by = 3u8;
    (1 << by, -64 >> 2, 0b1010_0000 >> by, 1 << 40i32, u128::MAX >> 100, (-128i8) >> 7)
}

/// What the system's own library works out. Some of it has another name there on
/// Windows.
fn system_math(x: f64, y: f32) -> [f64; 6] {
    [x.hypot(4.0), y.hypot(4.0).into(), x.atan2(1.0), y.tan().into(), x.sinh(), y.ln_1p().into()]
}

fn comparisons() -> [bool; 9] {
    let text = String::from("b");
    let point = Point { x: 1.0, y: 2.0 };
    [
        "a" < text.as_str(),
        text == "b",
        point == Point { x: 1.0, ..point },
        point < Point { x: 1.0, y: 3.0 },
        &5 == &5,
        (1, "x") < (1, "y"),
        Some(3) > None,
        [1, 2] != [1, 3],
        () == (),
    ]
}

fn overloaded() {
    let a = Point { x: 1.0, y: 2.0 };
    let mut b = a + a;
    b += 0.5;
    println!("{b:?} {:?} {:?} {}", &b + 1.0, -a, !Point { x: 0.0, y: 0.0 });
}

fn indexes() {
    let mut grid = Grid { cells: vec![0; 6], width: 3 };
    grid[(1, 1)] = 5;
    grid[(2, 0)] += 3;
    grid[(0, 0)] = grid[(1, 1)] + grid[(2, 0)];
    println!("{:?}", grid.cells);
    let mut nested = vec![vec![1, 2], vec![3]];
    nested[0][1] += nested[1][0];
    let last = nested[0][1];
    nested[1].push(last);
    println!("{nested:?} {:?} {}", &nested[0][..1], &"hello"[1..=3]);
}

fn derefs() {
    let mut wrapper = Wrapper { inner: vec![1, 2] };
    wrapper.push(3);
    println!("{}", wrapper.len());
    let first: &i32 = &wrapper[0];
    println!("{first}");
    *wrapper = vec![9];
    println!("{:?}", *wrapper);
    let nested = Box::new(Wrapper { inner: Box::new(5) });
    println!("{}", ***nested + 1);
    let text: &str = &Wrapper { inner: String::from("deep") };
    println!("{text}");
}

fn logic(n: i32) -> (bool, bool, bool, i32) {
    let mut asked = 0;
    let mut ask = |answer: bool| {
        asked += 1;
        answer
    };
    let a = ask(false) && ask(true);
    let b = ask(true) || ask(true);
    let c = !(ask(n == 3) && !ask(n == 4)) ^ true;
    (a, b, c, asked)
}

fn unions() -> (u32, [u8; 4], f32) {
    let mut bits = Bits { float: 1.0 };
    let (number, bytes) = unsafe { (bits.number, bits.bytes) };
    bits.number = 0x4048_f5c3;
    unsafe {
        bits.bytes[0] += 1;
        (number, bytes, bits.float)
    }
}

fn pointers() -> (i32, i32, usize, bool) {
    let mut all = [1, 2, 3, 4];
    let start: *mut i32 = all.as_mut_ptr();
    unsafe {
        *start.add(1) += 40;
        let second = &raw const all[1];
        let distance = (&raw const all[3]).offset_from(second);
        (*second, *start.add(3), distance as usize, second as *const u8 == start.wrapping_byte_add(4) as *const u8)
    }
}

fn strings() -> String {
    let mut text = String::from("a") + "b" + &String::from("c");
    text += "d";
    write!(text, "{:>5}|{:<4}|{:^5}|{:+}|{:#x}|{:08.3}", 42, "x", 'y', 7, 255, 3.14159).unwrap();
    let width = 6;
    let name = "named";
    text + &format!("|{name:>width$}|{0}{1}{0}|{:?}", 1, 2)
}

fn tuples() -> (i32, (u8, &'static str), i32) {
    let mut nested = (1, (2u8, "x"), [3, 4]);
    nested.1.0 += 5;
    nested.2[1] = nested.0 + nested.2[0];
    let (a, b, [_, c]) = nested;
    (a, b, c)
}

fn blocks(n: i32) -> (i32, i32, &'static str) {
    let a = 'found: {
        for i in 0..10 {
            if i * i > n {
                break 'found i;
            }
        }
        -1
    };
    let b = if n > 3 { n * 2 } else if n > 2 { 0 } else { return (0, 0, "early") };
    let c = loop {
        if n > 0 {
            break "left";
        }
    };
    (a, b, c)
}

fn assign_operations() -> (i32, u8, f64, bool, String) {
    let (mut a, mut b, mut c, mut d) = (10, 200u8, 1.5, true);
    a -= 3;
    a *= a;
    a /= 2;
    a %= 7;
    a <<= 2;
    b >>= 1;
    b |= 1;
    b &= !4;
    b ^= 0xf0;
    c *= 2.0;
    d &= a > 100;
    let mut text = String::new();
    text += &*String::from("x");
    (a, b, c, d, text)
}

fn floats() -> (f32, f64, bool, i64, f32, u32) {
    let a = 0.1f32 + 0.2;
    (a, 1e300 * 1e10, f64::NAN != f64::NAN, (2.5f64).round() as i64, -0.0, 1.5f32.to_bits())
}
