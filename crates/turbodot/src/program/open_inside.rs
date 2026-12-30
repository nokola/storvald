//! Pages opened inside a `ChildPage` box, over the page the box shows, each
//! with the one under it to go back to: `open_pages_inside=true` on the box,
//! `Nav::open_inside`, `Nav::back_to_first`.
//!
//! Needed so a program's own title bar, its bar at the bottom or its player
//! stays while pages come and go beside it: a page the back stack holds covers
//! the whole window.
//!
//! An opened page is a child page of the page the box is on, as the page under
//! it is, and comes after it in `child_order`, so it is drawn over it. While it
//! comes in, both are drawn. The two play their `page_transition` as two pages
//! of the window do: the page under exits, the new one may wait for that, and
//! a shared item flies from one to the other. In place, the new page hides
//! what is under it: those pages
//! are asleep, as the pages of tabs not picked are. `opened_over` says which
//! page each is over; the lowest of them is the box's own, kept under a tab's
//! key or set there.

use crate::App;

use super::*;

impl<A: App> Program<A> {
    /// The box that pages opened by page `asker` open in: the nearest one
    /// around it that says `open_pages_inside=true`, and its page. `None`:
    /// they cover the window.
    pub(super) fn box_for_pages_of(&self, asker: Option<PageId>) -> Option<(PageId, NodeId)> {
        let mut page: PageId = asker.filter(|id| self.stack.contains(*id))?;
        while let Some((parent, node)) = self.parent_of[page.index()] {
            // Kept off screen: in no box.
            if node == NO_NODE {
                return None;
            }
            let ui: &PageUi = self.stack.get(parent);
            if ui.runtime.resolved().get(&ui.page, node, prop::OPEN_PAGES_INSIDE).unwrap_or(false) {
                return Some((parent, node));
            }
            page = parent;
        }
        None
    }

    /// The page that page `id` was opened over, in the same box.
    pub(super) fn page_under(&self, id: PageId) -> Option<PageId> {
        self.opened_over.get(id.index()).copied().flatten()
    }

    /// The page opened over page `id`, in the same box.
    pub(super) fn page_over(&self, id: PageId) -> Option<PageId> {
        self.child_order.iter().copied().find(|other| self.page_under(*other) == Some(id))
    }

    /// The lowest page under page `id` in its box: the box's own.
    pub(super) fn first_page_under(&self, id: PageId) -> PageId {
        let mut first: PageId = id;
        while let Some(under) = self.page_under(first) {
            first = under;
        }
        first
    }

    /// The topmost page over page `id` in its box.
    pub(super) fn last_page_over(&self, id: PageId) -> PageId {
        let mut last: PageId = id;
        while let Some(over) = self.page_over(last) {
            last = over;
        }
        last
    }

    /// Whether page `id` hides all of what is under it: not an overlay.
    pub(super) fn is_fullscreen(&self, id: PageId) -> bool {
        self.objects[id.index()].as_ref().is_some_and(|object| object.kind(self.stack.get(id)) == PageKind::Fullscreen)
    }

