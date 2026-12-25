//! Items that are deleted while other code still names them.

use std::path::{Path, PathBuf};

use super::super::super::made::{KeptInstance, in_round};
use super::{Edited, Options, Project, Update, folder_with};
use crate::world::{UseOf, Used, World};

/// Each item that goes is between `/*<` and `/*>*/`, after what it is and its name.
const PROGRAM: &str = "mod far;
/*<const: SUN>*/const SUN: u32 = 7;/*>*/
/*<const of a const: PART>*/const PART: u32 = SUN + 1;/*>*/
/*<const with an address: LIST>*/const LIST: &[u32] = &[1, 2, 3];/*>*/
/*<const of a type: START>*/const START: Row = Row { wide: 5, kind: Kind::Low };/*>*/
/*<static: NAMES>*/static NAMES: [&str; 2] = [\"one\", \"two\"];/*>*/
/*<const fn: twice>*/const fn twice(of: u32) -> u32 { of * 2 }/*>*/
/*<function: plain>*/fn plain(of: u32) -> u32 { std::hint::black_box(of) + 1 }/*>*/
/*<generic function: shown>*/fn shown<T: std::fmt::Debug>(of: T) -> String { format!(\"{of:?}\") }/*>*/
/*<alias: Rows>*/type Rows = Vec<Row>;/*>*/
/*<macro: sum>*/macro_rules! sum { ($one:expr, $other:expr) => { $one + $other }; }/*>*/
/*<trait: Area>*/trait Area { fn area(&self) -> u32; fn double(&self) -> u32 { self.area() * 2 } }/*>*/
/*<impl of a trait: Area>*/impl Area for Row { fn area(&self) -> u32 { self.wide } }/*>*/
/*<impl: new>*/impl Row { const LONG: u32 = 9; fn new(wide: u32) -> Row { Row { wide, kind: Kind::Low } } fn is_wide(&self) -> bool { self.wide > Row::LONG } }/*>*/
/*<derive: clone>*/#[derive(Debug, Clone, PartialEq)]/*>*/
struct Row { wide: u32, /*<field: kind>*/kind: Kind,/*>*/ }
/*<struct: Page>*/#[derive(Debug)] struct Page { rows: Rows }/*>*/
/*<enum: Kind>*/#[derive(Debug, Clone, PartialEq)] enum Kind { Low, /*<variant: High>*/High,/*>*/ }/*>*/
/*<module: near>*/mod near { pub const AT: u32 = 3; pub fn at() -> u32 { AT + super::plain(1) } pub struct Spot(pub u32); }/*>*/
/*<use: Star>*/use far::Star;/*>*/
fn values() -> u32 { SUN + PART + twice(2) + plain(3) + sum!(1, 2) + NAMES.len() as u32 + LIST.iter().sum::<u32>() + START.wide }
fn rows() -> Page { Page { rows: vec![Row::new(3), Row { wide: 20, kind: Kind::High }] } }
fn areas(page: &Page) -> u32 { let first: &dyn Area = &page.rows[0]; first.double() + page.rows.iter().map(|row| row.area() + u32::from(row.is_wide())).sum::<u32>() }
fn is_low(kind: &Kind) -> bool { match kind { Kind::High => false, Kind::Low => true } }
fn told() { println!(\"{LIST:?} {:?} {:?} {}\", START, SUN, NAMES[0]); }
fn main() {
    told();
    let page = std::hint::black_box(rows());
    println!(\"{}\", is_low(&page.rows[0].kind));
    println!(\"{} {} {}\", values(), areas(&page), shown(&page));
    println!(\"{} {:?} {}\", near::at() + near::Spot(1).0, page.rows[0].clone() == page.rows[1], Star::new(4).light());
}
";

const FAR: &str = "pub struct Star { size: u32 }\nimpl Star {\n    pub fn new(size: u32) -> Star { Star { size } }\n    pub fn light(&self) -> u32 { std::hint::black_box(self.size) }\n}\n";

/// Of each item: what it is, its name, and the program without it.
fn without_each() -> Vec<(String, String, String)> {
    let starts = PROGRAM.match_indices("/*<").map(|(at, _)| at);
    starts.map(|start| {
        let (what, name): (&str, &str) = PROGRAM[start + 3..].split_once(">*/").unwrap().0.split_once(": ").unwrap();
        let mut depth: u32 = 0;
        let marks = PROGRAM[start..].match_indices("/*").map(|(at, _)| start + at);
        let end: usize = marks.map(|at| (at, PROGRAM[at..].starts_with("/*>*/"))).find(|(_, is_end)| {
            depth = if *is_end { depth - 1 } else { depth + 1 };
            depth == 0
        }).unwrap().0;
        (what.to_string(), name.to_string(), format!("{}{}", &PROGRAM[..start], &PROGRAM[end..]))
    }).collect()
}

/// Red when Rinko says that it panics, or tells no mistake.
#[test]
fn what_is_gone_and_still_named_is_a_mistake_where_it_is_named() {
    let folder: PathBuf = folder_with("reach-gone", PROGRAM);
    std::fs::write(folder.join("src/far.rs"), FAR).unwrap();
    let mut edited = Edited::open(&folder);
    let path = |edited: &Edited, name: &str| edited.texts.iter().find(|(path, _)| path.ends_with(name)).unwrap().0.clone();
    let (main, far): (PathBuf, PathBuf) = (path(&edited, "main.rs"), path(&edited, "far.rs"));
    let mut wrong: Vec<String> = Vec::new();
    // `word`: what is gone.
    let mut check = |name: &str, word: &str, update: &Update| {
        let is_in_source = |file: &Path| file.starts_with(&folder);
        let is_right: bool = update.mistakes.iter().all(|one| one.line > 0 && is_in_source(&one.file) && !one.text.contains("panics") && !one.text.contains("type annotations"));
        if !is_right || !update.mistakes.iter().any(|one| one.text.contains(word)) {
            wrong.push(format!("{name}: {:#?}", update.mistakes));
        }
    };
    for (name, word, text) in without_each() {
        check(&name, &word, &edited.set(&[(main.clone(), text.clone())]));
        // Another edit, before it is back.
        check(&format!("{name}, then another edit"), &word, &edited.set(&[(main.clone(), text.replace("shown(&page)", "shown(&&page)"))]));
        let back: Update = edited.set(&[(main.clone(), PROGRAM.to_string())]);
        assert!(back.mistakes.is_empty(), "{name} is back: {:#?}", back.mistakes);
        edited.compare(&format!("{name} is back"));
    }
    check("a file", "far.rs", &edited.set_files(&[(far.clone(), None)]));
    let back: Update = edited.set(&[(far.clone(), FAR.to_string())]);
    assert!(back.mistakes.is_empty(), "the file is back: {:#?}", back.mistakes);
    edited.compare("the file is back");
    check("a type in another file", "Star", &edited.set(&[(far, "pub struct Moon;\n".to_string())]));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when Rinko tells that it panics: the code from before asks for the constant,
/// and the source has it no more.
#[test]
fn a_constant_that_never_had_a_value_is_gone() {
    const LIST: &str = "const SUN: &[u8] = include_bytes!(\"sun.bin\");\n";
    let folder: PathBuf = folder_with("reach-gone-value", "include!(\"list.rs\");\nfn told() { println!(\"{:?}\", SUN); }\nfn main() { told(); }\n");
    std::fs::write(folder.join("src/list.rs"), LIST).unwrap();
    let mut project = Project::open(&Options::of_test(&folder), None, &|_| {}).unwrap();
    let told = |update: Update| -> Vec<(String, u32, String)> { update.mistakes.into_iter().map(|one| (one.file.file_name().unwrap_or_default().display().to_string(), one.line, one.text)).collect() };
    let first = told(project.update());
    assert!(matches!(first.as_slice(), [(file, 1, text)] if file == "list.rs" && text.starts_with("there is no file")), "{first:?}");
    project.set_text(&folder.join("src/list.rs"), "\n".to_string());
    assert_eq!(told(project.update()), [("main.rs".to_string(), 2, "no such value in this scope: `SUN`".to_string())]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when a file is missed that only an example names, in a comment of any kind.
#[test]
fn a_file_in_a_comment_is_no_mistake() {
    let folder: PathBuf = folder_with("reach-gone-example", "//! As `include!(\"a.rs\")`.\n\n/// As `include_str!(\"b.txt\")`.\nfn main() {\n    // include_bytes!(\"c.png\")\n}\n");
    let mut project = Project::open(&Options::of_test(&folder), None, &|_| {}).unwrap();
    assert_eq!(project.update().mistakes, []);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Red when Rinko panics over code from before that names what is gone, while it
/// looks which crates the program needs.
#[test]
fn what_code_goes_by_is_told_without_what_is_gone() {
    let folder: PathBuf = folder_with("reach-gone-use", PROGRAM);
    std::fs::write(folder.join("src/far.rs"), FAR).unwrap();
    let mut edited = Edited::open(&folder);
    let old: Vec<KeptInstance> = edited.project.made.all().map(|(id, _)| edited.project.made.instances.lock().unwrap().get(id)).collect();
    let files: Vec<(PathBuf, String)> = edited.texts.iter().map(|(path, _)| (path.clone(), "fn main() {}\n".to_string())).collect();
    edited.set(&files);
    let count: usize = edited.project.sources.in_world(|world: &World<'_>| {
        let nothing = Used::default();
        let mut use_of: UseOf<'_, '_> = world.use_of(&nothing);
        old.iter().for_each(|one| use_of.instance(&in_round(*one)));
        use_of.found().items.len()
    });
    // What the crates of others have is still told.
    assert!(count > 0);
    std::fs::remove_dir_all(&folder).unwrap();
}
