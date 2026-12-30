//! The windows that show pane windows of pages: panes of a `Dock` that lie
//! in a rectangle beside their page (`gogo_ui::dock`).
//!
//! Needed so a pane goes to another monitor and stays a pane of its page.
//! Such a window has no pages of its own: the loop draws the page's own
//! draw commands there, moved so that the rectangle's corner is the
//! window's, and sends the window's points to the page moved the other way.
//! So the page's code, and the pages its panes show, know nothing of it.
//!
//! A program whose pages have no `Dock` pays one compare a layout
//! (`PageUi::relayout`) and one at a page's end.

use gogo_ui::dock::{PANE_WINDOWS_APART_EPX, PaneWindowId, PaneWindowLook};
use gogo_ui::{Epx, ItemKey, PointEpx, RectEpx, SizeEpx};

use super::Program;
use crate::app::App;
use crate::door::door;
use crate::pages::{PageId, PageUi};
use crate::windows::{PaneWindowView, StaysOver, WindowId, WindowOptions, WindowsAsk};

/// A window that shows a pane window of a page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PaneView {
    /// The window's own id: no window with pages has it.
    id: WindowId,
    page: PageId,
    /// The pane window in the page's runtime.
    pane_window: PaneWindowId,
    /// Where its boxes lie, as the page was told
    /// (`gogo_ui::Runtime::set_pane_window_place`): a corner no other
    /// window of this kind has, in any page.
    place: RectEpx,
}

impl<A: App> Program<A> {
    /// Opens a window for each pane window a page has since the last look,
    /// and closes the window of each that is gone. Called after a layout
    /// that said one came or went.
    ///
    /// Where the host shows one window alone, a new pane window closes at
    /// once: its panes are back in their Dock.
    #[cold]
    #[inline(never)]
    pub(super) fn follow_pane_windows(&mut self) {
        let mut found: Vec<(PageId, PaneWindowLook)> = Vec::new();
        for (id, page) in self.stack.iter() {
            found.extend(page.runtime.pane_windows(&page.page).into_iter().map(|look| (id, look)));
        }
        let views: &mut Vec<PaneView> = &mut self.windows.pane_views;
        let asks: &mut Vec<WindowsAsk> = &mut self.windows.asks;
        views.retain(|view| {
            let is_there: bool = found.iter().any(|(page, look)| *page == view.page && look.id == view.pane_window);
            if !is_there {
                asks.push(WindowsAsk::Close { id: view.id });
            }
            is_there
        });
        for (page, look) in found {
            let page_ui: &mut PageUi = self.stack.get_mut(page);
            if let Some(view) = self.windows.pane_views.iter().find(|view| view.page == page && view.pane_window == look.id) {
                // The person drags it by its one tab.
                if page_ui.runtime.take_held_pane_window(look.id).is_some() {
                    self.windows.asks.push(WindowsAsk::FollowPointer { id: view.id });
                }
                // A button of the title bar its Dock draws.
                match page_ui.runtime.take_pane_window_ask(look.id) {
                    Some(gogo_ui::prop::WindowAction::Minimize) => self.windows.asks.push(WindowsAsk::Minimize { id: view.id }),
                    Some(gogo_ui::prop::WindowAction::Maximize) => self.windows.asks.push(WindowsAsk::MaximizeOrRestore { id: view.id }),
                    Some(gogo_ui::prop::WindowAction::Close) | None => {}
                }
                continue;
            }
            if self.windows.shows_one_window {
                page_ui.runtime.close_pane_window(&page_ui.page, look.id);
                continue;
            }
            // The first corner beside the pages that no such window has.
            let corner = |slot: u32| Epx(PANE_WINDOWS_APART_EPX * (slot + 1) as f32);
            let slot: u32 = (0..).find(|slot| !self.windows.pane_views.iter().any(|view| view.place.x == corner(*slot))).expect("a corner is free");
            let place: RectEpx = RectEpx { x: corner(slot), y: Epx::ZERO, w: look.place.w, h: look.place.h };
            page_ui.runtime.set_pane_window_place(look.id, place);
            let held_at: Option<PointEpx> = page_ui.runtime.take_held_pane_window(look.id);
            self.windows.opened_count += 1;
            let id: WindowId = WindowId(self.windows.opened_count);
            self.windows.pane_views.push(PaneView { id, page, pane_window: look.id, place });
            let options: WindowOptions = WindowOptions { title: String::new(), size: place.size(), stays_over: StaysOver::Nothing, remembers_place: false, held_at };
            self.windows.asks.push(WindowsAsk::OpenPaneWindow { id, of: self.facts.window_id_of(page), options, at_desktop: look.at_desktop });
        }
    }

