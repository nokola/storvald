use syntax::Edition;

use super::*;

fn parse(text: &str) -> SourceFile {
    SourceFile::parse(text, Edition::Edition2024).tree()
}

fn digest_of(text: &str) -> Digest {
    let file: SourceFile = parse(text);
    Digest::of(&file, &AstIdMap::from_source(file.syntax()))
}

fn changed(old: &str, new: &str) -> Option<These> {
    digest_of(old).changed(&digest_of(new))
}

/// These functions and names, nothing else.
fn these(functions: &[usize], names: &[&str]) -> Option<These> {
    Some(These { functions: functions.to_vec(), names: names.iter().map(|name| name.to_string()).collect(), ..These::default() })
}

/// These functions, with those that are found or called in another way.
fn in_another_way(functions: &[usize], function_names: &[&str], called: &[usize]) -> Option<These> {
    Some(These { functions: functions.to_vec(), function_names: function_names.iter().map(|name| name.to_string()).collect(), called: called.to_vec(), ..These::default() })
}

/// These functions and constants, with names whose value alone is another.
fn with_values(functions: &[usize], constants: &[usize], names: &[&str]) -> Option<These> {
    Some(These { functions: functions.to_vec(), constants: constants.to_vec(), value_names: names.iter().map(|name| name.to_string()).collect(), ..These::default() })
}

/// See `Import::attributes`: the hash of nothing.
const NO_ATTRIBUTES: u64 = 0;

const GAME: &str = "struct Game { score: u32 }\nconst STEP: u32 = 1;\nimpl Game {\n    fn step(&mut self) { self.score += STEP; }\n    const fn best() -> u32 { 10 }\n}\nfn all() -> impl Iterator<Item = u32> { 0..3 }\n";

#[test]
fn an_edit_in_a_body_changes_that_function_alone() {
    assert_eq!(changed(GAME, &GAME.replace("+= STEP", "+= 2")), these(&[0], &[]));
    let new = parse(&GAME.replace("+= STEP", "+= 2"));
    assert!(Parts::of(&new).functions[0].syntax().text().to_string().contains("+= 2"));
    let with = |inside: &str| GAME.replace("+= STEP", &format!("+= {{ {inside} 1 }}"));
    assert_eq!(changed(&with("const ONE: u32 = 1;"), &with("const ONE: u32 = 2; static TWO: u32 = 2; fn three() {}")), these(&[0], &[]));
}

#[test]
fn what_a_macro_gives_is_a_part_of_what_it_is_in() {
    let text = "fn icon() -> &'static [u8] { include_bytes!(\"a.png\") }\npub static ALL: &[&[u8]] = &[include_bytes!(\"a.png\"), include_bytes!(\"b.png\")];\nconst ONE: &[u8] = include_bytes!(\"b.png\");\nmacro_rules! more { () => { include_bytes!(\"c.png\") } }\n";
    let of = |name: &str| at_macros(text, &text.match_indices("include_bytes!").map(|(at, _)| at as u32).filter(|at| text[*at as usize..].starts_with(&format!("include_bytes!(\"{name}"))).collect::<Vec<u32>>());
    assert_eq!(of("a"), Some(These { functions: vec![0], statics: vec![0], ..These::default() }));
    assert_eq!(of("b"), Some(These { statics: vec![0], constants: vec![0], value_names: ["ONE".to_string()].into(), ..These::default() }));
    assert_eq!(of("c"), None);
}

#[test]
fn a_comment_or_a_blank_line_changes_nothing() {
    assert_eq!(changed(GAME, &GAME.replace("impl Game", "\n// the rules\nimpl Game")), these(&[], &[]));
    assert_eq!(changed(&format!("//! The game.\n{GAME}"), &format!("//! The game,\n//! and its rules.\n{GAME}")), these(&[], &[]));
    // The function's own: its body starts later in it.
    assert_eq!(changed(GAME, &GAME.replace("const fn best", "/// So far.\n    const fn best")), these(&[1], &[]));
    let with_docs = |doc: &str| GAME.replace("struct Game { ", &format!("//! {doc}\n\n/// {doc}\nstruct Game {{ /** {doc} */ ")).replace("impl Game", &format!("/// {doc}\nimpl Game"));
    assert_eq!(changed(&with_docs("One"), &with_docs("Other")), these(&[], &[]));
}

#[test]
fn a_macro_can_read_a_doc_comment() {
    let text = |derives: &str, doc: &str| format!("#[derive({derives})]\nstruct Options {{\n    /// {doc}\n    path: u32,\n}}\n");
    assert_eq!(changed(&text("Clone, Debug", "a"), &text("Clone, Debug", "b")), these(&[], &[]));
    assert_ne!(changed(&text("Clone, clap::Parser", "a"), &text("Clone, clap::Parser", "b")), these(&[], &[]));
    let item = |doc: &str| format!("#[component]\nmod all {{\n    /// {doc}\n    pub fn one() {{}}\n}}\n");
    assert_eq!(changed(&item("a"), &item("b")), None);
}

