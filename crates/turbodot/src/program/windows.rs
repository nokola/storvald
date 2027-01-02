//! A program's windows beside its first: the list of them, whose turn it is,
//! and how one opens and closes.
//!
//! Needed so every window's pages are in the one program. `Program::window`
//! holds the pages, size and mouse of one window at a time, the window whose
//! turn it is; the others wait here. A call that is for another window gives
//! it the turn first (`Program::in_window`), so the code that lays out, draws
//! and touches pages is the same for every window.
//!
//! A page's own calls need no turn: its host reads its own window
//! (`DeviceRef::page`), and what it asks of `Nav` is carried out in its window
//! (`Program::turn_to_asker`).

use gogo_ui::{EpxPerDp, Orientation, ScreenClass};

use super::{Arrival, Program, WindowPages};
use crate::app::App;
use crate::device_facts::{ProgramFacts, WindowFacts};
use crate::door::door;
use crate::page::{MakePage, Request};
use crate::pages::{PageId, PagePlatform};
use crate::screen::{EdgesEpx, PointEpx, SizeEpx};
use crate::windows::{WindowId, WindowName, WindowOptions, WindowsAsk};

/// A program's windows but the one whose turn it is.
#[derive(Default)]
pub(crate) struct Windows {
    /// Each window whose turn it is not. Empty in a program with one window.
    waiting: Vec<WaitingWindow>,
    /// The name of each open window but the first.
    names: Vec<(WindowId, WindowName)>,
    /// What the loop has not taken yet (`Program::take_windows_ask`).
    pub(super) asks: Vec<WindowsAsk>,
    /// How many windows were opened after the first. An id is used once: an
    /// ask about a closed window finds none.
    pub(super) opened_count: u32,
    /// True where the host shows one window alone (`Program::set_shows_one_window`).
    pub(super) shows_one_window: bool,
    /// Each page that stands in for a window, with that window's name:
    /// `Nav::show_window` opened it over the page that asked, where the host
    /// shows one window alone.
    stand_ins: Vec<(WindowName, PageId)>,
    /// The name of the window whose page is being made to stand in for it.
    /// The first page made takes it (`note_window_of`).
    stand_in_due: Option<WindowName>,
    /// Each window that shows a pane window of a page
    /// (`program::pane_windows`).
    pub(super) pane_views: Vec<super::pane_windows::PaneView>,
    /// Each child page whose box lies in a pane window while the box of its
    /// own parent page is not drawn: a window shows it, so it never heard
    /// that it is covered (`Program::follow_page_in_pane_window`).
    pub(super) shown_by_pane_window: Vec<PageId>,
    /// Each child page that its box keeps behind the page it shows now,
    /// and not asleep, because windows show pane windows of it
    /// (`Program::put_behind`).
    pub(super) pages_behind: Vec<PageId>,
    /// A page just took a dragged pane that the person let go of outside every
    /// window, and the pane's window is not asked for yet
    /// (`Program::is_dragged_pane_opening`).
    pub(super) is_dragged_pane_opening: bool,
}

/// What the program keeps of a window while another has the turn.
struct WaitingWindow {
    id: WindowId,
    pages: WindowPages,
    /// `PageStack::order` of its pages.
    order: Vec<PageId>,
    screen: ScreenOfWindow,
}

/// What a page's layout reads of its window's screen (`PagePlatform`).
#[derive(Clone, Copy)]
struct ScreenOfWindow {
    safe: EdgesEpx,
    orientation: Orientation,
    class: ScreenClass,
    epx_per_dp: EpxPerDp,
}

impl ScreenOfWindow {
    fn of_size(size: SizeEpx) -> ScreenOfWindow {
        ScreenOfWindow { safe: EdgesEpx::ZERO, orientation: Orientation::from_view(size), class: ScreenClass::from_view(size), epx_per_dp: EpxPerDp::ONE }
    }

