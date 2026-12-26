//! What stands for TurboDot in a program with a window.

use std::path::Path;

use super::{folder_of, manifest, write_all};

/// A crate that runs a program frame by frame, as one with a window does, and
/// holds its one value.
const WINDOW: &str = r#"
pub mod memory;

use std::alloc::{Layout, dealloc};
use std::cell::RefCell;

pub trait App: 'static {
    fn frame(&mut self);
}

struct Held {
    name: &'static str,
    layout: Layout,
    value: *mut u8,
    frame: fn(*mut u8),
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

pub fn run() -> ! {
    std::process::exit(rinko_player::connect().expect("Rinko starts this program").serve())
}

pub fn start<A: App>(app: A) {
    fn frame<A: App>(value: *mut u8) {
        unsafe { (*value.cast::<A>()).frame() }
    }
    start_held(Held { name: std::any::type_name::<A>(), layout: Layout::new::<A>(), value: Box::into_raw(Box::new(app)).cast(), frame: frame::<A> });
}

fn start_held(held: Held) {
    HELD.set(Some(held));
    let player = rinko_player::connect().expect("Rinko starts this program");
    player.on_waiting(|| {});
    while !player.apply_waiting().shall_quit {
        let (value, frame) = HELD.with_borrow(|held| held.as_ref().map(|held| (held.value, held.frame)).unwrap());
        frame(value);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// # Safety
///
/// `Old` is the type `name` as it was.
pub unsafe fn convert<Old: 'static, New: 'static>(name: &str, convert: fn(Old) -> New) -> bool {
    convert_held(name, Layout::new::<Old>(), Layout::new::<New>(), &mut |old| Box::into_raw(Box::new(convert(unsafe { old.cast::<Old>().read() }))).cast())
}

fn convert_held(name: &str, old: Layout, new: Layout, convert: &mut dyn FnMut(*mut u8) -> *mut u8) -> bool {
    HELD.with_borrow_mut(|held| {
        let Some(held) = held.as_mut().filter(|held| held.name == name) else { return true };
        if held.layout != old {
            return false;
        }
        let value: *mut u8 = convert(held.value);
        if old.size() > 0 {
            unsafe { dealloc(held.value, old) };
        }
        (held.value, held.layout) = (value, new);
        true
    })
}
"#;

/// The line for the `Cargo.toml` of a program with a window. Writes the crate too.
pub fn with_window() -> String {
    with_window_in("live-window")
}

/// The same with the crate in `folder_of(name)`, for a test that changes it.
pub fn with_window_in(name: &str) -> String {
    let player: String = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rinko-player").display().to_string();
    let window: String = manifest("window", &format!("rinko-player = {{ path = '{player}' }}\n\n[package.metadata.rinko]\nrun = \"run\"\nconvert = \"convert\"\n"));
    write_all(&folder_of(name), &[("Cargo.toml", &window), ("src/lib.rs", WINDOW), ("src/memory.rs", include_str!("../live/memory.rs"))]);
    format!("window = {{ path = \"../{name}\" }}\n")
}