#[test]
fn a_function_that_comes_goes_or_is_found_in_another_way_changes_its_name() {
    assert_eq!(changed(GAME, &GAME.replace("fn all", "fn one() {}\nfn all")), in_another_way(&[2], &["one"], &[]));
    assert_eq!(changed(&GAME.replace("fn all", "fn one() {}\nfn all"), GAME), in_another_way(&[], &["one"], &[]));
    assert_eq!(changed(GAME, &GAME.replace("    const fn", "    #[inline]\n    fn one(&self) {}\n    const fn")), in_another_way(&[1], &["one"], &[]));
    // Another function of the same name.
    assert_eq!(changed(GAME, &(GAME.to_string() + "fn step() {}")), in_another_way(&[3], &["step"], &[]));
    for (from, to) in [("&mut self", "&self"), ("fn step", "pub fn step"), ("fn step", "fn step<T>")] {
        assert_eq!(changed(GAME, &GAME.replace(from, to)), in_another_way(&[0], &["step"], &[]), "{to}");
    }
    assert_eq!(changed(GAME, &GAME.replace("const fn best", "fn best")), these(&[1], &["best"]));
}

#[test]
fn another_parameter_or_result_changes_what_calls_that_function() {
    for (from, to) in [("&mut self", "&mut self, by: u32"), ("&mut self)", "&mut self) -> u32")] {
        assert_eq!(changed(GAME, &GAME.replace(from, to)), in_another_way(&[0], &[], &[0]), "{to}");
    }
    // It gives constants their value.
    assert_eq!(changed(GAME, &GAME.replace("best()", "best(by: u32)")), these(&[1], &["best"]));
    // Nobody else has to do with a parameter's name.
    let with_params = |params: &str| GAME.replace("&mut self", &format!("&mut self, {params}"));
    for other in ["_by: u32, at: u8", "at: u32, by: u8", "mut by: u32, (at): u8"] {
        assert_eq!(changed(&with_params("by: u32, at: u8"), &with_params(other)), these(&[0], &[]), "{other}");
    }
    for other in ["by: u8, at: u32", "by: u32", "by: u32, at: u8, on: bool"] {
        assert_eq!(changed(&with_params("by: u32, at: u8"), &with_params(other)), in_another_way(&[0], &[], &[0]), "{other}");
    }
}

#[test]
fn what_others_see_of_a_body_changes_its_name() {
    assert_eq!(changed(GAME, &GAME.replace("{ 10 }", "{ 11 }")), Some(These { functions: vec![1], returned: vec![1], ..These::default() }));
    assert_eq!(changed(GAME, &GAME.replace("0..3", "0..4")), in_another_way(&[2], &[], &[2]));
}

#[test]
fn a_constant_changes_its_name() {
    assert_eq!(changed(GAME, &GAME.replace("= 1", "= 2")), with_values(&[], &[0], &["STEP"]));
    let another = These { constants: vec![0], names: BTreeSet::from(["STEP".to_string()]), ..These::default() };
    assert_eq!(changed(GAME, &GAME.replace("STEP: u32", "STEP: u64")), Some(another));
    assert_eq!(changed(GAME, &GAME.replace("const STEP: u32 = 1;", "")), these(&[], &["STEP"]));
}

#[test]
fn a_use_changes_what_its_names_stand_for_in_its_module() {
    let names = |new: &str| match changed(GAME, new) {
        Some(these) => these.imports.into_iter().map(|one| one.name).collect::<Vec<_>>(),
        None => vec!["anything".to_string()],
    };
    assert_eq!(names(&format!("use std::fmt::{{self, Write as _, Debug as Shown}};\n{GAME}")), ["Shown", "_", "fmt"]);
    assert_eq!(changed("use a::*;\nfn one() {}", "use b::Two;\nuse a::*;\nfn one() {}").unwrap().imports, BTreeSet::from([OtherImport { name: "Two".to_string(), path: "::b::Two".to_string(), is_given_on: false, attributes: NO_ATTRIBUTES }]));
    assert_eq!(names(&format!("#[cfg(windows)]\nuse sizes::Wide;\n{GAME}")), ["Wide"]);
    assert_eq!(changed("#[cfg(windows)] use a::One;", "#[cfg(unix)] use a::One;").unwrap().imports.len(), 2);
    assert_eq!(changed("use a::One;\nuse b::Two;", "use b::Two;\nuse a::{One};"), these(&[], &[]));
}

