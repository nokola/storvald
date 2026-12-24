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
//! let player = rinko_player::connect().expect("Rinko starts this program");
//! std::process::exit(player.serve());
//! ```

mod calls;
mod cleanup;
pub mod compiled;
mod connection;
pub mod encode;
pub mod helpers;
mod links;
mod loader;
mod memory;
pub mod message;
mod panics;
mod regions;
mod slots;
mod stop;
#[cfg(all(test, target_arch = "x86_64"))]
mod test_code;
mod threads;
mod unwind;

pub use connection::{Applied, Player, connect};
pub use panics::last_panic;
