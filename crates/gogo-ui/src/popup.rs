//! `Popup`: what a control opens beside itself, a menu or a strip of
//! choices.
//!
//! The file writes a Popup inside the node it belongs to. gogo draws it
//! above the whole page, sizes it by what it holds, places it against
//! that node's rectangle and keeps it inside the page. It shows and
//! hides with `visibility=`, like any node.
//!
//! How, with what the engine already has:
//!
//! - **Above the page.** A resolve seats every Popup under the page's
//!   root, after the root's own children (`runtime::settle_seats`), as a
//!   `when` seats a node in a `seat`. So layout, drawing and the search
//!   for the node under a finger meet it last among the root's children:
//!   drawn last, asked first, cut and turned by no node between it and
//!   the root.
//! - **Its size.** The root places it as any free child that hugs, at
//!   the page's top left corner.
//! - **Its place.** Each frame, after layout, `seat_popups` moves the
//!   rectangles of a shown Popup and of what it holds from that corner
//!   to their place against the parent's rectangle.

use crate::layout::RectEpx;
use crate::menu::MenuPlace;
use crate::page::{NodeId, Page, PropKey};
use crate::runtime::Resolved;
use crate::units::*;

/// The side of its parent's rectangle a Popup opens on: the word after
/// `side=`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupSide {
    Top,
    Bottom,
    Left,
    Right,
}

impl PopupSide {
    /// Every side, in the order the docs list them.
    pub const ALL: [PopupSide; 4] = [PopupSide::Top, PopupSide::Bottom, PopupSide::Left, PopupSide::Right];

    /// The word a file writes after `side=`.
    pub fn word(self) -> &'static str {
        match self {
            PopupSide::Top => "top",
            PopupSide::Bottom => "bottom",
            PopupSide::Left => "left",
            PopupSide::Right => "right",
        }
    }

    /// The side `word` names, if it names one.
    pub fn from_word(word: &str) -> Option<PopupSide> {
        PopupSide::ALL.into_iter().find(|side| side.word() == word)
    }
}

/// Where a Popup sits along the side it opens on: the word after
/// `align=`. Along a top or bottom side `Start` is the parent's left
/// edge, along a left or right side its top edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupAlign {
    Start,
    Center,
    End,
}

impl PopupAlign {
    /// Every alignment, in the order the docs list them.
    pub const ALL: [PopupAlign; 3] = [PopupAlign::Start, PopupAlign::Center, PopupAlign::End];

    /// The word a file writes after `align=`.
    pub fn word(self) -> &'static str {
        match self {
            PopupAlign::Start => "start",
            PopupAlign::Center => "center",
            PopupAlign::End => "end",
        }
    }

    /// The alignment `word` names, if it names one.
    pub fn from_word(word: &str) -> Option<PopupAlign> {
        PopupAlign::ALL.into_iter().find(|align| align.word() == word)
    }
}

/// Where a Popup of `size` goes: against `parent` on `side`, at `align`
/// along that side, then moved the least that puts it inside `bounds`.
///
/// A Popup larger than `bounds` starts at the left or top edge of
/// `bounds` and runs past the other: its start is what a user reads
/// first.
///
/// Returns the Popup's top left corner.
pub fn popup_corner(parent: RectEpx, size: SizeEpx, side: PopupSide, align: PopupAlign, bounds: RectEpx) -> PointEpx {
    let along = |start: Epx, length: Epx, own: Epx| -> Epx {
        match align {
            PopupAlign::Start => start,
            PopupAlign::Center => start + (length - own) / 2.0,
            PopupAlign::End => start + length - own,
        }
    };
    let (x, y): (Epx, Epx) = match side {
        PopupSide::Top => (along(parent.x, parent.w, size.w), parent.y - size.h),
        PopupSide::Bottom => (along(parent.x, parent.w, size.w), parent.bottom()),
        PopupSide::Left => (parent.x - size.w, along(parent.y, parent.h, size.h)),
        PopupSide::Right => (parent.right(), along(parent.y, parent.h, size.h)),
    };
    let inside = |at: Epx, own: Epx, start: Epx, length: Epx| -> Epx { at.min(start + length - own).max(start) };
    PointEpx { x: inside(x, size.w, bounds.x, bounds.w), y: inside(y, size.h, bounds.y, bounds.h) }
}

