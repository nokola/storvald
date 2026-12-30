//! A window's title bar, drawn by a page (a `TitleBar` in its file): where
//! the window can be taken by it, what its `WindowButton`s do, and on Windows
//! the window that has no other (`on_windows`).
//!
//! Needed so a program's first row is its own, as an editor's is: its tabs and
//! the window's buttons in one row, where the system's title bar over them
//! takes a second.
//!
//! Windows only. On every other system the window keeps the title bar the
//! system draws: the page's `WindowButton`s are gone, and its `TitleBar` too
//! when it says so (`show_under_system_title_bar_macos_linux=false`).

#[cfg(all(feature = "window", target_os = "windows"))]
mod on_windows;
#[cfg(all(feature = "window", target_os = "windows"))]
pub(crate) use on_windows::{forget, frame_size, is_moved_by_its_bar, is_on, note_pane_window_place, note_place, say_when_let_go, take_title_bar_off};
#[cfg(all(test, feature = "window", target_os = "windows"))]
pub(crate) use on_windows::{count_as_moved_by_its_bar, part_told_at};

use gogo_ui::prop::WindowAction;
use gogo_ui::{Epx, NodeId, PointEpx, RectEpx};

use crate::door::door;
use crate::Program;
use crate::pages::{PageId, PageUi};

/// The title bar of a page that shows now: its `TitleBar` box, and its
/// `WindowButton` that maximizes, if it has one.
#[derive(Clone, Copy)]
struct ShownTitleBar {
    /// Its free room moves the window, as a title bar does: the room where
    /// no Button, no tab and nothing else takes a press.
    bar: NodeId,
    /// Windows 11 shows its choice of places (Snap Layouts) as the mouse
    /// rests on it.
    maximize: Option<NodeId>,
}

/// The title bar page `page` draws; `None` for a page with none.
fn title_bar_of(page: &PageUi) -> Option<ShownTitleBar> {
    let bar: NodeId = page.page.title_bar?;
    Some(ShownTitleBar { bar, maximize: page.page.window_buttons().find(|button| page.page.window_action(*button) == Some(WindowAction::Maximize)) })
}

/// Takes away from `page` what the system's own title bar has already: its
/// `WindowButton`s, and its `TitleBar` when that says so
/// (`show_under_system_title_bar_macos_linux=false`).
///
/// Needed in a window whose title bar the system draws: with the page's
/// buttons left, the window had two rows of them.
#[cold]
#[inline(never)]
pub(crate) fn leave_title_bar_to_system(page_ui: &mut PageUi) {
    let PageUi { page, runtime, .. } = page_ui;
    let Some(bar) = page.title_bar else { return };
    if page.is_title_bar_shown_under_system() == Some(false) {
        runtime.set_visible(page, bar, false);
        return;
    }
    // The buttons of the page's one TitleBar. A Dock's pane windows have
    // buttons of their own, each for its window
    // (`gogo_ui::Runtime::leave_pane_window_bar_to_system`).
    let buttons: Vec<NodeId> = page.window_buttons().collect();
    for node in buttons {
        runtime.set_visible(page, node, false);
    }
}

/// Tells the `WindowButton`s of `page` whether their window is as large as
/// its screen (`when maximized` in a button's block).
///
/// Needed so the button that maximizes shows what a press does now.
#[cold]
#[inline(never)]
pub(crate) fn tell_window_buttons_maximized(page_ui: &mut PageUi, is_maximized: bool) {
    let PageUi { page, runtime, .. } = page_ui;
    // The buttons of the page's one TitleBar: those of a Dock's pane
    // windows say how large their own window is
    // (`Program::set_pane_window_maximized`).
    for node in page.window_buttons() {
        runtime.set_window_maximized(page, node, is_maximized);
    }
}

/// What a place in a title bar does to the window (`Program::title_bar_part_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarPart {
    /// A press there moves the window; a double click makes it as large as its
    /// screen, or gives it back the size it had.
    MovesWindow,
    /// The button that makes the window as large as its screen.
    Maximize,
}

/// Where the title bar that shows is, and what in it takes a press.
///
/// Needed apart from the pages: Windows asks what is under the mouse in the
/// middle of a call the pages may be in.
#[derive(Debug, Default)]
pub(crate) struct TitleBarPlace {
    /// `None`: no page that shows has one.
    bar: Option<RectEpx>,
    maximize: Option<RectEpx>,
    /// What takes a press in the bar.
    taken: Vec<RectEpx>,
    /// The boxes of a page that take a press. Kept between frames: a frame
    /// allocates nothing.
    boxes: Vec<NodeId>,
}

impl TitleBarPlace {
    /// No page that shows has a title bar.
    pub(crate) fn clear(&mut self) {
        self.bar = None;
        self.maximize = None;
        self.taken.clear();
    }

