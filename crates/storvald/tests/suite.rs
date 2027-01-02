//! Every test file of this crate that needs no test program of its own,
//! as one test program: each file is a module here.
//!
//! Needed because cargo builds a test program for each file it finds in
//! `tests/`: after a change in the crate each one was linked again, with all
//! of Storvald in it. One program links once and starts once.
//!
//! A new test file gets a `mod` line here, and takes what it shares with the
//! others by `use crate::place;`. The files that stay programs of their own are
//! the `[[test]]` entries of `Cargo.toml`, which says why for each.
//! `every_test_file_is_built` fails for a file that is in neither list: cargo
//! finds no test file by itself any more (`autotests = false`), so a file in
//! neither list would never run.
//!
//! One file's tests: `cargo test -p storvald --test suite chat::`.

mod agent_copies;
mod changelog;
mod chat;
mod chat_steps;
mod claude_anims;
mod command;
mod command_effects;
mod create;
mod debug_mode;
mod dragged_rows;
mod error_catalog_copy;
mod examples;
mod file_menu;
mod gogo_docs_copy;
mod find_in_files;
mod go_to;
mod guests;
mod home;
mod keeper;
mod look;
mod needed;
mod new_project;
mod new_tab_buttons;
mod offer;
mod page_commands;
mod pages;
mod place;
mod project;
mod sessions;
mod shell;
mod templates;
mod terminal;
mod typing;
mod zoom;

/// Every `.rs` file in `tests/` is a module of this program or a test
/// program of its own in `Cargo.toml`.
///
/// Needed because a test file in neither place is never built, and its
/// tests pass by never running.
#[test]
fn every_test_file_is_built() {
    let folder: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    let manifest: String = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).expect("Cargo.toml is read");
    let suite: &str = include_str!("suite.rs");
    let mut missing: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(folder).expect("tests/ is read") {
        let file: String = entry.expect("an entry of tests/").file_name().to_string_lossy().into_owned();
        let Some(name) = file.strip_suffix(".rs") else { continue };
        let is_module: bool = suite.lines().any(|line| line == format!("mod {name};"));
        let is_program: bool = manifest.lines().any(|line| line == format!("name = \"{name}\""));
        if !is_module && !is_program {
            missing.push(file);
        }
    }
    assert!(missing.is_empty(), "test files that no test program builds: {missing:?} - add `mod <name>;` to tests/suite.rs, or a `[[test]]` entry to Cargo.toml");
}