    /// Opens `fresh` in box `node` of page `parent`, over the page it shows,
    /// which hears `covered` as a page of the back stack does. An empty box
    /// shows `fresh` as its own page: there is nothing to go back to.
    pub(super) fn open_inside(&mut self, parent: PageId, node: NodeId, fresh: Box<dyn PageObject<A>>) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        self.end_ways_in(parent, node);
        let Some(under) = self.child_at(parent, node) else {
            self.set_child_page(parent, node, fresh);
            return;
        };
        self.close_menu();
        self.drop_focus_with_children(under, FocusToDrop::Caret);
        self.call_with_children(under, |page, host| page.covered(host));
        *slot_of(&mut self.is_passed, under) = true;
        let id: PageId = self.live_page_for(fresh, Arrival::Plays, Some((parent, node)));
        *slot_of(&mut self.opened_over, id) = Some(under);
        self.comes_into_box(id, parent, Some(under));
    }

    /// The page box `node` of page `parent` shows leaves unasked, and `fresh`
    /// opens in its place: over the same page, or kept under the same key.
    pub(super) fn replace_inside(&mut self, parent: PageId, node: NodeId, fresh: Box<dyn PageObject<A>>) {
        self.end_ways_in(parent, node);
        let Some(leaving) = self.child_at(parent, node) else {
            self.set_child_page(parent, node, fresh);
            return;
        };
        let under: Option<PageId> = slot_of(&mut self.opened_over, leaving).take();
        let key: Option<ItemKey> = slot_of(&mut self.kept_key, leaving).take();
        *slot_of(&mut self.is_passed, leaving) = true;
        self.start_replaced_leave(leaving);
        let id: PageId = self.live_page_for(fresh, Arrival::Plays, Some((parent, node)));
        *slot_of(&mut self.opened_over, id) = under;
        *slot_of(&mut self.kept_key, id) = key;
        // Over the one that leaves, as in the window.
        self.comes_into_box(id, parent, None);
        self.stay_under(leaving, id);
        self.end_ways();
    }

    /// Page `id`, just opened in a box of page `parent`, shows: drawn over
    /// what the box showed, on its way in when its root says how.
    ///
    /// `covered`: the page it opens over, which takes part as a page of
    /// the window does (`Program::open`): its shared items are paired
    /// with those of page `id`, it plays its `forward_exit` when page
    /// `id` is fullscreen, and page `id` waits for that exit when the
    /// slot says so. `None`: page `id` takes the place of a page that
    /// leaves by itself.
    fn comes_into_box(&mut self, id: PageId, parent: PageId, covered: Option<PageId>) {
        self.put_last(id);
        self.assets.note_mouse_capture_news();
        self.stack.get_mut(id).opened_at = self.window.pressed_at;
        if let Some(covered) = covered {
            // Before either page plays a slot: a shared item that is
            // held takes no part in its page's exit.
            self.pair_shared_items(id, PageSlot::ForwardEnter, covered);
            if self.is_fullscreen(id) && self.has_page_transition(id) {
                self.start_way(covered, Way::IsCovered, PageSlot::ForwardExit);
            }
        }
        if !self.start_enter(id, Way::ComesIn, PageSlot::ForwardEnter, covered) {
            self.rest_under(id);
        }
        self.order_with_parent(id, parent);
        self.to_arrive.push(id);
        self.call_with_children(id, |page, host| page.show(host));
    }

    /// Page `id` leaves its box, asked by a back request or unasked: the page
    /// under it shows again. Nothing for a page that was opened over none.
    pub(super) fn leave_inside(&mut self, id: PageId) {
        let Some((parent, node)) = self.parent_of[id.index()] else { return };
        self.end_ways_in(parent, node);
        let Some(under) = slot_of(&mut self.opened_over, id).take() else { return };
        *slot_of(&mut self.is_passed, id) = true;
        *slot_of(&mut self.is_passed, under) = false;
        self.wake_from(under);
        self.assets.note_mouse_capture_news();
        let is_fullscreen: bool = self.is_fullscreen(id);
        // Read before the page leaves: one gone at once is freed.
        let does_under_come_back: bool = is_fullscreen && self.has_page_transition(id);
        // Before either page plays a slot, as in the window
        // (`Program::leave`).
        if does_under_come_back {
            self.pair_shared_items(under, PageSlot::BackEnter, id);
        }
        self.note_back_press(id, under);
        let exiting: Option<PageId> = self.start_leave(id, PageSlot::BackExit).then_some(id);
        if does_under_come_back {
            self.start_enter(under, Way::ComesBack, PageSlot::BackEnter, exiting);
        }
        self.order_with_parent(under, parent);
        self.to_arrive.push(under);
        self.call_with_children(under, |page, host| page.show(host));
    }

    /// Box `node` of page `parent` shows its own page again: the topmost page
    /// opened over it leaves, those between go unseen (`Nav::back_to_first`).
    pub(super) fn back_to_first(&mut self, parent: PageId, node: NodeId) {
        if !self.stack.contains(parent) {
            return; // asking page was freed before its request's turn
        }
        let Some(top) = self.child_at(parent, node) else { return };
        let first: PageId = self.first_page_under(top);
        while let Some(between) = self.page_under(top).filter(|under| *under != first) {
            let under: Option<PageId> = self.page_under(between);
            *slot_of(&mut self.opened_over, top) = under;
            self.end_child_page(between);
        }
        self.leave_inside(top);
    }

    /// Frees page `id` of a box with the pages opened over it, topmost first.
    pub(super) fn end_with_pages_over(&mut self, id: PageId) {
        while let Some(over) = self.page_over(id) {
            self.end_with_pages_over(over);
        }
        self.end_child_page(id);
    }

    /// Page `id` is in place in its box: the pages it hides go asleep. They
    /// heard `covered` as it opened.
    pub(super) fn rest_under(&mut self, id: PageId) {
        let mut over: PageId = id;
        let mut is_hidden: bool = self.is_fullscreen(id);
        while let Some(under) = self.page_under(over).filter(|under| !is_set(&self.is_asleep, *under)) {
            if is_hidden {
                self.fall_asleep(under);
            }
            // Under an overlay a page shows, and hides those under itself.
            is_hidden |= self.is_fullscreen(under);
            over = under;
        }
    }

    /// Wakes page `id` of a box, and the pages that show under it: those under
    /// overlays, down to the first page that hides the rest.
    pub(super) fn wake_from(&mut self, id: PageId) {
        let mut at: Option<PageId> = Some(id);
        while let Some(page) = at.filter(|page| is_set(&self.is_asleep, *page)) {
            *slot_of(&mut self.is_asleep, page) = false;
            self.sleeper_count -= 1;
            at = if self.is_fullscreen(page) { None } else { self.page_under(page) };
        }
    }

    /// Ends the ways of the pages in box `node` of page `parent` that are on
    /// one, in this call: what leaves is gone, what comes in is in place,
    /// and a page that waited for an exit is in place too. Each slot that
    /// played is at its end (`Runtime::end_page_slots_now`), and no shared
    /// item of the box's pages flies on.
    ///
    /// Needed before the box shows another page: each of its lists then says
    /// what the box is to show, with nothing half done, and the next
    /// transition starts from pages that have arrived (`end_ways_now` does
    /// the same for the window's pages).
    pub(super) fn end_ways_in(&mut self, parent: PageId, node: NodeId) {
        let is_in_box = |program: &Program<A>, id: PageId| -> bool { program.parent_of[id.index()] == Some((parent, node)) };
        let mut flights: Vec<SharedFlight> = std::mem::take(&mut self.window.shared_flights);
        flights.retain(|flight| !is_in_box(self, flight.entering) && !is_in_box(self, flight.exiting));
        self.window.shared_flights = flights;
        // A page that waited starts as its exit ends, and is ended in the
        // next round.
        loop {
            let moving: Vec<PageId> = self.window.on_their_way.iter().map(|moving| moving.page).filter(|id| is_in_box(self, *id)).collect();
            let is_any_waiting: bool = self.window.waiting_to_enter.iter().any(|waiting| is_in_box(self, waiting.page));
            if moving.is_empty() && !is_any_waiting {
                break;
            }
            for id in moving {
                let PageUi { page, runtime, .. } = self.stack.get_mut(id);
                runtime.end_page_slots_now(page);
            }
            if !self.end_ways() {
                break;
            }
        }
        // What stayed on a way with nothing left to play.
        while let Some(at) = self.window.on_their_way.iter().position(|moving| is_in_box(self, moving.page)) {
            let ended: PageOnItsWay = self.window.on_their_way.remove(at);
            self.end_way(ended);
        }
    }

    /// Takes page `id` out of the box it was opened in, for a cached page: it
    /// may open next in the window, or in another box.
    pub(super) fn take_out_of_box(&mut self, id: PageId) {
        if self.parent_of[id.index()].take().is_none() {
            return;
        }
        self.child_order.retain(|other| *other != id);
        self.forget_box_of(id);
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        page_ui.viewport = None;
        page_ui.fit = None;
        page_ui.screen = None;
    }

    /// Forgets where page `id` was in a box: it is gone, or in none now.
    pub(super) fn forget_box_of(&mut self, id: PageId) {
        if let Some(under) = self.opened_over.get_mut(id.index()) {
            *under = None;
        }
        if let Some(is_passed) = self.is_passed.get_mut(id.index()) {
            *is_passed = false;
        }
        self.to_arrive.retain(|other| *other != id);
    }

    /// Puts page `id` last among the child pages, with its own after it: over
    /// the others of its box, and laid out after its parent page.
    pub(super) fn put_last(&mut self, id: PageId) {
        self.child_order.retain(|other| *other != id);
        self.child_order.push(id);
        let children: Vec<PageId> = self.child_order.iter().copied().filter(|child| self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id)).collect();
        for child in children {
            self.put_last(child);
        }
    }

    /// Puts what changed in a box of page `parent` into draw order; page `id`
    /// out of it while that page is not drawn.
    fn order_with_parent(&mut self, id: PageId, parent: PageId) {
        if self.stack.is_ordered(parent) {
            self.order_drawn_pages();
        } else {
            self.order_remove_with_children(id);
        }
    }

    /// The page opened in a box of page `top`, or of a page in it, that
    /// answers a back request: the last one opened that a press could reach.
    ///
    /// Not one under a part of its parent page that lies over the box and
    /// takes the presses: a question over the page is answered first. Nor one
    /// in a pane of a `Dock` that is not in use: Esc in one pane leaves no
    /// page in the pane beside it.
    ///
    /// `asker`: the page whose code asked for back. Opened in a box itself, or
    /// in such a page, it is that one that answers, wherever it is.
    ///
    /// A page that still waits for the exit of the page it opened over
    /// answers too, though it is not drawn yet: the person asked for it
    /// a moment ago, and back takes that open back. Left out, back went
    /// to the page the box is on, and the whole page left.
    pub(super) fn opened_page_for_back(&self, top: PageId, asker: Option<PageId>) -> Option<PageId> {
        if self.opened_over.is_empty() {
            return None;
        }
        let answers = |id: PageId| {
            let is_waiting: bool = self.is_waiting_to_enter(id, None);
            let is_shown: bool = self.page_under(id).is_some() && !is_set(&self.is_passed, id) && (is_waiting || self.stack.is_ordered(id)) && self.is_page_around(top, id);
            is_shown && (is_waiting || self.stack.get(id).viewport.is_some_and(|viewport| !self.is_child_covered_at(id, viewport.center(), PageUi::hit)))
        };
        let last_opened = |is_meant: &dyn Fn(PageId) -> bool| self.child_order.iter().rev().copied().find(|id| is_meant(*id) && answers(*id));
        let of_asker: Option<PageId> = asker.and_then(|asker| last_opened(&|id| id == asker || self.is_page_around(id, asker)));
        of_asker.or_else(|| last_opened(&|id| !self.is_beside_pane_in_use(id)))
    }

    /// The next page in a box that is in place and has not heard `arrived`.
    pub(super) fn take_page_to_arrive(&mut self) -> Option<PageId> {
        while let Some(id) = self.to_arrive.pop() {
            if self.stack.contains(id) && !is_set(&self.is_asleep, id) && !is_set(&self.is_passed, id) {
                return Some(id);
            }
        }
        None
    }
}