/// Red when a new `use …::*` has all made again, or when one that takes all names
/// of something else by now goes unseen.
#[test]
fn a_use_of_all_names_is_told_apart() {
    let star = |path: &str, is_gone: bool| OtherStar { path: path.to_string(), is_gone, attributes: NO_ATTRIBUTES };
    let stars = |old: &str, new: &str| changed(old, new).map(|these| these.stars.into_iter().collect::<Vec<OtherStar>>());
    assert_eq!(stars("use a::*; fn one() {}", "use a::b::*; fn one() {}"), Some(vec![star("::a", true), star("::a::b", false)]));
    assert_eq!(stars("mod a; use a::*;", "mod a; use a::*; mod b;"), Some(vec![]));
    // In a new module it changes nothing.
    assert_eq!(stars("", "mod more { use super::*; }"), Some(vec![]));
    for (old, new) in [("", "pub use a::*;"), ("mod more {}", "mod more { use super::*; }")] {
        assert_eq!(changed(old, new), None, "{new}");
    }
    // `of_heads` finds the `use`.
    for (old, new, name) in [("mod a; use a::b::*;", "pub mod a; use a::b::*;", "a"), ("use a::b; use b::*;", "use c::b; use b::*;", "b")] {
        assert_eq!(changed(old, new).unwrap().heads, BTreeSet::from([name.to_string()]), "{new}");
    }
}

/// Red when a type with other parameters has all made again.
#[test]
fn another_kind_of_struct_is_the_same_type() {
    let of_row = |new: &str| changed("struct Row;", new).map(|these| (these.types, these.function_names.into_iter().collect::<Vec<String>>()));
    assert_eq!(of_row("struct Row();"), Some((vec![0], vec![])));
    assert_eq!(of_row("struct Row { a: u8 }"), Some((vec![0], vec!["Row".to_string()])));
    assert_eq!(of_row("struct Row<T>(T) where T: Copy;"), Some((vec![0], vec![])));
    assert_eq!(of_row("#[non_exhaustive] struct Row;"), None);
    let with_drop = |ty: &str, by: &str| format!("struct {ty};\nimpl{by} Drop for {ty} {{ fn drop(&mut self) {{}} }}");
    assert_eq!(changed(&with_drop("Row", ""), &with_drop("Row<T>", "<T>")).unwrap().types, [0]);
    // An attribute that may be a macro is looked at.
    assert_eq!(changed("struct Row;", "#[serde(default)] struct Row;").unwrap().types_to_ask_for, [0]);
    assert_eq!(changed("#[serde(default)] struct Row;", "struct Row;"), None);
}

/// Red when a new `pub use` has all made again.
#[test]
fn a_use_that_gives_its_names_on_changes_them_for_others() {
    let told = |old: &str, new: &str| {
        let These { imports, new_names, .. } = changed(old, new).unwrap_or_else(|| panic!("anything for {new}"));
        (imports.into_iter().map(|one| (one.name, one.is_given_on)).collect::<Vec<_>>(), new_names.into_iter().collect::<Vec<String>>())
    };
    let wide = |is_given_on: bool| ("Wide".to_string(), is_given_on);
    assert_eq!(told(GAME, &format!("pub(crate) use sizes::Wide;\n{GAME}")), (vec![wide(true)], vec!["Wide".to_string()]));
    // Here it stays what it was, in the types of functions too.
    let own: String = format!("use sizes::Wide;\nfn one() -> Wide {{ todo!() }}\n{GAME}");
    assert_eq!(told(&own, &format!("pub {own}")), (vec![wide(false), wide(true)], vec!["Wide".to_string()]));
    assert_eq!(changed(&own, &own.replace("sizes::", "pub_sizes::")).unwrap().heads, BTreeSet::from(["Wide".to_string()]));
    assert_eq!(told(&format!("{GAME}mod more {{ pub use sizes::Wide; use sizes::Thin; }}"), GAME), (vec![], vec!["Wide".to_string(), "more".to_string()]));
}

#[test]
fn a_static_that_starts_with_another_value_changes_alone() {
    let text: &str = "const STEP: u32 = 1;\npub static ALL: &[u32] = &[1, 2];\npub static ONE: u32 = 1;\n";
    assert_eq!(changed(text, &text.replace("static ONE: u32 = 1", "static ONE: u32 = 2")), Some(These { statics: vec![1], ..These::default() }));
    for anything in [text.replace("ONE: u32", "ONE: u64"), text.replace("pub static ONE", "pub static mut ONE")] {
        assert_eq!(changed(text, &anything), None, "{anything}");
    }
}