    /// Swaps this with what `platform` has.
    fn swap_with(&mut self, platform: &mut PagePlatform) {
        std::mem::swap(&mut self.safe, &mut platform.safe);
        std::mem::swap(&mut self.orientation, &mut platform.orientation);
        std::mem::swap(&mut self.class, &mut platform.class);
        std::mem::swap(&mut self.epx_per_dp, &mut platform.epx_per_dp);
    }
}

impl<A: App> Program<A> {
    /// The window whose turn it is: the one `frame`, a touch and a key are for.
    pub fn window_in_turn(&self) -> WindowId {
        self.facts.window_in_turn
    }

    /// The open window a page named `name` (`Nav::show_window`).
    pub fn window_named(&self, name: &WindowName) -> Option<WindowId> {
        self.windows.names.iter().find(|(_, of)| of == name).map(|(id, _)| *id)
    }

    /// Whether the pages of window `id` that are drawn this frame include
    /// `page` (`PageStack::order`), whichever window has the turn.
    pub(super) fn is_drawn_in(&self, id: WindowId, page: PageId) -> bool {
        if id == self.facts.window_in_turn {
            return self.stack.is_ordered(page);
        }
        self.windows.waiting.iter().find(|waiting| waiting.id == id).is_some_and(|waiting| waiting.order.contains(&page))
    }

    /// Whether window `id` is open. The first window always is.
    pub fn has_window(&self, id: WindowId) -> bool {
        id == self.facts.window_in_turn || self.windows.waiting.iter().any(|waiting| waiting.id == id)
    }

    /// How many windows the program has, the first one counted.
    pub fn window_count(&self) -> usize {
        self.windows.waiting.len() + 1
    }

    /// Calls `call` with window `id` in turn: `frame_window_pages`, a touch,
    /// a key and `ui` in it are that window's. The turn goes back after.
    ///
    /// Needed by a test and by the loop: each hands a window its input and
    /// reads its pages, with the calls it has for the first window.
    ///
    /// WARNING: `call` must not close window `id` (`close_window`).
    ///
    /// Returns `None`, with `call` not run, when no such window is open.
    pub fn in_window<R>(&mut self, id: WindowId, call: impl FnOnce(&mut Program<A>) -> R) -> Option<R> {
        if !self.has_window(id) {
            return None;
        }
        let before: WindowId = self.turn_to(id);
        let result: R = call(self);
        self.turn_to(before);
        Some(result)
    }

    /// Gives window `id` the turn. Does nothing for a window that is not
    /// open, or whose turn it is.
    ///
    /// Returns the window whose turn it was: the caller gives it back.
    pub(crate) fn turn_to(&mut self, id: WindowId) -> WindowId {
        door!(self.turn_to_body(id: WindowId) -> WindowId)
    }

    fn turn_to_body(&mut self, id: WindowId) -> WindowId {
        let before: WindowId = self.facts.window_in_turn;
        if id == before {
            return before;
        }
        let Some(waiting) = self.windows.waiting.iter_mut().find(|waiting| waiting.id == id) else { return before };
        std::mem::swap(&mut self.window, &mut waiting.pages);
        std::mem::swap(&mut self.stack.order, &mut waiting.order);
        waiting.screen.swap_with(&mut self.platform);
        waiting.id = before;
        // Through one reference: with live code `facts` is behind a wrapper,
        // and two of its fields are not borrowed apart through it.
        let facts: &mut ProgramFacts = &mut self.facts;
        if let Some((of, of_window)) = facts.windows_waiting.iter_mut().find(|(of, _)| *of == id) {
            std::mem::swap(&mut facts.window, of_window);
            *of = before;
        }
        facts.window_in_turn = id;
        before
    }

    /// Gives the turn to the window page `asker` is in, for what it asked of
    /// `Nav`. One compare in a program with one window.
    ///
    /// Returns the window to give the turn back to; `None` when the turn
    /// did not change.
    #[inline]
    pub(super) fn turn_to_asker(&mut self, asker: Option<PageId>) -> Option<WindowId> {
        if self.windows.waiting.is_empty() {
            return None;
        }
        let of_asker: WindowId = self.facts.window_id_of(asker?);
        (of_asker != self.facts.window_in_turn).then(|| self.turn_to(of_asker))
    }

