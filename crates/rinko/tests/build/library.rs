//! The code of a crate from crates.io, which rustc has compiled.

use hir::Crate;
use rinko::build::build;

use super::project::{folder_of, manifest, package, write_all};
use super::source::{bodies, load};

/// rust-analyzer finds something wrong in a `right_…` too, but nothing that makes
/// other code of it. Such code is in `std` alone: Rust does not take it from others.
const SOURCE: &str = r#"
macro_rules! is_small { ($to:ident) => { 1 as $to < 2 } }
macro_rules! quiet { () => {{ #![allow(unused)] 3 }} }

pub fn wrong_type() -> u8 { "text" }
pub fn wrong_macro() -> bool { is_small!(u8) }
pub fn wrong_line() { stop!(); }
pub fn right_macro() -> u8 { let all: u8 = quiet!(); all }
pub fn right_size<T: ?Sized>(of: &T) { take(of) }
fn take<T: std::marker::MetaSized>(_: &T) {}
"#;

const WRONG: [(&str, &str); 3] = [
    ("wrong_type", "rust-analyzer reads this wrong: a type error, other, line 5"),
    ("wrong_macro", "rust-analyzer reads this wrong: a type error, other, line 6"),
    ("wrong_line", "rust-analyzer reads this wrong: unresolved macro `stop!`, other, line 7"),
];

#[test]
fn a_library_that_rust_analyzer_reads_wrong_is_refused() {
    let folder = folder_of("reads-wrong");
    let files: [(&str, &str); 6] = [
        // For cargo a crate of this folder comes from crates.io.
        (".cargo/config.toml", "[source.crates-io]\nreplace-with = \"here\"\n[source.here]\ndirectory = \"crates\"\n"),
        ("Cargo.toml", &manifest("reads-wrong", "other = \"0.1\"")),
        ("src/lib.rs", ""),
        ("crates/other/Cargo.toml", &package("other")),
        ("crates/other/.cargo-checksum.json", "{\"files\":{}}"),
        ("crates/other/src/lib.rs", SOURCE),
    ];
    write_all(&folder, &files);
    let (db, _files) = load(&folder, None, None);
    hir::attach_db(&db, || {
        let krate: Crate = Crate::all(&db).into_iter().find(|krate| krate.display_name(&db).is_some_and(|name| name.to_string() == "other")).unwrap();
        for body in bodies(&db, krate) {
            let built = build(&db, body.key);
            let fault: Option<String> = built.err().map(|why| why.fault.unwrap_or(why.what));
            let expected: Option<&str> = WRONG.iter().find(|(name, _)| *name == body.name).map(|(_, fault)| *fault);
            assert_eq!(fault.as_deref(), expected, "{}", body.name);
        }
    });
}