/// `static ONE`, `value HIGH`
fn told(user: User) -> String {
    match user {
        User::Alias(name) => format!("alias {name}"),
        User::Value(name) => format!("value {name}"),
        User::Static(of) => format!("static {}", of.name().unwrap().text()),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_static_reaches_what_gets_its_value_from_it() {
    let with = |text: &str| users_of_static("PAGE", &parse(text), text).into_iter().map(|(user, _)| told(user)).collect::<Vec<String>>();
    assert_eq!(with("static PAGE: Page = Page { wide: 1 }; static ALL: &[&Page] = &[&PAGE, &home::PAGE]; fn show() { draw(PAGE.wide) } pub use home::PAGE; impl View for Home { const PAGE: &'static Page = &PAGE; }"), [""; 0]);
    assert_eq!(with("static ONE: u32 = 1; static WIDE: u32 = PAGE.wide; const HIGH: u32 = PAGE.high; const fn all() -> u32 { PAGE.all }"), ["static WIDE", "value HIGH", "value all"]);
    for anything in ["use home::PAGE as HOME;", "macro_rules! page { () => { PAGE.wide } }", "thread_local! { static WIDE: u32 = PAGE.wide; }"] {
        assert_eq!(with(anything), ["Anything"], "{anything}");
    }
}

/// Red when the text of one page reaches all pages.
#[test]
fn a_name_stands_for_the_static_of_its_own_module() {
    let text: &str = "mod a { static ROWS: u32 = 1; static A: u32 = ROWS; } mod b { static ROWS: u32 = 2; static B: u32 = ROWS + super::a::ROWS; } static C: u32 = ROWS;";
    let value_of = |of: ast::Static| of.body().unwrap().syntax().text().to_string();
    let users: Vec<(String, Option<String>)> = users_of_static("ROWS", &parse(text), text).into_iter().map(|(user, own)| (told(user), own.map(value_of))).collect();
    let expected = [("static A", Some("1")), ("static B", Some("2")), ("static B", None), ("static C", None)];
    assert_eq!(users, expected.map(|(user, own)| (user.to_string(), own.map(str::to_string))));
}

/// Red when a save has all pages read that have a `PAGE` of their own, or when a
/// use of another one's is missed.
#[test]
fn a_search_reads_a_file_for_the_names_it_may_have_from_others() {
    let text: &str = "use home::ROWS as LINES; use home::{NAMES, Look}; static NODES: &[Node] = &[]; static PAGE: Page = Page { nodes: NODES, wide: WIDE, other: &OTHER }; struct Names { back: Id } const ALL: Names = Names { back: super::FIRST }; #[serde(default = \"home::two\")] struct Kept; const fn half() -> u32 { TEN / 2 } fn show() { draw(HIDDEN) } fn size() { const LONG: u32 = SHORT; } impl Wide for Kept { const BY: u32 = PAD; }";
    let found = NamesFromOutside::of(&parse(text));
    let has = |search: SearchFor, names: &[&str]| -> Vec<bool> { names.iter().map(|name| found.has(name, search)).collect() };
    assert_eq!(has(SearchFor::Values, &["ROWS", "WIDE", "OTHER", "FIRST", "two", "SHORT", "PAD"]), [true; 7]);
    assert_eq!(has(SearchFor::Values, &["NODES", "PAGE", "NAMES", "HIDDEN", "ALL"]), [false; 5]);
    assert_eq!(has(SearchFor::Statics, &["ROWS", "WIDE", "FIRST", "TEN", "SHORT"]), [true; 5]);
    // Whoever has its address alone has it whatever is there.
    assert_eq!(has(SearchFor::Statics, &["OTHER", "NODES", "PAGE", "HIDDEN"]), [false; 4]);
    assert_eq!(has(SearchFor::Types, &["ROWS"]), [true]);
    assert_eq!(has(SearchFor::Types, &["Names", "Look", "Kept"]), [false; 3]);
    // Of one's own, and all the same another one can be meant.
    let text: &str = "#[cfg(windows)] const SIGN: u8 = 1; #[cfg(unix)] use unix::SIGN; const SIGNS: [u8; 1] = [SIGN]; const TAB: u8 = 1; const fn tab() -> u8 { use home::TAB; TAB }";
    let found = NamesFromOutside::of(&parse(text));
    assert!(found.has("SIGN", SearchFor::Values) && found.has("TAB", SearchFor::Statics));
}

#[test]
fn another_field_changes_its_type() {
    let Some(these) = changed(GAME, &GAME.replace("score: u32", "score: u64, name: String")) else { panic!("anything") };
    assert_eq!((these.types, these.functions, these.names.len()), (vec![0], vec![], 0));
    assert_eq!(these.type_names.into_iter().collect::<Vec<_>>(), ["Game"]);
    let kinds: &str = "enum Kind { A, B(u32), C { a: u8 } }";
    let these: These = changed(kinds, &kinds.replace("B(u32)", "B(u64), D").replace("A, ", "")).unwrap();
    assert_eq!(these.variants, ["A", "D"].map(|name| ("Kind".to_string(), name.to_string())).into());
    let new = parse("const SIZE: u32 = 1; fn one() { struct Inside; } enum Two { A, B }");
    assert_eq!(Parts::of(&new).types[0].syntax().text().to_string(), "enum Two { A, B }");
}

/// Red when one more `#[derive]`, or a type that others can see now, has all made
/// again.
#[test]
fn another_derive_changes_the_functions_that_come_with_it() {
    let with = |before: &str| GAME.replace("struct Game", &format!("{before} struct Game"));
    let other = |old: &str, new: &str| match changed(&with(old), &with(new)) {
        Some(These { derives, types, new_names, .. }) => {
            assert!(types.is_empty() && new_names.is_empty(), "{new}");
            derives.into_iter().map(|one| (one.functions.into_iter().collect::<Vec<_>>().join(" "), one.has_other_marker)).collect::<Vec<_>>()
        }
        None => panic!("anything for {new}"),
    };
    assert_eq!(other("", "#[derive(Debug)]"), [("fmt".to_string(), false)]);
    assert_eq!(other("#[derive(Debug)]", "#[derive(Default)] #[derive(Debug)]"), [("default fmt".to_string(), false)]);
    assert_eq!(other("#[derive(Debug)]", "#[allow(dead_code)] #[derive(Debug)]"), [("fmt".to_string(), false)]);
    assert_eq!(other("#[derive(Clone)]", "#[derive(Clone, Copy)]"), [("clone clone_from".to_string(), true)]);
    assert_eq!(changed(GAME, &with("pub")), with_new(&[], &[], &["Game"], &[]));
    assert_eq!(other("#[derive(Parser)] #[command(version)]", "#[derive(Parser, Debug)] #[command(name)]"), [("fmt".to_string(), false)]);
    assert!(changed(GAME, &with("#[derive(serde::Serialize)]")).unwrap().derives[0].has_macro);
    assert_eq!(changed(GAME, &with("#[command(version)]")).unwrap().types_to_ask_for, [0]);
    // Nobody knows which functions `Parser` gave it.
    for (old, new) in [("#[derive(Parser)]", ""), ("", "#[cfg(windows)]"), ("", "#[a::b]")] {
        assert_eq!(changed(&with(old), &with(new)), None, "{new}");
    }
    let size = changed(GAME, &with("#[repr(C)]")).unwrap();
    assert_eq!((size.types, size.derives), (vec![0], vec![]));
}

/// These functions and `impl`s, with names that are new or gone.
fn with_new(functions: &[usize], impls: &[usize], new_names: &[&str], trait_names: &[&str]) -> Option<These> {
    let all = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<BTreeSet<String>>();
    Some(These { functions: functions.to_vec(), impls: impls.to_vec(), new_names: all(new_names), trait_names: all(trait_names), ..These::default() })
}

#[test]
fn a_new_type_changes_its_name_and_none_of_what_comes_with_it() {
    let with_row: String = format!("{GAME}struct Row {{ a: u8 }}\nimpl Row {{ fn step() -> Row {{ Row {{ a: 1 }} }} }}\nimpl Drop for Row {{ fn drop(&mut self) {{}} }}\nstatic ROWS: u32 = 1;\ntrait Shape {{ fn area(&self) -> u32; }}\n");
    assert_eq!(changed(GAME, &with_row), with_new(&[3, 4, 5], &[], &["ROWS", "Row", "Shape"], &[]));
    assert_eq!(changed(&with_row, GAME), with_new(&[], &[], &["ROWS", "Row", "Shape"], &[]));
    // A macro can make anything of it, and serde has words of its own.
    assert_eq!(changed(GAME, &format!("{GAME}#[component]\nstruct Row;")).unwrap().types_to_ask_for, [1]);
    assert_eq!(changed(&format!("{GAME}#[component]\nstruct Row;"), GAME), None);
}

/// Red when a type that comes from another file has all made again, or when what
/// has its name keeps the one before.
#[test]
fn what_a_name_stands_for_changes_the_heads_that_have_it() {
    let text: &str = "use a::Row;\nfn one(row: &Row) {}\nfn two() { Row::new() }\nstruct Page { row: Row }\nconst SIZE: Row = 1;\nconst fn three(row: Row) {}\ntrait Show { fn show(row: Row); }\n";
    let heads = |old: &str, new: &str| changed(old, new).unwrap().heads.into_iter().collect::<Vec<String>>();
    assert_eq!(heads(text, &text.replace("a::Row", "b::Row")), ["Row"]);
    assert_eq!(heads(GAME, &format!("{GAME}struct u32;")), ["u32"]);
    // Only bodies have it.
    assert_eq!(heads(text, &format!("use a::Two;\n{text}")), [""; 0]);

    let of_row = |text: &str| {
        let file: SourceFile = SourceFile::parse(text, Edition::CURRENT).tree();
        These::of_heads(&["Row".to_string()].into(), &Parts::of(&file), &file)
    };
    let names = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|name| name.to_string()).collect() };
    let expected = These { functions: vec![0, 2, 3], constants: vec![0], types: vec![0], names: names(&["SIZE", "three"]), function_names: names(&["one"]), trait_names: names(&["show"]), method_names: names(&["show"]), type_names: names(&["Page"]), ..These::default() };
    assert_eq!(of_row(text), Some(expected));
    let of_impl = These { functions: vec![0], impls: vec![0], trait_names: names(&["show"]), method_names: names(&["show"]), ..These::default() };
    assert_eq!(of_row("impl Show for Row { fn show(&self) {} }"), Some(of_impl));
    let own = These { functions: vec![0], constants: vec![0], names: names(&["ONE"]), function_names: names(&["new"]), ..These::default() };
    assert_eq!(of_row("impl Row { const ONE: u32 = 1; fn new() {} }"), Some(own));
    for anything in ["impl Drop for Row { fn drop(&mut self) {} }", "impl Iterator for Row { type Item = u8; fn next(&mut self) -> Option<u8> { None } }", "#[derive(Row)] struct One;", "#[component] fn one(row: Row) {}", "all!(Row);", "use Row::*;"] {
        assert_eq!(of_row(anything), None, "{anything}");
    }
}

