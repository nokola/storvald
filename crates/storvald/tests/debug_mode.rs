//! F12: debug mode, which shows what Storvald repaints.

use crate::guests::{open_and_keep, two_projects};
use crate::place;

use place::*;
use storvald::AppState;
use turbodot::gogo::{Key, Mods};
use turbodot::prelude::Epx;
use turbodot::{DebugPainting, Program};

/// Whether repaints flash, and whether the line that says so shows.
fn debug_mode(program: &Program<AppState>) -> (bool, bool) {
    (program.debug_painting().flash_repaints, program.ui().layout().expect("laid out").rect(SHELL.debug_mode).h > Epx::ZERO)
}

/// F12 turns debug mode on and off in a project, with the line that says how to
/// leave it. In a `.gogo` file F12 stays the key that goes to where a name is
/// written.
///
/// Red when F12 does nothing, when the line stays, or when a look at a name in
/// a file has the whole window flash.
#[test]
fn f12_turns_debug_mode_on_and_off() {
    let (_place, _rover, mut program) = two_projects("debug_mode", &[("page.gogo", "View page { }\n")]);
    assert_eq!(debug_mode(&program), (false, false));
    for is_on in [true, false] {
        program.key(Key::F(12), Mods::NONE);
        frames(&mut program);
        assert_eq!(debug_mode(&program), (is_on, is_on));
    }
    assert_eq!(program.debug_painting(), DebugPainting::default());

    open_and_keep(&mut program, "page.gogo");
    program.key(Key::F(12), Mods::NONE);
    frames(&mut program);
    assert_eq!(debug_mode(&program), (false, false), "the file has the key");
}
