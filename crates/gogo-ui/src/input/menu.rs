//! How a `Menu` is opened, picked from and closed (`crate::menu`): the
//! mouse's right button, a finger held still, the menu key, and the keys its
//! items say. The open list of a `DropDown` is one too (`crate::drop_down`).

use super::{DeadZone, EventKind, EventList, Input, Key, LONG_PRESS_S, MOUSE_ID, Mods, Touch, event_action, hit, pointer_wire};
use super::{Buttons, Phase, Press, Tool};
use crate::document::SelectAsk;
use crate::frame::Frame;
use crate::layout::RectEpx;
use crate::menu::{MenuKeys, MenuPlace};
use crate::page::{Kind, NO_NODE, NodeId, Page, PropKey};
use crate::runtime::{Runtime, SELECTED};
use crate::units::PointEpx;

/// A finger that landed where a Menu opens, and lies still.
#[derive(Clone, Copy, Debug)]
pub(super) struct MenuHold {
    finger: u64,
    secs: f32,
}

/// Whether `node` is a Document that is typed in: it has a caret.
fn is_typed_in_document(page: &Page, rt: &Runtime, node: NodeId) -> bool {
    page.nodes[node].kind == Kind::Document && rt.is_editable(page, node)
}

/// Whether `node` is in the open Menu.
pub(super) fn is_in_open_menu(page: &Page, rt: &Runtime, node: NodeId) -> bool {
    rt.menu_place().is_some_and(|(menu, _)| page.is_under(node, menu))
}

impl Input {
    /// The press `t`, asked of the page's menus before anything else: one
    /// beside the open Menu closes it, and one of the right button opens the
    /// Menu of the node under it.
    ///
    /// Returns whether that was all it does. A press on the open Menu goes on
    /// to the item it is on.
    pub(super) fn press_for_menu(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, t: &Touch, events: &mut EventList) -> bool {
        self.menu_hold = None;
        if page.menus.is_empty() && page.drop_downs.is_empty() {
            return false;
        }
        let is_primary: bool = t.buttons.has(Buttons::PRIMARY);
        if rt.is_menu_open() {
            if hit(page, f, t.at, false).is_some_and(|node| is_in_open_menu(page, rt, node)) {
                return !is_primary;
            }
            rt.close_menu();
            if is_primary {
                return true;
            }
        }
        if t.id == MOUSE_ID {
            if is_primary || !t.buttons.has(Buttons::SECONDARY) {
                return false;
            }
            // A box that hears every button of the mouse hears this one.
            let hears_it: bool = hit(page, f, t.at, false).is_some_and(|node| pointer_wire(page, node).is_some() && f.look().ident(page, node, PropKey::MouseButtons) == Some("any"));
            return !hears_it && self.open_menu_at(page, rt, f, t.at, events);
        }
        // A finger held still on a text that is typed in selects the word
        // there, with the edit bar's Cut, Copy and Paste.
        if t.tool == Tool::Finger && hit(page, f, t.at, true).is_some_and(|node| !is_typed_in_document(page, rt, node) && rt.menu_over(page, node).is_some()) {
            self.menu_hold = Some(MenuHold { finger: t.id, secs: 0.0 });
        }
        false
    }

    /// Opens the Menu of the node under `at`, there.
    ///
    /// Returns whether there was one.
    fn open_menu_at(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, at: PointEpx, events: &mut EventList) -> bool {
        let Some(node) = hit(page, f, at, true) else { return false };
        let Some((place, host)) = rt.menu_over(page, node) else { return false };
        // What its items do goes on from there: a paste, the word under the
        // mouse.
        if is_typed_in_document(page, rt, node) {
            self.grant(page, rt, f.look(), f.rects(), Some(node), false, events);
            rt.ask_select(node, SelectAsk::Menu { at: at - f.rects()[node].origin() });
        }
        rt.open_menu_for(page, place, host, Some(MenuPlace::At(at)));
        self.say_menu_opened(page, rt, place, events);
        true
    }