    /// Writes down that new page `id` is in the window whose turn it is.
    ///
    /// A program that never opened a second window keeps no list.
    #[inline]
    pub(super) fn note_window_of(&mut self, id: PageId) {
        if self.windows.stand_in_due.is_some() {
            self.note_stand_in(id);
        }
        let in_turn: WindowId = self.facts.window_in_turn;
        let of_page: &mut Vec<WindowId> = &mut self.facts.window_of_page;
        if of_page.len() <= id.index() {
            if in_turn == WindowId::FIRST {
                return;
            }
            of_page.resize(id.index() + 1, WindowId::FIRST);
        }
        of_page[id.index()] = in_turn;
    }

    /// Writes down that new page `id` stands in for the window whose name
    /// waits (`Windows::stand_in_due`).
    #[cold]
    #[inline(never)]
    fn note_stand_in(&mut self, id: PageId) {
        if let Some(name) = self.windows.stand_in_due.take() {
            self.windows.stand_ins.push((name, id));
        }
    }

    /// Whether page `id` stands in for a window (`Windows::stand_ins`). Its
    /// `TitleBar` is no window's title bar then.
    #[inline]
    pub(crate) fn is_stand_in(&self, id: PageId) -> bool {
        !self.windows.stand_ins.is_empty() && self.windows.stand_ins.iter().any(|(_, page)| *page == id)
    }

    /// Forgets that page `id`, which is gone, stood in for a window: a page
    /// made later may take its id.
    #[inline]
    pub(super) fn forget_stand_in(&mut self, id: PageId) {
        if !self.windows.stand_ins.is_empty() {
            self.windows.stand_ins.retain(|(_, page)| *page != id);
        }
    }

    /// The name of the window that page `asker` stands in for: `asker`
    /// itself, or a page it is a child page of. `None` for a page of a real
    /// window.
    fn stand_in_name_of(&self, asker: PageId) -> Option<WindowName> {
        if self.windows.stand_ins.is_empty() {
            return None;
        }
        let mut at: Option<PageId> = Some(asker);
        while let Some(id) = at {
            if let Some((name, _)) = self.windows.stand_ins.iter().find(|(_, page)| *page == id) {
                return Some(name.clone());
            }
            at = self.parent_of.get(id.index()).copied().flatten().map(|(parent, _)| parent);
        }
        None
    }

    /// Before a page that `asker` goes on to is made: when `asker` stands in
    /// for a window, the new page stands in for that window too.
    ///
    /// Needed so the pages a window's page opens close with it, and none of
    /// them is taken for a page of the first window.
    /// A name that waits already stays: `show_window` wrote it for this page.
    #[inline]
    pub(super) fn note_go_from_stand_in(&mut self, asker: Option<PageId>) {
        if !self.windows.stand_ins.is_empty() && self.windows.stand_in_due.is_none() {
            self.windows.stand_in_due = asker.and_then(|asker| self.stand_in_name_of(asker));
        }
    }

    /// After the page `Nav::go` asked for is made: no name waits for a page.
    #[inline]
    pub(super) fn forget_stand_in_due(&mut self) {
        self.windows.stand_in_due = None;
    }

    /// Goes back from the pages that stand in for a window, when page `asker`
    /// is one of them or a child page in one: what closing its window means
    /// where there is none.
    ///
    /// Needed because a page's ask to close its window means the window it
    /// is in, and a page that stands in for one is in the program's first:
    /// a press on its close button would close the whole program.
    ///
    /// Returns false for a page that stands in for no window: its ask is
    /// the host's.
    #[cold]
    #[inline(never)]
    pub(super) fn close_stand_in_of(&mut self, asker: PageId) -> bool {
        let Some(name) = self.stand_in_name_of(asker) else { return false };
        // One step back a page; a page that says no to back stays, and the
        // steps end.
        for _ in 0..self.windows.stand_ins.len() {
            let Some(top) = self.windows.stand_ins.iter().rev().find(|(of, _)| *of == name).map(|(_, page)| *page) else { break };
            self.carry_out_body(Request::Back { asker: Some(top) });
            if self.is_stand_in(top) {
                break;
            }
        }
        true
    }