/// The side a Popup's line names. `Bottom` for a word that names none:
/// the compiler refuses such a file, a write from code may hold any word.
fn side_of(page: &Page, look: &Resolved, popup: NodeId) -> PopupSide {
    look.ident(page, popup, PropKey::Side).and_then(PopupSide::from_word).unwrap_or(PopupSide::Bottom)
}

/// The alignment a Popup's line names, `Center` when it names none.
fn align_of(page: &Page, look: &Resolved, popup: NodeId) -> PopupAlign {
    look.ident(page, popup, PropKey::Align).and_then(PopupAlign::from_word).unwrap_or(PopupAlign::Center)
}

/// Moves each shown Popup of the page, with what it holds, from where
/// layout put it (the page's top left corner) to its place: against the
/// rectangle of the node it is written in, inside `viewport` less the
/// safe insets.
///
/// Needed after layout, on the rectangles a frame draws and hits with:
/// a Popup's place follows another node's rectangle, which no placement
/// word can say. A move costs no layout, so a Popup also follows a
/// parent that a Scroll pans.
///
/// A Popup inside a Popup works: the outer one is earlier in
/// `Page::popups` and has moved its content, the inner one's parent
/// with it, when the inner one is placed.
///
/// WARNING: `rects` must come straight from layout. Called twice on the
/// same rectangles it moves nothing the second time, as each Popup is
/// then where it belongs; called on rectangles of another look it reads
/// the wrong parent.
///
/// `menu`: the open `Menu`, or the open list of a DropDown, and where it
/// goes.
///
/// `docks`: the page's Docks. A Popup opened against a place in a pane
/// window of one stays inside that window's rectangle: another window of
/// the program shows it, and the page's own window would show a Popup that
/// was moved into the page.
pub(crate) fn seat_popups(page: &Page, look: &Resolved, menu: Option<(NodeId, MenuPlace)>, viewport: RectEpx, docks: &[crate::dock::Dock], rects: &mut [RectEpx]) {
    let in_page: RectEpx = viewport.inset(look.safe);
    for at in 0..page.popups.len() {
        let popup: NodeId = page.popups[at];
        let parent: NodeId = page.declared_parent(popup);
        if popup.index() >= rects.len() || parent.index() >= rects.len() || look.gone(page, popup) {
            continue;
        }
        let own: RectEpx = rects[popup.index()];
        let place: Option<MenuPlace> = menu.filter(|(menu, _)| *menu == popup).map(|(_, place)| place);
        let against: RectEpx = match place {
            Some(MenuPlace::Beside(node)) => rects.get(node.index()).copied().unwrap_or(RectEpx::ZERO),
            Some(MenuPlace::At(at)) => RectEpx { x: at.x, y: at.y, w: Epx::ZERO, h: Epx::ZERO },
            None => opened_against(page, rects, popup, parent),
        };
        let bounds: RectEpx = if docks.is_empty() { in_page } else { crate::dock::pane_window_place_at(docks, against.center()).unwrap_or(in_page) };
        let corner: PointEpx = match place {
            Some(MenuPlace::Beside(_)) => crate::drop_down::drop_corner(against, own.size(), bounds),
            Some(MenuPlace::At(at)) => crate::menu::menu_corner(at, own.size(), bounds),
            None => popup_corner(against, own.size(), side_of(page, look, popup), align_of(page, look, popup), bounds),
        };
        let step: PointEpx = corner - own.origin();
        if step == PointEpx::ZERO {
            continue;
        }
        for node in look.tree.subtree(popup) {
            let rect: &mut RectEpx = &mut rects[node.index()];
            *rect = rect.moved(step);
        }
    }
}

