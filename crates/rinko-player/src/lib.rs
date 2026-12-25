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
//! A library with a window names in its `Cargo.toml` what Rinko calls, as
//! `turbodot` does:
//!
//! ```toml
//! [package.metadata.rinko]
//! run = "live::run"          # the running program's `main`
//! features = ["live"]        # on in a program that runs live
//! convert = "live::convert"  # puts a changed struct's new values in place
//! ```
//!
//! `Player::take_texts` gives it what is typed in a file that is no Rust, such as
//! a page it reads itself. To answer `rinko ask`, it takes the words that Rinko
//! doesn't know itself from `Player::take_asked`, and gives the answer to
//! `Player::answer`, in the same frame or a later one.
//!
//! What a library calls is here at the root: `connect`, `run_alone`, `Player`,
//! `Applied`, `Asked`, `FileText`, `last_panic` and `Panic`. All of it stays as
//! it is, because Rinko puts the crate it brings along in the place of the
//! project's: a library made years ago runs with the newest one. The modules are
//! for Rinko, and change with it.

pub mod allocator;
pub mod alone;
mod calls;
mod chosen;
mod cleanup;
pub mod compiled;
mod connection;
pub mod encode;
pub mod handles;
pub mod helpers;
pub mod libraries;
mod links;
mod loader;
mod memory;
pub mod message;
mod missing;
pub mod name;
mod own_start;
mod panics;
pub mod part;
mod regions;
mod slots;
#[cfg(any(feature = "source", test))]
mod source;
mod stop;
#[cfg(all(test, target_arch = "x86_64"))]
mod test_code;
mod threads;
mod too_late;
mod turn;
mod unwind;

pub use alone::run_alone;
pub use connection::{Applied, Player, connect};
pub use message::{Asked, FileText, Panic};
pub use panics::last_panic;
#[cfg(feature = "source")]
pub use source::SOURCE;