    /// A number that changes when the pages of the window whose turn it is
    /// may draw another picture: one of them was laid out again, or they are
    /// other pages, or in another order.
    ///
    /// Needed by the loop, which draws a window but the first only when its
    /// picture may have changed.
    ///
    /// Gotcha: a page that moves with no new layout (its slide in) keeps its
    /// number; `frame_window_pages` says that it moves.
    pub fn picture_stamp_of_turn(&self) -> u64 {
        let mut stamp: u64 = 0;
        for id in &self.stack.order {
            stamp = stamp.wrapping_mul(31).wrapping_add(id.index() as u64 + 1);
            stamp = stamp.wrapping_mul(31).wrapping_add(u64::from(self.stack.get(*id).layouts));
        }
        stamp ^ self.drag_label_stamp()
    }

    /// Says whether the host shows one window alone: a phone, a program
    /// drawn with no GPU, a program shown inside another one.
    ///
    /// Needed so `Nav::show_window` still shows its page there: it opens over
    /// the page that asked, as `Nav::go` opens one.
    pub fn set_shows_one_window(&mut self, shows_one_window: bool) {
        self.windows.shows_one_window = shows_one_window;
        self.facts.shows_one_window = shows_one_window;
    }

    /// Says whether a window the host opens for a pane follows the pointer
    /// that dragged the pane's tab out of its Dock, until the person lets go
    /// (`WindowOptions::held_at`). False until said.
    ///
    /// Needed for where a dragged tab gets its window
    /// (`gogo_ui::Input::set_can_windows_follow_pointer`): at the edge of
    /// its strip with such a host, where the window then lands under the
    /// pointer; at the edge of its Dock with any other, where a new window
    /// stays where the system puts it.
    pub fn set_can_windows_follow_pointer(&mut self, can_windows_follow_pointer: bool) {
        self.stack.can_windows_follow_pointer = can_windows_follow_pointer;
    }

    /// Carries out `Nav::show_window`: opens a window named `name` with the
    /// page `make` gives, laid out for `options.size` until the loop says the
    /// window's own. A window of that name that is open comes to the front,
    /// and `make` does not run.
    pub(super) fn show_window(&mut self, asker: Option<PageId>, name: WindowName, options: WindowOptions, make: MakePage<A>) {
        if let Some(id) = self.window_named(&name) {
            self.windows.asks.push(WindowsAsk::BringToFront { id });
            return;
        }
        if self.windows.shows_one_window {
            // The one that stands in for it shows already.
            if self.windows.stand_ins.iter().any(|(of, _)| *of == name) {
                return;
            }
            self.windows.stand_in_due = Some(name);
            self.carry_out_one(Request::Go { page: make(), asker });
            return;
        }
        let opener: WindowId = asker.map_or(self.facts.window_in_turn, |page| self.facts.window_id_of(page));
        self.windows.opened_count += 1;
        let id: WindowId = WindowId(self.windows.opened_count);
        let mut pages: WindowPages = WindowPages::new();
        // The opener's, until the loop says the scale of the screen it opens on.
        pages.px_per_epx = self.window.px_per_epx;
        self.windows.waiting.push(WaitingWindow { id, pages, order: Vec::new(), screen: ScreenOfWindow::of_size(options.size) });
        self.facts.windows_waiting.push((id, WindowFacts::new()));
        self.windows.names.push((id, name.clone()));
        let before: WindowId = self.turn_to(id);
        self.set_size(options.size);
        // What the page asks while it is made is carried out after this ask,
        // in its window (`turn_to_asker`).
        self.open(make(), Arrival::Plays, None, None);
        self.turn_to(before);
        self.windows.asks.push(WindowsAsk::Open { id, name, options, opener });
    }