/// The rectangle `popup` opens against: its parent's. A Toolbar's list
/// (`crate::toolbar`) opens against its "…" button across the Toolbar's
/// whole height, so it lies under the Toolbar and not over its padding.
fn opened_against(page: &Page, rects: &[RectEpx], popup: NodeId, parent: NodeId) -> RectEpx {
    let button: RectEpx = rects[parent.index()];
    match page.toolbar_mores.iter().find(|more| more.list == popup) {
        Some(more) if more.toolbar.index() < rects.len() => {
            let toolbar: RectEpx = rects[more.toolbar.index()];
            RectEpx { y: toolbar.y, h: toolbar.h, ..button }
        }
        _ => button,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: RectEpx = RectEpx::new(0.0, 0.0, 320.0, 680.0);
    const BUTTON: RectEpx = RectEpx::new(200.0, 600.0, 60.0, 50.0);

    #[test]
    fn a_popup_sits_against_the_side_its_line_names() {
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(70.0, 300.0), PopupSide::Top, PopupAlign::Center, PAGE), PointEpx::new(195.0, 300.0), "above, centered: its bottom on the button's top");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(70.0, 20.0), PopupSide::Bottom, PopupAlign::Start, PAGE), PointEpx::new(200.0, 650.0), "under it, left edges in line");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(70.0, 20.0), PopupSide::Top, PopupAlign::End, PAGE), PointEpx::new(190.0, 580.0), "above it, right edges in line");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(40.0, 20.0), PopupSide::Left, PopupAlign::Start, PAGE), PointEpx::new(160.0, 600.0), "left of it, top edges in line");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(40.0, 20.0), PopupSide::Right, PopupAlign::Center, PAGE), PointEpx::new(260.0, 615.0), "right of it, centered");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(40.0, 20.0), PopupSide::Left, PopupAlign::End, PAGE), PointEpx::new(160.0, 630.0), "left of it, bottom edges in line");
    }

    #[test]
    fn a_popup_is_moved_the_least_that_keeps_it_inside_the_page() {
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(200.0, 100.0), PopupSide::Top, PopupAlign::Center, PAGE), PointEpx::new(120.0, 500.0), "wider than the room to the right: its right edge on the page's");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(70.0, 100.0), PopupSide::Bottom, PopupAlign::Center, PAGE), PointEpx::new(195.0, 580.0), "no room under the button: it covers the button");
        assert_eq!(popup_corner(RectEpx::new(4.0, 4.0, 20.0, 20.0), SizeEpx::new(100.0, 40.0), PopupSide::Top, PopupAlign::Center, PAGE), PointEpx::new(0.0, 0.0), "past the top left corner: back to it");
        assert_eq!(popup_corner(BUTTON, SizeEpx::new(400.0, 100.0), PopupSide::Top, PopupAlign::Center, PAGE).x, Epx(0.0), "wider than the page: from the left edge, the rest runs past the right");
        let safe: RectEpx = PAGE.inset(EdgesEpx::new(0.0, 30.0, 0.0, 20.0));
        assert_eq!(popup_corner(RectEpx::new(100.0, 40.0, 60.0, 20.0), SizeEpx::new(60.0, 30.0), PopupSide::Top, PopupAlign::Center, safe), PointEpx::new(100.0, 30.0), "the page's safe area is the room, not the window");
    }

    #[test]
    fn a_side_and_an_alignment_have_one_word_each() {
        for side in PopupSide::ALL {
            assert_eq!(PopupSide::from_word(side.word()), Some(side));
        }
        for align in PopupAlign::ALL {
            assert_eq!(PopupAlign::from_word(align.word()), Some(align));
        }
        assert_eq!((PopupSide::from_word("above"), PopupAlign::from_word("middle")), (None, None));
    }
}
