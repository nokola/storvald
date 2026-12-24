//! With which bits a type says "nothing here": live code reads the `None` that
//! compiled code wrote, and the other way around.

use std::borrow::Cow;
use std::cell::Cell;
use std::mem::{MaybeUninit, size_of};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::num::NonZeroI16;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy)] enum Plain { A, B }
enum Small { A(u8), B(u8) }
enum Middle { A(u16), B(u16) }
enum Large { A(u64), B(u64) }
enum Lists { A(Vec<u8>), B(Vec<u16>) }
enum Boxes { A(Box<u8>), B(Box<u16>) }
enum ListOrNumber { A(Vec<u8>), B(u64) }
enum Four { A(Vec<u8>), B(Vec<u8>), C(Vec<u8>), D }
enum Far { A = 0, B = 200 }
enum Around { A = -5, B = 5 }
enum Three { A = 1, B = 2, C = 100 }
enum High { A = 250, B = 255, C = 0 }
#[repr(u16)] enum InTwo { A = 7, B = 60000 }
#[repr(i32)] enum InFour { A(u8) = -1, B(u8) = 1 }
#[repr(C)] enum LikeC { A, B }
struct Two { one: Vec<u8>, other: Vec<u8> }
struct Flags { one: bool, wide: u32, other: bool }

/// Prints the bytes of a value that was put on zeros. `count`: how many mean
/// something in every compiler run.
fn show<T>(name: &str, value: T, count: usize) {
    let mut place: MaybeUninit<T> = MaybeUninit::zeroed();
    place.write(value);
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(place.as_ptr().cast(), count) };
    println!("{name}: {} bytes, {bytes:x?}", size_of::<T>());
}

fn none<T>(name: &str, count: usize) {
    show::<Option<T>>(name, None, count);
}

fn main() {
    none::<Plain>("Plain", 1);
    none::<Small>("Small", 1);
    none::<Middle>("Middle", 2);
    none::<Large>("Large", 8);
    none::<Lists>("Lists", 8);
    none::<Boxes>("Boxes", 8);
    none::<ListOrNumber>("ListOrNumber", 8);
    none::<Four>("Four", 8);
    none::<Far>("Far", 1);
    none::<Around>("Around", 1);
    none::<Three>("Three", 1);
    none::<High>("High", 1);
    none::<InTwo>("InTwo", 2);
    none::<InFour>("InFour", 4);
    none::<LikeC>("LikeC", 4);
    none::<Two>("Two", 8);
    none::<bool>("bool", 1);
    none::<char>("char", 4);
    none::<&str>("&str", 8);
    none::<NonZeroI16>("NonZeroI16", 2);
    none::<NonNull<u8>>("NonNull", 8);
    none::<Rc<u8>>("Rc", 8);
    none::<Cell<bool>>("Cell", 1);
    none::<fn()>("fn", 8);
    none::<Box<dyn Fn()>>("Box<dyn Fn>", 8);
    none::<Cow<str>>("Cow", 8);
    none::<IpAddr>("IpAddr", 1);
    none::<SocketAddr>("SocketAddr", 2);
    none::<Duration>("Duration", 0);
    none::<SystemTime>("SystemTime", 0);
    none::<std::io::Error>("io::Error", 8);
    none::<std::env::VarError>("VarError", 8);
    none::<Option<Large>>("Option<Large>", 8);
    none::<Option<Option<Lists>>>("Option<Option<Lists>>", 8);
    none::<Option<Option<bool>>>("Option<Option<bool>>", 1);
    none::<Result<Large, Plain>>("Result<Large, Plain>", 8);
    show::<Option<Flags>>("Flags", None, size_of::<Flags>().min(0));
    show::<Result<Large, Plain>>("Err(B)", Err(Plain::B), 9);
    show::<Result<Large, Plain>>("Ok(B)", Ok(Large::B(5)), 16);
    show("Far::B", Far::B, 1);
    show("Around::A", Around::A, 1);
    show("High::C", High::C, 1);
    show("Some(High::B)", Some(High::B), 1);
    show("InFour::B", InFour::B(9), 5);

    // These come from compiled code.
    let mut found = "127.0.0.1:80".to_socket_addrs().unwrap();
    println!("{:?} {:?}", found.next(), found.next());
    println!("{:?}", std::env::var("RINKO_NOBODY_SETS_THIS"));
    println!("{:?}", "::1".parse::<IpAddr>().ok().map(|it| it.is_ipv6()));
}
