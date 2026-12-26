//! Mistakes that a person makes while they write.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use tracing::span;

use super::{Edited, MistakeKind, Options, Project, Update, folder_with};

const PROGRAM: &str = "use std::collections::HashMap;
mod home { pub struct Lamp { pub is_on: bool, watts: u32 } impl Lamp { pub fn new(watts: u32) -> Lamp { Lamp { is_on: false, watts } } fn turn(&mut self) { self.is_on = !self.is_on; } pub fn press(&mut self) { self.turn(); } pub fn watts(&self) -> u32 { self.watts } } }
use home::Lamp;
#[derive(Debug, Clone, PartialEq)]
struct Row { wide: u32, name: String }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Low, High(u32) }
trait Area { fn area(&self) -> u32; fn name(&self) -> String; }
impl Area for Row { fn area(&self) -> u32 { self.wide } fn name(&self) -> String { self.name.clone() } }
impl Row { fn grow(&mut self, by: u32) -> u32 { self.wide += by; self.wide } }
fn plain(of: u32, more: u32) -> u32 { of + more }
fn made() -> Row { Row { wide: 3, name: \"row\".to_string() } }
fn parsed(text: &str) -> Result<u32, std::num::ParseIntError> { let number: u32 = text.parse()?; Ok(number) }
fn told(row: &Row) -> String { format!(\"{} {}\", row.wide, row.name) }
fn shown<T: std::fmt::Debug>(of: T) -> String { format!(\"{of:?}\") }
fn high(kind: Kind) -> u32 { match kind { Kind::Low => 0, Kind::High(one) => one } }
fn counted() -> u32 { let mut counts: HashMap<&str, u32> = HashMap::new(); *counts.entry(\"a\").or_insert(0) += 1; let all: u32 = counts.values().sum(); all }
fn longest<'a>(one: &'a str, other: &'a str) -> &'a str { if one.len() > other.len() { one } else { other } }
fn lit() -> u32 { let mut lamp = Lamp::new(40); lamp.press(); if lamp.is_on { lamp.watts() } else { 0 } }
fn kept() -> usize { let names = vec![made()]; let first = &names[0]; first.name.len() + names.len() }
fn main() {
    let mut row = made();
    println!(\"{} {} {}\", row.grow(2), plain(1, 2), told(&row));
    println!(\"{:?} {} {} {}\", parsed(\"5\"), shown(&row), high(Kind::High(3)), counted());
    println!(\"{} {} {} {} {}\", longest(\"a\", \"bc\"), lit(), kept(), row.area(), row.name());
}
";

/// What it is, what stands in `PROGRAM`, what the person writes there, and what is
/// told: line, column and text.
const MISTAKES: &[(&str, &str, &str, &[&str])] = &[
    ("an argument more", "plain(1, 2), told", "plain(1, 2, 3), told", &["23:51 this function takes 2 arguments, but 3 were given"]),
    ("an argument less", "plain(1, 2), told", "plain(1), told", &["23:46 this function takes 2 arguments, but 1 was given"]),
    ("an argument less of a method", "row.grow(2)", "row.grow()", &["23:34 this function takes 1 argument, but 0 were given"]),
    ("a parameter more", "fn plain(of: u32, more: u32)", "fn plain(of: u32, more: u32, last: u32)", &["23:49 this function takes 3 arguments, but 2 were given"]),
    ("an argument of another type", "plain(1, 2), told", "plain(1, \"2\"), told", &["23:48 expected u32, found &'static str: `\"2\"`"]),
    ("a field that has no value", "Row { wide: 3, name: \"row\".to_string() }", "Row { wide: 3 }", &["12:20 missing structure fields: name"]),
    ("a new field", "struct Row { wide: u32,", "struct Row { high: u32, wide: u32,", &["12:20 missing structure fields: high"]),
    ("a field that is not there", "row.wide, row.name", "row.high, row.name", &["14:53 no field `high` on type `&Row`"]),
    ("a private field", "lamp.watts()", "lamp.watts", &["19:79 field `watts` of `Lamp` is private"]),
    ("a private method", "lamp.press()", "lamp.turn()", &["19:49 function `turn` is private"]),
    ("a value of another type returned", "{ of + more }", "{ \"none\" }", &["11:39 expected u32, found &'static str: `\"none\"`"]),
    ("nothing returned", "{ of + more }", "{ of + more; }", &["11:50 expected u32, found (): `}`"]),
    ("a name that is not there", "{ of + more }", "{ of + mroe }", &["11:44 no such value in this scope: `mroe`"]),
    ("a function that is not there", "row.area(), row", "area(&row), row", &["25:67 no such value in this scope: `area`"]),
    ("a method that is not there", "row.area(), row", "row.aera(), row", &["25:71 no method `aera` on type `Row`"]),
    ("a variant that is not there", "Kind::High(3)", "Kind::Hihg(3)", &["24:62 no such associated item: `Kind::Hihg`"]),
    ("a value used after it moved", "let mut row = made();", "let mut row = made(); let other = row; println!(\"{}\", other.wide);", &["23:26 `row` was moved on line 22, and is used again"]),
    ("a function of a trait that is missing", "fn name(&self) -> String { self.name.clone() } }", "}", &["25:83 `name` is missing in the `impl` of `Area` for `Row`"]),
    ("a trait that is missing", "#[derive(Debug, Clone, PartialEq)]\nstruct Row", "#[derive(Clone, PartialEq)]\nstruct Row", &["15:1 `Row` doesn't implement `Debug`"]),
    ("a trait that is not in use", "row.area(), row", "std::io::stdout().flush().is_ok(), row", &["25:85 no method `flush` on type `Stdout`"]),
    ("a question mark for no Result", "fn counted() -> u32 {", "fn counted() -> u32 { let _: u32 = \"5\".parse()?;", &["17:36 `?` works only in a function that returns `Result` or `Option`"]),
    ("two types of an if", "{ lamp.watts() } else { 0 }", "{ lamp.watts() } else { \"0\" }", &["19:101 expected u32, found &'static str: `\"0\"`"]),
    ("an Option taken for its value", "counts.values().sum();", "counts.values().max();", &["17:145 expected u32, found Option<&u32>: `max`"]),
    ("a bracket that is missing", "{ of + more }", "{ (of + more }", &["11:49 expected `,`"]),
    ("a semicolon that is missing", "let mut row = made();", "let mut row = made()", &["22:25 expected `;`"]),
    ("a use that is missing", "use std::collections::HashMap;\n", "", &["16:39 no such type in this scope: `HashMap`", "16:60 no such name in this scope: `HashMap`"]),
    ("a value that is missing in a text", "\"{} {}\", row.wide, row.name", "\"{} {} {}\", row.wide, row.name", &["14:32 a `{}` in this text has no argument"]),
    ("a name in a text that is not there", "\"{} {}\", row.wide, row.name", "\"{wide} {}\", row.name", &["14:42 no such value in this scope: `wide`"]),
    ("a value too much in a text", "\"{} {}\", row.wide, row.name", "\"{}\", row.wide, row.name", &["14:56 argument never used"]),
    ("a cast that is none", "{ of + more }", "{ (\"1\" as u32) + more }", &["11:40 casting `&'static str` as `u32` is invalid: needs casting through a raw pointer first"]),
    ("a type with one parameter less", "HashMap<&str, u32>", "HashMap<&str>", &["17:46 this struct takes 4 generic arguments but 1 generic argument was supplied: `<&str>`"]),
    ("a minus for a number without one", "wide: 3,", "wide: -3,", &["12:32 cannot apply unary operator `-` to type `u32`"]),
    ("a number that is too large", "wide: 3,", "wide: 3_000_000_000_000,", &["12:32 3000000000000 doesn't fit into `u32`"]),
    ("a negative one", "wide: 3,", "wide: -129i8 as u32,", &["12:33 -129 doesn't fit into `i8`"]),
    ("two numbers of different types", "{ of + more }", "{ of + more as u64 }", &["11:39 `u32` doesn't implement `Add<u64>`", "11:39 expected u32, found u64: `of + more as u64`"]),
    ("a type nobody can tell", "let names = vec![made()];", "let names = vec![made()]; let none = Vec::new();", &["20:59 type annotations needed for `Vec<_>`"]),
    ("a value where a reference goes", "told(&row));", "told(row));", &["23:57 expected &Row, found Row: `row`"]),
    ("a condition that is no bool", "if lamp.is_on {", "if lamp.watts() {", &["19:71 expected bool, found u32: `watts`"]),
    ("an assignment for a comparison", "if lamp.is_on {", "if lamp.is_on = true {", &["19:66 expected bool, found (): `lamp.is_on = true`"]),
    ("a trait that is missing in a body alone", "kept(), row.area()", "{ println!(\"{:?}\", Lamp::new(1)); 1 }, row.area()", &["25:78 `Lamp` doesn't implement `Debug`"]),
    ("a trait that is missing in a list", "kept(), row.area()", "{ println!(\"{:?}\", vec![Lamp::new(1)]); 1 }, row.area()", &["25:78 `Vec<Lamp>` doesn't implement `Debug`"]),
    ("a trait that is missing in text braces", "kept(), row.area()", "{ let lamp = Lamp::new(1); println!(\"{lamp:?}\"); 1 }, row.area()", &["25:95 `Lamp` doesn't implement `Debug`"]),
    ("a new type with a derive that a field's type lacks", "kept(), row.area()", "{ #[derive(Debug)] struct Desk { lamp: Lamp } println!(\"{:?}\", Desk { lamp: Lamp::new(1) }); 1 }, row.area()", &["21:1 `Lamp` doesn't implement `Debug`"]),
    ("a dyn of a type that lacks a function", "fn area(&self) -> u32 { self.wide } fn name", "fn name", &["25:71 `area` is missing in the `impl` of `Area` for `Row`"]),
    ("a type that lacks the trait of a dyn", "kept(), row.area()", "{ let area: &dyn Area = &Lamp::new(1); area.area() }, row.area()", &["25:83 `Lamp` doesn't implement `Area`"]),
    ("a field too much in a literal", "Row { wide: 3,", "Row { high: 1, wide: 3,", &["12:26 no such field: `high: 1`"]),
    ("a pattern with a value less", "Kind::High(one) => one", "Kind::High => 1", &["16:59 expected Kind, found fn High(u32) -> Kind: `Kind::High`"]),
    ("a pattern with a value more", "Kind::High(one) => one", "Kind::High(one, _) => one", &["16:75 this pattern has 2 fields, but the corresponding tuple struct has 1 field: `_)`"]),
    ("a type with a parameter that has none", "fn made() -> Row {", "fn made() -> Row<u32> {", &["12:17 this struct takes 0 generic arguments but 1 generic argument was supplied: `<u32>`"]),
    ("a function with a parameter that has none", "plain(1, 2), told", "plain::<u32>(1, 2), told", &["23:44 this function takes 0 generic arguments but 1 generic argument was supplied: `::<u32>`"]),
    ("a comparison of a type without one", "kept(), row.area()", "usize::from(Lamp::new(1) == Lamp::new(2)), row.area()", &["25:71 `==` cannot be applied to type `Lamp`"]),
    ("a clone of a type without one", "kept(), row.area()", "{ let lamp = Lamp::new(1); lamp.clone().watts() }, row.area()", &["25:91 no method `clone` on type `Lamp`"]),
    ("a value that can't be added", "kept(), row.area()", "{ let sum = Lamp::new(1) + Lamp::new(2); sum.watts() }, row.area()", &["25:71 `+` cannot be applied to type `Lamp`"]),
    ("a for of a number", "kept(), row.area()", "{ for one in 3 { print!(\"{one}\"); } 1 }, row.area()", &["25:72 `i32` doesn't implement `Iterator`"]),
    ("a question mark on a None", "let number: u32 = text.parse()?;", "let number: u32 = Some(1u32)?;", &["13:83 `?` gives something else here than this function returns: `Result<u32, ParseIntError>`"]),
    ("a question mark with another mistake", "let number: u32 = text.parse()?;", "std::fs::read(\"a\")?; let number: u32 = text.parse()?;", &["13:65 `ParseIntError` doesn't implement `From<Error>`"]),
    ("an index that is no number", "names[0]", "names[\"0\"]", &["20:61 `&str` doesn't implement `SliceIndex<[Row]>`"]),
    ("no value for a text", "\"{} {}\", row.wide, row.name", "\"{} {}\"", &["14:32 a `{}` in this text has no argument"]),
    ("a value for a text without a place", "\"{} {}\", row.wide, row.name", "\"row\", row.wide", &["14:47 argument never used"]),
    ("a field of a type that is not there", "struct Row { wide: u32,", "struct Row { high: Hihg, wide: u32,", &["5:20 no such type in this scope: `Hihg`"]),
    ("an impl of a trait that is not there", "impl Area for Row", "impl Aera for Row", &["9:6 no such name in this scope: `Aera`", "25:71 no method `area` on type `Row`", "25:83 no method `name` on type `Row`, but a field with a similar name exists"]),
    ("an impl for a type that is not there", "impl Area for Row", "impl Area for Rwo", &["9:15 no such name in this scope: `Rwo`", "25:71 no method `area` on type `Row`", "25:83 no method `name` on type `Row`, but a field with a similar name exists"]),
    ("a function with other parameters in an impl", "fn area(&self) -> u32 { self.wide }", "fn area(&self, by: u32) -> u32 { self.wide * by }", &["25:71 `area` has an incompatible type for trait `Area`: expected `fn(&Row) -> u32`, found `fn(&Row, u32) -> u32`"]),
    ("a function with another result in an impl", "fn area(&self) -> u32 { self.wide }", "fn area(&self) -> u64 { 1 }", &["25:71 `area` has an incompatible type for trait `Area`: expected `fn(&Row) -> u32`, found `fn(&Row) -> u64`"]),
    ("a trait that a parameter wants", "kept(), row.area()", "shown(Lamp::new(1)), row.area()", &["25:59 `Lamp` doesn't implement `Debug`"]),
    ("a self that is missing", "fn turn(&mut self)", "fn turn()", &["2:207 no method `turn` on type `&mut Lamp`"]),
    ("a Copy of a type that has none", "#[derive(Debug, Clone, PartialEq)]", "#[derive(Debug, Clone, Copy, PartialEq)]", &["21:1 the trait `Copy` cannot be implemented for `Row`"]),
    ("a return of nothing", "{ of + more }", "{ if of > 3 { return; } of + more }", &["11:51 expected u32, found (): `return`"]),
    ("a break outside", "{ of + more }", "{ break; of + more }", &["11:39 break outside of loop: `break`"]),
    ("an await in a plain function", "{ of + more }", "{ async { 1 }.await; of + more }", &["11:51 `await` is used inside non-async function, which is not an `async` context"]),
    ("a macro that is not there", "{ of + more }", "{ prinln!(\"a\"); of + more }", &["11:39 unresolved macro `prinln!`"]),
    ("a static without a type", "fn made() -> Row {", "static NAME = 1;\nfn made() -> Row {", &["12:12 missing type for `static`"]),
    ("a type that has itself as a field", "struct Row { wide: u32,", "struct Row { next: Option<Row>, wide: u32,", &["21:1 the type `Row`: it has itself as a field"]),
    ("a new type that has itself as a field", "kept(), row.area()", "{ struct Tree { next: Option<Tree> } Tree { next: None }.next.is_some() }, row.area()", &["25:96 the type `Tree`: it has itself as a field"]),
    ("a new function with a type that is not there", "kept(), row.area()", "{ fn one() -> usize { let all: Vec<Rwo> = Vec::new(); all.len() } one() }, row.area()", &["25:94 no such type in this scope: `Rwo`"]),
    ("a new type with a field of a type that is not there", "kept(), row.area()", "{ struct Tree { next: Option<Rwo> } fn one(_: Tree) {} one(Tree { next: None }); 1 }, row.area()", &["25:88 no such type in this scope: `Rwo`"]),
    ("a macro with something else in it", "{ of + more }", "{ println!(\"a\" \"b\"); of + more }", &["11:39 expected `)`"]),
    ("a macro without a rule for what it is given", "fn main() {", "macro_rules! one { (a) => { 1 } }\nfn main() {\n    let _one = one!(b);", &["23:21 unexpected token in input: `b`"]),
    ("a macro without a rule for what it is given, for an item", "fn main() {", "macro_rules! one { (a) => { fn one() {} } }\none!(b);\nfn main() {", &["22:1 unexpected token in input"]),
    ("a macro without a rule for what it is given, in an impl", "fn main() {", "macro_rules! one { (a) => { fn one() {} } }\nimpl Row { one!(b); }\nfn main() {", &["22:12 unexpected token in input"]),
    ("a macro without a rule for what it is given, in a trait", "fn main() {", "macro_rules! one { (a) => { fn one() {} } }\ntrait One { one!(b); }\nfn main() {", &["22:13 unexpected token in input"]),
    ("a compile_error among items", "fn main() {", "compile_error!(\"not on Mars\");\nfn main() {", &["21:1 not on Mars"]),
    ("a compile_error that a macro among items writes", "fn main() {", "macro_rules! one { () => { compile_error!(\"not on Mars\"); } }\none!();\nfn main() {", &["22:1 not on Mars"]),
    ("a derive that is not there", "#[derive(Debug, Clone, PartialEq)]", "#[derive(Debug, Clone, PartialEq, Moon)]", &["4:1 unresolved macro `Moon`"]),
    ("a macro among items that is not there", "fn main() {", "one!();\nfn main() {", &["21:1 unresolved macro `one`"]),
    ("a macro that is not there, in what another is given", "{ of + more }", "{ assert!({ prinln!(\"a\"); true }); of + more }", &["11:49 unresolved macro `prinln!`"]),
    ("a macro that is not there, for its value", "{ of + more }", "{ formt!(\"a\").len() as u32 + of + more }", &["11:39 unresolved macro `formt!`"]),
    ("a match of another type", "Kind::Low => 0,", "0 => 0,", &["16:43 expected Kind, found i32: `0`"]),
    ("a bail without its use", "if one.len() > other.len() { one }", "if one.len() > other.len() { bail!(\"no\"); }\n if one.len() > other.len() { one }", &["18:88 unresolved macro `bail!`"]),
    ("a bail without its use, last in a block", "if one.len() > other.len() { one }", "if one.len() > 9 { bail!(\"no\") }\n if one.len() > other.len() { one }", &["18:78 unresolved macro `bail!`"]),
    ("a `use` that leads nowhere", "use home::Lamp;", "use home::Lapm;", &["3:5 unresolved import: `home::Lapm`", "19:34 no such name in this scope: `Lamp`"]),
    ("a `use` that leads nowhere, in a list", "use home::Lamp;", "use home::{self as rooms, Lapm as Lamp};", &["3:27 unresolved import: `Lapm as Lamp`"]),
    ("an `extern crate` that is not there", "use home::Lamp;", "extern crate lamps; use lamps::Lamp;", &["3:1 unresolved extern crate: `extern crate lamps;`"]),
    ("an Rc for another thread", "kept(), row.area()", "{ let one = std::rc::Rc::new(1); std::thread::spawn(move || *one).join().unwrap() }, row.area()", &["25:92 `Rc<i32>` doesn't implement `Send`"]),
];

/// As `MISTAKES`: what rustc ends at a limit, or never.
const ENDLESS: &[(&str, &str, &str, &[&str])] = &[
    (
        "two types that hold each other twice",
        "let mut row = made();",
        "let mut row = made(); let mut one = Default::default(); let mut two = Default::default(); one = (two, two); two = (one, one);",
        &["22:75 type annotations needed for `fn default<(((((((((_, _), (_, _)), ((_, _), (_, _))), (((_, _), (_, _)), ((_, _), (_, _)))), ((((_, _), (_, _)), ((_, _), (_, _))), (((_, _), (_, _))…`"],
    ),
    (
        "a function that calls itself with a larger type",
        "fn main() {",
        "fn grow<T>(of: T, by: u32) { if by > 0 { grow(Some(of), by - 1) } }\nfn main() {\n    grow(1, std::env::args().count() as u32);",
        &["21:1 a type that gets larger without end: `Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Option<Opt…`"],
    ),
    (
        "a function that calls itself with a type of twice the size",
        "fn main() {",
        "fn grow<T: Copy>(of: T, by: u32) { if by > 0 { grow((of, of), by - 1) } }\nfn main() {\n    grow(1, std::env::args().count() as u32);",
        &["21:1 a type that gets larger without end: `((((((((((((((((((((i32, i32), (i32, i32)), ((i32, i32), (i32, i32))), (((i32, i32), (i32, i32)), ((i32, i32), (i32, i32)))), ((((i32, i32), (i32, i32…`"],
    ),
    (
        "a type with a larger one of its own kind in it",
        "fn main() {",
        "struct Grows<T>(T, Option<Box<Grows<(T, T)>>>);\nfn main() {\n    let one = Grows(1, None); println!(\"{}\", one.0);",
        &["22:1 a type that gets larger without end: `Option<Box<Grows<(((((((((((((((((((i32, i32), (i32, i32)), ((i32, i32), (i32, i32))), (((i32, i32), (i32, i32)), ((i32, i32), (i32, i32)))), ((((i32,…`"],
    ),
    (
        "a constant that is made of the one of a larger type",
        "fn main() {",
        "trait Deep { const AT: usize; }\nimpl<T> Deep for T { const AT: usize = <(T, T) as Deep>::AT + 1; }\nfn main() {\n    println!(\"{}\", <u8 as Deep>::AT);",
        &["22:22 a type that gets larger without end: `((((((((((((((((((((u8, u8), (u8, u8)), ((u8, u8), (u8, u8))), (((u8, u8), (u8, u8)), ((u8, u8), (u8, u8)))), ((((u8, u8), (u8, u8)), ((u8, u8), (u8, …`"],
    ),
    ("a macro among items that calls itself with more each time", "fn main() {", "macro_rules! more { ($($t:tt)*) => { more!($($t)* a); } }\nmore!(a);\nfn main() {", &["22:1 this macro calls itself without end"]),
    ("a macro that calls itself with twice as much", "fn main() {", "macro_rules! more { ($($t:tt)*) => { more!($($t)* $($t)*) } }\nfn main() {\n    more!(a);", &["23:5 this macro calls itself without end", "23:5 this macro writes more than a program can have"]),
    ("a macro that calls itself twice", "fn main() {", "macro_rules! twice { ($t:tt) => { twice!($t); twice!($t); } }\nfn main() {\n    twice!(a);", &["23:5 this macro calls itself without end"]),
    ("a macro that calls itself twice by a path", "fn main() {", "#[macro_export]\nmacro_rules! twice { ($t:tt) => { $crate::twice!($t); $crate::twice!($t); } }\ntwice!(a);\nfn main() {", &["23:1 this macro calls itself without end"]),
];

thread_local! {
    /// How many bodies rust-analyzer looked for mistakes in, on this thread.
    static LOOKED_AT: Cell<usize> = const { Cell::new(0) };
}

/// Counts them. For all threads: with a subscriber for one thread, `tracing` leaves out
/// what another test comes to first.
struct Counts;

impl tracing::Subscriber for Counts {
    fn enabled(&self, about: &tracing::Metadata<'_>) -> bool {
        about.name() == "BodyValidationDiagnostic::collect"
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        LOOKED_AT.set(LOOKED_AT.get() + 1);
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, _: &tracing::Event<'_>) {}

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

/// Red when Rinko has every body of a file looked at to tell of a mistake in one of
/// them: in a large file that takes longer than all else.
#[test]
fn a_mistake_is_told_without_the_other_bodies_of_its_file() {
    let others: String = (0..50).map(|at| format!("pub fn other_{at}() -> u32 {{ let one = {at}; one }}\n")).collect();
    let folder: PathBuf = folder_with("reach-one-body", &format!("{PROGRAM}{others}"));
    let mut edited = Edited::open(&folder);
    let (path, text): (PathBuf, String) = edited.texts.iter().find(|(path, _)| path.ends_with("main.rs")).unwrap().clone();
    edited.project.sources.take_edit(path, Some(text.replace("{ of + more }", "{ \"none\" }")));
    tracing::subscriber::set_global_default(Counts).unwrap();
    let update: Update = edited.project.update();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((update.mistakes.len(), LOOKED_AT.get()), (1, 1), "{:?}", update.mistakes);
}

/// Returns what was told otherwise than `mistakes` says.
fn told_otherwise(folder_name: &str, mistakes: &[(&str, &str, &str, &[&str])]) -> Vec<String> {
    let folder: PathBuf = folder_with(folder_name, PROGRAM);
    let mut edited = Edited::open(&folder);
    let path: PathBuf = edited.texts.iter().find(|(path, _)| path.ends_with("main.rs")).unwrap().0.clone();
    let mut wrong: Vec<String> = Vec::new();
    for (what, old, new, told) in mistakes {
        assert_eq!(PROGRAM.matches(old).count(), 1, "{what}: {old}");
        let update: Update = edited.set(&[(path.clone(), PROGRAM.replace(old, new))]);
        let found: Vec<String> = update.mistakes.iter().map(|one| format!("{}:{} {}", one.line, one.column, one.text)).collect();
        let waits: bool = update.change.is_none() && update.mistakes.iter().all(|one| one.kind == MistakeKind::Waits);
        if found != *told || !waits {
            wrong.push(format!("{what}: waits {waits}, {found:#?}"));
        }
        let fixed: Update = edited.set(&[(path.clone(), PROGRAM.to_string())]);
        assert!(fixed.mistakes.is_empty(), "{what}: {:?}", fixed.mistakes);
    }
    std::fs::remove_dir_all(&folder).unwrap();
    wrong
}

#[test]
fn a_change_with_a_mistake_waits_and_says_why() {
    let wrong: Vec<String> = told_otherwise("reach-mistaken", MISTAKES);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Red when a limit is missing: then Rinko works at one of them until its memory is full.
#[test]
fn a_mistake_without_end_is_told_soon() {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(told_otherwise("reach-endless", ENDLESS)));
    // Ten seconds on a PC with nothing else to do, and over four minutes beside all tests.
    let wrong: Vec<String> = told.recv_timeout(Duration::from_secs(600)).expect("Rinko comes to an end with each of them");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Red when only a file that was edited is looked at: rust-analyzer reads on after a
/// missing `;`, and the program would run as if it were there.
#[test]
fn a_project_that_opens_with_a_mistake_tells_it() {
    let folder: PathBuf = folder_with("reach-opens-mistaken", &PROGRAM.replace("let names = vec![made()];", "let names = vec![made()]").replace("row.wide, row.name", "row.high, row.name"));
    let mut project = Project::open(&Options::of_test(&folder), None, &|_| {}).unwrap();
    let update: Update = project.update();
    let told: Vec<String> = update.mistakes.iter().map(|one| format!("{}:{} {}", one.line, one.column, one.text)).collect();
    assert_eq!(told, ["14:53 no field `high` on type `&Row`", "20:46 expected `;`"]);
    assert!(project.has_mistake() && !update.is_held, "what has no mistake runs");
    project.sources.take_edit(super::source_of(&project).iter().find(|(path, _)| path.ends_with("main.rs")).unwrap().0.clone(), Some(PROGRAM.to_string()));
    assert!(project.update().mistakes.is_empty() && !project.has_mistake());
    std::fs::remove_dir_all(&folder).unwrap();
}