    /// Reads the title bar `bar` of `page`, which another window than the
    /// page's shows from `corner` of the page on: the bar of a pane window
    /// (`Program::read_pane_window_title_bar_place`). `maximize`: the bar's
    /// button that makes the window as large as its screen. `tabs`: the
    /// strip of the window's tabs, when it sits in the bar.
    ///
    /// What takes a press in the bar is every box of the page that does and
    /// lies over it, but the strip `tabs` itself: its tabs take a press, and
    /// its free room moves the window as the bar's does. The places are
    /// that window's: from its own corner.
    pub(crate) fn read_bar_of(&mut self, page: &PageUi, bar: NodeId, maximize: Option<NodeId>, tabs: Option<NodeId>, corner: PointEpx) {
        let in_window = |rect: RectEpx| rect.moved(PointEpx { x: -corner.x, y: -corner.y });
        let Some(bar_rect) = shown_rect(page, bar) else { return };
        self.bar = Some(in_window(bar_rect));
        self.maximize = maximize.and_then(|maximize| shown_rect(page, maximize)).map(in_window);
        gogo_ui::input_boxes(&page.page, page.kept.frame(), &mut self.boxes);
        for &node in &self.boxes {
            if node != bar && Some(node) != tabs {
                self.taken.extend(shown_rect(page, node).filter(|rect| is_over(*rect, bar_rect)).map(in_window));
            }
        }
    }

    /// What `at` does to the window; `None` for a place that is the page's.
    pub(crate) fn part_at(&self, at: PointEpx) -> Option<TitleBarPart> {
        if !self.bar?.contains(at) {
            return None;
        }
        if self.maximize.is_some_and(|button| button.contains(at)) {
            return Some(TitleBarPart::Maximize);
        }
        (!self.taken.iter().any(|taken| taken.contains(at))).then_some(TitleBarPart::MovesWindow)
    }
}

/// The window keeps the title bar its system draws.
#[cfg(all(feature = "window", not(target_os = "windows")))]
pub(crate) fn take_title_bar_off(_window: &winit::window::Window) -> bool {
    false
}

#[cfg(all(feature = "window", not(target_os = "windows")))]
pub(crate) fn note_place<A: crate::App>(_program: &Program<A>, _window: &winit::window::Window) {}

/// The window keeps the title bar its system draws.
#[cfg(all(feature = "window", not(target_os = "windows")))]
pub(crate) fn note_pane_window_place<A: crate::App>(_program: &Program<A>, _id: crate::WindowId, _window: &winit::window::Window, _px_per_epx: gogo_ui::PxPerEpx) {}

/// No window has a page's title bar to forget.
#[cfg(all(feature = "window", not(target_os = "windows")))]
pub(crate) fn forget(_window: &winit::window::Window) {}

impl<A: crate::App> Program<A> {
    /// What a press at `at` does to the window, as a page's own title bar says
    /// (a `TitleBar` in its file); `None` for a place that is the page's: a
    /// button, a tab, all that is under the bar.
    ///
    /// Needed by a test of a page that draws its title bar: with a window,
    /// Windows takes the presses on the free room, and the page gets none.
    ///
    /// Allocates: a window's loop keeps the places of the last frame.
    pub fn title_bar_part_at(&self, at: PointEpx) -> Option<TitleBarPart> {
        door!(&self.title_bar_part_at_body(at: PointEpx) -> Option<TitleBarPart>)
    }

    fn title_bar_part_at_body(&self, at: PointEpx) -> Option<TitleBarPart> {
        let mut place: TitleBarPlace = TitleBarPlace::default();
        self.read_title_bar_place(&mut place);
        place.part_at(at)
    }

    /// Whether a page that is alive in the window whose turn it is draws that
    /// window's title bar.
    #[cfg(feature = "window")]
    pub(crate) fn has_title_bar(&self) -> bool {
        self.objects.iter().enumerate().any(|(index, page)| page.is_some() && self.stack.get(PageId::from_index(index)).page.title_bar.is_some() && self.facts.is_in_turn(PageId::from_index(index)) && !self.is_stand_in(PageId::from_index(index)))
    }