    /// Asks the loop to close window `id`: `take_windows_ask` frees its pages
    /// and hands the ask on. The first window closes with the program
    /// (`Platform::close_window`).
    ///
    /// Needed apart from `close_window`: a page asks while its own function
    /// runs, in its window's turn.
    pub(crate) fn ask_to_close_window(&mut self, id: WindowId) {
        let ask: WindowsAsk = WindowsAsk::Close { id };
        if id != WindowId::FIRST && self.has_window(id) && !self.windows.asks.contains(&ask) {
            self.windows.asks.push(ask);
        }
    }

    /// Carries out `Nav::close_window`.
    pub(super) fn ask_to_close_window_named(&mut self, name: &WindowName) {
        if let Some(id) = self.window_named(name) {
            self.ask_to_close_window(id);
        } else if let Some(page) = self.windows.stand_ins.iter().find(|(of, _)| of == name).map(|(_, page)| *page) {
            self.close_stand_in_of(page);
        }
    }

    /// Asks the loop to move the window named `name` with the pointer that
    /// is down in it (`Nav::move_window_with_pointer`). Nothing for the
    /// first window, which has no name, and for a name no window has.
    #[cold]
    #[inline(never)]
    pub(super) fn ask_window_to_follow_pointer(&mut self, name: &WindowName) {
        if let Some(id) = self.window_named(name).filter(|id| *id != WindowId::FIRST) {
            self.windows.asks.push(WindowsAsk::FollowPointer { id });
        }
    }

    /// The oldest thing the program asks of the loop about its windows.
    /// For `WindowsAsk::Close` the window's pages are freed before it is
    /// handed out.
    ///
    /// WARNING: not inside `in_window`: a close ends that window's turn.
    pub fn take_windows_ask(&mut self) -> Option<WindowsAsk> {
        if self.windows.asks.is_empty() {
            return None;
        }
        let ask: WindowsAsk = self.windows.asks.remove(0);
        if let WindowsAsk::Close { id } = ask {
            self.close_window(id);
        }
        Some(ask)
    }

    /// Whether the pages of window `id` let it close (`Page::may_close`).
    /// True for a window that is not open.
    pub fn may_close_window(&mut self, id: WindowId) -> bool {
        door!(self.may_close_window_body(id: WindowId) -> bool)
    }

    fn may_close_window_body(&mut self, id: WindowId) -> bool {
        let pages: Vec<PageId> = (0..self.objects.len()).map(PageId::from_index).filter(|page| self.objects[page.index()].is_some() && self.stack.contains(*page) && self.facts.window_id_of(*page) == id).collect();
        let may_close: bool = pages.into_iter().all(|page| self.call(page, |page, host| page.may_close(host)));
        self.carry_out_requests();
        may_close
    }

    /// Tells the pages of the window whose turn it is that its screen changed
    /// (`Page::screen_changed`): its size, or whether it is as large as its
    /// screen.
    ///
    /// Needed apart from `screen_changed`, which tells the program's state and
    /// every page: the screen of another window than the first is no news to
    /// them.
    pub fn window_screen_changed(&mut self) {
        door!(self.window_screen_changed_body())
    }

    fn window_screen_changed_body(&mut self) {
        let pages: Vec<PageId> = (0..self.objects.len()).map(PageId::from_index).filter(|page| self.objects[page.index()].is_some() && self.stack.contains(*page) && self.facts.is_in_turn(*page)).collect();
        for page in pages {
            self.call(page, |page, host| page.screen_changed(host));
        }
        self.carry_out_requests();
    }

    /// Tells the pages drawn in the window whose turn it is that the person
    /// let go of window `window` with the pointer at `at` of the window in
    /// turn (`Page::window_dropped_here`), then carries out what they ask.
    /// Called by the loop, for a window the pointer held
    /// (`WindowOptions::held_at`), and by a test.
    ///
    /// Does nothing when `window` is the one in turn, or no page named it.
    pub fn window_dropped_here(&mut self, window: WindowId, at: PointEpx) {
        door!(self.window_dropped_here_body(window: WindowId, at: PointEpx))
    }