#[test]
fn a_new_impl_changes_the_names_in_it() {
    // Another name of a type gives it none of what is new for it.
    let with_alias: String = format!("{GAME}type Match = Game;\nimpl Match {{ fn more(&self) {{}} }}");
    let these: These = changed(GAME, &with_alias).unwrap();
    assert_eq!((these.new_names, these.function_names), (["Match".to_string()].into(), ["more".to_string()].into()));
    assert_eq!(changed(&with_alias, GAME).unwrap().new_names, ["Match".to_string()].into());
    assert_eq!(changed(&with_alias, &with_alias.replace("= Game", "= u32")), Some(These { aliases: ["Match".to_string()].into(), ..These::default() }));
    assert_eq!(changed(GAME, &format!("{GAME}impl Game {{ fn more(&self) {{}} }}")), in_another_way(&[3], &["more"], &[]));
    // The other one has another id with it.
    assert_eq!(changed(GAME, &GAME.replace("impl Game", "impl Game { fn more(&self) {} }\nimpl Game")), None);
    assert_eq!(changed(GAME, &format!("{GAME}impl Hash for Game {{ fn hash(&self) {{}} }}")), with_new(&[3], &[1], &[], &["hash"]));
    // No name says who has to do with those.
    let marked = OtherDerives { at: 0, functions: BTreeSet::new(), has_other_marker: true, has_macro: false };
    for marker in ["impl Drop for Game { fn drop(&mut self) {} }", "impl Copy for Game {}", "unsafe impl Send for Game {}"] {
        let with: String = format!("{GAME}{marker}");
        assert_eq!(changed(GAME, &with).unwrap().derives, std::slice::from_ref(&marked), "{marker}");
        assert_eq!(changed(&with, GAME).unwrap().derives, std::slice::from_ref(&marked), "{marker}");
    }
    assert_eq!(changed(GAME, &format!("{GAME}impl Drop for other::Row {{ fn drop(&mut self) {{}} }}")), None);
}