    fn say_menu_opened(&mut self, page: &Page, rt: &mut Runtime, place: usize, events: &mut EventList) {
        let menu: NodeId = page.menus[place].menu;
        if let Some(action) = event_action(page, menu, "open") {
            self.push_event(page, rt, events, menu, EventKind::Open(true), Some(action));
        }
    }

    /// Counts the time a finger lies still where a Menu opens: after
    /// `LONG_PRESS_S` it opens, and the finger's lift taps nothing.
    ///
    /// Its events go out with the Buttons' repeats (`take_autorepeats`): no
    /// sample of the finger makes them.
    pub(super) fn tick_menu_hold(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, dt: f32) {
        let Some(mut hold) = self.menu_hold.take() else { return };
        let Some(press) = self.presses.iter().find(|press| press.id == hold.finger).copied() else { return };
        if press.panning || (press.last - press.start).length() > rt.dead_zone(DeadZone::Pan, Tool::Finger) {
            return;
        }
        hold.secs += dt;
        if hold.secs < LONG_PRESS_S {
            self.menu_hold = Some(hold);
            return;
        }
        let mut events: EventList = std::mem::take(&mut self.autorepeat_events);
        if let Some(mut press) = self.presses.take(|press| press.id == hold.finger) {
            self.restore_press(page, rt, &mut press);
            self.release(page, rt, &mut events, &mut press);
        }
        self.open_menu_at(page, rt, f, press.start, &mut events);
        self.autorepeat_events = events;
    }

    /// What the mouse is over while a Menu is open: the Menu and what is in
    /// it, and nothing else of the page.
    pub(super) fn over_with_menu(&self, page: &Page, rt: &Runtime, over: Option<NodeId>) -> Option<NodeId> {
        if rt.is_menu_open() { over.filter(|node| is_in_open_menu(page, rt, *node)) } else { over }
    }

    /// The mouse moved onto `over`: an item of the open Menu under it is the
    /// one Enter takes. Beside the rows of a DropDown's list it stays as it
    /// was: the picked row, as the list opens under the mouse.
    pub(super) fn light_menu_item(&self, page: &Page, rt: &mut Runtime, over: Option<NodeId>) {
        let Some((menu, _)) = rt.menu_place() else { return };
        match over.filter(|node| page.nodes[*node].is_menu_line() && !rt.disabled(page, *node)) {
            Some(item) => rt.set_menu_item(item),
            None if page.drop_down_of_list(menu).is_some() => {}
            None => rt.set_menu_item(NO_NODE),
        }
    }

    /// `item` of a Menu, or a row of a DropDown's list, is picked: the Menu
    /// closes, then the pick is heard.
    pub(super) fn pick_menu_item(&mut self, page: &Page, rt: &mut Runtime, item: NodeId, events: &mut EventList) {
        rt.close_menu();
        if page.nodes[item].is_drop_row {
            self.pick_radio(page, rt, item, events);
        } else {
            self.push_event(page, rt, events, item, EventKind::Activate, event_action(page, item, "activate"));
        }
    }