    /// Closes the windows that show pane windows of `page`, which is freed.
    #[cold]
    #[inline(never)]
    pub(super) fn close_pane_views_of(&mut self, page: PageId) {
        let asks: &mut Vec<WindowsAsk> = &mut self.windows.asks;
        self.windows.pane_views.retain(|view| {
            if view.page == page {
                asks.push(WindowsAsk::Close { id: view.id });
            }
            view.page != page
        });
    }

    /// Whether a window shows a pane window of a page.
    pub(super) fn has_pane_views(&self) -> bool {
        !self.windows.pane_views.is_empty()
    }

    fn pane_view(&self, id: WindowId) -> Option<PaneView> {
        self.windows.pane_views.iter().copied().find(|view| view.id == id)
    }

    /// The window `id`, when it shows a pane window of a page: which
    /// window's pages it shows, and which rectangle of that window.
    ///
    /// Returns `None` for a window with pages of its own, and for one that
    /// is not open.
    pub fn pane_window_view(&self, id: WindowId) -> Option<PaneWindowView> {
        let view: PaneView = self.pane_view(id)?;
        Some(PaneWindowView { id, of: self.facts.window_id_of(view.page), place: view.place })
    }

    /// Every window that shows a pane window of a page, oldest first.
    pub fn pane_window_views(&self) -> Vec<PaneWindowView> {
        self.windows.pane_views.iter().filter_map(|view| self.pane_window_view(view.id)).collect()
    }

    /// Says how large the inside of window `id` is now, which shows a pane
    /// window: the page lays its boxes out again for it.
    pub fn set_pane_window_size(&mut self, id: WindowId, size: SizeEpx) {
        door!(self.set_pane_window_size_body(id: WindowId, size: SizeEpx))
    }

    fn set_pane_window_size_body(&mut self, id: WindowId, size: SizeEpx) {
        let Some(view) = self.windows.pane_views.iter_mut().find(|view| view.id == id) else { return };
        if view.place.size() == size {
            return;
        }
        (view.place.w, view.place.h) = (size.w, size.h);
        let view: PaneView = *view;
        self.stack.get_mut(view.page).runtime.set_pane_window_place(view.pane_window, view.place);
    }

    /// Says where on the desktop window `id` is, which shows a pane window:
    /// the corner of the window with its frame. The loop calls it as the
    /// window opens and moves.
    ///
    /// Needed for the layout a page saves (`PageUi::save_layout`): it says
    /// where each pane window's window was, and the next run opens it
    /// there.
    pub fn set_pane_window_desktop_place(&mut self, id: WindowId, at: Option<gogo_ui::dock::DesktopPoint>) {
        door!(self.set_pane_window_desktop_place_body(id: WindowId, at: Option<gogo_ui::dock::DesktopPoint>))
    }

    fn set_pane_window_desktop_place_body(&mut self, id: WindowId, at: Option<gogo_ui::dock::DesktopPoint>) {
        let Some(view) = self.pane_view(id) else { return };
        self.stack.get_mut(view.page).runtime.set_pane_window_desktop_place(view.pane_window, at);
    }

