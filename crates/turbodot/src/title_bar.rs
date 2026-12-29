//! A window's title bar, drawn by a page (`Page::TITLE_BAR`): where the
//! window can be taken by it, and on Windows the window that has no other
//! (`on_windows`).
//!
//! Needed so a program's first row is its own, as an editor's is: its tabs and
//! the window's buttons in one row, where the system's title bar over them
//! takes a second.
//!
//! Windows only. On every other system the window keeps the title bar the
//! system draws, and the page's own buttons are gone (`TitleBar::buttons`).

#[cfg(all(feature = "window", target_os = "windows"))]
mod on_windows;
#[cfg(all(feature = "window", target_os = "windows"))]
pub(crate) use on_windows::{forget, frame_size, is_on, note_place, take_title_bar_off};

use gogo_ui::{Epx, NodeId, PointEpx, RectEpx};

use crate::door::door;
use crate::Program;
use crate::pages::{PageId, PageUi};

/// The boxes of a page that make its title bar (`Page::TITLE_BAR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleBar {
    /// The bar itself. Its free room moves the window, as a title bar does:
    /// the room where no Button, no tab and nothing else takes a press.
    pub bar: NodeId,
    /// The box with the window's buttons. Gone where the system draws its own
    /// title bar, so that no window has two rows of them.
    pub buttons: NodeId,
    /// The button that makes the window as large as its screen. Windows 11
    /// shows its choice of places (Snap Layouts) as the mouse rests on it.
    /// `None`: the title bar has no such button.
    pub maximize: Option<NodeId>,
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

/// No window has a page's title bar to forget.
#[cfg(all(feature = "window", not(target_os = "windows")))]
pub(crate) fn forget(_window: &winit::window::Window) {}

impl<A: crate::App> Program<A> {
    /// What a press at `at` does to the window, as a page's own title bar says
    /// (`Page::TITLE_BAR`); `None` for a place that is the page's: a button, a
    /// tab, all that is under the bar.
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
        self.objects.iter().enumerate().any(|(index, page)| page.as_ref().is_some_and(|page| page.title_bar().is_some()) && self.facts.is_in_turn(PageId::from_index(index)))
    }

    /// The window whose turn it is keeps the title bar the system draws: its
    /// pages' own buttons for it are gone, those of pages made later too.
    #[cfg(feature = "window")]
    pub(crate) fn keep_systems_title_bar(&mut self) {
        self.window.has_systems_title_bar = true;
        for index in 0..self.objects.len() {
            let Some(title_bar) = self.objects[index].as_ref().and_then(|page| page.title_bar()) else { continue };
            if !self.facts.is_in_turn(PageId::from_index(index)) {
                continue;
            }
            let PageUi { page, runtime, .. } = self.stack.get_mut(PageId::from_index(index));
            runtime.set_visible(page, title_bar.buttons, false);
        }
    }

    /// Writes into `place` where the title bar of the topmost page that has
    /// one is, as the last frame laid it out.
    ///
    /// A strip of tabs, a list or a scroller in the bar counts as free where
    /// it holds nothing: its tabs take their own presses.
    ///
    /// While a page with no title bar covers the one that has it, the strip
    /// the bar was in still moves the window, all across it, but for what the
    /// covering page has there to press: a `Scroll` over the whole window is no
    /// such thing, a button in it is.
    pub(crate) fn read_title_bar_place(&self, place: &mut TitleBarPlace) {
        place.bar = None;
        place.maximize = None;
        place.taken.clear();
        let order: &[PageId] = &self.stack.order;
        let has_bar = |id: &PageId| self.objects[id.index()].as_ref().and_then(|page| page.title_bar());
        let topmost: Option<(usize, TitleBar)> = order.iter().enumerate().rev().find_map(|(at, id)| Some((at, has_bar(id)?)));
        let Some((at, title_bar)) = topmost else {
            let covered: Option<RectEpx> = (0..self.objects.len()).rev().map(PageId::from_index).find_map(|id| shown_rect(self.stack.get(id), has_bar(&id)?.bar));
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
                Some(own) => node == own || (kind.is_scroller() && is_in(page, node, own)),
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
