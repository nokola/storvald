//! The tool Pick: the mouse points at the boxes of a page and presses none of
//! them, and a click goes to the line of the box it is on. A `.gogo` file's
//! preview has it (`preview_page`), and the program that runs live
//! (`live_pick`).
//!
//! Its button turns it on until it is turned off, and Ctrl as long as it is
//! held with the mouse over the page.

use turbodot::MarkLook;
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Epx, PointEpx};

/// How the box picked shows, and each box the caret's line makes: as gogo's
/// Godot plugin showed them (its `gogo_editor_panel.gd`, `RevealFlash`).
pub const PICKED: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0xF2]), thickness: Epx(3.0), tint: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0x29]) };
/// How the box under the mouse shows while Pick is on: a little lighter than
/// the one picked.
pub const UNDER_MOUSE: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0xE6]), thickness: Epx(2.0), tint: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0x21]) };

/// How long Ctrl is held before Pick is on for a person who types: the mouse
/// lies where it lay at their last letter. Any other time Pick is on at once.
///
/// Needed for the keys a person types with Ctrl while the mouse lies over the
/// page: an outline came and went at each Ctrl+Z.
const PICK_AFTER_CTRL_SECS: f32 = 0.2;

/// How far from the last click with Pick on a click still counts as a
/// click again at the same place: a hand that clicks over and over moves
/// the mouse a little.
const CLICK_AGAIN_EPX: Epx = Epx(4.0);

/// What has Pick on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Picking {
    #[default]
    Off,
    /// The Pick button: until it is turned off.
    ByButton,
    /// Ctrl, held with the mouse over the page: until it is let go or the
    /// mouse leaves.
    ByCtrl,
}

/// Whether Pick is on, and what the person did that turns it on and off.
#[derive(Debug, Default)]
pub struct PickTool {
    picking: Picking,
    /// The wheel zoomed the page with the Ctrl that is held still: until it is
    /// let go it turns no Pick on.
    is_ctrl_for_zoom: bool,
    /// While Ctrl is held over the page and Pick is not on yet: for how many
    /// seconds (`follow_ctrl`).
    ctrl_held: Option<f32>,
    /// Where the mouse was as the person typed last.
    mouse_at_typing: Option<PointEpx>,
    /// Where the last click with Pick on was: a click again there picks the next
    /// box under it.
    last_click: Option<PointEpx>,
}

impl PickTool {
    pub fn picking(&self) -> Picking {
        self.picking
    }

    pub fn is_on(&self) -> bool {
        self.picking != Picking::Off
    }

    /// Returns what had it on before.
    pub fn set(&mut self, picking: Picking) -> Picking {
        self.last_click = None;
        std::mem::replace(&mut self.picking, picking)
    }

    /// The person typed a letter, or pressed another key, with the mouse here.
    pub fn typed(&mut self, mouse_at: Option<PointEpx>) {
        self.mouse_at_typing = mouse_at;
    }

    /// The person zooms with the Ctrl that is held.
    pub fn ctrl_zooms(&mut self) {
        self.is_ctrl_for_zoom = true;
    }

    /// What Ctrl makes of the tool, `dt_sec` after the last frame: `ByCtrl` when
    /// it turns it on, `Off` when it turns it off again. `over_page`: where the
    /// mouse is, when it is over the page.
    ///
    /// Needed in each frame: the page has the mouse, and who has the tool hears
    /// nothing of it, nor of Ctrl alone. For a person who types it waits for
    /// `PICK_AFTER_CTRL_SECS`.
    pub fn follow_ctrl(&mut self, is_ctrl_held: bool, over_page: Option<PointEpx>, dt_sec: f32) -> Option<Picking> {
        if self.picking == Picking::ByButton {
            self.ctrl_held = None;
            return None;
        }
        self.is_ctrl_for_zoom &= is_ctrl_held;
        let Some(at) = over_page.filter(|_| is_ctrl_held && !self.is_ctrl_for_zoom) else {
            self.ctrl_held = None;
            return (self.picking == Picking::ByCtrl).then_some(Picking::Off);
        };
        if self.picking == Picking::ByCtrl {
            return None;
        }
        let secs: f32 = self.ctrl_held.map_or(0.0, |secs| secs + dt_sec);
        self.ctrl_held = Some(secs);
        if self.mouse_at_typing == Some(at) && secs < PICK_AFTER_CTRL_SECS {
            return None;
        }
        self.ctrl_held = None;
        Some(Picking::ByCtrl)
    }

    /// Whether the time Ctrl is held counts, for `Page::needs_frames`.
    pub fn counts_time(&self) -> bool {
        self.ctrl_held.is_some()
    }

    /// Notes a click at `at`. Returns whether it is one again at the place of the
    /// last one.
    pub fn clicks_again(&mut self, at: PointEpx) -> bool {
        self.last_click.replace(at).is_some_and(|last| last.distance_to(at) <= CLICK_AGAIN_EPX)
    }

    /// Another box is under the mouse now: a click at the same place is a first
    /// one.
    pub fn forget_click(&mut self) {
        self.last_click = None;
    }
}
