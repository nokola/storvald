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

/// As TurboDot holds a page: in a type of its own, which nobody can tell from
/// outside.
struct Around<A> {
    app: A,
    others: Vec<A>,
}

trait Shown {
    fn frame(&mut self);
    fn app(&mut self) -> *mut u8;
}

impl<A: App> Shown for Around<A> {
    fn frame(&mut self) {
        self.others.clear();
        self.app.frame();
    }

    fn app(&mut self) -> *mut u8 {
        (&raw mut self.app).cast()
    }
}

struct Held {
    name: &'static str,
    /// Of the program's value, and of what is around it.
    layouts: [Layout; 2],
    shown: Box<dyn Shown>,
    /// Takes a `Box` of the program's value.
    around: unsafe fn(*mut u8) -> Box<dyn Shown>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

pub fn run() -> ! {
    std::process::exit(rinko_player::connect().expect("Rinko starts this program").serve())
}

pub fn start<A: App>(app: A) {
    unsafe fn around<A: App>(app: *mut u8) -> Box<dyn Shown> {
        Box::new(Around { app: *unsafe { Box::from_raw(app.cast::<A>()) }, others: Vec::new() })
    }
    start_held(Held { name: std::any::type_name::<A>(), layouts: [Layout::new::<A>(), Layout::new::<Around<A>>()], shown: Box::new(Around { app, others: Vec::new() }), around: around::<A> });
}

fn start_held(held: Held) {
    HELD.set(Some(held));
    let player = rinko_player::connect().expect("Rinko starts this program");
    player.on_waiting(|| {});
    while !player.apply_waiting().shall_quit {
        let shown: *mut dyn Shown = HELD.with_borrow_mut(|held| &raw mut *held.as_mut().unwrap().shown);
        unsafe { (*shown).frame() };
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
        let [app, whole] = held.layouts;
        if app != old {
            return false;
        }
        let value: *mut u8 = convert(held.shown.app());
        let shown = std::mem::replace(&mut held.shown, unsafe { (held.around)(value) });
        held.layouts = [new, Layout::for_value(&*held.shown)];
        // What was in it is in the new one.
        unsafe { dealloc(Box::into_raw(shown).cast(), whole) };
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
