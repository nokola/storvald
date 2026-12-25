#![doc = include_str!("../README.md")]
//!
//! # The library
//!
//! - `session` runs a project live, `testing` its tests. Each says what happens,
//!   and can be told things meanwhile, such as an editor's text of a file.
//! - `ask` asks the program that runs live in a folder.
//! - `program` is `rinko` itself, with its command line.
//!
//! What this page doesn't list is for Rinko's own tests, and changes at any time.
//!
//! # Inside
//!
//! The way of an edit, from the file to the running program:
//!
//! 1. `session` (`rinko run`) or `testing` (`rinko test`) hears of a saved
//!    file.
//! 2. `project` reads it with rust-analyzer's crates, and finds the functions
//!    that changed.
//! 3. `build` writes each of them as plain `steps`.
//! 4. `shorten` copies small functions into those that call them, and leaves
//!    out steps that nothing needs.
//! 5. `code` makes machine code of the steps.
//! 6. `player` sends the code to the running program, where the crate
//!    `rinko-player` takes it in.
//!
//! `world` knows the project's types: `shorten` and `code` ask it how one lies
//! in memory, and which function a call means.
//!
//! The running program is the player. It holds every crate the project uses but
//! does not own: `player_build` has rustc build it, and `symbols` finds the
//! compiled functions in it.

pub mod ask;
mod at_work;
#[doc(hidden)]
pub mod build;
#[doc(hidden)]
pub mod build_folder;
mod cargo_settings;
mod children;
#[doc(hidden)]
pub mod code;
mod layouts;
pub mod memory;
#[doc(hidden)]
pub mod player;
#[doc(hidden)]
pub mod player_build;
mod player_source;
pub mod program;
#[doc(hidden)]
pub mod project;
mod quiet;
#[doc(hidden)]
pub mod refusal;
pub mod session;
#[doc(hidden)]
pub mod shorten;
mod shown;
#[doc(hidden)]
pub mod steps;
#[doc(hidden)]
pub mod symbols;
pub mod testing;
mod thread_addresses;
mod tools;
mod watch;
#[doc(hidden)]
pub mod world;
mod written;

pub use project::Options;