    /// The press `p` of a DropDown's box ends at `at`: on a row of its open
    /// list it picks that row; on the box itself a finger opens the list, and
    /// the mouse, which opened it as it went down, leaves it open; anywhere
    /// else it closes.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn let_go_of_drop_down(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, p: &Press, at: PointEpx, is_inside: bool, events: &mut EventList) {
        let over: Option<NodeId> = self.over_with_menu(page, rt, hit(page, f, at, false)).filter(|_| rt.is_menu_open());
        match over {
            Some(node) if page.nodes[node].is_drop_row && !rt.disabled(page, node) => self.pick_menu_item(page, rt, node, events),
            Some(_) => {}
            None if is_inside => {
                if !rt.is_menu_open() && p.id != MOUSE_ID && let Some(info) = page.drop_down(p.node) {
                    rt.open_drop_down(page, info, f.rects());
                }
            }
            None => rt.close_menu(),
        }
    }

    /// Whether a closed DropDown has a use for the key `k` (`key_on_drop_down`):
    /// Enter and Space are those of any box that is pressed.
    pub(super) fn is_drop_down_key(&self, k: Key, mods: Mods) -> bool {
        match k {
            Key::Up | Key::Down => !(mods.ctrl || mods.shift),
            Key::Home | Key::End => mods == Mods::NONE,
            Key::Char(letter) => letter != ' ' && !(mods.ctrl || mods.alt),
            _ => false,
        }
    }

    /// The key `k` on the closed DropDown `drop_down`: Alt with Down or Up opens
    /// its list; Up, Down, Home and End pick the row they go to, a letter the
    /// next row that starts with it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn key_on_drop_down(&mut self, page: &Page, rt: &mut Runtime, rects: &[RectEpx], drop_down: NodeId, k: Key, mods: Mods, events: &mut EventList) {
        let Some(info) = page.drop_down(drop_down) else { return };
        if mods.alt {
            return rt.open_drop_down(page, info, rects);
        }
        let row: Option<NodeId> = match k {
            Key::Char(letter) => rt.drop_row_of_letter(page, info.list, rt.picked_row(page, info.list).unwrap_or(NO_NODE), letter),
            _ => rt.drop_row_beside(page, info.list, matches!(k, Key::Up | Key::Home), matches!(k, Key::Home | Key::End)),
        };
        if let Some(row) = row.filter(|row| !rt.has(*row, SELECTED)) {
            self.pick_radio(page, rt, row, events);
        }
    }

    /// Whether a right click at `at`, or a finger held still there, opens a
    /// Menu of the page.
    ///
    /// Needed by a host with several pages: a press belongs to the page that
    /// has a use for it, and plain words with a Menu take no other press.
    pub fn opens_menu_at(page: &Page, rt: &Runtime, f: Frame<'_>, at: PointEpx) -> bool {
        !page.menus.is_empty() && hit(page, f, at, true).is_some_and(|node| rt.menu_over(page, node).is_some())
    }

    /// Whether `at` is over the open Menu, or the open list of a `DropDown`.
    ///
    /// Needed by a host that turns the wheel: a long list scrolls, and nothing
    /// beside it does while it is open.
    pub fn is_over_menu(page: &Page, rt: &Runtime, f: Frame<'_>, at: PointEpx) -> bool {
        rt.is_menu_open() && hit(page, f, at, false).is_some_and(|node| is_in_open_menu(page, rt, node))
    }

    /// Offers the key `k` to the page's menus alone: to the open Menu, which
    /// takes every key, or to the keys of the items (`keys=`) of the Menus
    /// around the node that has the keyboard.
    ///
    /// Needed by a host that has uses of its own for some keys (Ctrl+C copies,
    /// Escape goes back): it asks here first. `key` asks here too.
    ///
    /// Returns `None` when no Menu takes it.
    pub fn menu_key(&mut self, page: &mut Page, rt: &mut Runtime, f: Frame<'_>, k: Key, mods: Mods) -> Option<EventList> {
        if !rt.is_menu_open() && (page.menus.is_empty() || self.takes_every_key(page)) {
            return None;
        }
        self.follow_runtime(page, rt);
        if rt.is_menu_open() { Some(self.key_in_open_menu(page, rt, k, mods)) } else { self.key_for_menus(page, rt, f.rects(), k, mods) }
    }

    /// The key `k` while a Menu is open: every key is the Menu's.
    pub(super) fn key_in_open_menu(&mut self, page: &Page, rt: &mut Runtime, k: Key, mods: Mods) -> EventList {
        let mut events: EventList = EventList::new();
        let Some((menu, current)) = rt.menu.as_ref().map(|opened| (opened.menu, opened.current)) else { return events };
        let is_drop_list: bool = page.drop_down_of_list(menu).is_some();
        let next: NodeId = match k {
            Key::Escape | Key::Menu => {
                rt.close_menu();
                return events;
            }
            // The keys that open a DropDown's list close it.
            Key::Down | Key::Up if is_drop_list && mods.alt => {
                rt.close_menu();
                return events;
            }
            Key::Down | Key::Tab => rt.menu_item_beside(page, false, false),
            Key::Up | Key::TabBack => rt.menu_item_beside(page, true, false),
            Key::Home | Key::PageUp => rt.menu_item_beside(page, false, true),
            Key::End | Key::PageDown => rt.menu_item_beside(page, true, true),
            Key::Enter | Key::Char(' ') if mods == Mods::NONE => {
                if current != NO_NODE {
                    self.pick_menu_item(page, rt, current, &mut events);
                }
                return events;
            }
            Key::Char(letter) if is_drop_list && !(mods.ctrl || mods.alt) => rt.drop_row_of_letter(page, menu, current, letter).unwrap_or(current),
            _ => {
                if let Some(item) = rt.menu_item_of_keys(page, menu, MenuKeys::pressed(k, mods)) {
                    self.pick_menu_item(page, rt, item, &mut events);
                }
                return events;
            }
        };
        rt.set_menu_item(next);
        rt.reveal_menu_item();
        events
    }

    /// The key `k` with no Menu open, for the node that has the keyboard: the
    /// menu key (and Shift+F10) opens its Menu under it, and the keys of an
    /// item of its Menu, or of one around it, do what the item does.
    ///
    /// Returns `None` when no Menu takes it. A field and a text that is typed
    /// in keep their keys: Delete takes a letter there, not the row's file.
    pub(super) fn key_for_menus(&mut self, page: &mut Page, rt: &mut Runtime, rects: &[RectEpx], k: Key, mods: Mods) -> Option<EventList> {
        let focus: NodeId = self.focus.filter(|_| !page.menus.is_empty())?;
        let mut events: EventList = EventList::new();
        if k == Key::Menu || (k == Key::F(10) && mods == Mods::SHIFT) {
            let (place, host): (usize, NodeId) = rt.menu_over(page, focus)?;
            // In a text that is typed in, under its caret.
            let under: RectEpx = page.caret_box(focus, rects).filter(|_| is_typed_in_document(page, rt, focus)).or_else(|| rects.get(focus.index()).copied()).unwrap_or(RectEpx::ZERO);
            rt.open_menu_for(page, place, host, Some(MenuPlace::At(PointEpx { x: under.x, y: under.bottom() })));
            // The first item, once the frame knows which show: its fields are
            // the row's.
            rt.fill_menu(page);
            rt.set_menu_item(rt.menu_item_beside(page, false, true));
            self.say_menu_opened(page, rt, place, &mut events);
            return Some(events);
        }
        if page.nodes[focus].kind == Kind::Input || is_typed_in_document(page, rt, focus) {
            return None;
        }
        let keys: MenuKeys = MenuKeys::pressed(k, mods);
        let mut from: NodeId = focus;
        while let Some((place, host)) = rt.menu_over(page, from) {
            let menu: NodeId = page.menus[place].menu;
            if page.menu_items(menu).any(|item| MenuKeys::of(page, item) == Some(keys)) {
                rt.open_menu_for(page, place, host, None);
                rt.fill_menu(page);
                if let Some(item) = rt.menu_item_of_keys(page, menu, keys) {
                    self.pick_menu_item(page, rt, item, &mut events);
                    return Some(events);
                }
            }
            from = rt.written_in(page, host);
        }
        None
    }

    /// Forgets a finger that lies where a Menu opens, once it lifts.
    pub(super) fn follow_menu_hold(&mut self, t: &Touch) {
        if matches!(t.phase, Phase::Up | Phase::Cancel) {
            self.menu_hold.take_if(|hold| hold.finger == t.id);
        }
    }
}
