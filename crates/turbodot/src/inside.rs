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

pub use guest::{Guest, GuestPicture, GuestPlace};
pub use guest_box::GuestBox;

use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};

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

/// Another handle to `connection`, for another thread.
///
/// Needed in place of `TcpStream::try_clone`: on Windows a program that this
/// one starts then gets the handle too, and the other side does not hear that
/// the connection ended while that program runs.
fn second_handle(connection: &TcpStream) -> io::Result<TcpStream> {
    let second: TcpStream = connection.try_clone()?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
        // SAFETY: `second` keeps its handle open.
        unsafe { SetHandleInformation(second.as_raw_socket() as HANDLE, HANDLE_FLAG_INHERIT, 0) };
    }
    Ok(second)
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpListener;
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use super::*;

    /// Red when the other side waits for the end of a program that this one
    /// started, and that knows nothing of the connection.
    #[test]
    fn a_program_that_is_started_gets_no_handle_of_a_connection() {
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let connection: TcpStream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut other_side, _) = listener.accept().unwrap();
        let second: TcpStream = second_handle(&connection).unwrap();
        let mut sleeps: Command = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
        sleeps.args(if cfg!(windows) { &["-n", "30", "127.0.0.1"][..] } else { &["30"] }).stdout(Stdio::null());
        let mut started: Child = sleeps.spawn().unwrap();
        drop((connection, second));
        other_side.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let end: io::Result<usize> = other_side.read(&mut [0]);
        started.kill().unwrap();
        started.wait().unwrap();
        assert!(matches!(end, Ok(0)), "{end:?}");
    }

    #[test]
    fn an_address_comes_back_from_its_variable_and_its_word_is_new_each_time() {
        let address: Address = Address::new(4711);
        assert_eq!(Address::parse(&address.variable()), Some(address.clone()));
        assert_eq!(address.word.len(), 32);
        assert_ne!(Address::new(4711).word, address.word);
        assert_eq!((Address::parse("4711"), Address::parse("port:word")), (None, None));
    }
}