    fn window_dropped_here_body(&mut self, window: WindowId, at: PointEpx) {
        if window == self.facts.window_in_turn {
            return;
        }
        let Some(name) = self.windows.names.iter().find(|(id, _)| *id == window).map(|(_, name)| name.clone()) else { return };
        // The pages that a frame calls. What they ask is carried out after
        // the last one: the list stays as it is until then.
        for i in 0..self.stack.order.len() {
            let page: PageId = self.stack.order[i];
            if self.sleeper_count != 0 && self.is_in_hidden_box(page) {
                continue;
            }
            self.call(page, |page, host| page.window_dropped_here(host, &name, at));
        }
        self.carry_out_requests();
    }

    /// Tells the pages drawn in the window whose turn it is that the pointer
    /// holds window `window` over that window, at `at` of it
    /// (`Page::window_held_here`); `None`: the pointer left the window in
    /// turn, or `window` was let go. Called by the loop at each move of a
    /// window the pointer holds, and by a test.
    ///
    /// Returns whether a page said that a drop there lands. False when
    /// `window` is the one in turn, or no page named it.
    pub fn window_held_here(&mut self, window: WindowId, at: Option<PointEpx>) -> bool {
        door!(self.window_held_here_body(window: WindowId, at: Option<PointEpx>) -> bool)
    }

    fn window_held_here_body(&mut self, window: WindowId, at: Option<PointEpx>) -> bool {
        if window == self.facts.window_in_turn {
            return false;
        }
        let Some(name) = self.windows.names.iter().find(|(id, _)| *id == window).map(|(_, name)| name.clone()) else { return false };
        let mut lands: bool = false;
        for i in 0..self.stack.order.len() {
            let page: PageId = self.stack.order[i];
            if self.sleeper_count != 0 && self.is_in_hidden_box(page) {
                continue;
            }
            self.call(page, |page, host| lands |= page.window_held_here(host, &name, at));
        }
        self.carry_out_requests();
        lands
    }

    /// Closes window `id`: each of its pages hears `window_closing`, then
    /// `left`, and is freed, and the window is no more. Does nothing for the first window and for one
    /// that is not open. No ask is left for the loop: it called.
    ///
    /// When `id` has the turn, the first window gets it.
    pub fn close_window(&mut self, id: WindowId) {
        door!(self.close_window_body(id: WindowId))
    }

    fn close_window_body(&mut self, id: WindowId) {
        if id == WindowId::FIRST || !self.has_window(id) {
            return;
        }
        let before: WindowId = self.turn_to(id);
        self.end_ways_now(None);
        // From the top: a page hears `left` before the one under it.
        let roots: Vec<PageId> = self.window.layers.iter().rev().chain(self.window.back_stack.iter().rev()).chain(self.window.backdrop.iter()).copied().collect();
        // First each hears that its window closes, and what the pages ask
        // then is carried out: a page that another window takes out here
        // (`Nav::move_child_page_here`) is none of this window's below.
        for page in &roots {
            self.call_with_every_child(*page, |page, host| page.window_closing(host));
        }
        self.carry_out_requests();
        for page in &roots {
            self.call_with_every_child(*page, |page, host| page.left(host));
        }
        // What a page asked while it left is carried out while its window is
        // there.
        self.carry_out_requests();
        for page in roots {
            if self.stack.contains(page) {
                self.free(page);
            }
        }
        // A cached page made in this window is in none now.
        for index in 0..self.facts.window_of_page.len() {
            if self.facts.window_of_page[index] == id {
                self.facts.window_of_page[index] = WindowId::FIRST;
            }
        }
        self.turn_to(WindowId::FIRST);
        self.windows.waiting.retain(|waiting| waiting.id != id);
        self.facts.windows_waiting.retain(|(of, _)| *of != id);
        self.windows.names.retain(|(of, _)| *of != id);
        self.windows.asks.retain(|ask| !matches!(ask, WindowsAsk::BringToFront { id: of } | WindowsAsk::Close { id: of } if *of == id));
        if before != id {
            self.turn_to(before);
        }
    }
}
