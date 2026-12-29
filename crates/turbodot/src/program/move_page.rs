//! A child page that moves, alive, from a box of one page into a box of
//! another, in the same window or in another one
//! (`Nav::move_child_page_here`).
//!
//! Needed for a tab torn out into a window of its own: what the tab shows
//! keeps its struct, its nodes, its scroll place and its child pages, and no
//! page is made again.
//!
//! The move is a page going asleep in one box and waking in another: it hears
//! `covered` where it was and `show` where it is now, as a page of a tab that
//! is not picked does.

use gogo_ui::{ItemKey, NodeId};

use super::{FocusToDrop, Program, is_set};
use crate::app::App;
use crate::device_facts::ProgramFacts;
use crate::page::ChildPageBoxId;
use crate::pages::PageId;
use crate::windows::WindowId;

impl<A: App> Program<A> {
    /// Carries out `Nav::move_child_page_here`: the page box `from` keeps
    /// under `key`, with the pages opened over it, is kept under `key` in box
    /// `node` of page `parent` from here on, and shows there. What that box
    /// showed goes asleep, or is freed when it has no key, as at
    /// `show_child_page`.
    ///
    /// Does nothing when `from` keeps no such page, when the box of `parent`
    /// keeps one under `key` already, or when the page would move into
    /// itself.
    ///
    /// WARNING: the window of `parent` must have the turn (`turn_to_asker`).
    pub(super) fn move_child_page_here(&mut self, parent: PageId, node: NodeId, from: ChildPageBoxId, key: ItemKey) {
        if !self.stack.contains(parent) || !self.stack.contains(from.page) || (from.page, from.node) == (parent, node) {
            return;
        }
        let Some(first) = self.kept_child(from.page, from.node, &key) else { return };
        if first == parent || self.is_page_around(first, parent) || self.kept_child(parent, node, &key).is_some() {
            return;
        }
        let top: PageId = self.last_page_over(first);

        // Where it was, in that window's turn: off screen, as a page whose
        // box shows another one. Its fields let go of the keyboard: the
        // window it leaves must not type into it.
        let to_window: WindowId = self.facts.window_in_turn;
        self.turn_to(self.facts.window_id_of(from.page));
        self.end_ways_in(from.page, from.node);
        if !is_set(&self.is_asleep, top) {
            self.put_asleep(top);
        }
        let mut moved: Vec<PageId> = Vec::new();
        let mut at: Option<PageId> = Some(top);
        while let Some(page) = at {
            self.drop_focus_with_children(page, FocusToDrop::Any);
            moved.push(page);
            at = self.page_under(page);
        }
        self.turn_to(to_window);

        // The lowest first: a page opened over another comes after it among
        // the child pages, and all of them after the page they are in now.
        for &page in moved.iter().rev() {
            self.parent_of[page.index()] = Some((parent, node));
            self.put_last(page);
            self.note_window_of_with_children(page, to_window);
        }

        // Where it is now: what the box showed makes room, and the page wakes.
        self.end_ways_in(parent, node);
        if let Some(shown) = self.child_at(parent, node) {
            let shown_first: PageId = self.first_page_under(shown);
            if self.kept_key.get(shown_first.index()).is_some_and(Option::is_some) {
                self.put_asleep(shown);
            } else {
                self.end_with_pages_over(shown_first);
            }
        }
        self.wake_from(top);
        if self.stack.is_ordered(parent) {
            self.order_drawn_pages();
        }
        self.call_with_children(top, |page, host| page.show(host));
    }

    /// Writes down that page `id` and every child page of it are in window
    /// `window`.
    fn note_window_of_with_children(&mut self, id: PageId, window: WindowId) {
        // Through one reference: with live code `facts` is behind a wrapper.
        let facts: &mut ProgramFacts = &mut self.facts;
        let of_page: &mut Vec<WindowId> = &mut facts.window_of_page;
        if of_page.len() <= id.index() && window != WindowId::FIRST {
            of_page.resize(id.index() + 1, WindowId::FIRST);
        }
        // A list shorter than the id says the first window.
        if let Some(of) = of_page.get_mut(id.index()) {
            *of = window;
        }
        for i in 0..self.child_order.len() {
            let child: PageId = self.child_order[i];
            if self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id) {
                self.note_window_of_with_children(child, window);
            }
        }
    }
}
