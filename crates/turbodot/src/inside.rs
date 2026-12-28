//! A program inside another one's window, as one of its boxes, while it
//! stays a process of its own (`Guest`, `GuestBox`).
//!
//! Needed by a program that shows other programs, as an editor shows the app
//! that is being written: a crash or a hang of the app ends the app alone,
//! and the app is any TurboDot program, with no change to its code.
//!
//! ```text
//!   outer program                          the program inside, a guest
//!   Guest (guest.rs)    --- TCP, JSON -->  Outer (outer.rs), for Loop
//!     size, mouse, keys, close               draws each frame into a picture
//!                       <-- TCP, JSON ---    of `pictures.rs`, says so
//!   GuestBox (guest_box.rs)
//!     shows the picture in a page's box
//! ```
//!
//! - The outer program starts the guest with the variable `VARIABLE` set. A
//!   guest that finds it opens no window (`Outer::find`).
//! - The command that is started may be another program that starts the guest,
//!   ends it and starts it again (a tool that builds it): each one that
//!   connects takes the place of the one before (`guest_link.rs`).
//! - Three textures both programs have open, on Windows with Direct3D 12
//!   (`textures_d3d12.rs`). Everywhere else the guest reads its picture back
//!   and hands it over in memory both programs see (`memory.rs`).
//! - A guest's first pictures are its CPU's, through that memory: its GPU takes
//!   half a second to start.
//! - The guest draws when something moves in it or something was sent to it,
//!   and not again before the outer program showed that picture: so it keeps
//!   the outer window's pace.
// An Android app is inside no other program.
#![cfg_attr(target_os = "android", allow(dead_code))]

pub(crate) mod guest;
pub(crate) mod guest_box;
mod guest_link;
mod memory;
pub(crate) mod message;
pub(crate) mod outer;
mod pictures;
mod process;
#[cfg(windows)]
mod textures_d3d12;

pub use guest::{AnotherVersion, Guest, GuestEnd, GuestPicture, GuestPlace};
pub use guest_box::GuestBox;

use std::hash::{BuildHasher, RandomState};
use std::net::{Ipv4Addr, SocketAddrV4};

/// The environment variable that tells a program it is started inside another
/// one: `<port>:<word>`. It connects to that port of this PC and says the
/// word.
pub const VARIABLE: &str = "TURBODOT_INSIDE";

/// Where a guest finds the program it runs inside, and what it says there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Address {
    port: u16,
    /// Known to the outer program and the guest alone, so that no other
    /// program of the PC can take the guest's place.
    word: String,
}

impl Address {
    /// One with a word nobody can guess.
    fn new(port: u16) -> Address {
        // The standard library seeds each of these from the OS.
        let random = || RandomState::new().hash_one(port);
        Address { port, word: format!("{:016x}{:016x}", random(), random()) }
    }

    /// What `VARIABLE` holds, read back.
    fn parse(variable: &str) -> Option<Address> {
        let (port, word) = variable.split_once(':')?;
        Some(Address { port: port.parse().ok()?, word: word.to_string() })
    }

    fn variable(&self) -> String {
        format!("{}:{}", self.port, self.word)
    }

    fn socket(&self) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_comes_back_from_its_variable_and_its_word_is_new_each_time() {
        let address: Address = Address::new(4711);
        assert_eq!(Address::parse(&address.variable()), Some(address.clone()));
        assert_eq!(address.word.len(), 32);
        assert_ne!(Address::new(4711).word, address.word);
        assert_eq!((Address::parse("4711"), Address::parse("port:word")), (None, None));
    }
}
