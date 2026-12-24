//! A change going in: what is done around it, and the project's values the
//! program holds, for a struct whose fields changed.

use std::alloc::Layout;
use std::cell::RefCell;

use rinko_player::Applied;
use rinko_player::message::Panic;

use super::code_state::{is_code_lost, let_code_run, panic_of, stop_for_good};
use super::{LiveApp, outside_the_window};
use crate::Program;
use crate::page::PageAround;
use crate::pages::PageId;
use crate::panic::catch_panic;

/// A value of the project's that the program holds itself: its state, or a
/// page's struct. All of it is from before the change, or from the last
/// `convert`: with new code in place, the tables say the new sizes, and the
/// values still have the old ones.
pub(crate) struct HeldValue {
    /// The name of its type (`std::any::type_name`): `game::GamePage`. A copy:
    /// the change can free the text the old code had.
    pub(crate) type_name: String,
    pub(crate) address: *mut u8,
    pub(crate) layout: Layout,
    pub(crate) place: Place,
}

/// Where the program holds a value.
#[derive(Clone, Copy)]
pub(crate) enum Place {
    /// In a box of its own.
    State,
    /// In the box of a page object, beside the page's table of handlers.
    Page { id: PageId, object_layout: Layout, around: PageAround<LiveApp> },
}

/// What `convert` works on.
struct Change {
    program: *mut Program<LiveApp>,
    values: Vec<HeldValue>,
    /// Why a value could not be converted, which is gone now.
    lost: Option<Panic>,
}

thread_local! {
    /// `None` but while a change goes in.
    static CHANGE: RefCell<Option<Change>> = const { RefCell::new(None) };
}

/// Makes a `New` of each value of the type `name` that the program holds
/// itself, its state or the struct of a page, and puts it in the old one's
/// place. A page goes on as it was, with its texts, its scroll and its place
/// among the pages.
///
/// Needed for a struct whose fields changed: with its new code in place, that
/// code can't read the old value. A value inside another one, an `Enemy` in a
/// `Vec` of the state, is for the `convert` of the outer struct.
///
/// `name`: the type's name (`std::any::type_name`), `game::GamePage`.
///
/// ```ignore
/// mod old {
///     pub struct GamePage { pub score: u32 }
/// }
/// fn convert(old: old::GamePage) -> GamePage {
///     GamePage { score: old.score, lives: Default::default() }
/// }
/// // SAFETY: `old::GamePage` is the struct as it was.
/// let has_all: bool = unsafe { turbodot::live::convert("game::GamePage", convert) };
/// ```
///
/// WARNING: call it on the program's thread, after the new code is in place and
/// before `rinko_player::Player::apply_waiting` returns: the next call into the
/// project reads the values. At any other time it does nothing.
///
/// Returns false when `convert` panicked, or `Old` is not laid out as the type
/// was. The old value is gone then, and there is no new one: the picture stays,
/// a box over it says why, and no code of the project's is called any more,
/// after a later change neither. The program must be started again.
///
/// # Safety
///
/// `Old` has the fields of the type `name` as they were before the change, in
/// the same places. `New` is that type now.
pub unsafe fn convert<Old: 'static, New: 'static>(name: &str, convert: fn(Old) -> New) -> bool {
    convert_held(name, [Layout::new::<Old>(), Layout::new::<New>()], &mut |old| {
        // SAFETY: `convert_held` gives the address of a value of the type
        // `name`, an `Old` by the caller's word, and does not read it again.
        let old: Old = unsafe { old.cast::<Old>().read() };
        Box::into_raw(Box::new(convert(old))).cast()
    })
}

/// `convert`, in compiled code. `convert`: takes the value out of the address it
/// gets, and returns a `Box` of the new one.
///
/// The new values are in the list again: two saves can go in at once, and the
/// second one converts what the first one made.
fn convert_held(name: &str, [old_layout, new_layout]: [Layout; 2], convert: &mut dyn FnMut(*mut u8) -> *mut u8) -> bool {
    let Some((program, values)) = take_values(name) else { return !is_a_value_lost() };
    for mut value in values {
        if value.layout != old_layout {
            lose(Panic { message: format!("What a `{name}` held could not be kept: it is {:?} in memory, and its old fields make {old_layout:?}", value.layout), ..Panic::default() });
            return false;
        }
        match catch_panic(|| convert(value.address)) {
            // SAFETY: `take_change` has the program to itself, and does not
            // touch it while the change goes in. The new value is in a box of
            // its own, and the old one was taken out.
            Ok(new) => unsafe { (*program).put_value(&mut value, new, new_layout) },
            Err(said) => {
                lose(panic_of(&*said));
                return false;
            }
        }
        CHANGE.with_borrow_mut(|change| {
            if let Some(change) = change {
                change.values.push(value);
            }
        });
    }
    true
}

/// Takes the values of the type `name` out of the change's list. `None`: no
/// change goes in, or it lost a value.
fn take_values(name: &str) -> Option<(*mut Program<LiveApp>, Vec<HeldValue>)> {
    CHANGE.with_borrow_mut(|change| {
        let change: &mut Change = change.as_mut().filter(|change| change.lost.is_none())?;
        Some((change.program, change.values.extract_if(.., |value| value.type_name == name).collect()))
    })
}

fn is_a_value_lost() -> bool {
    CHANGE.with_borrow(|change| change.as_ref().is_some_and(|change| change.lost.is_some()))
}

fn lose(why: Panic) {
    CHANGE.with_borrow_mut(|change| {
        if let Some(change) = change {
            change.lost = Some(why);
        }
    });
}

/// Has `apply` put a waiting change in, and the program go on with it.
///
/// WARNING: between two frames only, when no function of the project runs.
///
/// Returns true when Rinko asks the program to end.
pub(super) fn take_change(program: &mut Program<LiveApp>, apply: impl FnOnce() -> Applied) -> bool {
    if is_code_lost() {
        return outside_the_window(apply).shall_quit;
    }
    program.before_change();
    let built_before = program.built_pages();
    let values: Vec<HeldValue> = program.held_values();
    CHANGE.set(Some(Change { program: &raw mut *program, values, lost: None }));
    let applied: Applied = outside_the_window(apply);
    if let Some(why) = CHANGE.take().and_then(|change| change.lost) {
        log::warn!("TURBODOT_LIVE a value is lost: {}", why.message);
        program.forget_pages();
        stop_for_good(why);
        return applied.shall_quit;
    }
    if applied.has_new_code {
        let_code_run();
        log::info!("TURBODOT_LIVE new code is in place");
    }
    program.after_change(applied.has_new_code, &built_before);
    applied.shall_quit
}

/// Works on the values of the change that goes in, as Rinko's own part of it
/// does.
#[cfg(test)]
pub(super) fn with_held_values(work: impl FnOnce(&mut [HeldValue])) {
    CHANGE.with_borrow_mut(|change| work(&mut change.as_mut().expect("a change goes in").values));
}