#[test]
fn a_function_for_a_trait_changes_its_name_there() {
    let text: &str = "trait Shape { fn area(&self) -> u32; fn size(&self) -> u32 { 1 } }\nimpl Shape for Game { fn area(&self) -> u32 { 2 } }\n";
    assert_eq!(changed(text, &text.replace("{ 1 }", "{ 3 }")), these(&[1], &[]));
    assert_eq!(changed(text, &text.replace("{ 2 }", "{ 3 }")), these(&[2], &[]));
    let with_own: String = text.replace("{ 2 }", "{ 2 } fn size(&self) -> u32 { 4 }");
    assert_eq!(changed(text, &with_own), with_new(&[3], &[], &[], &["size"]));
    assert_eq!(changed(&with_own, text), with_new(&[], &[], &[], &["size"]));
}

/// Red when another function in a trait has all made again, or when code calls
/// what was at a place in the trait's table before.
#[test]
fn a_function_in_a_trait_changes_its_name_and_the_table() {
    let text: &str = "trait Shape { fn area(&self) -> u32; fn size(&self) -> u32 { 1 } }\nimpl Shape for Game { fn area(&self) -> u32 { 2 } }\n";
    let with = |functions: &[usize], names: &[&str], tables: &[usize]| {
        let names: BTreeSet<String> = names.iter().map(|name| name.to_string()).collect();
        Some(These { functions: functions.to_vec(), trait_names: names.clone(), method_names: names, tables: tables.to_vec(), ..These::default() })
    };
    let edits: [(&str, &str, Option<These>); 8] = [
        ("fn size", "fn wide(&self) {} fn size", with(&[1], &["wide"], &[0])),
        ("fn size(&self) -> u32 { 1 }", "", with(&[], &["size"], &[0])),
        // No `dyn` value can be asked for it.
        ("fn size", "fn new() {} fn size", with(&[1], &["new"], &[])),
        ("fn area(&self) -> u32; fn size(&self) -> u32 { 1 }", "fn size(&self) -> u32 { 1 } fn area(&self) -> u32;", with(&[], &[], &[0])),
        ("fn area(&self) -> u32;", "fn area(&self, by: u32) -> u32;", with(&[0], &["area"], &[])),
        ("-> u32 { 2 }", "-> u64 { 2 }", with(&[2], &["area"], &[])),
        ("{ 1 }", ";", with(&[1], &["size"], &[])),
        ("trait Shape", "trait Shape: Debug", None),
    ];
    for (old, new, expected) in edits {
        assert_eq!(changed(text, &text.replace(old, new)), expected, "{new}");
    }
}

#[test]
fn an_attribute_or_something_inside_of_a_body_can_change_anything() {
    // rust-analyzer knows whether it is a macro.
    assert_eq!(changed(GAME, &GAME.replace("struct Game", "#[component]\nstruct Game")).unwrap().types_to_ask_for, [0]);
    assert_eq!(changed(GAME, &GAME.replace("fn all", "#[tokio::test]\nfn one() {}\nfn all")), None);
    for inside in ["impl Copy for Game {}", "struct Row;", "#[component] fn one() {}", "macro_rules! one { () => {} }"] {
        assert_eq!(changed(GAME, &GAME.replace("+= STEP", &format!("+= {{ {inside} 1 }}"))), None, "{inside}");
    }
}

