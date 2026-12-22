//! `Menu`: what a right click on a node opens, where the mouse is.
//!
//! ```gogo
//! template TreeItem for_type=file, $title="" {
//!     Label text=$title
//!     Menu {
//!         MenuItem text="Rename", keys=F2, on:activate=RenameFile
//!         MenuItem text="Delete", keys=Delete, on:activate=DeleteFile
//!     }
//! }
//! ```
//!
//! The file writes a Menu inside the node it belongs to, a row's template
//! included. How, with what the engine already has:
//!
//! - **Above the page.** A Menu is one of `Page::popups`: it sits on the
//!   page's root, and each frame moves it from there to its place
//!   (`crate::popup`), here to where it was opened.
//! - **One Menu for all rows.** A Menu in a `repeat`'s row is built once, at
//!   the page's root (`compile/menu.rs`). Opened, it takes the row's item:
//!   its `$item.<field>`s are written then, and its handlers get the row's key.
//! - **Which one opens** is the innermost: the node under the mouse is
//!   asked first, then each node it is written in.
//! - **The keys** of its items (`keys=`) are heard while it is closed too, by
//!   the node that has the keyboard and each node that one is written in.

use crate::drop_down::DropDownInfo;
use crate::input::{Key, Mods};
use crate::layout::RectEpx;
use crate::page::{BindSite, Kind, NO_NODE, NodeId, NodeName, Page, PropKey, RepeatInfo, Value, Visibility};
use crate::runtime::{FOCUSED, Item, ItemKey, MENU_OPENED, Resolved, Runtime};
use crate::units::{Epx, PointEpx, SizeEpx};

/// The room inside a Menu with none written: left, top, right, bottom.
pub(crate) const MENU_PADDING: [Epx; 4] = [Epx(4.0), Epx(4.0), Epx(4.0), Epx(4.0)];
/// The room around a MenuItem's words with none written.
pub(crate) const MENU_ITEM_PADDING: [Epx; 4] = [Epx(12.0), Epx(5.0), Epx(12.0), Epx(5.0)];
/// The least room between a MenuItem's words and its keys.
pub(crate) const MENU_KEYS_GAP: Epx = Epx(32.0);

/// A `Menu` of the file (`Page::menus`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuInfo {
    /// Its node.
    pub menu: NodeId,
    /// The node its line is written in: for a Menu of a `repeat`'s rows, the
    /// one in the rows' template.
    pub host: NodeId,
    /// The `repeat` whose rows it belongs to; `NO_NODE` for any other Menu.
    pub repeat: NodeId,
    /// Where its items read the row's item, in `Page::bind_sites` (first,
    /// count): `BindSite::node_off` counts from `menu`.
    pub sites: (u32, u32),
}

impl Page {
    /// Each place a row of `repeat` reads its item at: in the row, then in
    /// its Menus. With the node `BindSite::node_off` counts from.
    pub(crate) fn sites_of(&self, repeat: &RepeatInfo) -> impl Iterator<Item = (NodeId, &BindSite)> + use<'_> {
        let of = |(first, count): (u32, u32)| &self.bind_sites[first as usize..(first + count) as usize];
        let (template, node): (NodeId, NodeId) = (repeat.template, repeat.node);
        of(repeat.sites).iter().map(move |site| (template, site)).chain(self.menus.iter().filter(move |menu| menu.repeat == node).flat_map(move |menu| of(menu.sites).iter().map(move |site| (menu.menu, site))))
    }

    /// The node `node`'s line is written in: its parent, or for the Menu of
    /// a row, which is built at the page's root, its node in the row's
    /// template.
    ///
    /// Needed so a handler of such a Menu is one of the row, and of the
    /// widget the row is in. While the page runs, `Runtime::written_in` says
    /// which row.
    pub fn written_in(&self, node: impl NodeName) -> NodeId {
        let node: NodeId = node.node();
        match self.menu_of_row(node) {
            Some(menu) => menu.host,
            None => self.declared_parent(node),
        }
    }

    /// The Menu `node` is, if it is one of a `repeat`'s rows.
    fn menu_of_row(&self, node: NodeId) -> Option<&MenuInfo> {
        (self.nodes[node].kind == Kind::Menu).then(|| self.menus.iter().find(|menu| menu.menu == node && menu.repeat != NO_NODE)).flatten()
    }

    /// The place in `Page::menus` of the Menu written in `node`.
    fn menu_in(&self, node: NodeId) -> Option<usize> {
        match self.prop(node, PropKey::MenuOf) {
            Some(Value::VNum(place)) if self.nodes[node].kind != Kind::Menu => Some(place as usize),
            _ => None,
        }
    }

    /// The items of `menu`, in the order they show.
    pub(crate) fn menu_items(&self, menu: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.descendants(menu).filter(|node| self.nodes[*node].kind == Kind::MenuItem)
    }
}

