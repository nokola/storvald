//! Functions that a program declares in an `extern` block and no library here
//! has: a stand-in takes the place of each, and panics with its name.
//!
//! Needed because one such name must not keep the whole program from starting.
//! rustc's linker does not ask for a function that nobody calls. Rinko can't
//! know which ones that is.

use std::sync::{Mutex, PoisonError};

use crate::libraries;

/// A panic goes on through the live function that calls it.
type StandIn = extern "C-unwind" fn() -> !;

macro_rules! row {
    ($row:literal) => {
        [
            stand_in::<$row, 0>,
            stand_in::<$row, 1>,
            stand_in::<$row, 2>,
            stand_in::<$row, 3>,
            stand_in::<$row, 4>,
            stand_in::<$row, 5>,
            stand_in::<$row, 6>,
            stand_in::<$row, 7>,
        ]
    };
}

/// One for each name, for all that a program has.
const STAND_INS: [[StandIn; 8]; 16] = [row!(0), row!(1), row!(2), row!(3), row!(4), row!(5), row!(6), row!(7), row!(8), row!(9), row!(10), row!(11), row!(12), row!(13), row!(14), row!(15)];

/// The names that have a stand-in, in the order of `STAND_INS`.
static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The address of the function that stands in for `name`. `None`: all of them
/// are taken.
pub fn stand_in_for(name: &str) -> Option<usize> {
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let known: Option<usize> = names.iter().position(|one| one == name);
    let at: usize = known.unwrap_or(names.len());
    let address: usize = *STAND_INS.as_flattened().get(at)? as usize;
    if known.is_none() {
        names.push(name.to_owned());
    }
    Some(address)
}

/// What there is to say about a function that is not there.
pub fn text(name: &str) -> String {
    format!("there is no function in the system's libraries `{name}`")
}

/// Whoever calls it hands it arguments. It never looks at them.
extern "C-unwind" fn stand_in<const ROW: usize, const PLACE: usize>() -> ! {
    let name: String = NAMES.lock().unwrap_or_else(PoisonError::into_inner)[ROW * STAND_INS[0].len() + PLACE].clone();
    panic!("{}{}", text(&name), libraries::why_missing())
}

/// Whether a panic at this place in the source is a stand-in's.
pub fn is_own_file(file: &str) -> bool {
    file == file!()
}