#[test]
fn a_macro_can_make_anything_of_what_it_is_an_attribute_of() {
    for around in ["#[tokio::main]\nfn main() { 1 }", "#[async_trait]\nimpl Game { fn one() { 1 } }", "#[gen]\nmod game { const ONE: u32 = 1; }"] {
        assert_eq!(changed(around, &around.replace("1", "2")), None, "{around}");
    }
    let test: &str = "#[cfg(windows)]\nmod game { #[test] fn one() { 1 } }";
    assert_eq!(changed(test, &test.replace("1", "2")), these(&[0], &[]));
}

/// Red when a new module, or another test in one, has all made again.
#[test]
fn a_module_comes_and_goes_with_what_is_in_it() {
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<BTreeSet<String>>();
    let with: String = GAME.to_string() + "#[cfg(test)]\nmod tests {\n    use super::*;\n    use std::fmt::Write;\n    const TEN: u32 = 10;\n    struct Row;\n    impl Row { fn new() -> Row { Row } }\n    #[test]\n    fn adds() {}\n}\n";
    let new = These { functions: vec![3, 4], constants: vec![1], new_names: names(&["tests"]), ..These::default() };
    assert_eq!(changed(GAME, &with), Some(new));
    // A `use` of another file may have given it any of these.
    let gone = These { names: names(&["TEN"]), function_names: names(&["adds"]), new_names: names(&["Row", "tests"]), ..These::default() };
    assert_eq!(changed(&with, GAME), Some(gone));
    assert_eq!(changed(&with, &with.replace("#[test]", "#[test]\n    fn more() {}\n    #[test]")), in_another_way(&[4], &["more"], &[]));
    let small: String = GAME.to_string() + "mod more { fn adds() {} }";
    for other in ["pub mod more", "#[cfg(windows)] mod more"] {
        let these: These = changed(&small, &small.replace("mod more", other)).unwrap();
        assert_eq!((these.functions, these.new_names, these.function_names), (vec![3], names(&["more"]), names(&["adds"])), "{other}");
    }
    assert_eq!(changed(GAME, &format!("mod score;\n{GAME}")), Some(These { new_names: names(&["score"]), ..These::default() }));
    assert_eq!(changed(&with, &with.replace("super::*", "crate::*")), None);
}

#[test]
fn a_module_can_reach_who_does_not_name_it() {
    let around = |inside: &str| format!("{GAME}mod more {{ {inside} }}");
    let these: These = changed(GAME, &around("impl Shape for crate::Game { fn area(&self) -> u32 { 1 } } impl crate::Game { fn best_two(&self) {} }")).unwrap();
    assert_eq!((these.impls.len(), these.function_names), (1, BTreeSet::from(["best_two".to_string()])));
    for anything in ["impl Drop for crate::Game { fn drop(&mut self) {} }", "#[macro_export] macro_rules! one { () => {} }", "make_impls!();", "#[component] fn one() {}", "fn one() { impl crate::Game {} }"] {
        assert_eq!(changed(GAME, &around(anything)), None, "{anything}");
    }
    assert_eq!(changed(GAME, &format!("#[macro_use] mod more;\n{GAME}")), None);
    // Once it is gone, others may have what it gave on.
    for more in ["pub use crate::sizes::*;", "extern \"C\" { fn wide(); }"] {
        assert!(changed(GAME, &around(more)).is_some(), "{more}");
        assert_eq!(changed(&around(more), GAME), None, "{more}");
    }
}

/// `Digest::default()`: there is no such file.
#[test]
fn a_file_comes_and_goes_as_a_module_does() {
    let file: &str = "use super::*;\npub struct Row;\nimpl Row { pub fn new() -> Row { Row } }\npub fn all() -> u32 { 1 }\nmod deeper;\n";
    assert_eq!(Digest::default().changed(&digest_of(file)), these(&[0, 1], &[]));
    let gone: These = digest_of(file).changed(&Digest::default()).unwrap();
    assert_eq!(gone.new_names, BTreeSet::from(["Row", "deeper"].map(str::to_string)));
    assert_eq!(gone.function_names, BTreeSet::from(["all".to_string()]));
}

