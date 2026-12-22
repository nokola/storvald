//! The switch of `ui/on_off_switch.gogo`: "On" at the left, "Off" at the
//! right.

use turbodot::prelude::*;

use crate::ui::OnOffSwitchNames;

/// Turns `switch` on or off, as code does; a press of the person tells the
/// page with `turned_off`.
///
/// Needed so no page has to know that "On" is the switch's side of 0.
pub fn turn(ui: &mut PageUi, switch: &OnOffSwitchNames, is_on: bool) {
    ui.set_value(switch.root, if is_on { 0.0 } else { 1.0 });
    ui.set_checked(switch.root, !is_on);
}

/// Whether `switch` stands on "On", or slides there.
pub fn is_on(ui: &PageUi, switch: &OnOffSwitchNames) -> bool {
    !ui.is_checked(switch.root)
}
