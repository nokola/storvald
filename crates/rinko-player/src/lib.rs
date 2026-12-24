//! The half of Rinko inside the running program.
//!
//! Rinko reads a Rust project and makes machine code of it (the crate `rinko`,
//! in a process of its own). This crate takes the code in, puts it in the
//! place of what ran before, and keeps the program going when it panics.
//!
//! It knows nothing about the program it is in. A program with a window tells
//! it when a change may go in (`Player::apply_waiting`), so that nothing
//! changes in the middle of a frame. Any other lets it run everything:
//!
//! ```no_run
//! let code = match rinko_player::connect() {
//!     Some(player) => player.serve(),
//!     None => rinko_player::run_alone().expect("Rinko starts this program"),
//! };
//! std::process::exit(code);
//! ```
//!
//! What a library calls is here at the root: `connect`, `run_alone`, `Player`,
//! `Applied`, `Asked`, `FileText`, `last_panic` and `Panic`. All of it stays as it is, because Rinko
//! puts the crate it brings along in the place of the project's: a library made
//! years ago runs with the newest one. The modules are for Rinko, and change
//! with it.

pub mod allocator;
pub mod alone;
mod calls;
mod chosen;
mod cleanup;
pub mod compiled;
mod connection;
pub mod encode;
pub mod helpers;
mod links;
mod loader;
mod memory;
pub mod message;
mod missing;
mod own_start;
mod panics;
mod regions;
mod slots;
mod stop;
#[cfg(all(test, target_arch = "x86_64"))]
mod test_code;
mod threads;
mod unwind;

pub use alone::run_alone;
pub use connection::{Applied, Player, connect};
pub use message::{Asked, FileText, Panic};
pub use panics::last_panic;