/// The keys of a MenuItem (`keys="Ctrl+Shift+N"`).
#[derive(Clone, Copy, Debug)]
pub struct MenuKeys {
    key: Key,
    mods: Mods,
}

/// Letters compare with no case: Shift makes an `n` an `N`, and `Ctrl+N` is
/// written with a capital.
impl PartialEq for MenuKeys {
    fn eq(&self, other: &MenuKeys) -> bool {
        let is_same_key: bool = match (self.key, other.key) {
            (Key::Char(one), Key::Char(two)) => one.to_lowercase().eq(two.to_lowercase()),
            (one, two) => one == two,
        };
        is_same_key && self.mods == other.mods
    }
}

impl MenuKeys {
    pub(crate) fn pressed(key: Key, mods: Mods) -> MenuKeys {
        MenuKeys { key, mods }
    }

    /// Reads the keys as a file writes them. `Err`: what is wrong, for the
    /// build's error.
    pub(crate) fn read(text: &str) -> Result<MenuKeys, String> {
        let mut mods: Mods = Mods::NONE;
        let mut rest: &str = text;
        // The key itself is the last word, `+` too (`Ctrl++`).
        while let Some((held, after)) = rest.split_once('+').filter(|(held, after)| !held.is_empty() && !after.is_empty()) {
            match held {
                "Ctrl" => mods.ctrl = true,
                "Shift" => mods.shift = true,
                "Alt" => mods.alt = true,
                _ => return Err(format!("`keys={text}`: `{held}` is no key that is held — `Ctrl`, `Shift` and `Alt` are, in any order, before the one that is pressed (`Ctrl+Shift+N`)")),
            }
            rest = after;
        }
        let mut letters = rest.chars();
        let key: Key = match (letters.next(), letters.next()) {
            (Some(letter), None) => Key::Char(letter),
            _ => match rest {
                "Delete" => Key::Delete,
                "Backspace" => Key::Backspace,
                "Insert" => Key::Insert,
                "Enter" => Key::Enter,
                "Space" => Key::Char(' '),
                "Home" => Key::Home,
                "End" => Key::End,
                "PageUp" => Key::PageUp,
                "PageDown" => Key::PageDown,
                "Left" => Key::Left,
                "Right" => Key::Right,
                "Up" => Key::Up,
                "Down" => Key::Down,
                _ => match rest.strip_prefix('F').and_then(|number| number.parse().ok()) {
                    Some(number @ 1..=24) => Key::F(number),
                    _ => return Err(format!("`keys={text}`: `{rest}` is no key — a letter or a digit, `F1` to `F24`, `Delete`, `Backspace`, `Insert`, `Enter`, `Space`, `Home`, `End`, `PageUp`, `PageDown`, `Left`, `Right`, `Up` or `Down`")),
                },
            },
        };
        // Heard by a menu before the field that is typed in, a bare letter
        // would be no letter any more; the rest mean the same everywhere.
        if matches!(key, Key::Char(_)) && !(mods.ctrl || mods.alt) {
            return Err(format!("`keys={text}`: a letter alone is typed, and a list goes to the row that starts with it — hold a key with it (`Ctrl+{rest}`)"));
        }
        Ok(MenuKeys { key, mods })
    }

    /// Whether they copy, cut or paste the words that are picked, whichever
    /// node has the keyboard: free for the Menu of a text alone, whose items
    /// do the same.
    pub(crate) fn are_the_clipboards(self) -> bool {
        self.mods == Mods::CTRL && matches!(self.key, Key::Char('c' | 'C' | 'x' | 'X' | 'v' | 'V'))
    }