    /// The window whose turn it is keeps the title bar the system draws: its
    /// pages' own buttons for it are gone, those of pages made later too
    /// (`leave_title_bar_to_system`).
    #[cfg(feature = "window")]
    pub(crate) fn keep_systems_title_bar(&mut self) {
        self.window.has_systems_title_bar = true;
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            if self.objects[index].is_none() || !self.facts.is_in_turn(id) {
                continue;
            }
            leave_title_bar_to_system(self.stack.get_mut(id));
        }
    }

    /// Tells the title bars of the pages in the window whose turn it is
    /// whether that window is as large as its screen.
    #[cold]
    #[inline(never)]
    pub(crate) fn tell_title_bars_maximized(&mut self, is_maximized: bool) {
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            if self.objects[index].is_none() || !self.facts.is_in_turn(id) {
                continue;
            }
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            if page_ui.page.title_bar.is_some() {
                tell_window_buttons_maximized(page_ui, is_maximized);
            }
        }
    }

    /// Writes into `place` where the title bar of the topmost page that has
    /// one is, as the last frame laid it out.
    ///
    /// A strip of tabs, a list or a scroller in the bar counts as free where
    /// it holds nothing: its tabs take their own presses. So does a strip of a
    /// Dock that lies under the bar.
    ///
    /// While a page with no title bar covers the one that has it, the strip
    /// the bar was in still moves the window, all across it, but for what the
    /// covering page has there to press: a `Scroll` over the whole window is no
    /// such thing, a button in it is.
    pub(crate) fn read_title_bar_place(&self, place: &mut TitleBarPlace) {
        place.clear();
        let order: &[PageId] = &self.stack.order;
        // A page that stands in for a window draws no window's title bar.
        let has_bar = |id: &PageId| self.objects[id.index()].as_ref().filter(|_| !self.is_stand_in(*id)).and_then(|_| title_bar_of(self.stack.get(*id)));
        let topmost: Option<(usize, ShownTitleBar)> = order.iter().enumerate().rev().find_map(|(at, id)| Some((at, has_bar(id)?)));
        let Some((at, title_bar)) = topmost else {
            // A bar that a page covers: of this window's live pages only.
            // `has_bar` first: it says no for a page that is gone, which
            // `PageStack::get` panics for.
            let covered: Option<RectEpx> = (0..self.objects.len()).rev().map(PageId::from_index).filter(|id| self.facts.is_in_turn(*id)).find_map(|id| {
                let bar: NodeId = has_bar(&id)?.bar;
                shown_rect(self.stack.get(id), bar)
            });
            let Some(bar) = covered.map(|bar| RectEpx::new(0.0, 0.0, self.size().w.0, bar.bottom().0)) else { return };
            place.bar = Some(bar);
            for id in order {
                self.note_taken(*id, bar, None, place);
            }
            return;
        };
        let page: &PageUi = self.stack.get(order[at]);
        let Some(bar) = shown_rect(page, title_bar.bar) else { return };
        place.bar = Some(bar);
        place.maximize = title_bar.maximize.and_then(|maximize| shown_rect(page, maximize));
        for (above, id) in order[at..].iter().enumerate() {
            self.note_taken(*id, bar, (above == 0).then_some(title_bar.bar), place);
        }
    }

    /// Adds to `place` what takes a press on page `id` in the title bar's
    /// place `bar`. `own_bar`: that bar's box, on the page that has it.
    fn note_taken(&self, id: PageId, bar: RectEpx, own_bar: Option<NodeId>, place: &mut TitleBarPlace) {
        let page: &PageUi = self.stack.get(id);
        // A page in a box beside the bar, under it as a rule.
        if page.viewport.is_some_and(|viewport| !is_over(viewport, bar)) || !page.kept.is_laid_out() {
            return;
        }
        gogo_ui::input_boxes(&page.page, page.kept.frame(), &mut place.boxes);
        for &node in &place.boxes {
            let kind: gogo_ui::Kind = page.page.nodes[node].kind;
            let is_free_room: bool = match own_bar {
                Some(own) => node == own || (kind.is_scroller() && (is_in(page, node, own) || gogo_ui::dock::is_strip(&page.page, node))),
                // What a `Scroll` holds takes its own presses. A list has its
                // rows' too.
                None => kind == gogo_ui::Kind::Scroll,
            };
            if !is_free_room {
                place.taken.extend(shown_rect(page, node).filter(|rect| is_over(*rect, bar)));
            }
        }
    }
}

/// The part of `node` that shows in the window; `None` for none.
fn shown_rect(page: &PageUi, node: NodeId) -> Option<RectEpx> {
    if !page.kept.is_laid_out() {
        return None;
    }
    let shown: gogo_ui::DrawnBox = gogo_ui::drawn_box(&page.page, page.kept.frame(), node)?;
    Some(shown.clip.map_or(shown.rect, |clip| clip.intersect(&shown.rect)))
}

/// Whether two rectangles share a place.
fn is_over(a: RectEpx, b: RectEpx) -> bool {
    let shared: RectEpx = a.intersect(&b);
    shared.w > Epx::ZERO && shared.h > Epx::ZERO
}

/// Whether `node` is in the box `around`, however deep.
fn is_in(page: &PageUi, node: NodeId, around: NodeId) -> bool {
    let look: &gogo_ui::Resolved = page.kept.look();
    let mut at: NodeId = node;
    while at != gogo_ui::NO_NODE {
        if at == around {
            return true;
        }
        at = look.placed_parent(&page.page, at);
    }
    false
}
