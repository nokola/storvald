//! Edits after which a name stands for something else where nobody edited it.

use std::path::{Path, PathBuf};

use super::{Edited, Update, folder_with, forty_functions};

/// A text in `main.rs`, and what stands there next.
type Change = (&'static str, &'static str);

/// Red when one of `steps` has all made again, or leaves old code behind.
///
/// Each is the edits of one save, with how many pieces they may have made again.
fn check(name: &str, program: &str, files: &[(&str, &str)], steps: &[(&[Change], usize)]) {
    let (count, calls): (String, String) = forty_functions();
    let program: String = program.replace("CALLS", &calls.replace("other_", "others::other_"));
    let folder: PathBuf = folder_with(name, &format!("mod others;\n{program}"));
    let write = |name: &str, text: &str| std::fs::write(folder.join("src").join(name), text).unwrap();
    write("others.rs", &count.replace("fn other_", "pub fn other_"));
    files.iter().for_each(|(name, text)| write(name, text));
    let mut edited = Edited::open(&folder);
    for (changes, most) in steps {
        let is_main = |path: &Path| path.ends_with("main.rs");
        let (path, mut text): (PathBuf, String) = edited.texts.iter().find(|(path, _)| is_main(path)).unwrap().clone();
        for (old, new) in *changes {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            text = text.replace(old, new);
        }
        let update: Update = edited.set(&[(path, text)]);
        assert!(update.mistakes.is_empty(), "{changes:?}: {:#?}", update.mistakes);
        edited.compare(changes[0].1);
        assert!(update.made_count <= *most, "{changes:?}: {} made", update.made_count);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn another_type_behind_an_alias_gives_the_code_of_a_new_start() {
    let program: &str = "mod lines;
type Count = u8;
type Counts = Vec<Count>;
struct Page { count: Count, all: Counts }
const ROOM: usize = size_of::<Count>() * 2;
struct Held;
trait Hold { fn held(&self) -> Count { 1 } }
impl Hold for Held {}
#[inline(never)]
fn count_of(page: &Page) -> Count { page.count }
#[inline(never)]
fn first_of(counts: &Counts) -> u32 { u32::from(counts[0]) }
#[inline(never)]
fn wide_of(page: &Page) -> u32 { first_of(&page.all) + u32::from(count_of(page)) }
fn main() {
    let page = std::hint::black_box(Page { count: 3, all: vec![1, 2] });
    println!(\"{} {ROOM} {}\", CALLS wide_of(&page), u32::from(Held.held()) + lines::sum(&[4]));
}
";
    let lines: &str = "use crate::Count as One;\npub struct Line { pub at: One }\n#[inline(never)]\npub fn sum(of: &[One]) -> u32 { let line = std::hint::black_box(Line { at: of[0] }); u32::from(line.at) }\n";
    check("reach-alias", program, &[("lines.rs", lines)], &[
        (&[("type Count = u8;", "type Count = u16;")], 39),
        (&[("type Count = u16;", "pub type Count = u16;")], 39),
        (&[("type Counts = Vec<Count>;", "type Counts = [Count; 2];"), ("vec![1, 2]", "[1, 2]")], 39),
    ]);
}

#[test]
fn a_type_with_other_parameters_gives_the_code_of_a_new_start() {
    let program: &str = "struct Row;
impl Row { fn size() -> u32 { std::hint::black_box(4) } }
impl Drop for Row { fn drop(&mut self) { println!(\"gone\"); } }
struct Page { row: Row }
fn row() -> Row { Row }
#[inline(never)]
fn wide_of(_page: &Page) -> usize { size_of::<Page>() }
fn main() {
    let page = std::hint::black_box(Page { row: row() });
    println!(\"{} {} {}\", CALLS wide_of(&page) as u32, Row::size(), size_of_val(&page.row));
}
";
    check("reach-parameters", program, &[], &[
        (&[("struct Row;", "struct Row { wide: u32 }"), ("Row { Row }", "Row { Row { wide: 3 } }")], 39),
        (&[("struct Row {", "struct Row<T = u64> {"), ("wide: u32", "wide: T"), ("impl Row", "impl<T> Row<T>"), ("Drop for Row", "Drop for Row<u64>"), ("Row::size()", "Row::<u8>::size()")], 39),
        (&[("struct Row<T = u64> {", "struct Row<'a> {"), ("wide: T", "wide: &'a u8"), ("impl<T> Row<T>", "impl Row<'_>"), ("Drop for Row<u64>", "Drop for Row<'_>"), ("wide: 3", "wide: &3"), ("struct Page {", "struct Page<'a> {"), ("row: Row }", "row: Row<'a> }"), ("-> Row {", "-> Row<'static> {"), ("Row::<u8>::size()", "Row::size()")], 39),
    ]);
}

#[test]
fn all_names_of_another_module_give_the_code_of_a_new_start() {
    let program: &str = "mod sizes;
mod shapes;
use sizes::{Row, Show, narrow};
enum Kind { Low(u32), High }
struct Page { row: Row }
#[inline(never)]
fn wide_of(row: &Row) -> usize { size_of_val(row) }
#[inline(never)]
fn shown(at: u32) -> u32 { at.show() + narrow(at) }
#[inline(never)]
fn high_of(kind: &Kind) -> u32 { match kind { Kind::Low(at) => *at, Kind::High => 0 } }
fn main() {
    let page = std::hint::black_box(Page { row: Row::default() });
    println!(\"{} {} {} {}\", CALLS wide_of(&page.row) as u32, size_of::<Page>(), shown(3), high_of(&Kind::Low(1)) + high_of(&Kind::High));
}
";
    let module = |ty: &str, by: u32| format!("#[derive(Default)]\npub struct Row {{ pub at: {ty} }}\npub trait Show {{ fn show(&self) -> u32; }}\nimpl Show for u32 {{ fn show(&self) -> u32 {{ self + {by} }} }}\n#[inline(never)]\npub fn narrow(at: u32) -> u32 {{ at * {by} }}\npub fn unused() {{}}\n");
    check("reach-star", program, &[("sizes.rs", &module("u8", 1)), ("shapes.rs", &module("u64", 2))], &[
        // The same names for the same.
        (&[("use sizes::{Row, Show, narrow};", "use sizes::*;")], 0),
        (&[("use sizes::*;", "use shapes::*;")], 39),
        (&[("use shapes::*;", "use shapes::*; use sizes::narrow;")], 39),
        // Whether `narrow` was hidden before is not known.
        (&[("use shapes::*; use sizes::narrow;", "use shapes::{Row, Show}; use sizes::narrow;")], 1),
        (&[("enum Kind", "use Kind::*; enum Kind"), ("Kind::High => 0", "High => 5")], 39),
        (&[("use Kind::*; ", ""), ("High => 5", "Kind::High => 6")], 39),
    ]);
}
