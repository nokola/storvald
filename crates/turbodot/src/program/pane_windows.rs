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
use gogo_ui::{Epx, PointEpx, RectEpx, SizeEpx};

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
        self.windows.is_dragged_pane_opening = false;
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

    /// Whether `at` is a point of a pane window of page `page` that a window
    /// shows.
    #[inline]
    pub(super) fn is_in_pane_window_of(&self, page: PageId, at: PointEpx) -> bool {
        self.windows.pane_views.iter().any(|view| view.page == page && view.place.contains(at))
    }

    /// Whether the box `node` of page `parent` lies in a pane window of
    /// that page which a window shows: in a pane of it, or over it, where the
    /// page's code laid the box (a box that finds a file, at the top of the
    /// window the person types in).
    ///
    /// Needed for a page in such a box while the box of `parent` itself is
    /// not drawn, as a project's behind another tab: the window still shows
    /// the page, so it goes on getting frames, keys and presses.
    #[cold]
    #[inline(never)]
    pub(super) fn is_box_in_pane_window(&self, parent: PageId, node: gogo_ui::NodeId) -> bool {
        if node == gogo_ui::NO_NODE || !self.has_pane_views() {
            return false;
        }
        let page: &PageUi = self.stack.get(parent);
        let mut views = self.windows.pane_views.iter().filter(|view| view.page == parent);
        if let Some(window) = page.runtime.pane_window_of(&page.page, node) {
            return views.any(|view| view.pane_window == window);
        }
        // No other box of the page lies out there.
        let corner: Option<PointEpx> = page.layout().and_then(|layout| layout.try_rect(node)).map(|place| place.origin());
        corner.is_some_and(|corner| views.any(|view| view.place.contains(corner)))
    }

    /// The child page `id`, in the box `node` of `parent` whose own box is
    /// not drawn, came into a pane window of `parent` or left one: it
    /// hears `show`, or lets go of the keyboard and hears `covered`, each
    /// with its child pages. Called in each frame for such a page.
    ///
    /// Needed because the window of a pane closes, or a pane is moved into
    /// one by code, while the rest of the page shows nowhere: the page in
    /// the pane is seen from then on, or no more.
    #[cold]
    #[inline(never)]
    pub(super) fn follow_page_in_pane_window(&mut self, id: PageId, parent: PageId, node: gogo_ui::NodeId) {
        let is_in_window: bool = self.is_box_in_pane_window(parent, node);
        let was_in_window: bool = self.windows.shown_by_pane_window.contains(&id);
        if is_in_window == was_in_window {
            return;
        }
        if is_in_window {
            self.windows.shown_by_pane_window.push(id);
            self.call_with_children(id, |page, host| page.show(host));
        } else {
            self.windows.shown_by_pane_window.retain(|other| *other != id);
            self.drop_focus_with_children(id, super::FocusToDrop::Any);
            self.call_with_children(id, |page, host| page.covered(host));
        }
    }

    /// Whether windows show pane windows of page `id`.
    pub(super) fn has_pane_views_of(&self, id: PageId) -> bool {
        self.windows.pane_views.iter().any(|view| view.page == id)
    }

    /// Whether windows show pane windows of page `id`, or will once it is laid
    /// out.
    ///
    /// Needed for a page that another one takes the place of before its first
    /// frame, as those of the tabs a start does not pick: its panes' windows,
    /// kept from the last run, are asked for by its first layout.
    pub(super) fn has_pane_windows_of(&self, id: PageId) -> bool {
        self.has_pane_views_of(id) || self.stack.get(id).runtime.has_pane_windows()
    }

    /// Whether the box of child page `id` keeps it behind the page it shows
    /// now (`put_behind`).
    #[inline]
    pub(super) fn is_behind(&self, id: PageId) -> bool {
        !self.windows.pages_behind.is_empty() && self.windows.pages_behind.contains(&id)
    }

    /// Keeps child page `id` behind the page its box shows from now on, in
    /// place of putting it asleep: windows show pane windows of it.
    ///
    /// Needed so a file in a window of its own stays on the screen when the
    /// tab of another project is picked: a page asleep is not laid out, and
    /// its panes' windows had nothing to show.
    ///
    /// The page counts as one whose box is not drawn: it is laid out, gets
    /// no `frame` call and no key, and is neither drawn nor pressed in its
    /// box. It hears `covered` with its child pages, but for those in its
    /// pane windows, which go on (`follow_page_in_pane_window`). It falls
    /// asleep when its last pane window closes (`put_asleep_behind`).
    #[cold]
    #[inline(never)]
    pub(super) fn put_behind(&mut self, id: PageId) {
        if !super::is_set(&self.is_box_hidden, id) {
            self.tell_box_shown(id, false);
        }
        self.windows.pages_behind.push(id);
    }

    /// The box of child page `id`, which it kept behind, shows it again: it
    /// hears `show` with its child pages, but for those its pane windows
    /// showed all the while.
    #[cold]
    #[inline(never)]
    pub(super) fn come_from_behind(&mut self, id: PageId) {
        self.windows.pages_behind.retain(|other| *other != id);
        if super::is_set(&self.is_box_hidden, id) {
            self.tell_box_shown(id, true);
        }
    }

    /// Puts asleep each page kept behind whose last pane window closed: no
    /// window shows anything of it. Called after the frame of the child
    /// pages, which told the pages in those panes that they are covered.
    #[cold]
    #[inline(never)]
    pub(super) fn put_asleep_behind(&mut self) {
        while let Some(id) = self.windows.pages_behind.iter().copied().find(|id| !self.has_pane_windows_of(*id)) {
            self.windows.pages_behind.retain(|other| *other != id);
            self.fall_asleep(id);
        }
    }

    /// Notes the child pages of `parent` that a pane window shows, as the
    /// box of `parent` stops being drawn: they stay seen.
    #[cold]
    #[inline(never)]
    pub(super) fn note_pages_in_pane_windows(&mut self, parent: PageId) {
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if let Some((of, node)) = self.parent_of[child.index()]
                && of == parent
                && self.is_box_in_pane_window(parent, node)
                && !self.windows.shown_by_pane_window.contains(&child)
            {
                self.windows.shown_by_pane_window.push(child);
            }
        }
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
    #[cfg_attr(not(feature = "window"), allow(dead_code))]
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

    /// Carries out `Nav::bring_pane_window_to_front`: asks the loop to bring
    /// the window to the front that shows the pane `pane` of page `page`
    /// (`WindowsAsk::BringToFront`). Nothing for a pane in its Dock.
    pub(super) fn bring_pane_window_to_front(&mut self, page: PageId, pane: gogo_ui::NodeId) {
        if !self.stack.contains(page) {
            return; // asking page was freed before its request's turn
        }
        let ui: &PageUi = self.stack.get(page);
        let Some(pane_window) = ui.runtime.pane_window_of(&ui.page, pane) else { return };
        if let Some(view) = self.windows.pane_views.iter().find(|view| view.page == page && view.pane_window == pane_window) {
            self.windows.asks.push(WindowsAsk::BringToFront { id: view.id });
        }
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

    /// The pages of the window whose turn it is that a pane of `own` can be
    /// let go over at `at`: those drawn there but for `own`, and the page
    /// whose pane window lies at `at`. `None`: each of them, whose mark is
    /// to go.
    ///
    /// Needed because a page whose box is not drawn, as a project's behind
    /// another tab, still shows its pane windows: a file let go over one of
    /// them is that page's, while a point of the window itself is not.
    ///
    /// Not a page that `own` holds: a pane cannot go into what lies in it.
    pub(super) fn pages_under_outside_pane(&self, own: PageId, at: Option<PointEpx>) -> Vec<PageId> {
        let Some(at) = at else { return self.stack.order.iter().copied().filter(|page| *page != own && !self.is_page_around(own, *page)).collect() };
        let in_pane_window: Option<PageId> = self.windows.pane_views.iter().find(|view| view.place.contains(at)).map(|view| view.page);
        self.stack.order.iter().copied().filter(|page| *page != own && !self.is_page_around(own, *page) && (Some(*page) == in_pane_window || !(self.sleeper_count != 0 && self.is_in_hidden_box(*page)))).collect()
    }

    /// Whether window `over` shows the page whose pane window window `id`
    /// shows: the window the page lies in while its box is drawn
    /// (`window_with`), or a window with another pane window of that page.
    ///
    /// Needed by a loop that moves window `id` with the pointer: over such
    /// a window the pane goes back among its page's panes
    /// (`drop_pane_window`), over any other it is offered to the pages
    /// there (`drop_pane_window_outside`). A project's page behind another
    /// tab is in its window and shows nothing there.
    pub fn is_page_of_pane_window_seen_in(&self, id: WindowId, over: WindowId) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        self.pane_view(over).is_some_and(|other| other.page == view.page) || over == self.window_with(view.page) && !self.is_in_hidden_box(view.page)
    }

    /// The window that page `id` lies in: the one that shows the pane window
    /// its box is in, or that of a page it is in, however deep, and else the
    /// window whose pages it is among.
    ///
    /// Needed for a page with a `Dock` in a pane of another page's `Dock`,
    /// as a project in a window of its own: its files go back to it there,
    /// and not in the window the project left.
    fn window_with(&self, id: PageId) -> WindowId {
        let mut page: PageId = id;
        while let Some((parent, node)) = self.parent_of[page.index()] {
            let parent_ui: &PageUi = self.stack.get(parent);
            if node != gogo_ui::NO_NODE
                && let Some(pane_window) = parent_ui.runtime.pane_window_of(&parent_ui.page, node)
                && let Some(view) = self.windows.pane_views.iter().find(|view| view.page == parent && view.pane_window == pane_window)
            {
                return view.id;
            }
            page = parent;
        }
        self.facts.window_id_of(id)
    }

    /// Shows where the panes of the pane window that window `id` shows land
    /// in ANOTHER page, one of the window whose turn it is, if the person
    /// lets go of window `id` with the pointer at `at`: the mark of a Dock
    /// there whose line says `on:pane_from_outside=`. `at` is a point of
    /// the window in turn, or of the rectangle that a pane window of one of
    /// its pages shows, as `drop_pane_window` takes it. `None` takes the
    /// mark away.
    ///
    /// Needed by a loop that moves the window with the pointer over a
    /// window of another page, as a file of one project over another
    /// project's panes, or over that project's file in a window of its own.
    ///
    /// Returns whether a mark shows: let go there, that page hears the
    /// drop (`drop_pane_window_outside`).
    #[cold]
    #[inline(never)]
    pub fn show_outside_pane_landing(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        door!(self.show_outside_pane_landing_body(id: WindowId, at: Option<PointEpx>) -> bool)
    }

    fn show_outside_pane_landing_body(&mut self, id: WindowId, at: Option<PointEpx>) -> bool {
        let Some(view) = self.pane_view(id) else { return false };
        let has_panes: bool = !self.stack.get(view.page).runtime.pane_window_panes(view.pane_window).is_empty();
        let pages: Vec<PageId> = self.pages_under_outside_pane(view.page, at);
        self.show_landing_in_pages(&pages, at.filter(|_| has_panes))
    }

    /// Shows, in the first of `pages` whose Dock takes panes from outside,
    /// where one lands that is let go at `at`; `None`: no mark.
    ///
    /// Returns whether a mark shows.
    pub(super) fn show_landing_in_pages(&mut self, pages: &[PageId], at: Option<PointEpx>) -> bool {
        let mut lands: bool = false;
        for page in pages {
            let page: &mut PageUi = self.stack.get_mut(*page);
            // The first page that takes it shows the mark; the others none.
            let at: Option<PointEpx> = at.filter(|_| !lands).map(|at| page.to_page(at));
            lands |= page.runtime.show_outside_pane_landing(&page.page, page.kept.rects(), at);
        }
        lands
    }

    /// The person let go of window `id`, which shows a pane window, with the
    /// pointer at `at` (a point as `show_outside_pane_landing` takes it),
    /// over ANOTHER page than the pane window's own, one of the window
    /// whose turn it is. A page there with a Dock that takes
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
        let panes: Vec<gogo_ui::dock::OutsidePane> = self.stack.get(view.page).runtime.pane_window_panes(view.pane_window);
        let pages: Vec<PageId> = self.pages_under_outside_pane(view.page, Some(at));
        !panes.is_empty() && self.drop_panes_in_pages(&pages, view.page, panes, at)
    }

    /// The person let go of `panes` of page `own` at `at`: the first of
    /// `pages` whose Dock takes panes from outside there hears it.
    ///
    /// Returns whether one did.
    pub(super) fn drop_panes_in_pages(&mut self, pages: &[PageId], own: PageId, panes: Vec<gogo_ui::dock::OutsidePane>, at: PointEpx) -> bool {
        for page in pages.iter().copied() {
            let page_ui: &mut PageUi = self.stack.get_mut(page);
            let at: PointEpx = page_ui.to_page(at);
            if let Some(event) = page_ui.runtime.drop_outside_pane(&page_ui.page, page_ui.kept.rects(), at) {
                self.hand_outside_panes(page, event, own, panes);
                return true;
            }
        }
        false
    }

    /// Hands page `page` its event `on:pane_from_outside=` for `panes` of page
    /// `own`.
    pub(super) fn hand_outside_panes(&mut self, page: PageId, event: gogo_ui::Event, own: PageId, panes: Vec<gogo_ui::dock::OutsidePane>) {
        self.nav.panes_from_outside = Some(Box::new((own, panes)));
        self.hand_events(page, &[event]);
        self.nav.panes_from_outside = None;
        if self.stack.contains(page) {
            self.stack.get_mut(page).runtime.forget_outside_landing();
        }
    }

    /// The window that shows a pane window at `at`, a point beside the pages,
    /// and the corner its boxes lie at.
    pub(super) fn pane_window_at(&self, at: PointEpx) -> Option<(WindowId, PointEpx)> {
        self.windows.pane_views.iter().find(|view| view.place.contains(at)).map(|view| (view.id, view.place.origin()))
    }

    /// Whether the page whose pane window the window `id` shows is among
    /// the pages of its own window this frame: the loop hides the window
    /// while it is not, as under a page that covers the whole window.
    ///
    /// A page in a box that is not drawn, as a project's behind another
    /// tab, is among them: its panes' windows stay on the screen.
    pub fn is_pane_window_shown(&self, id: WindowId) -> bool {
        self.pane_view(id).is_some_and(|view| self.is_drawn_in(self.facts.window_id_of(view.page), view.page))
    }

    /// The draw commands of the window `id`, which shows a pane window: its
    /// page's and those of the pages in the page's boxes, moved so that the
    /// pane window's corner is the window's.
    ///
    /// Returns `None` for a window that shows no pane window.
    #[cfg(feature = "gpu")]
    pub fn pane_window_lists(&self, id: WindowId) -> Option<PaneWindowLists<'_, A>> {
        let view: PaneView = self.pane_view(id)?;
        Some(PaneWindowLists { program: self, view })
    }
}

/// What a window that shows a pane window draws
/// (`Program::pane_window_lists`).
#[cfg(feature = "gpu")]
pub struct PaneWindowLists<'a, A> {
    program: &'a Program<A>,
    view: PaneView,
}

#[cfg(feature = "gpu")]
impl<A> gogo_wgpu::DrawLists for PaneWindowLists<'_, A> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[gogo_ui::Draw], &'a gogo_ui::Page)) {
        // One list at a time: each is handed on before the next is made.
        let mut moved: Vec<gogo_ui::Draw> = Vec::new();
        let corner: PointEpx = self.view.place.origin();
        self.program.list_page_and_children(self.view.page, false, Some(self.view.page), &mut |draws, page| {
            moved.clear();
            moved.extend(draws.iter().map(|draw| draw.posed(-corner.x, -corner.y, 1.0)));
            f(&moved, page);
        });
        self.program.list_drag_label(self.view.id, self.view.place.size(), f);
    }
}