    /// The window `id`, which shows a pane window, keeps the title bar the
    /// system draws: the one its Dock draws is gone
    /// (`gogo_ui::Runtime::leave_pane_window_bar_to_system`).
    ///
    /// Needed by a loop that cannot take the system's title bar off, as on
    /// macOS and Linux: the window had two bars, each with its buttons.
    pub fn leave_pane_window_bar_to_system(&mut self, id: WindowId) {
        door!(self.leave_pane_window_bar_to_system_body(id: WindowId))
    }

    fn leave_pane_window_bar_to_system_body(&mut self, id: WindowId) {
        let Some(view) = self.pane_view(id) else { return };
        self.stack.get_mut(view.page).runtime.leave_pane_window_bar_to_system(view.pane_window);
    }

    /// Says whether window `id`, which shows a pane window, is as large as
    /// its screen: the button of its title bar that maximizes shows what a
    /// press does now.
    pub fn set_pane_window_maximized(&mut self, id: WindowId, is_maximized: bool) {
        door!(self.set_pane_window_maximized_body(id: WindowId, is_maximized: bool))
    }

    fn set_pane_window_maximized_body(&mut self, id: WindowId, is_maximized: bool) {
        let Some(view) = self.pane_view(id) else { return };
        self.stack.get_mut(view.page).runtime.set_pane_window_maximized(view.pane_window, is_maximized);
    }

    /// Writes into `place` where the title bar is that the Dock draws on the
    /// pane window which window `id` shows, as the last frame laid it out,
    /// in that window's own epx. Nothing of it is in `place` for a window
    /// whose bar is the system's.
    ///
    /// Needed by a loop that takes the system's title bar off window `id`:
    /// the bar's free room moves the window, where no button of it takes a
    /// press.
    pub(crate) fn read_pane_window_title_bar_place(&self, id: WindowId, place: &mut crate::title_bar::TitleBarPlace) {
        place.clear();
        let Some(view) = self.pane_view(id) else { return };
        let page: &PageUi = self.stack.get(view.page);
        let Some(bar) = page.runtime.pane_window_bar(&page.page, view.pane_window) else { return };
        let given = |node: gogo_ui::NodeId| (node != gogo_ui::NO_NODE).then_some(node);
        place.read_bar_of(page, bar.bar, given(bar.maximize), given(bar.tabs), view.place.origin());
    }

    /// The name of the pane window that window `id` shows: the words on
    /// the tab of the pane its first group shows
    /// (`gogo_ui::Runtime::pane_window_name`).
    ///
    /// Needed by a loop for the title of the pane's window: the taskbar
    /// named every pane's window as the program.
    ///
    /// Returns `None` for a window with pages of its own, and for a pane
    /// window whose tab has no words.
    pub(crate) fn pane_window_name(&self, id: WindowId) -> Option<&str> {
        let view: PaneView = self.pane_view(id)?;
        let page: &PageUi = self.stack.get(view.page);
        page.runtime.pane_window_name(&page.page, view.pane_window)
    }

    /// What a press at `at` of window `id` does to that window, which shows
    /// a pane window, as the title bar its Dock draws says; `None` for a
    /// place that is the page's: a button of the bar, a tab, a pane.
    ///
    /// Needed by a test of a pane window's bar: with a window, Windows takes
    /// the presses on the bar's free room, and the page gets none.
    ///
    /// Allocates: a window's loop keeps the places of the last frame.
    pub fn pane_window_title_bar_part_at(&self, id: WindowId, at: PointEpx) -> Option<crate::TitleBarPart> {
        door!(&self.pane_window_title_bar_part_at_body(id: WindowId, at: PointEpx) -> Option<crate::TitleBarPart>)
    }

    fn pane_window_title_bar_part_at_body(&self, id: WindowId, at: PointEpx) -> Option<crate::TitleBarPart> {
        let mut place: crate::title_bar::TitleBarPlace = crate::title_bar::TitleBarPlace::default();
        self.read_pane_window_title_bar_place(id, &mut place);
        place.part_at(at)
    }