    /// The keys of `item`, if its line has any.
    pub(crate) fn of(page: &Page, item: NodeId) -> Option<MenuKeys> {
        match page.prop(item, PropKey::Keys)? {
            Value::VText { text, .. } => MenuKeys::read(page.str(text)).ok(),
            _ => None,
        }
    }
}

/// The Menu that was opened last (`Runtime::menu`). It stays here once it is
/// closed: what its item says is heard after that.
#[derive(Clone, Debug)]
pub(crate) struct OpenedMenu {
    pub menu: NodeId,
    /// The node it was opened for: the one it is written in, in the row it
    /// was opened on.
    pub host: NodeId,
    /// The key of that row's item, and the row's number.
    ///
    /// Kept, not asked for when an item is picked: the row may show another
    /// item by then, and `Delete` would take that one.
    key: Option<ItemKey>,
    row: Option<usize>,
    /// The item itself until its fields are written into the Menu.
    item: Option<Item>,
    /// They are (`Runtime::fill_menu`).
    is_filled: bool,
    /// The item Enter takes is to be scrolled into view, in the list of a
    /// DropDown (`Runtime::scroll_to_menu_item`).
    pub is_item_owed: bool,
    pub place: MenuPlace,
    pub is_shown: bool,
    /// The one Enter takes (`FOCUSED`), or `NO_NODE`.
    pub current: NodeId,
}

/// Where an open Menu goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MenuPlace {
    /// Where it was opened, in the page: its corner there (`menu_corner`).
    At(PointEpx),
    /// Under this node, or over it (`crate::drop_down::drop_corner`): the
    /// Menu of a button that was pressed, the list of a DropDown.
    Beside(NodeId),
}

impl OpenedMenu {
    /// The list of the DropDown `info`: it reads no row's item.
    pub(crate) fn of_drop_down(info: DropDownInfo) -> OpenedMenu {
        OpenedMenu { menu: info.list, host: info.node, key: None, row: None, item: None, is_filled: true, is_item_owed: false, place: MenuPlace::Beside(info.node), is_shown: true, current: NO_NODE }
    }
}

/// Where the top left corner of a menu of `size` opened at `at` goes: right
/// and down of it, on the other side where `bounds` end before the menu
/// does, and inside `bounds` where neither side has the room.
pub(crate) fn menu_corner(at: PointEpx, size: SizeEpx, bounds: RectEpx) -> PointEpx {
    let along = |at: Epx, own: Epx, start: Epx, end: Epx| -> Epx {
        if at + own <= end {
            at.max(start)
        } else if at - own >= start {
            at - own
        } else {
            (end - own).max(start)
        }
    };
    PointEpx { x: along(at.x, size.w, bounds.x, bounds.right()), y: along(at.y, size.h, bounds.y, bounds.bottom()) }
}