#[test]
fn a_name_reaches_what_is_made_of_it() {
    let with = |text: &str| users_of("PAD", &parse(text), text);
    assert_eq!(with("const PAD: f32 = 1.0; fn show() { draw(PAD) } use sizes::PAD; struct Sizes { PAD: f32 }"), []);
    assert_eq!(with("const WIDE: f32 = PAD * 2.0; use sizes::PAD as SPACE;"), [User::Value("WIDE".to_string()), User::Alias("SPACE".to_string())]);
    assert_eq!(with("impl Wide for Row { const WIDE: f32 = PAD; }"), [User::Value("WIDE".to_string())]);
    for a_static in ["static ALL: f32 = PAD;", "fn show() { static ALL: f32 = PAD; }"] {
        assert!(matches!(with(a_static).as_slice(), [User::Static(_)]), "{a_static}");
    }
    assert_eq!(with("fn show() { const WIDE: f32 = PAD; fn one() { PAD } }"), [User::Value("WIDE".to_string())]);
    for anything in ["struct Row { cells: [u8; PAD] }", "fn show() { struct Row { cells: [u8; PAD] } }", "fn row() -> [u8; PAD] { todo!() }", "static ALL: [u8; PAD] = todo!();", "macro_rules! pad { () => { PAD } }", "#[serde(default = \"PAD\")] struct Row;"] {
        assert_eq!(with(anything), [User::Anything], "{anything}");
    }
}

#[test]
fn a_type_reaches_its_other_names_and_constants() {
    let with = |text: &str| users_of_type("Row", &parse(text), text);
    assert_eq!(with("struct Row { a: u8 } struct Table { rows: Vec<Row> } impl Row { fn new() -> Row { Row { a: 1 } } } static ROWS: Vec<Row> = vec![]; thread_local! { static ROW: Row = Row::new(); }"), []);
    assert_eq!(with("type Line = Row; use table::Row as Other; const SIZE: usize = size_of::<Row>();"), [User::Alias("Line".to_string()), User::Alias("Other".to_string()), User::Value("SIZE".to_string())]);
    for anything in ["struct Bytes([u8; size_of::<Row>()]);", "macro_rules! row { () => { [u8; size_of::<Row>()] } }"] {
        assert_eq!(with(anything), [User::Anything], "{anything}");
    }
}

/// Red when each save of a page has all code made again, because the crate that
/// writes its numbers names the file.
#[test]
fn only_a_macro_can_take_a_file_in() {
    let can = |text: &str| names_file_in_macro(parse(text).syntax(), "words.txt");
    let plain = ["const FILE: &str = \"words.txt\"; #[derive(Clone)] struct Of(u8);", "fn at() -> Path { folder().join(\"words.txt\") }", "// include_str!(\"words.txt\")\nfn at() {}"];
    assert_eq!(plain.map(can), [false; 3]);
    let of_another = ["const FILE: &str = include_str!(\"license.txt\");", "fn at(file: &File) { assert_eq!(file.txt, \"a.b\") }"];
    assert_eq!(of_another.map(can), [false; 2]);
    let macros = ["const FILE: &str = include_str!(\"words.txt\");", "macro_rules! words { () => { include_str!(\"words.txt\") } }", "#[template(path = \"words.txt\")] struct Of(u8);", "#[page] const FILE: &str = \"words.txt\";"];
    assert_eq!(macros.map(can), [true; 4]);
    let put_together = ["const FILE: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/words\", \".txt\"));", "const FILE: &str = include_str!(concat!(\"in/wo\", r#\"rds.txt\"#));"];
    assert_eq!(put_together.map(can), [true; 2]);
}

#[test]
fn what_is_there_for_tests_becomes_blank() {
    let without = |text: &str| without(parse(text), &places_of_tests(&parse(text), text)).syntax().text().to_string();
    for whole in ["fn one() {}\n#[cfg(not(test))]\nfn two() {}\n", "fn one() { \"#[cfg(test)]\" }"] {
        assert_eq!(without(whole), whole);
    }
    let text: &str = "#[cfg(test)]\nuse a::B;\nimpl Row {\n    #[cfg(test)]\n    fn new() {}\n    fn one() {}\n}\nmod rows {\n    #[cfg(test)] mod tests { fn é() {} }\n}\nfn last() {}\n";
    let other: String = without(text);
    assert_eq!(other.split_whitespace().collect::<Vec<&str>>().join(" "), "impl Row { fn one() {} } mod rows { } fn last() {}");
    assert_eq!(["fn one", "}\nfn last"].map(|part| other.find(part)), ["fn one", "}\nfn last"].map(|part| text.find(part)));
}

#[test]
fn a_use_of_all_names_is_found_unless_a_macro_has_it() {
    let found = |text: &str| stars(|| parse(text), text);
    for (text, paths) in [
        ("use a::*;", &["::a"][..]),
        ("use a::{b, c::*};\nfn one() { use Kind::*; }", &["::a::c", "::Kind"]),
        ("use a::{self, *};", &["::a"]),
        ("// `use a::*`\nfn one(of: &mut u32) { *of = 2 * 3; words!(2 * 3, *of) }", &[]),
    ] {
        assert_eq!(found(text).as_deref(), Some(&paths.iter().map(|path| path.to_string()).collect::<Vec<String>>()[..]), "{text}");
    }
    let of_macro = |inside: &str| found(&format!("macro_rules! all {{\n    ($name:ident) => {{\n        {inside}\n    }};\n}}\n"));
    assert_eq!(["use a::*;", "use a::{b, *};", "use super::*;", "mod $name { use super::super::*; }"].map(of_macro), [None, None, None, None]);
    assert_eq!(of_macro("pub mod $name { use super::*; }"), Some(Vec::new()));
}
