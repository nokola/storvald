//! Runs a Rust project as you save it.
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
pub mod build;
pub mod build_folder;
mod cargo_settings;
pub mod children;
pub mod code;
mod layouts;
pub mod memory;
pub mod player;
pub mod player_build;
mod player_source;
pub mod program;
pub mod project;
mod quiet;
pub mod refusal;
pub mod session;
pub mod shorten;
mod shown;
pub mod steps;
pub mod symbols;
pub mod testing;
mod thread_addresses;
mod tools;
mod watch;
pub mod world;
mod written;