impl Runtime {
    /// Whether a Menu of the page is open.
    ///
    /// Needed by a host with several pages: the keys, a press and the wheel
    /// are the open menu's, whichever page they would go to.
    pub fn is_menu_open(&self) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.is_shown)
    }

    /// The open Menu and where it goes.
    pub(crate) fn menu_place(&self) -> Option<(NodeId, MenuPlace)> {
        self.menu.as_ref().filter(|menu| menu.is_shown).map(|menu| (menu.menu, menu.place))
    }

    /// The item of the open Menu that Enter takes, or the Menu itself while
    /// Enter takes none. `None` with no Menu open.
    pub(crate) fn menu_current(&self) -> Option<NodeId> {
        self.menu.as_ref().filter(|menu| menu.is_shown).map(|menu| if menu.current == NO_NODE { menu.menu } else { menu.current })
    }

    /// The node `node`'s line is written in, as `Page::written_in` says, in
    /// the row the Menu was opened on.
    pub fn written_in(&self, page: &Page, node: impl NodeName) -> NodeId {
        let node: NodeId = node.node();
        match &self.menu {
            Some(opened) if opened.menu == node => opened.host,
            _ => page.written_in(node),
        }
    }

    /// The row `node`, a Menu, was opened on: the key of its item and its
    /// number. `None` for any other node.
    pub(crate) fn row_of_menu(&self, node: NodeId) -> Option<(Option<&ItemKey>, Option<usize>)> {
        self.menu.as_ref().filter(|opened| opened.menu == node).map(|opened| (opened.key.as_ref(), opened.row))
    }

    /// The Menu a right click on `node` opens, and the node it is opened for:
    /// the Menu written in `node`, else the one written in the nearest node
    /// around it. A row answers with the Menu of the body it shows.
    ///
    /// Returns `None` with no Menu around, and inside a Menu.
    pub(crate) fn menu_over(&self, page: &Page, node: NodeId) -> Option<(usize, NodeId)> {
        let mut at: NodeId = node;
        while at != NO_NODE {
            if page.nodes[at].kind == Kind::Menu || self.disabled(page, at) {
                return None;
            }
            if let Some(menu) = page.menu_in(at) {
                // The row itself is what a row's menu is about.
                let around: NodeId = page.declared_parent(at);
                let is_body: bool = !page.nodes[at].kind.is_press_surface() && around != NO_NODE && page.nodes[around].kind.is_row();
                return Some((menu, if is_body { around } else { at }));
            }
            if page.nodes[at].kind.is_row()
                && let Some(menu) = page.children(at).filter(|body| !self.is_off(page, *body)).find_map(|body| page.menu_in(body))
            {
                return Some((menu, at));
            }
            at = self.written_in(page, at);
        }
        None
    }

    /// Whether `node`'s own `visibility=` takes it away, as it was written
    /// last: before a frame shows that write.
    fn is_off(&self, page: &Page, node: NodeId) -> bool {
        let written: Option<Value> = self.written_value(node, PropKey::Visibility).or_else(|| page.prop(node, PropKey::Visibility));
        matches!(written, Some(Value::VWord(word)) if word != Visibility::Visible as u8)
    }

    /// Whether `item` of `menu` shows.
    fn is_item_shown(&self, page: &Page, menu: NodeId, item: NodeId) -> bool {
        !page.node_and_around(item).take_while(|at| *at != menu).any(|at| self.is_off(page, at) || page.repeats.iter().any(|repeat| repeat.template == at))
    }

    /// Opens the Menu written in `node`, under it, or over it where the page
    /// ends before the Menu does. In a `repeat`'s row it reads the row's item,
    /// as one a right click opened.
    ///
    /// Needed by a button that has more to it than one press: its
    /// `on:activate=` opens a list. A press on the button closes it again. The
    /// Menu's own `on:open=` is not raised: code that opens it fills it.
    ///
    /// Returns false when no Menu is written in `node`.
    pub fn open_menu(&mut self, page: &Page, node: impl NodeName) -> bool {
        let node: NodeId = node.node();
        let Some(menu) = page.menu_in(node) else { return false };
        self.open_menu_for(page, menu, node, Some(MenuPlace::Beside(node)));
        true
    }

    /// Opens the Menu number `menu` of `Page::menus` for `host`, at `place`;
    /// with `None` it is made ready for a key of one of its items, and stays
    /// closed.
    pub(crate) fn open_menu_for(&mut self, page: &Page, menu: usize, host: NodeId, place: Option<MenuPlace>) {
        let info: MenuInfo = page.menus[menu];
        let item: Option<Item> = if info.sites.1 > 0 { self.item_over(page, host).cloned() } else { None };
        let opened: OpenedMenu = OpenedMenu { menu: info.menu, host, key: self.item_key(page, host).cloned(), row: self.row_of(page, host), item, is_filled: false, is_item_owed: false, place: place.unwrap_or(MenuPlace::Beside(host)), is_shown: place.is_some(), current: NO_NODE };
        self.show_menu(opened);
    }

    /// Makes `opened` the Menu that was opened last, in place of the one
    /// before, and shows it from the next frame on if it is shown.
    pub(crate) fn show_menu(&mut self, opened: OpenedMenu) {
        self.close_menu();
        let (menu, host, is_shown): (NodeId, NodeId, bool) = (opened.menu, opened.host, opened.is_shown);
        self.menu = Some(opened);
        if is_shown {
            self.set_prop_raw(menu, PropKey::Visibility, Value::VWord(Visibility::Visible as u8));
            self.set_state(host, MENU_OPENED, true);
        }
    }

    /// Writes the fields of the row's item into the Menu that was opened on
    /// it. A Menu with no item to show for that row closes again.
    ///
    /// Needed apart from `open_menu`, at the start of the next frame: a field
    /// can be a word the page has to keep, and a press has no hold of it.
    pub(crate) fn fill_menu(&mut self, page: &mut Page) {
        let Some(opened) = self.menu.as_mut().filter(|opened| !opened.is_filled) else { return };
        opened.is_filled = true;
        let (menu, item): (NodeId, Option<Item>) = (opened.menu, opened.item.take());
        if let (Some(item), Some(info)) = (item, page.menus.iter().find(|info| info.menu == menu).copied()) {
            for at in info.sites.0..info.sites.0 + info.sites.1 {
                let site: BindSite = page.bind_sites[at as usize];
                self.write_site(page, menu, &site, &item);
            }
        }
        if self.shown_menu_items(page, menu).is_empty() {
            self.close_menu();
        }
    }

    /// Closes the open Menu, if one is.
    pub fn close_menu(&mut self) {
        let Some(opened) = self.menu.as_mut().filter(|opened| opened.is_shown) else { return };
        let (menu, host, current): (NodeId, NodeId, NodeId) = (opened.menu, opened.host, opened.current);
        (opened.is_shown, opened.current) = (false, NO_NODE);
        self.clear_prop(menu, PropKey::Visibility);
        self.set_state(host, MENU_OPENED, false);
        if current != NO_NODE {
            self.set_state(current, FOCUSED, false);
        }
    }

    /// Makes `item` the one Enter takes; `NO_NODE`: none.
    pub(crate) fn set_menu_item(&mut self, item: NodeId) {
        let Some(opened) = self.menu.as_mut().filter(|opened| opened.current != item) else { return };
        let before: NodeId = std::mem::replace(&mut opened.current, item);
        for (node, is_on) in [(before, false), (item, true)] {
            if node != NO_NODE {
                self.set_state(node, FOCUSED, is_on);
            }
        }
    }

    /// Asks that the item Enter takes is scrolled into view: a key moved to it,
    /// or the list just opened. Not for the mouse: the row it is over shows.
    pub(crate) fn reveal_menu_item(&mut self) {
        if let Some(opened) = self.menu.as_mut() {
            opened.is_item_owed = true;
            self.dirty = true;
        }
    }

    /// The item of the open Menu to go to from the one Enter takes now: the
    /// next one, or the one before (`is_back`), around its ends; with
    /// `from_end` the first or the last.
    pub(crate) fn menu_item_beside(&self, page: &Page, is_back: bool, from_end: bool) -> NodeId {
        let Some(opened) = self.menu.as_ref() else { return NO_NODE };
        let mut items: Vec<NodeId> = self.shown_menu_items(page, opened.menu);
        items.retain(|item| !self.disabled(page, *item));
        let at: Option<usize> = items.iter().position(|item| *item == opened.current).filter(|_| !from_end);
        let next: Option<&NodeId> = match (at, is_back) {
            (Some(at), false) => items.get(at + 1).or(items.first()),
            (Some(at), true) => at.checked_sub(1).map_or(items.last(), |before| items.get(before)),
            (None, false) => items.first(),
            (None, true) => items.last(),
        };
        next.copied().unwrap_or(NO_NODE)
    }

    /// The items of `menu` that show, top to bottom: the rows of a DropDown
    /// for its list.
    pub(crate) fn shown_menu_items(&self, page: &Page, menu: NodeId) -> Vec<NodeId> {
        let mut items: Vec<NodeId> = Vec::new();
        for node in page.descendants(menu) {
            // A `repeat`'s rows are no descendants: they were copied after
            // the page was built.
            if page.nodes[node].kind == Kind::Repeat {
                items.extend(self.rows_shown(node).into_iter().filter(|row| page.nodes[*row].is_menu_line()));
            } else if page.nodes[node].is_menu_line() {
                items.push(node);
            }
        }
        items.retain(|item| self.is_item_shown(page, menu, *item));
        items
    }

    /// The item of `menu` that `keys` press.
    pub(crate) fn menu_item_of_keys(&self, page: &Page, menu: NodeId, keys: MenuKeys) -> Option<NodeId> {
        page.menu_items(menu).find(|item| MenuKeys::of(page, *item) == Some(keys) && !self.disabled(page, *item) && self.is_item_shown(page, menu, *item))
    }
}