    /// Closes window `id`, which shows a pane window: its panes go back
    /// into their Dock, and the program asks the loop to close the window
    /// (`WindowsAsk::Close`). Called when the person closes the window, and
    /// by a loop that cannot show it.
    pub fn close_pane_window(&mut self, id: WindowId) {
        door!(self.close_pane_window_body(id: WindowId))
    }

    fn close_pane_window_body(&mut self, id: WindowId) {
        let Some(view) = self.pane_view(id) else { return };
        let page: &mut PageUi = self.stack.get_mut(view.page);
        page.runtime.close_pane_window(&page.page, view.pane_window);
        // Now, not at the page's next layout: the loop closes the window
        // with this ask.
        page.runtime.take_pane_windows_news();
        self.follow_pane_windows();
    }

    /// Lands the pane window that window `id` shows at `at`, where the
    /// person let go of that window: a point of the page's own window, or of
    /// the rectangle of the page that another pane window of it shows. Its
    /// panes go into the Dock or into that pane window, as a group dragged
    /// there does (`gogo_ui::Runtime::drop_pane_window_at`).
    ///
    /// WARNING: call with the page's window in turn (`in_window`).
    ///
    /// Returns whether it landed: the program asks the loop to close window
    /// `id` after the page's next layout.
    pub fn drop_pane_window(&mut self, id: WindowId, at: PointEpx) -> bool {
        door!(self.drop_pane_window_body(id: WindowId, at: PointEpx) -> bool)
    }