/// Whether `item` has the room of a check mark before its words: its line
/// says whether it is picked (`selected=`).
///
/// Needed so the words of such items stand in one line down the Menu, picked
/// or not.
pub(crate) fn has_mark(page: &Page, item: NodeId) -> bool {
    page.prop(item, PropKey::SelectedProp).is_some()
}

/// The text of `item`'s keys, as its line writes them.
pub(crate) fn keys_text(page: &Page, look: &Resolved, item: NodeId) -> Option<crate::page::StrId> {
    match look.prop(page, item, PropKey::Keys) {
        Some(Value::VText { text, .. }) => Some(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_opens_away_from_the_edge_it_would_cross() {
        let page = RectEpx::new(10.0, 20.0, 300.0, 200.0);
        let corner = |x: f32, y: f32, w: f32, h: f32| menu_corner(PointEpx::new(x, y), SizeEpx::new(w, h), page);
        assert_eq!(corner(50.0, 60.0, 100.0, 80.0), PointEpx::new(50.0, 60.0), "right and down of the mouse");
        assert_eq!(corner(250.0, 60.0, 100.0, 80.0), PointEpx::new(150.0, 60.0), "no room to the right: to the left");
        assert_eq!(corner(50.0, 180.0, 100.0, 80.0), PointEpx::new(50.0, 100.0), "no room below: above");
        assert_eq!(corner(100.0, 120.0, 250.0, 150.0), PointEpx::new(60.0, 70.0), "no room on either side: as far as the page goes");
        assert_eq!(corner(100.0, 120.0, 400.0, 300.0), PointEpx::new(10.0, 20.0), "larger than the page: from its corner");
        assert_eq!(corner(210.0, 140.0, 100.0, 80.0), PointEpx::new(210.0, 140.0), "to the very edge");
    }

    #[test]
    fn keys_are_read_as_a_person_writes_them() {
        let read = |text: &str| MenuKeys::read(text).map(|keys| (keys.key, keys.mods));
        assert_eq!(read("F2"), Ok((Key::F(2), Mods::NONE)));
        assert_eq!(read("Delete"), Ok((Key::Delete, Mods::NONE)));
        assert_eq!(read("Ctrl+Shift+N"), Ok((Key::Char('N'), Mods { shift: true, ctrl: true, alt: false })));
        assert_eq!(read("Shift+F10"), Ok((Key::F(10), Mods::SHIFT)));
        assert_eq!(read("Ctrl++"), Ok((Key::Char('+'), Mods::CTRL)));
        assert_eq!(read("Alt+Enter"), Ok((Key::Enter, Mods::ALT)));
        for wrong in ["", "F0", "F25", "Del", "delete", "Cmd+N", "Ctrl+", "N", "Shift+N", "Ctrl+Shift"] {
            assert!(MenuKeys::read(wrong).is_err(), "{wrong}");
        }
        for (text, is_the_clipboards) in [("Ctrl+C", true), ("Ctrl+v", true), ("Ctrl+X", true), ("Ctrl+Shift+C", false), ("Alt+C", false), ("Ctrl+N", false)] {
            assert_eq!(MenuKeys::read(text).expect("it reads").are_the_clipboards(), is_the_clipboards, "{text}");
        }
        assert!(MenuKeys::pressed(Key::Char('n'), Mods::CTRL) == MenuKeys::read("Ctrl+N").expect("it reads"), "a letter has no case");
        assert!(MenuKeys::pressed(Key::Char('n'), Mods::ALT) != MenuKeys::read("Ctrl+N").expect("it reads"));
    }
}