    fn drop_pane_window_body(&mut self, id: WindowId, at: PointEpx) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        let page: &mut PageUi = self.stack.get_mut(view.page);
        let at: PointEpx = page.to_page(at);
        page.runtime.drop_pane_window_at(&page.page, page.kept.rects(), view.pane_window, at)
    }

    /// Shows where the pane window that window `id` shows lands if the
    /// person lets go of that window with the pointer at `at`: the mark of
    /// the page's Dock (`gogo_ui::Runtime::show_pane_window_landing`). `at`
    /// is a point as `drop_pane_window` takes it; `None` takes the mark
    /// away.
    ///
    /// Needed by a loop that moves the window with the pointer: the person
    /// sees where the pane goes before letting go.
    ///
    /// WARNING: call with the page's window in turn (`in_window`).
    ///
    /// Returns whether a mark shows: let go there, the pane window lands.
    pub fn show_pane_window_landing(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        door!(self.show_pane_window_landing_body(id: WindowId, at: Option<PointEpx>) -> bool)
    }

    fn show_pane_window_landing_body(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        let page: &mut PageUi = self.stack.get_mut(view.page);
        let at: Option<PointEpx> = at.map(|at| page.to_page(at));
        page.runtime.show_pane_window_landing(&page.page, page.kept.rects(), view.pane_window, at)
    }

    /// The pages drawn in the window whose turn it is, but for `own`: those
    /// a pane of `own` can be let go over.
    fn pages_under_outside_pane(&self, own: PageId) -> Vec<PageId> {
        self.stack.order.iter().copied().filter(|page| *page != own && !(self.sleeper_count != 0 && self.is_in_hidden_box(*page))).collect()
    }

    /// Shows where the panes of the pane window that window `id` shows land
    /// in ANOTHER page, one drawn in the window whose turn it is, if the
    /// person lets go of window `id` with the pointer at `at` of the window
    /// in turn: the mark of a Dock there whose line says
    /// `on:pane_from_outside=`. `None` takes the mark away.
    ///
    /// Needed by a loop that moves the window with the pointer over a
    /// window of another page, as a file of one project over another
    /// project's panes.
    ///
    /// Returns whether a mark shows: let go there, that page hears the
    /// drop (`drop_pane_window_outside`). False for a pane window none of
    /// whose panes is a row of a `repeat`.
    #[cold]
    #[inline(never)]
    pub fn show_outside_pane_landing(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        door!(self.show_outside_pane_landing_body(id: WindowId, at: Option<PointEpx>) -> bool)
    }

    fn show_outside_pane_landing_body(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        let has_keys: bool = !self.stack.get(view.page).runtime.pane_window_keys(view.pane_window).is_empty();
        let mut lands: bool = false;
        for page in self.pages_under_outside_pane(view.page) {
            let page: &mut PageUi = self.stack.get_mut(page);
            // The first page that takes it shows the mark; the others none.
            let at: Option<PointEpx> = at.filter(|_| has_keys && !lands).map(|at| page.to_page(at));
            lands |= page.runtime.show_outside_pane_landing(&page.page, page.kept.rects(), at);
        }
        lands
    }

    /// The person let go of window `id`, which shows a pane window, with the
    /// pointer at `at` of the window whose turn it is, over ANOTHER page
    /// than the pane window's own. A page there with a Dock that takes
    /// panes from outside hears `on:pane_from_outside=`, and its code moves
    /// the panes (`Host::with_page_of_outside_panes`,
    /// `PageUi::land_panes_from_outside`).
    ///
    /// Returns whether a page heard it. The pane window closes once its
    /// page has no pane left in it.
    #[cold]
    #[inline(never)]
    pub fn drop_pane_window_outside(&mut self, id: WindowId, at: PointEpx) -> bool {
        door!(self.drop_pane_window_outside_body(id: WindowId, at: PointEpx) -> bool)
    }

    fn drop_pane_window_outside_body(&mut self, id: WindowId, at: PointEpx) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        let keys: Vec<ItemKey> = self.stack.get(view.page).runtime.pane_window_keys(view.pane_window);
        if keys.is_empty() {
            return false;
        }
        for page in self.pages_under_outside_pane(view.page) {
            let page_ui: &mut PageUi = self.stack.get_mut(page);
            let at: PointEpx = page_ui.to_page(at);
            let Some(event) = page_ui.runtime.drop_outside_pane(&page_ui.page, page_ui.kept.rects(), at) else { continue };
            self.nav.panes_from_outside = Some(Box::new((view.page, keys)));
            self.hand_events(page, &[event]);
            self.nav.panes_from_outside = None;
            if self.stack.contains(page) {
                self.stack.get_mut(page).runtime.forget_outside_landing();
            }
            return true;
        }
        false
    }

    /// Whether the page whose pane window the window `id` shows is drawn
    /// in its own window this frame: the loop hides the window while it is
    /// not, as behind another tab.
    pub fn is_pane_window_shown(&self, id: WindowId) -> bool {
        self.pane_view(id).is_some_and(|view| self.is_drawn_in(self.facts.window_id_of(view.page), view.page) && !self.is_in_hidden_box(view.page))
    }

    /// The draw commands of the window `id`, which shows a pane window: its
    /// page's and those of the pages in the page's boxes, moved so that the
    /// pane window's corner is the window's.
    ///
    /// Returns `None` for a window that shows no pane window.
    #[cfg(feature = "gpu")]
    pub fn pane_window_lists(&self, id: WindowId) -> Option<PaneWindowLists<'_, A>> {
        let view: PaneView = self.pane_view(id)?;
        Some(PaneWindowLists { program: self, page: view.page, corner: view.place.origin() })
    }
}

/// What a window that shows a pane window draws
/// (`Program::pane_window_lists`).
#[cfg(feature = "gpu")]
pub struct PaneWindowLists<'a, A> {
    program: &'a Program<A>,
    page: PageId,
    corner: PointEpx,
}

#[cfg(feature = "gpu")]
impl<A> gogo_wgpu::DrawLists for PaneWindowLists<'_, A> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[gogo_ui::Draw], &'a gogo_ui::Page)) {
        // One list at a time: each is handed on before the next is made.
        let mut moved: Vec<gogo_ui::Draw> = Vec::new();
        self.program.list_page_and_children(self.page, false, Some(self.page), &mut |draws, page| {
            moved.clear();
            moved.extend(draws.iter().map(|draw| draw.posed(-self.corner.x, -self.corner.y, 1.0)));
            f(&moved, page);
        });
    }
}
