//! Dock: panes a person moves, in groups with tabs, side by side or one
//! over the other, with a bar between each two.
//!
//! ```text
//! Dock work {
//!     template Tab $title="" { Label text=$title }
//!     layout Row {
//!         Pane files title="Files", width=260 { … }
//!         Tabs editors { repeat open by $item.path { Pane file title=$item.name { … } } }
//!     }
//! }
//! ```
//!
//! The boxes of a layout are gogo's own: a split is a `Row` or a `Column`,
//! a bar is a `Splitter`, a group is a `Column` that holds a `Tabs` strip
//! over its panes. A Dock keeps a pool of each, as rows of `repeat`s the
//! build writes into it, and places them as the person's layout says
//! (`Runtime::dock_seats`). So the bars, the least sizes, the keys and a
//! strip's scroll are the code of those kinds.
//!
//! The panes stay the Dock's own children in the file's tree. Only where a
//! pane and its tab are laid out and drawn changes, so a move makes and
//! frees no node, and a pane keeps its scroll place, its caret and its
//! text.

use crate::page::{Kind, Len, NO_NODE, NO_STR, NodeId, NodeName, Page, PropKey, StrId, Value, Visibility};
use crate::new_numbers::NewNumbers;
use crate::prop::{PropValue, Sizing};
use crate::runtime::{Item, ItemKey, ItemValue, Resolved, Runtime, SELECTED};
use crate::saved_layout::{SavedBox, SavedPart, SavedWindow};
use crate::splitter::SplitBar;
use crate::units::{Epx, PointEpx, RectEpx, SizeEpx};

/// In `DockPart::parent` and `Group::home`: none.
pub(crate) const NO_PART: u32 = u32::MAX;

/// The least size of a pane that writes none.
///
/// Needed so a group dragged small can still be seen and dragged back.
const LEAST_PANE_EPX: Epx = Epx(40.0);

/// How far to the right of the page a pane window's boxes lie, and each
/// next one from the one before (`PaneWindow::place`).
///
/// Needed so far that no page reaches there: the boxes are laid out, drawn
/// and pressed with the page's own, and only the window that shows them
/// looks there. A power of two, so a host's step back to the window's own
/// corner loses no part of an epx.
pub const PANE_WINDOWS_APART_EPX: f32 = 65536.0;

/// How high the title bar is that a Dock draws on each of its pane windows.
///
/// Needed in two places that must agree: the bar's line the build writes
/// (`compile::dock`), and the point a new pane window is held by, which
/// lies on its first tab, under the bar.
pub(crate) const PANE_WINDOW_BAR_HEIGHT_EPX: Epx = Epx(36.0);

/// The name of the box, in the title bar of a Dock's pane windows, that
/// the strip of a window's tabs is seated in: the build gives it to the
/// `Row` a `PaneTabs` line becomes (`compile::dock`). No name a file writes
/// has a `#`.
pub(crate) const TABS_ROOM: &str = "#tabs";

/// The field of a pane window's item that names the window: the row of
/// the Dock's pool for it is kept by it (`Dock::give_nodes`).
pub(crate) const WINDOW_FIELD: &str = "window";

/// Names a pane window of a page for as long as it is open
/// (`Runtime::pane_windows`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaneWindowId(u32);

impl PaneWindowId {
    /// The key of the window's row in its Dock's pool of pane windows.
    fn key(self) -> ItemKey {
        ItemKey::Int(i64::from(self.0))
    }
}

/// Panes of a Dock that another window of the program shows: groups and
/// splits as in the Dock itself, laid out in a rectangle beside the page.
///
/// Needed so a pane goes to another monitor and stays a pane of its page:
/// its nodes, its text and its scroll place are the ones it had, and code
/// reaches it as before.
#[derive(Clone, Debug)]
pub(crate) struct PaneWindow {
    pub id: PaneWindowId,
    pub root: Part,
    /// Where its boxes lie, in the page's own epx: its size is the
    /// window's, its corner far to the right of the page.
    pub place: RectEpx,
    /// The point of the window that is under the pointer that dragged its
    /// pane out of the Dock. `None`: code made it, or the host took the
    /// point (`Runtime::take_held_pane_window`).
    pub held_at: Option<PointEpx>,
    /// Where the host's window is on the desktop, as the host said last
    /// (`Runtime::set_pane_window_desktop_place`). gogo only keeps it, for
    /// the layout a program saves.
    pub at_desktop: Option<DesktopPoint>,
    /// The box that is as large as its window: the title bar the Dock
    /// draws, over `root`. A row of the Dock's pool of them
    /// (`DockPlan::windows`); `NO_NODE` until the next `settle`.
    pub frame: NodeId,
    /// The host's window has a title bar the system draws
    /// (`Runtime::leave_pane_window_bar_to_system`): the Dock's own is
    /// gone.
    pub is_bar_left_to_system: bool,
    /// The host's window is as large as its screen, as the host said last
    /// (`Runtime::set_pane_window_maximized`).
    pub is_maximized: bool,
    /// What a press of a button of its bar asks of the host's window, until
    /// the host takes it (`Runtime::take_pane_window_ask`).
    pub asked: Option<crate::prop::WindowAction>,
}

impl PaneWindow {
    /// A pane window that shows `root` in `place`, new: its host has heard
    /// nothing of it yet.
    pub(crate) fn new(id: PaneWindowId, root: Part, place: RectEpx, held_at: Option<PointEpx>, at_desktop: Option<DesktopPoint>) -> PaneWindow {
        PaneWindow { id, root, place, held_at, at_desktop, frame: NO_NODE, is_bar_left_to_system: false, is_maximized: false, asked: None }
    }
}

impl PaneWindow {
    /// The title bar in its frame; `NO_NODE` before the frame has a node.
    fn bar(&self, page: &Page) -> NodeId {
        if self.frame == NO_NODE {
            return NO_NODE;
        }
        page.children(self.frame).find(|child| page.nodes[*child].kind == Kind::Row).unwrap_or(NO_NODE)
    }

    /// The first button of its bar that does `action` to the window,
    /// however deep in the bar.
    fn button(&self, page: &Page, action: crate::prop::WindowAction) -> NodeId {
        let bar: NodeId = self.bar(page);
        if bar == NO_NODE {
            return NO_NODE;
        }
        page.descendants(bar).find(|inside| page.window_action(*inside) == Some(action)).unwrap_or(NO_NODE)
    }

    /// The room for the window's tabs in its title bar (`TABS_ROOM`);
    /// `NO_NODE` for a bar with none.
    fn tabs_room(&self, page: &Page) -> NodeId {
        let bar: NodeId = self.bar(page);
        if bar == NO_NODE {
            return NO_NODE;
        }
        let is_room = |inside: &NodeId| page.nodes[*inside].name != NO_STR && page.str(page.nodes[*inside].name).ends_with(TABS_ROOM);
        page.descendants(bar).find(is_room).unwrap_or(NO_NODE)
    }

    /// Where the strip of the window's tabs sits while it sits in the
    /// window's title bar: the room in the bar, and the strip.
    ///
    /// Needed so a window with one group of tabs has one row on top, its
    /// tabs and then the window's buttons, where it had the bar with the
    /// pane's name over the strip.
    ///
    /// Returns `None`, and the strip stays over its panes, for a window
    /// split into several groups (no one strip is the window's), for a bar
    /// with no room for tabs, and for a bar that is gone under a title bar
    /// the system draws. `plan`: the window's Dock.
    fn strip_in_bar(&self, page: &Page, plan: &DockPlan) -> Option<(NodeId, NodeId)> {
        let is_bar_shown: bool = !self.is_bar_left_to_system || plan.is_bar_shown_under_system;
        if !plan.has_tabs_in_bar || !is_bar_shown || self.root.node == NO_NODE {
            return None;
        }
        self.root.group().filter(|group| group.shown().is_some())?;
        let (room, strip): (NodeId, NodeId) = (self.tabs_room(page), strip_in(page, self.root.node));
        (room != NO_NODE && strip != NO_NODE).then_some((room, strip))
    }

    /// Whether `node` is in the window's title bar, however deep.
    fn has_in_bar(&self, page: &Page, node: NodeId) -> bool {
        let bar: NodeId = self.bar(page);
        let mut at: NodeId = node;
        while bar != NO_NODE && at != NO_NODE {
            if at == bar {
                return true;
            }
            at = page.nodes[at].parent;
        }
        false
    }

    /// The tab of the pane that the window's first group shows.
    ///
    /// Needed because a pane window is named after that pane: on the plain
    /// title bar, and in the title of its host's window.
    ///
    /// Returns `None` for a window whose panes all hide.
    fn shown_tab(&self) -> Option<NodeId> {
        let group: &Group = self.root.find(&|part| part.group().is_some_and(|group| group.shown().is_some())).and_then(Part::group)?;
        group.shown().map(|at| group.tabs[at].tab).filter(|tab| *tab != NO_NODE)
    }

    /// Shows the bar, or hides it where the system draws one, and tells
    /// its button that maximizes whether the window is as large as its
    /// screen.
    ///
    /// A bar the file writes (`template TitleBar`) has its words from the
    /// pane's line (`Dock::window_item`).
    ///
    /// `plan`: the window's Dock.
    fn write_bar(&self, rt: &mut Runtime, page: &Page, plan: &DockPlan) {
        let bar: NodeId = self.bar(page);
        if bar == NO_NODE {
            return;
        }
        let is_shown: bool = !self.is_bar_left_to_system || plan.is_bar_shown_under_system;
        set_shown(rt, bar, is_shown);
        if !is_shown {
            return;
        }
        // Under a title bar the system draws, the window's buttons are the
        // system's.
        if self.is_bar_left_to_system {
            for button in page.descendants(bar).filter(|inside| page.window_action(*inside).is_some()) {
                set_shown(rt, button, false);
            }
        }
        let maximize: NodeId = self.button(page, crate::prop::WindowAction::Maximize);
        if maximize != NO_NODE {
            rt.set_window_maximized(page, maximize, self.is_maximized);
        }
    }
}

/// The title bar a Dock draws on a pane window, as a host reads it
/// (`Runtime::pane_window_bar`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneWindowBar {
    /// The bar's own box. Its free room moves the window: where no button
    /// of it takes a press.
    pub bar: NodeId,
    /// Its button that makes the window as large as its screen; `NO_NODE`
    /// for a bar with none.
    pub maximize: NodeId,
    /// The strip of the window's tabs, while it sits in the bar
    /// (`PaneTabs`); `NO_NODE` while it sits over its panes. The strip's
    /// own free room moves the window too: only its tabs take a press.
    pub tabs: NodeId,
}

/// A point of the desktop: the top left corner of a host's window with its
/// frame, in the host's own pixels.
///
/// Needed so a pane window opens at the next run where the person left its
/// window. gogo knows no desktop: it keeps the two numbers and hands them
/// back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopPoint {
    pub x: i32,
    pub y: i32,
}

/// Where on the desktop a host opens a new window for a pane, and how large it
/// is inside (`Runtime::drop_outside_pane_in_window`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopPlace {
    pub corner: DesktopPoint,
    pub size: SizeEpx,
}

/// The rectangle of the pane window of `docks` that `at` lies in.
pub(crate) fn pane_window_place_at(docks: &[Dock], at: PointEpx) -> Option<RectEpx> {
    docks.iter().flat_map(|dock| &dock.windows).find(|window| window.place.contains(at)).map(|window| window.place)
}

/// A pane of a page, as the page hears of it when the person lets go of it
/// over a Dock of another page (`Runtime::pane_window_panes`).
///
/// Needed because a page knows its panes in two ways: a row of a `repeat`
/// by its key, a pane its file writes by itself by its node.
#[derive(Clone, Debug, PartialEq)]
pub enum OutsidePane {
    /// A row of a `repeat`: its key there.
    Row(ItemKey),
    /// A pane the file writes by itself: its node in its page.
    Written(NodeId),
}

impl From<ItemKey> for OutsidePane {
    fn from(key: ItemKey) -> OutsidePane {
        OutsidePane::Row(key)
    }
}

/// A pane window as a host reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneWindowLook {
    pub id: PaneWindowId,
    /// The Dock its panes are of.
    pub dock: NodeId,
    /// Where its boxes lie in the page's own epx (`PaneWindow::place`): the
    /// host's window shows this rectangle of the page.
    pub place: RectEpx,
    /// The pane its first group shows: a host names the window by it.
    /// `NO_NODE`: none shows.
    pub pane: NodeId,
    /// Where the host's window was on the desktop when the layout was
    /// saved, or as the host said last. `None`: the host places it.
    pub at_desktop: Option<DesktopPoint>,
}

/// A `Dock` of a page: the layout its file writes, and the pools its boxes
/// come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockPlan {
    pub dock: NodeId,
    /// The counted `repeat`s the build writes into the Dock: its groups,
    /// Rows, Columns and bars.
    pub groups: NodeId,
    pub rows: NodeId,
    pub columns: NodeId,
    pub bars: NodeId,
    /// The `repeat` of the boxes its pane windows are in, each with the
    /// window's title bar. `NO_NODE` for a Dock whose line does not say
    /// `can_drag_pane_to_new_window=true`: it has no pane windows, and
    /// pays for none.
    pub windows: NodeId,
    /// The Dock's file writes the title bar of its pane windows
    /// (`template TitleBar`): each window's bar gets the words of the pane
    /// it shows (`Page::dock_bar_words`). False: the plain bar every Dock
    /// has, which names the pane by the words of its tab.
    pub is_bar_written: bool,
    /// The bar stays where the system draws a window's title bar, as a row
    /// under that one with its `WindowButton`s gone
    /// (`show_under_system_title_bar_macos_linux=true` on the template's
    /// line). False: it is gone there.
    pub is_bar_shown_under_system: bool,
    /// The title bar of its pane windows has room for a window's tabs: the
    /// plain bar, and a written one whose block says `PaneTabs`. The strip
    /// of a window with one group of tabs sits there, and that window has
    /// one row on top. False also for a Dock with no pane windows.
    pub has_tabs_in_bar: bool,
    /// Its `template TabBar` holds boxes: they stand in each bar of tabs
    /// after the last tab (`bar_end`).
    pub has_bar_end: bool,
    /// Its `template TabBar` has a block: the bar of the group in use holds
    /// the state `selected`, and what the block shows can follow it.
    ///
    /// Needed so a Dock whose template has no block pays nothing for it.
    pub is_bar_lit: bool,
    /// Its boxes in `Page::dock_parts` (first, count). The first is the one
    /// after the word `layout`.
    pub parts: (u32, u32),
}

impl DockPlan {
    /// The `repeat`s the build writes into the Dock, which no file writes.
    /// The last is `NO_NODE` for a Dock with no pane windows.
    pub fn pools(&self) -> [NodeId; 5] {
        [self.groups, self.rows, self.columns, self.bars, self.windows]
    }
}

/// One box of a Dock's `layout` block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockPart {
    /// The box it is in, a place in `Page::dock_parts`; `u32::MAX` for the
    /// block's own.
    pub parent: u32,
    /// `Row` and `Column` are splits. `Tabs` is a group the file writes: it
    /// stays when its last pane is gone. `Pane` is the group of one pane
    /// written by itself.
    pub kind: Kind,
    /// Its size along the box it is in.
    pub size: Len,
    /// A `Tabs`' name: a saved layout finds the group by it.
    pub name: StrId,
    /// What a `Tabs` shows with no pane in it (its `empty` block).
    pub empty: NodeId,
    /// Its panes in `Page::dock_panes` (first, count).
    pub panes: (u32, u32),
}

/// One `Pane` line of a Dock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockPane {
    /// The `Pane`, or the `repeat` that makes them.
    pub node: NodeId,
    /// Its place in the Dock's enum (`Node::choice_place` of its tab).
    pub place: u16,
    /// Its name: a saved layout finds it by it.
    pub name: StrId,
    pub is_repeat: bool,
    /// How small its place goes, across and down (`min_width=`,
    /// `min_height=`); zero when the line says none.
    pub least: [Epx; 2],
    /// How large its place goes.
    pub most: [Option<Epx>; 2],
    /// `visibility=gone` on its line: hidden until code shows it.
    pub is_hidden: bool,
}

/// What one `Pane` line gives one `$param` of its Dock's
/// `template TitleBar`: the title bar of the pane's window shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockBarWord {
    /// The line, a place in `Page::dock_panes`.
    pub pane: u32,
    /// The `$param`'s name.
    pub param: StrId,
    /// What the line writes (`title="Files"`), as the property takes it
    /// that the bar puts the `$param` into: a text, a picture, a number.
    /// Not read for a line that gives a field.
    pub value: Value,
    /// The field of the pane's item the line gives (`title=$item.name`);
    /// `NO_STR` for a line that writes its value out.
    pub field: StrId,
}

/// The property that the title bar of a Dock's pane windows puts its
/// `$param` named `param` into, the first one in the template.
/// `windows`: the Dock's pool of pane windows (`DockPlan::windows`).
///
/// Needed to make a value of the kind that property takes: a picture for
/// `source=`, a text for `text=`.
///
/// Returns `None` for a `$param` the template's block reads nowhere.
pub(crate) fn bar_word_key(page: &Page, windows: NodeId, param: &str) -> Option<PropKey> {
    let info = page.repeats.iter().find(|repeat| repeat.node == windows)?;
    let (root, site) = page.sites_of(info).find(|(_, site)| page.str(site.field) == param)?;
    let node: NodeId = root.offset(site.node_off);
    Some(page.props[(page.nodes[node].props.0 + site.prop_off) as usize].key)
}

/// What a Pane's line writes out for a `$param` of its window's title bar,
/// as a field of that window's item.
fn written_item_value(rt: &Runtime, page: &Page, value: Value) -> ItemValue {
    match value {
        Value::VText { text, key } => ItemValue::Str(crate::locale::display(page, rt.resolved.locale.as_deref(), text, key).to_string()),
        Value::VIdent(word) => ItemValue::Str(page.str(word).to_string()),
        Value::VImage(picture) => ItemValue::Picture(picture),
        Value::VNum(number) => ItemValue::Num(number),
        Value::VLen(length) => ItemValue::Len(length),
        Value::VBool(is_on) => ItemValue::Bool(is_on),
        Value::VColor(color) => ItemValue::Color(color),
        _ => ItemValue::Str(String::new()),
    }
}

/// A value that shows nothing in the property `key`, of the kind that
/// property takes from an item.
///
/// Needed while a pane window shows no pane, and for a field a pane's item
/// lacks: an item with a field of another kind is refused whole, and the
/// window had no box.
fn empty_item_value(key: Option<PropKey>) -> ItemValue {
    match key {
        Some(PropKey::Source) => ItemValue::Picture(crate::page::NO_IMAGE),
        Some(key) if key.closed_words().is_some() => ItemValue::Str(key.closed_words().and_then(|words| words.first()).copied().unwrap_or_default().to_string()),
        Some(key) if key.is_length() => ItemValue::Len(Epx::ZERO),
        Some(key) if key.is_number() => ItemValue::Num(0.0),
        _ => ItemValue::Str(String::new()),
    }
}

/// A Dock as it is now: the person's layout.
#[derive(Clone, Debug)]
pub(crate) struct Dock {
    /// Its place in `Page::docks`.
    pub(crate) plan: usize,
    pub(crate) root: Part,
    /// How thick the bar between two boxes is, at the last layout.
    pub(crate) bar: Epx,
    /// What the next box made gets as its `Part::id`.
    next_id: u32,
    /// The group used last: code that asks for the picked pane and the tab
    /// keys get this one's.
    active: u32,
    /// For the panes of a `repeat`, by their place: the group one of them
    /// was used in last. A new item opens there.
    pub(crate) used: Vec<(u16, u32)>,
    /// Every group a pane of a `repeat` was used in, the one used last
    /// first, whichever window it is in
    /// (`Runtime::open_new_panes_in_window_of`).
    recent: Vec<u32>,
    /// A pane code picked before its item came.
    wanted: Option<(u16, ItemKey)>,
    /// The boxes are to be placed again before the next look.
    pub(crate) is_stale: bool,
    /// The group whose bar holds `selected` now (`Runtime::light_bars_in_use`).
    /// `NO_PART`: none yet.
    lit: u32,
    /// A person moved, sized or picked something, or a saved layout was put
    /// back: it is worth saving.
    pub(crate) is_changed: bool,
    /// What code wrote on the strip of every group (`set_dock_strips`): a
    /// group made later gets it too.
    on_strips: Vec<(PropKey, Value)>,
    /// The panes other windows show, each window's boxes beside `root`.
    pub(crate) windows: Vec<PaneWindow>,
    /// A pane window came or went since `Runtime::take_pane_windows_news`.
    has_window_news: bool,
    /// Where the pane of another page lands that the person let go over this
    /// Dock. Kept from the drop (`Runtime::drop_outside_pane`) until the
    /// page's code puts its own panes there
    /// (`Runtime::land_panes_from_outside`).
    ///
    /// Here and not in the `Runtime`: a page with no Dock pays nothing for
    /// it.
    pub(crate) outside_drop: Option<crate::tab_drag::TabDrop>,
}

/// One box of a layout: a split or a group.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    /// Names the box while it lives, wherever it lies in the tree.
    pub id: u32,
    /// Its size along the split it is in.
    pub size: Len,
    /// The node it is shown with. `NO_NODE` until the next `settle`.
    pub node: NodeId,
    pub holds: Holds,
    /// How wide and high it is on the screen, in the units of a written size:
    /// at the last layout, with what moved in the Dock since. Zero: it was
    /// hidden. `None`: no layout had it yet.
    ///
    /// Needed by the boxes that keep their size as another one goes
    /// (`RoomSharing::take_out`): a share says nothing about a size.
    pub room: Option<[Epx; 2]>,
    /// The id of the box it took its room from, as it was put beside that one
    /// (`Dock::put_beside`): it gets the room back.
    pub origin: Option<u32>,
    /// How large it was before others were put beside it, for a box that keeps
    /// its size (`RoomSharing::keeps_size`): it grows back to that and no further.
    /// `None`: it is as large as the file or the person made it.
    pub own_size: Option<Epx>,
}

#[derive(Clone, Debug)]
pub(crate) enum Holds {
    Split { is_sideways: bool, parts: Vec<Part> },
    Group(Group),
}

/// Panes that share a place: one shows, under the tabs of all.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    /// The box of the file it started as, or a `Tabs` it stands in for
    /// (`Dock::hand_on_emptied_tabs`). `NO_PART` for one a person made.
    pub home: u32,
    pub tabs: Vec<DockTab>,
    /// The picked one's place in `tabs`.
    pub picked: usize,
}

/// A pane in its group.
#[derive(Clone, Debug)]
pub(crate) struct DockTab {
    pub place: u16,
    /// The item's key, for a pane of a `repeat`.
    pub key: Option<ItemKey>,
    /// `NO_NODE` while a saved layout names a pane whose item has not come:
    /// its place is kept, and nothing shows for it.
    pub pane: NodeId,
    pub tab: NodeId,
    /// Code hid it (`Runtime::set_visible`), or its line says so: it keeps
    /// its place, and neither its tab nor the pane shows.
    pub is_hidden: bool,
    /// Code said so (`Runtime::keep_pane_width`).
    pub keeps_width: bool,
}

impl DockTab {
    /// Whether it has a tab in its strip: its item has come, and it is not
    /// hidden.
    pub fn is_here(&self) -> bool {
        self.pane != NO_NODE && !self.is_hidden
    }
}

impl Group {
    /// The place of the pane that shows: the picked one, or while its item
    /// has not come or it is hidden the nearest one that is there.
    pub fn shown(&self) -> Option<usize> {
        let is_here = |at: &usize| -> bool { self.tabs[*at].is_here() };
        let picked: usize = self.picked.min(self.tabs.len());
        (0..self.tabs.len()).skip(picked).take(1).find(is_here).or_else(|| (0..picked).rev().find(is_here)).or_else(|| (picked..self.tabs.len()).find(is_here))
    }

    /// Takes out the tab at `at`. The one before it is picked when it was
    /// the picked one (the first, when it was the first).
    pub fn take(&mut self, at: usize) -> DockTab {
        let tab: DockTab = self.tabs.remove(at);
        if at < self.picked || (at == self.picked && at > 0) {
            self.picked -= 1;
        }
        tab
    }

    /// Puts `tab` in at `at`; the picked one stays picked.
    fn put(&mut self, at: usize, tab: DockTab) {
        if at <= self.picked && !self.tabs.is_empty() {
            self.picked += 1;
        }
        self.tabs.insert(at, tab);
    }
}

impl Part {
    pub fn new(id: u32, size: Len, holds: Holds) -> Part {
        Part { id, size, node: NO_NODE, holds, room: None, origin: None, own_size: None }
    }

    /// A box for panes of the file's box `home`, with none in it yet.
    fn empty_group(id: u32, size: Len, home: u32) -> Part {
        Part::new(id, size, Holds::Group(Group { home, tabs: Vec::new(), picked: 0 }))
    }

    /// Nobody knows how large it is, and what is in it, any more.
    pub(crate) fn forget_rooms(&mut self) {
        self.each_mut(&mut |part| (part.room, part.origin, part.own_size) = (None, None, None));
    }

    /// Whether the box `id` is this one, or lies in it.
    fn holds_box(&self, id: u32) -> bool {
        self.find(&|part| part.id == id).is_some()
    }

    pub fn group(&self) -> Option<&Group> {
        match &self.holds {
            Holds::Group(group) => Some(group),
            Holds::Split { .. } => None,
        }
    }

    /// Whether the box takes no room: every pane in it is hidden.
    ///
    /// Gotcha: a `Tabs` with an `empty` block never folds, it shows that
    /// block, and neither does a group with no pane at all.
    pub fn is_folded(&self, page: &Page) -> bool {
        match &self.holds {
            Holds::Group(group) => !group.tabs.is_empty() && group.tabs.iter().all(|tab| tab.is_hidden) && (group.home == NO_PART || page.dock_parts[group.home as usize].empty == NO_NODE),
            Holds::Split { parts, .. } => parts.iter().all(|part| part.is_folded(page)),
        }
    }

    /// Every box that has room on screen, as `each` walks them.
    pub fn each_open<'a>(&'a self, page: &Page, see: &mut impl FnMut(&'a Part)) {
        if self.is_folded(page) {
            return;
        }
        see(self);
        if let Holds::Split { parts, .. } = &self.holds {
            for part in parts {
                part.each_open(page, see);
            }
        }
    }

    /// Every box that has room on screen, to change it. The others lose the
    /// node they were shown with. `see` gets `page` back: it may add nodes.
    fn each_open_mut(&mut self, page: &mut Page, see: &mut impl FnMut(&mut Page, &mut Part)) {
        if self.is_folded(page) {
            self.each_mut(&mut |part| part.node = NO_NODE);
            return;
        }
        see(page, self);
        if let Holds::Split { parts, .. } = &mut self.holds {
            for part in parts {
                part.each_open_mut(page, see);
            }
        }
    }

    /// Every box of this one, itself first, a box before what it holds.
    pub fn each<'a>(&'a self, see: &mut impl FnMut(&'a Part)) {
        see(self);
        if let Holds::Split { parts, .. } = &self.holds {
            for part in parts {
                part.each(see);
            }
        }
    }

    fn each_mut(&mut self, see: &mut impl FnMut(&mut Part)) {
        see(self);
        if let Holds::Split { parts, .. } = &mut self.holds {
            for part in parts {
                part.each_mut(see);
            }
        }
    }

    /// The first box `is` says yes to.
    pub fn find<'a>(&'a self, is: &impl Fn(&Part) -> bool) -> Option<&'a Part> {
        if is(self) {
            return Some(self);
        }
        match &self.holds {
            Holds::Split { parts, .. } => parts.iter().find_map(|part| part.find(is)),
            Holds::Group(_) => None,
        }
    }

    pub fn find_mut<'a>(&'a mut self, is: &impl Fn(&Part) -> bool) -> Option<&'a mut Part> {
        if is(self) {
            return Some(self);
        }
        match &mut self.holds {
            Holds::Split { parts, .. } => parts.iter_mut().find_map(|part| part.find_mut(is)),
            Holds::Group(_) => None,
        }
    }

    /// Takes away the groups with no pane that the file did not write as a
    /// `Tabs`, and the splits left with one box: that box takes the split's
    /// place and size.
    ///
    /// Returns whether this box is to go as well.
    fn prune(&mut self, sharing: &mut RoomSharing<'_>) -> bool {
        let whole: Option<[Epx; 2]> = self.room;
        match &mut self.holds {
            Holds::Group(_) => {}
            Holds::Split { is_sideways, parts } => {
                for part in &mut *parts {
                    part.prune(sharing);
                }
                while let Some(at) = parts.iter().position(|part| part.is_to_go(sharing.page)) {
                    sharing.take_out(*is_sideways, whole, parts, at);
                }
                lift_shares(*is_sideways, parts);
                if parts.len() == 1
                    && let Some(only) = parts.pop()
                {
                    (self.id, self.node, self.holds) = (only.id, only.node, only.holds);
                }
            }
        }
        self.is_to_go(sharing.page)
    }

    /// Whether nothing is in the box any more, and it is none that the file
    /// writes as a `Tabs`: the next `prune` takes it away.
    fn is_to_go(&self, page: &Page) -> bool {
        match &self.holds {
            Holds::Group(group) => group.tabs.is_empty() && !stays(page, group.home),
            Holds::Split { parts, .. } => parts.is_empty(),
        }
    }
}

/// A group that stands in for an emptied `Tabs`
/// (`Dock::hand_on_emptied_tabs`).
struct StandIn {
    emptied: u32,
    /// The box of the same split which the group is, or lies in.
    box_beside: u32,
    group: u32,
    home: u32,
    /// The box that keeps its size and gave `box_beside` some of it, and how
    /// much of its own room `box_beside` gives back (`given`).
    owed_to: Option<u32>,
    given: Epx,
    /// 0 in a split whose boxes lie side by side, else 1.
    along: usize,
}

/// What shares out the room of a Dock's boxes as one comes or goes
/// (`Part::prune`, `Dock::put_beside`).
pub(crate) struct RoomSharing<'a> {
    page: &'a Page,
    plan: DockPlan,
    /// How thick the bar between two boxes is.
    pub(crate) bar: Epx,
    /// Each box that went, and the one that stands in for it where it was a
    /// `Part::origin`.
    heirs: Vec<(u32, Option<u32>)>,
}

impl RoomSharing<'_> {
    /// Takes the box at `at` out of `parts`, the boxes of a split, and gives its
    /// room to one of the others.
    ///
    /// Needed because the sizes of the others are the person's work: a closed
    /// pane that left its room to every box changed all of them.
    ///
    /// The room goes, in this order, to: a box beside it that keeps its size
    /// and lost some of it as another was put beside it, up to what it had; the
    /// box it took its room from, when that is beside it; the nearest box that
    /// does not keep its size, the left or upper one before the other.
    ///
    /// Gotcha: with none but boxes that keep their size, one with a share takes
    /// it. With sizes in epx alone nothing is written: the last box is shown as
    /// large as what is left (`Dock::write_looks`).
    ///
    /// `whole`: the split's own room.
    fn take_out(&mut self, is_sideways: bool, whole: Option<[Epx; 2]>, parts: &mut Vec<Part>, at: usize) {
        let along: usize = usize::from(!is_sideways);
        let has_rooms: bool = self.are_rooms_known(along, whole, parts);
        let gone: Part = parts.remove(at);
        let origin: Option<u32> = self.heir_of(gone.origin);
        // Those that stay and show, the nearest first, the one before it ahead
        // of the one after it.
        let stays_open = |at: &usize| -> bool { !parts[*at].is_to_go(self.page) && !parts[*at].is_folded(self.page) };
        let (mut before, mut after) = ((0..at).rev().filter(stays_open), (at..parts.len()).filter(stays_open));
        let (mut nearest, mut beside): (Vec<usize>, [Option<usize>; 2]) = (Vec::new(), [None; 2]);
        loop {
            let pair: [Option<usize>; 2] = [before.next(), after.next()];
            if pair == [None; 2] {
                break;
            }
            if nearest.is_empty() {
                beside = pair;
            }
            nearest.extend(pair.into_iter().flatten());
        }
        let keeps_size: Vec<bool> = parts.iter().map(|part| self.keeps_size(part, is_sideways)).collect();
        let origin_at: Option<usize> = origin.and_then(|id| nearest.iter().copied().find(|at| parts[*at].holds_box(id)));
        let mut free: Epx = match (has_rooms, gone.room, gone.size) {
            (true, Some(room), _) => room[along] + self.bar,
            (false, _, Len::Exact(size)) => size,
            _ => Epx::ZERO,
        };
        // It was hidden: what shows has all the room already.
        let had_no_room: bool = gone.room.is_some_and(|room| room[along] <= Epx::ZERO);
        let mut taker: Option<usize> = None;
        if !had_no_room {
            for at in origin_at.into_iter().chain(beside.into_iter().flatten()) {
                let part: &mut Part = &mut parts[at];
                let (Some(own), Len::Exact(size)) = (part.own_size, part.size) else { continue };
                // A least size may show it larger than its own number.
                let shown: Epx = part.room.filter(|_| has_rooms).map_or(size, |room| room[along]);
                let grown: Epx = (own - shown).min(free).max(Epx::ZERO);
                if grown > Epx::ZERO {
                    part.size = Len::Exact(shown + grown);
                    part.room = part.room.map(|room| with_along(room, along, shown + grown));
                }
                part.own_size = part.own_size.filter(|own| *own > shown + grown);
                free -= grown;
            }
            let origin_beside: Option<usize> = origin_at.filter(|at| beside.contains(&Some(*at)));
            let in_order = || origin_beside.into_iter().chain(nearest.iter().copied());
            // One put here by this same move has the size its mark showed.
            taker = in_order().find(|at| !keeps_size[*at] && parts[*at].node != NO_NODE).or_else(|| in_order().find(|at| !keeps_size[*at])).or_else(|| in_order().find(|at| matches!(parts[*at].size, Len::Fill(_))));
            if let Some(at) = taker {
                let part: &mut Part = &mut parts[at];
                match (has_rooms, part.size, gone.size) {
                    (true, _, _) => part.room = part.room.map(|room| with_along(room, along, room[along] + free)),
                    (false, Len::Fill(share), Len::Fill(more)) => part.size = Len::Fill(share + more),
                    (false, Len::Exact(size), Len::Exact(_)) => part.size = Len::Exact(size + free),
                    _ => {}
                }
                if has_rooms && let (Len::Exact(_), Some(room)) = (part.size, part.room) {
                    part.size = Len::Exact(room[along]);
                }
            }
            if has_rooms {
                let share: f32 = if let Len::Fill(share) = gone.size { share } else { 0.0 };
                self.size_by_rooms(along, parts, &keeps_size, taker, share);
            }
        }
        let heir: Option<u32> = origin.or_else(|| taker.or(nearest.first().copied()).map(|at| parts[at].id));
        self.heirs.push((gone.id, heir));
    }

    /// Writes sizes that give the boxes of a split the room `Part::room` says
    /// they have: an epx for one that keeps its size, a share for the others.
    ///
    /// Needed because `fill` boxes share what is left: without it each would
    /// change with a box that comes or goes, or with the bar beside it.
    ///
    /// `taker`: made `fill` where no box that may change is. `more`: a share
    /// that went with a box. The sum of all shares stays what it was.
    pub(crate) fn size_by_rooms(&self, along: usize, parts: &mut [Part], keeps_size: &[bool], taker: Option<usize>, more: f32) {
        let room_of = |part: &Part| -> Epx { part.room.map_or(Epx::ZERO, |room| room[along]) };
        let share_of = |part: &Part| -> Option<f32> { if let Len::Fill(share) = part.size && !part.is_folded(self.page) { Some(share) } else { None } };
        let shares: f32 = more + parts.iter().filter_map(share_of).sum::<f32>();
        let flexible: Option<usize> = taker.filter(|at| !keeps_size[*at]).or_else(|| (0..parts.len()).find(|at| !keeps_size[*at] && !parts[*at].is_folded(self.page)));
        if let Some(flexible) = flexible {
            for (part, keeps_size) in parts.iter_mut().zip(keeps_size) {
                if *keeps_size && share_of(part).is_some() {
                    part.size = Len::Exact(room_of(part));
                }
            }
            if !parts.iter().any(|part| share_of(part).is_some()) {
                parts[flexible].size = Len::Fill(1.0);
            }
        }
        let total: Epx = parts.iter().filter(|part| share_of(part).is_some()).map(room_of).fold(Epx::ZERO, |sum, room| sum + room);
        if total <= Epx::ZERO {
            return;
        }
        let shares: f32 = if shares > 0.0 { shares } else { 1.0 };
        for part in parts.iter_mut().filter(|part| share_of(part).is_some()) {
            part.size = Len::Fill(shares * room_of(part).0 / total.0);
        }
    }

    /// Whether the sizes of `parts` on the screen are known, and are those of
    /// the boxes that show now: together with the bars they are as long as
    /// their split.
    ///
    /// Needed because boxes can come, hide and go between two layouts, and a
    /// window too small for the least sizes cuts its boxes off.
    ///
    /// Gotcha: a box that is to go still has its room.
    pub(crate) fn are_rooms_known(&self, along: usize, whole: Option<[Epx; 2]>, parts: &[Part]) -> bool {
        let mut sum: Epx = Epx::ZERO;
        let mut count: usize = 0;
        for part in parts {
            let is_to_go: bool = part.is_to_go(self.page);
            if !is_to_go && part.is_folded(self.page) {
                continue;
            }
            match part.room {
                Some(room) if room[along] > Epx::ZERO => (sum, count) = (sum + room[along], count + 1),
                // Hidden at the last layout, and gone since.
                Some(_) if is_to_go => {}
                _ => return false,
            }
        }
        whole.is_some_and(|whole| (whole[along] - sum - self.bar * count.saturating_sub(1) as f32).0.abs() < 2.0)
    }

    /// Whether the box `part` is one whose size along its split the file or the
    /// person sets: a pane with a `width=` (`height=` in a Column), as a
    /// project's tree is, and a `Tabs` or a split with a size that holds it. The
    /// others, a `fill`, hold what opens and closes.
    ///
    /// Needed because the box's own size does not tell: a pane dragged to another
    /// place has half of a box's room there, a share.
    pub(crate) fn keeps_size(&self, part: &Part, is_sideways: bool) -> bool {
        match &part.holds {
            Holds::Group(group) => {
                // An empty `Tabs` is where panes open. Any other group with none
                // is about to go: a box that came from it changes nothing.
                let is_empty_tabs: bool = group.tabs.is_empty() && stays(self.page, group.home);
                !is_empty_tabs && group.tabs.iter().filter(|tab| !tab.is_hidden).all(|tab| self.keeps_its_size(tab, is_sideways))
            }
            // Side by side, one that may change takes what comes. One over the
            // other, all are as wide as the one that keeps its width.
            Holds::Split { is_sideways: way, parts } if *way == is_sideways => parts.iter().filter(|part| !part.is_folded(self.page)).all(|part| self.keeps_size(part, is_sideways)),
            Holds::Split { parts, .. } => parts.iter().any(|part| self.keeps_size(part, is_sideways)),
        }
    }

    /// Whether code or the file says how large the pane of `tab` is along a split.
    fn keeps_its_size(&self, tab: &DockTab, is_sideways: bool) -> bool {
        (is_sideways && tab.keeps_width) || has_written_size(self.page, &self.plan, tab.place, is_sideways)
    }

    /// The box that stands in for `origin`, which may have gone.
    fn heir_of(&self, origin: Option<u32>) -> Option<u32> {
        self.heirs.iter().fold(origin, |origin, (gone, heir)| if origin == Some(*gone) { *heir } else { origin })
    }
}

/// `room` with `size` along its split.
pub(crate) fn with_along(room: [Epx; 2], along: usize, size: Epx) -> [Epx; 2] {
    let mut room: [Epx; 2] = room;
    room[along] = size;
    room
}

/// Whether the file writes a size on the pane with the place `place`, or on a box
/// around it, for a Row (`width=`) or for a Column (`height=`).
fn has_written_size(page: &Page, plan: &DockPlan, place: u16, is_sideways: bool) -> bool {
    let mut at: u32 = home_of(page, plan, place).unwrap_or(NO_PART);
    while at != NO_PART {
        let part: &DockPart = &page.dock_parts[at as usize];
        let is_along: bool = part.parent != NO_PART && (page.dock_parts[part.parent as usize].kind == Kind::Row) == is_sideways;
        if is_along && matches!(part.size, Len::Exact(_)) {
            return true;
        }
        at = part.parent;
    }
    false
}

/// Puts the boxes of a split that lies in `parts` the same way in its place,
/// when all of them share its room: a row in a row is one row.
///
/// Needed because a bar moves the two boxes beside it, and those of the
/// inner split were no neighbors of the outer one's. An inner split with a
/// size in epx stays: how large its `fill` boxes are is not known here.
fn lift_shares(is_sideways: bool, parts: &mut Vec<Part>) {
    let mut at: usize = 0;
    while at < parts.len() {
        let (Len::Fill(share), Holds::Split { is_sideways: way, parts: inside }) = (parts[at].size, &mut parts[at].holds) else {
            at += 1;
            continue;
        };
        let shares: Option<f32> = inside.iter().map(|part| if let Len::Fill(share) = part.size { Some(share) } else { None }).sum();
        let Some(total) = shares.filter(|total| *way == is_sideways && *total > 0.0) else {
            at += 1;
            continue;
        };
        let mut inside: Vec<Part> = std::mem::take(inside);
        for part in &mut inside {
            if let Len::Fill(own) = part.size {
                part.size = Len::Fill(share * own / total);
            }
        }
        let count: usize = inside.len();
        parts.splice(at..=at, inside);
        at += count;
    }
}

/// Whether the group that started as the file's box `home` stays with no
/// pane in it.
fn stays(page: &Page, home: u32) -> bool {
    home != NO_PART && page.dock_parts[home as usize].kind == Kind::Tabs
}

/// The `Pane` lines of the Dock of `plan`.
fn panes_of<'a>(page: &'a Page, plan: &DockPlan) -> impl Iterator<Item = &'a DockPane> + use<'a> {
    let (first, count): (u32, u32) = plan.parts;
    page.dock_parts[first as usize..(first + count) as usize].iter().flat_map(|part| &page.dock_panes[part.panes.0 as usize..(part.panes.0 + part.panes.1) as usize])
}

/// The box of the file the pane of `place` is written in.
fn home_of(page: &Page, plan: &DockPlan, place: u16) -> Option<u32> {
    let (first, count): (u32, u32) = plan.parts;
    (first..first + count).find(|at| {
        let (first, count): (u32, u32) = page.dock_parts[*at as usize].panes;
        page.dock_panes[first as usize..(first + count) as usize].iter().any(|pane| pane.place == place)
    })
}

/// The `Tab` of the pane `pane`.
fn tab_in(page: &Page, pane: NodeId) -> NodeId {
    page.children(pane).find(|child| page.nodes[*child].kind == Kind::Tab).unwrap_or(NO_NODE)
}

/// The pane the file writes out on the line `line`, as its group starts
/// with it.
fn written_tab(page: &Page, line: &DockPane) -> DockTab {
    DockTab { place: line.place, key: None, pane: line.node, tab: tab_in(page, line.node), is_hidden: line.is_hidden, keeps_width: false }
}

/// A key as a saved layout writes it.
fn key_text(key: &ItemKey) -> String {
    match key {
        ItemKey::Str(text) => text.clone(),
        ItemKey::Int(number) => number.to_string(),
    }
}

/// The strip of tabs in the node of a group.
pub(crate) fn strip_in(page: &Page, group: NodeId) -> NodeId {
    page.children(group).find(|child| page.nodes[*child].kind == Kind::Tabs).unwrap_or(NO_NODE)
}

/// Whether `node` is the strip of a group of a Dock, a `Tabs` the build
/// wrote.
///
/// Needed where the page's own `Tabs` are looked for: a group's tabs are
/// asked of its Dock. And by a host: a strip under a page's `TitleBar` moves
/// the window by its free room, as the bar does.
pub fn is_strip(page: &Page, node: NodeId) -> bool {
    page.nodes[node].kind == Kind::Tabs && !page.docks.is_empty() && {
        let group: NodeId = page.nodes[node].parent;
        let pool: NodeId = if group == NO_NODE { NO_NODE } else { page.nodes[group].parent };
        page.docks.iter().any(|plan| plan.groups == pool)
    }
}

/// The box in the strip `strip` that stands after its last tab: it holds the
/// boxes of the Dock's `template TabBar`.
///
/// Needed for what the tabs do beside it: when they do not fit, that box stays
/// at the strip's end, and the tabs scroll in the room it leaves
/// (`layout::Lay::place_bar_of_tabs`).
///
/// Returns `None` for any other box, and for a strip with no such box.
#[inline]
pub(crate) fn bar_end(page: &Page, strip: NodeId) -> Option<NodeId> {
    if page.docks.is_empty() { None } else { bar_end_in_dock(page, strip) }
}

/// `bar_end` on a page with a Dock.
///
/// Needed apart from it, as `strip_scrolling_in_dock` is from
/// `strip_scrolling_in`: both are asked of every box of every layout and draw,
/// and a page with no Dock then pays one compare, with no call.
fn bar_end_in_dock(page: &Page, strip: NodeId) -> Option<NodeId> {
    if page.nodes[strip].kind != Kind::Tabs || !page.docks.iter().any(|plan| plan.has_bar_end) || !is_strip(page, strip) {
        return None;
    }
    let rows: NodeId = crate::layout::rows_box(page, strip)?;
    page.children(strip).find(|child| *child != rows)
}

/// The strip whose tabs are in `rows` and scroll there: a strip with a box
/// after its tabs (`bar_end`). `None` for any other box.
#[inline]
pub(crate) fn strip_scrolling_in(page: &Page, rows: NodeId) -> Option<NodeId> {
    if page.docks.is_empty() { None } else { strip_scrolling_in_dock(page, rows) }
}

/// `strip_scrolling_in` on a page with a Dock (`bar_end_in_dock`).
fn strip_scrolling_in_dock(page: &Page, rows: NodeId) -> Option<NodeId> {
    if page.nodes[rows].kind != Kind::Row {
        return None;
    }
    let strip: NodeId = page.nodes[rows].parent;
    (strip != NO_NODE && bar_end(page, strip).is_some_and(|end| end != rows)).then_some(strip)
}

impl Dock {
    /// The Dock at `plan` of `Page::docks`, as its file writes it.
    pub(crate) fn from_file(page: &Page, plan: usize) -> Dock {
        let mut dock = Dock { plan, root: Part::empty_group(0, Len::Fill(1.0), NO_PART), bar: Epx::ZERO, next_id: 1, active: 0, used: Vec::new(), recent: Vec::new(), wanted: None, is_stale: true, lit: NO_PART, is_changed: false, on_strips: Vec::new(), windows: Vec::new(), has_window_news: false, outside_drop: None };
        dock.root = dock.part_from_file(page, page.docks[plan].parts.0);
        dock.active = dock.first_group(page);
        dock
    }

    pub(crate) fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    fn part_from_file(&mut self, page: &Page, at: u32) -> Part {
        let part: DockPart = page.dock_parts[at as usize];
        let id: u32 = self.new_id();
        let holds: Holds = match part.kind {
            Kind::Row | Kind::Column => {
                let (first, count): (u32, u32) = page.docks[self.plan].parts;
                let inside: Vec<u32> = (first..first + count).filter(|of| page.dock_parts[*of as usize].parent == at).collect();
                Holds::Split { is_sideways: part.kind == Kind::Row, parts: inside.into_iter().map(|of| self.part_from_file(page, of)).collect() }
            }
            _ => {
                let written = &page.dock_panes[part.panes.0 as usize..(part.panes.0 + part.panes.1) as usize];
                let tabs: Vec<DockTab> = written.iter().filter(|pane| !pane.is_repeat).map(|pane| written_tab(page, pane)).collect();
                let picked: usize = tabs.iter().position(|tab| page.nodes[tab.tab].initial_states & SELECTED != 0).unwrap_or(0);
                Holds::Group(Group { home: at, tabs, picked })
            }
        };
        Part::new(id, part.size, holds)
    }

    /// The first group that has room on screen; with every pane hidden, the
    /// first of all.
    fn first_group(&self, page: &Page) -> u32 {
        self.find(&|part| part.group().is_some() && !part.is_folded(page)).or_else(|| self.find(&|part| part.group().is_some())).map_or(0, |part| part.id)
    }

    pub(crate) fn group(&self, id: u32) -> Option<&Group> {
        self.find(&|part| part.id == id).and_then(Part::group)
    }

    /// The group that `is` says yes to, with its box.
    pub(crate) fn group_mut(&mut self, is: impl Fn(&Part, &Group) -> bool) -> Option<(u32, &mut Group)> {
        let part: &mut Part = self.find_mut(&|part| part.group().is_some_and(|group| is(part, group)))?;
        let id: u32 = part.id;
        match &mut part.holds {
            Holds::Group(group) => Some((id, group)),
            Holds::Split { .. } => None,
        }
    }

    /// Where the pane whose tab is `tab` sits: its group and its place
    /// there.
    /// The group that `what` is, or that its tab is in.
    pub(crate) fn group_dragged(&self, page: &Page, what: crate::tab_drag::Dragged) -> Option<u32> {
        match what {
            crate::tab_drag::Dragged::Tab(tab) => Some(self.place_of(tab)?.0),
            crate::tab_drag::Dragged::Group(strip) => Some(self.find(&|part| part.node == page.nodes[strip].parent && part.group().is_some())?.id),
        }
    }

    /// Whether `what`, of the group `source`, is every pane that shows in
    /// its root: the Dock itself, or one pane window.
    pub(crate) fn is_all_of_its_root(&self, source: u32, what: crate::tab_drag::Dragged) -> bool {
        let here = |group: &Group| group.tabs.iter().filter(|tab| tab.is_here()).count();
        let mut panes: usize = 0;
        self.root_at(self.root_of(source)).each(&mut |part| panes += part.group().map_or(0, here));
        let moved: usize = match what {
            crate::tab_drag::Dragged::Tab(_) => 1,
            crate::tab_drag::Dragged::Group(_) => self.group(source).map_or(0, here),
        };
        moved >= panes
    }

    pub(crate) fn place_of(&self, tab: NodeId) -> Option<(u32, usize)> {
        let part: &Part = self.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|of| of.tab == tab)))?;
        Some((part.id, part.group()?.tabs.iter().position(|of| of.tab == tab)?))
    }

    /// The tab of the pane that shows in the group that has the tab `tab`.
    pub(crate) fn shown_beside(&self, tab: NodeId) -> Option<NodeId> {
        let group: &Group = self.group(self.place_of(tab)?.0)?;
        group.shown().map(|at| group.tabs[at].tab)
    }

    /// The tab of the pane in use: the one the group used last shows.
    /// `picked_tab` of a Dock gives it, and its `on:change=` says when it
    /// is another.
    fn tab_in_use(&self) -> Option<NodeId> {
        let group: &Group = self.group(self.active)?;
        group.shown().map(|at| group.tabs[at].tab)
    }

    /// Notes that the group `id` is in use, with the pane it shows.
    pub(crate) fn note_use(&mut self, id: u32) {
        self.active = id;
        let Some(place) = self.group(id).and_then(|group| group.shown().map(|at| &group.tabs[at])).filter(|tab| tab.key.is_some()).map(|tab| tab.place) else { return };
        match self.used.iter_mut().find(|(of, _)| *of == place) {
            Some(entry) => entry.1 = id,
            None => self.used.push((place, id)),
        }
        if self.recent.first() != Some(&id) {
            let is_there: Vec<u32> = self.recent.iter().copied().filter(|other| *other != id && self.group(*other).is_some()).collect();
            self.recent = std::iter::once(id).chain(is_there).collect();
        }
    }

    /// The group a new pane of the line `place` opens in, of those in the
    /// window `pane` is in (`Runtime::open_new_panes_in_window_of`, which says
    /// the order).
    fn group_in_window_of(&self, page: &Page, pane: NodeId, place: u16, is_beside: &dyn Fn(&ItemKey) -> bool) -> Option<u32> {
        let is_match = |tab: &DockTab| tab.place == place && tab.is_here() && tab.key.as_ref().is_some_and(is_beside);
        let shows = |part: &Part| part.group().is_some_and(|group| group.shown().is_some_and(|at| is_match(&group.tabs[at])));
        let holds = |part: &Part| part.group().is_some_and(|group| group.tabs.iter().any(is_match));
        let root: &Part = self.roots().find(|root| root.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane))).is_some())?;
        let used_last = |is: &dyn Fn(&Part) -> bool| self.recent.iter().find_map(|id| root.find(&|part| part.id == *id && is(part))).or_else(|| root.find(&is));
        let home: u32 = home_of(page, &page.docks[self.plan], place).unwrap_or(NO_PART);
        let is_empty_home = |part: &Part| part.group().is_some_and(|group| group.home == home && group.shown().is_none());
        used_last(&shows).or_else(|| used_last(&holds)).or_else(|| root.find(&is_empty_home)).map(|part| part.id)
    }

    /// The group a new pane of the line `place` opens in: the one a pane of
    /// that line was used in last, else the one where the file writes the line.
    /// `None` when the person closed or moved all that one held.
    fn group_for_new(&self, page: &Page, place: u16) -> Option<u32> {
        if let Some((_, id)) = self.used.iter().find(|(of, id)| *of == place && self.group(*id).is_some()) {
            return Some(*id);
        }
        let home: u32 = home_of(page, &page.docks[self.plan], place).unwrap_or(NO_PART);
        self.find(&|part| part.group().is_some_and(|group| group.home == home)).map(|part| part.id)
    }

    /// The group of the file's box `home`, made again where the file has it
    /// when the person closed or moved all it held.
    fn group_of_home(&mut self, page: &Page, home: u32) -> u32 {
        if let Some((id, _)) = self.group_mut(|_, group| group.home == home) {
            return id;
        }
        let (first, _): (u32, u32) = page.docks[self.plan].parts;
        let is_sideways: bool = page.dock_parts[first as usize].kind == Kind::Row;
        // At the start when the file has it in its first box, else at the
        // end.
        let mut top: u32 = home;
        while page.dock_parts[top as usize].parent != NO_PART && page.dock_parts[top as usize].parent != first {
            top = page.dock_parts[top as usize].parent;
        }
        let is_first: bool = page.dock_parts[first as usize..].iter().position(|part| part.parent == first).is_none_or(|at| first + at as u32 == top);
        let id: u32 = self.new_id();
        let made = Part::empty_group(id, page.dock_parts[top as usize].size, home);
        let is_empty: bool = self.root.group().is_some_and(|group| group.tabs.is_empty() && group.home == NO_PART);
        if is_empty {
            self.root = Part { size: Len::Fill(1.0), ..made };
            return id;
        }
        if !matches!(&self.root.holds, Holds::Split { is_sideways: way, .. } if *way == is_sideways) {
            self.wrap_root(is_sideways);
        }
        if let Holds::Split { parts, .. } = &mut self.root.holds {
            parts.insert(if is_first { 0 } else { parts.len() }, made);
        }
        id
    }

    /// Puts a new split around everything in the Dock itself.
    pub(crate) fn wrap_root(&mut self, is_sideways: bool) {
        self.wrap_root_at(0, is_sideways);
    }

    /// Puts a new split around everything in the root `at` (`root_at`).
    pub(crate) fn wrap_root_at(&mut self, at: usize, is_sideways: bool) {
        let id: u32 = self.new_id();
        let root: &mut Part = self.root_at_mut(at);
        let around = Part { room: root.room, ..Part::new(id, Len::Fill(1.0), Holds::Split { is_sideways, parts: Vec::new() }) };
        let mut inside: Part = std::mem::replace(root, around);
        inside.size = Len::Fill(1.0);
        if let Holds::Split { parts, .. } = &mut root.holds {
            parts.push(inside);
        }
    }

    /// The Dock's own boxes, then those of each pane window.
    pub(crate) fn roots(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(&self.root).chain(self.windows.iter().map(|window| &window.root))
    }

    /// The root at `at`: 0 the Dock's own, 1 the first pane window's.
    pub(crate) fn root_at(&self, at: usize) -> &Part {
        if at == 0 { &self.root } else { &self.windows[at - 1].root }
    }

    pub(crate) fn root_at_mut(&mut self, at: usize) -> &mut Part {
        if at == 0 { &mut self.root } else { &mut self.windows[at - 1].root }
    }

    /// Which root the box `id` is in (`root_at`); the Dock's own for a box
    /// that is in none.
    pub(crate) fn root_of(&self, id: u32) -> usize {
        self.roots().position(|root| root.find(&|part| part.id == id).is_some()).unwrap_or(0)
    }

    /// `Part::find` in the Dock's own boxes, then in each pane window's.
    pub(crate) fn find<'a>(&'a self, is: &impl Fn(&Part) -> bool) -> Option<&'a Part> {
        self.roots().find_map(|root| root.find(is))
    }

    pub(crate) fn find_mut<'a>(&'a mut self, is: &impl Fn(&Part) -> bool) -> Option<&'a mut Part> {
        if self.root.find(is).is_some() {
            return self.root.find_mut(is);
        }
        self.windows.iter_mut().find_map(|window| window.root.find_mut(is))
    }

    /// `Part::each` of every root.
    pub(crate) fn each<'a>(&'a self, see: &mut impl FnMut(&'a Part)) {
        for root in self.roots() {
            root.each(see);
        }
    }

    fn each_mut(&mut self, see: &mut impl FnMut(&mut Part)) {
        self.root.each_mut(see);
        for window in &mut self.windows {
            window.root.each_mut(see);
        }
    }

    /// `Part::each_open` of every root.
    pub(crate) fn each_open<'a>(&'a self, page: &Page, see: &mut impl FnMut(&'a Part)) {
        for root in self.roots() {
            root.each_open(page, see);
        }
    }

    fn each_open_mut(&mut self, page: &mut Page, see: &mut impl FnMut(&mut Page, &mut Part)) {
        self.root.each_open_mut(page, see);
        for window in &mut self.windows {
            window.root.each_open_mut(page, see);
        }
    }

    /// Puts the first group that has room in use when the one in use has
    /// none: its panes were hidden.
    fn leave_folded(&mut self, page: &Page) {
        if self.find(&|part| part.id == self.active && part.group().is_some()).is_none_or(|part| part.is_folded(page)) {
            self.active = self.first_group(page);
        }
    }

    /// What a box needs that comes or goes.
    pub(crate) fn sharing<'a>(&self, page: &'a Page) -> RoomSharing<'a> {
        RoomSharing { page, plan: page.docks[self.plan], bar: self.bar, heirs: Vec::new() }
    }

    /// Notes how large each box is in `rects`, the places of a layout.
    pub(crate) fn note_rooms(&mut self, rects: &[RectEpx], res: &Resolved, bar: NodeId) {
        if bar != NO_NODE {
            self.bar = rects[bar].w.min(rects[bar].h) / res.zoom_of(bar);
        }
        self.each_mut(&mut |part| {
            part.room = Some(if part.node == NO_NODE { [Epx::ZERO; 2] } else { [rects[part.node].w, rects[part.node].h].map(|size| size / res.zoom_of(part.node)) });
        });
    }

    /// Has another group stand in for each `Tabs` of the file whose last pane
    /// went: one in a box of the same split that has nothing but rows the file
    /// opens in that `Tabs`. New ones open there from now on, and the emptied one goes as
    /// any other group does.
    ///
    /// Needed because the person sees two groups of open files alike: its `empty`
    /// block, "Press a file to open it", would take the middle of the window
    /// while files are open beside it, or not, by which of the two the file wrote.
    ///
    /// Gotcha: a box with any other pane in it does not count, such as a list of
    /// files with a file under it. It would take the emptied one's room, and the
    /// list would fill the window; and with its rows gone too, no `empty` block
    /// would show.
    ///
    /// Gotcha: not for the group a pane from outside is to land at
    /// (`outside_drop`): the page's code makes that pane first, and the place
    /// the person saw the mark at would be gone.
    ///
    /// What the box that stands in took of one that keeps its size goes back
    /// now, out of the emptied one's room and its own: that box does not close
    /// any more, which is when it would.
    fn hand_on_emptied_tabs(&mut self, page: &Page) {
        let sharing: RoomSharing<'_> = self.sharing(page);
        let awaits_pane: Option<u32> = self.outside_drop.and_then(crate::tab_drag::TabDrop::group);
        let mut stand_ins: Vec<StandIn> = Vec::new();
        self.each(&mut |around| {
            let Holds::Split { is_sideways, parts } = &around.holds else { return };
            for part in parts {
                let Some(home) = part.group().filter(|group| group.tabs.is_empty() && stays(page, group.home) && awaits_pane != Some(part.id)).map(|group| group.home) else { continue };
                let opens_here = |tab: &DockTab| tab.key.is_some() && home_of(page, &page.docks[self.plan], tab.place) == Some(home);
                let is_other = |other: &Part| -> bool {
                    let has_rows_alone: bool = other.group().is_none_or(|group| !group.tabs.is_empty() && !stays(page, group.home) && group.tabs.iter().all(opens_here) && !sharing.keeps_size(other, *is_sideways));
                    !other.is_folded(page) && !has_rows_alone
                };
                let beside = || parts.iter().filter(|other| !other.is_folded(page) && other.find(&is_other).is_none());
                let in_use = self.recent.iter().find_map(|id| beside().find(|other| other.holds_box(*id)).map(|other| (other, *id)));
                let Some((box_beside, stand_in)) = in_use.or_else(|| beside().find_map(|other| Some((other, other.find(&|part| part.group().is_some() && !part.is_folded(page))?.id)))) else { continue };
                let along: usize = usize::from(!is_sideways);
                let room_of = |part: &Part| -> Epx { part.room.map_or(Epx::ZERO, |room| room[along]) };
                let owed: Option<(u32, Epx)> = box_beside.origin.and_then(|id| parts.iter().find(|other| other.holds_box(id))).and_then(|other| Some((other.id, other.own_size? - room_of(other))));
                let given: Epx = owed.map_or(Epx::ZERO, |(_, missing)| (missing - room_of(part) - sharing.bar).min(room_of(box_beside) - LEAST_PANE_EPX).max(Epx::ZERO));
                stand_ins.push(StandIn { emptied: part.id, box_beside: box_beside.id, group: stand_in, home, owed_to: owed.map(|(to, _)| to), given, along });
            }
        });
        for StandIn { emptied, box_beside, group, home, owed_to, given, along } in stand_ins {
            if let Some(emptied) = self.find_mut(&|part| part.id == emptied) {
                emptied.origin = owed_to.or(emptied.origin);
                emptied.room = emptied.room.map(|room| with_along(room, along, room[along] + given));
            }
            if let Some(beside) = self.find_mut(&|part| part.id == box_beside) {
                beside.room = beside.room.map(|room| with_along(room, along, room[along] - given));
                if let Len::Exact(size) = beside.size {
                    beside.size = Len::Exact(size - given);
                }
            }
            for (id, home) in [(emptied, NO_PART), (group, home)] {
                if let Some((_, group)) = self.group_mut(|part, _| part.id == id) {
                    group.home = home;
                }
            }
        }
    }

    /// How large the panes `tabs` are along a split, for panes that keep their
    /// size in a group that does too: as large as they are beside another group
    /// they are moved to. `None`: they take the room every other pane gets.
    ///
    /// Needed because a list of files 300 wide that takes half of a chat has to
    /// be made narrow by hand again.
    pub(crate) fn size_to_keep(&self, page: &Page, source: u32, tabs: &[DockTab], is_sideways: bool) -> Option<Epx> {
        let sharing: RoomSharing<'_> = self.sharing(page);
        let source: &Part = self.find(&|part| part.id == source && part.group().is_some()).filter(|part| sharing.keeps_size(part, is_sideways))?;
        let does_each_keep: bool = tabs.iter().filter(|tab| tab.is_here()).all(|tab| sharing.keeps_its_size(tab, is_sideways));
        source.room.map(|room| room[usize::from(!is_sideways)]).filter(|size| does_each_keep && *size > Epx::ZERO)
    }

    /// Takes away what holds no pane any more.
    pub(crate) fn prune(&mut self, page: &Page) {
        self.hand_on_emptied_tabs(page);
        let mut sharing: RoomSharing<'_> = self.sharing(page);
        if self.root.prune(&mut sharing) {
            let id: u32 = self.new_id();
            self.root = Part::empty_group(id, Len::Fill(1.0), NO_PART);
        }
        self.root.size = Len::Fill(1.0);
        // A pane window with no pane left closes.
        let before: usize = self.windows.len();
        self.windows.retain_mut(|window| {
            let is_gone: bool = window.root.prune(&mut sharing) || window.root.find(&|part| part.group().is_some_and(|group| !group.tabs.is_empty())).is_none();
            window.root.size = Len::Fill(1.0);
            !is_gone
        });
        self.has_window_news |= self.windows.len() != before;
        if !sharing.heirs.is_empty() {
            self.each_mut(&mut |part| part.origin = sharing.heir_of(part.origin).filter(|heir| !part.holds_box(*heir)));
        }
        self.leave_folded(page);
        let used: Vec<(u16, u32)> = std::mem::take(&mut self.used);
        self.used = used.into_iter().filter(|(_, id)| self.find(&|part| part.id == *id).is_some()).collect();
    }

    /// Brings the panes of the `repeat` line `line` in step with `rows`, its
    /// rows as they are now: each key and its row.
    ///
    /// A key that is in the layout keeps its place there. A new one opens
    /// beside the item before it in the list (the first one before the
    /// `repeat`'s others), in the group a pane of this
    /// `repeat` was used in last, else where the file writes the `repeat`.
    /// One that is gone leaves its group; with `keeps_absent` a place a
    /// saved layout keeps for an item that has not come stays.
    ///
    /// Returns whether a pane came, went or got another row: handing the
    /// same items again moves nothing.
    fn take_rows(&mut self, page: &Page, line: DockPane, rows: &[(ItemKey, NodeId)], keeps_absent: bool) -> bool {
        let place: u16 = line.place;
        let mut is_changed: bool = false;
        let mut is_seen: Vec<bool> = vec![false; rows.len()];
        self.each_mut(&mut |part| {
            let Holds::Group(group) = &mut part.holds else { return };
            let mut at: usize = 0;
            while at < group.tabs.len() {
                let tab: &mut DockTab = &mut group.tabs[at];
                if tab.place != place {
                    at += 1;
                    continue;
                }
                let is_waiting: bool = tab.pane == NO_NODE;
                let found: Option<usize> = rows.iter().position(|(key, _)| tab.key.as_ref() == Some(key) || is_waiting && tab.key.as_ref().is_some_and(|text| key_text(text) == key_text(key)));
                match found.filter(|row| !is_seen[*row]) {
                    Some(row) => {
                        is_seen[row] = true;
                        if tab.pane != rows[row].1 {
                            tab.key = Some(rows[row].0.clone());
                            (tab.pane, tab.tab) = (rows[row].1, tab_in(page, rows[row].1));
                            is_changed = true;
                        }
                        at += 1;
                    }
                    None if is_waiting && keeps_absent => at += 1,
                    None => {
                        group.take(at);
                        is_changed = true;
                    }
                }
            }
        });
        for (row, (key, pane)) in rows.iter().enumerate() {
            if is_seen[row] {
                continue;
            }
            is_changed = true;
            let id: u32 = match self.group_for_new(page, place) {
                Some(id) => id,
                None => {
                    let home: u32 = home_of(page, &page.docks[self.plan], place).unwrap_or(NO_PART);
                    self.group_of_home(page, home)
                }
            };
            if let Some((_, group)) = self.group_mut(|part, _| part.id == id) {
                let beside: Option<usize> = match row.checked_sub(1).map(|at| &rows[at].0) {
                    Some(before) => group.tabs.iter().position(|tab| tab.place == place && tab.key.as_ref() == Some(before)).map(|at| at + 1),
                    None => group.tabs.iter().position(|tab| tab.place == place),
                };
                let at: usize = beside.unwrap_or(group.tabs.len());
                group.put(at, DockTab { place, key: Some(key.clone()), pane: *pane, tab: tab_in(page, *pane), is_hidden: false, keeps_width: false });
            }
        }
        if let Some((of, key)) = self.wanted.clone()
            && of == place
            && let Some(tab) = rows.iter().find(|(is, _)| *is == key).map(|(_, pane)| tab_in(page, *pane))
        {
            self.wanted = None;
            self.pick(tab);
            self.is_changed = true;
            is_changed = true;
        }
        if is_changed {
            self.prune(page);
            self.is_stale = true;
        }
        is_changed
    }

    /// Picks the pane whose tab is `tab` in its group, shows it there when
    /// it was hidden, and puts the group in use.
    ///
    /// Returns whether another pane showed in the group, then whether
    /// another pane is in use (`tab_in_use`): a pick of the picked tab of
    /// another group is only the second.
    fn pick(&mut self, tab: NodeId) -> (bool, bool) {
        let Some((id, at)) = self.place_of(tab) else { return (false, false) };
        let was_in_use: Option<NodeId> = self.tab_in_use();
        let mut was: Option<usize> = None;
        let mut was_hidden: bool = false;
        if let Some((_, group)) = self.group_mut(|part, _| part.id == id) {
            was = group.shown();
            group.picked = at;
            was_hidden = std::mem::take(&mut group.tabs[at].is_hidden);
        }
        self.is_stale |= was_hidden;
        self.note_use(id);
        (was != Some(at), was_in_use != Some(tab))
    }

    /// Gives each box a node of its pool, and shows those and no others.
    fn give_nodes(&mut self, rt: &mut Runtime, page: &mut Page) {
        let plan: DockPlan = page.docks[self.plan];
        let pool_for = |part: &Part| -> usize {
            match part.holds {
                Holds::Group(_) => 0,
                Holds::Split { is_sideways: true, .. } => 1,
                Holds::Split { is_sideways: false, .. } => 2,
            }
        };
        let repeats: [NodeId; 3] = [plan.groups, plan.rows, plan.columns];
        let mut in_use: [Vec<NodeId>; 3] = Default::default();
        self.each_open(page, &mut |part| {
            if part.node != NO_NODE {
                in_use[pool_for(part)].push(part.node);
            }
        });
        self.each_open_mut(page, &mut |page, part| {
            if part.node == NO_NODE {
                let pool: usize = pool_for(part);
                part.node = rt.free_row(page, repeats[pool], &in_use[pool]);
                in_use[pool].push(part.node);
            }
        });
        for (repeat, rows) in repeats.into_iter().zip(&in_use) {
            rt.show_rows(page, repeat, rows);
        }
        if plan.windows == NO_NODE || (self.windows.is_empty() && rt.row_slots(plan.windows).is_empty()) {
            return;
        }
        // The frame of each pane window: the row of its item, kept by the
        // window's name. A pane window whose panes all hide has no box, and
        // no frame.
        let shown = |window: &&PaneWindow| window.root.node != NO_NODE;
        let items: Vec<Item> = self.windows.iter().filter(shown).map(|window| self.window_item(rt, page, window, true)).collect();
        if rt.set_items(page, plan.windows, &items).is_err() {
            // A field the bar cannot show, as a number where it shows a
            // text: the bar shows nothing there, and the panes stay in view.
            let plain: Vec<Item> = self.windows.iter().filter(shown).map(|window| self.window_item(rt, page, window, false)).collect();
            let _ = rt.set_items(page, plan.windows, &plain);
        }
        let rows: Vec<(ItemKey, NodeId)> = rt.keyed_rows(plan.windows);
        for window in &mut self.windows {
            let key: ItemKey = window.id.key();
            window.frame = rows.iter().find(|(of, _)| *of == key).filter(|_| window.root.node != NO_NODE).map_or(NO_NODE, |(_, frame)| *frame);
        }
    }

    /// The item of the pane window `window` in the Dock's pool of them: the
    /// window's name, and for a Dock whose file writes the windows' title
    /// bar (`template TitleBar`) a field for each `$param` of it, with what
    /// the line of the pane that shows in the window's first group gives.
    ///
    /// `has_words`: false gives every field a value that shows nothing.
    fn window_item(&self, rt: &Runtime, page: &Page, window: &PaneWindow, has_words: bool) -> Item {
        let plan: &DockPlan = &page.docks[self.plan];
        let mut fields: Vec<(String, ItemValue)> = vec![(WINDOW_FIELD.to_string(), ItemValue::Int(i64::from(window.id.0)))];
        if !plan.is_bar_written {
            return Item::Record(fields);
        }
        let tab: Option<&DockTab> = window.root.find(&|part| part.group().is_some_and(|group| group.shown().is_some())).and_then(Part::group).and_then(|group| group.shown().map(|at| &group.tabs[at]));
        let (first, count): (u32, u32) = plan.parts;
        let lines = || page.dock_parts[first as usize..(first + count) as usize].iter().flat_map(|part| part.panes.0..part.panes.0 + part.panes.1);
        // With no pane in view, the words of any line name the fields.
        let line: Option<u32> = match tab {
            Some(tab) => lines().find(|line| page.dock_panes[*line as usize].place == tab.place),
            None => lines().next(),
        };
        let Some(line) = line else { return Item::Record(fields) };
        let item: Option<&Item> = tab.filter(|_| has_words).and_then(|tab| rt.keyed_item(page.dock_panes[line as usize].node, tab.key.as_ref()?));
        for word in page.dock_bar_words.iter().filter(|word| word.pane == line) {
            let value: Option<ItemValue> = match (tab.filter(|_| has_words), item) {
                (None, _) => None,
                (Some(_), _) if word.field == NO_STR => Some(written_item_value(rt, page, word.value)),
                (Some(_), Some(Item::Record(of))) => of.iter().find(|(name, _)| name == page.str(word.field)).map(|(_, value)| value.clone()),
                (Some(_), _) => None,
            };
            let param: &str = page.str(word.param);
            fields.push((param.to_string(), value.unwrap_or_else(|| empty_item_value(bar_word_key(page, plan.windows, param)))));
        }
        Item::Record(fields)
    }

    /// The line of the file that made the pane of `tab`.
    fn line_of(&self, page: &Page, tab: &DockTab) -> DockPane {
        *panes_of(page, &page.docks[self.plan]).find(|pane| pane.place == tab.place).expect("every tab is made from a line")
    }

    /// How small the box `part` goes: across and down.
    fn least(&self, page: &Page, part: &Part) -> [Epx; 2] {
        match &part.holds {
            Holds::Group(group) => group.tabs.iter().filter(|tab| tab.is_here()).fold([LEAST_PANE_EPX; 2], |[w, h], tab| {
                let [own_w, own_h]: [Epx; 2] = self.line_of(page, tab).least;
                [w.max(own_w), h.max(own_h)]
            }),
            Holds::Split { is_sideways, parts } => parts.iter().filter(|part| !part.is_folded(page)).map(|part| self.least(page, part)).fold([Epx::ZERO; 2], |[w, h], [own_w, own_h]| if *is_sideways { [w + own_w, h.max(own_h)] } else { [w.max(own_w), h + own_h] }),
        }
    }

    /// How large the group `part` goes along its split: the largest
    /// `max_width=` (`max_height=`) of its panes, when each writes one.
    fn most(&self, page: &Page, part: &Part, is_sideways: bool) -> Option<Epx> {
        let mut largest: Option<Epx> = None;
        for tab in part.group()?.tabs.iter().filter(|tab| tab.is_here()) {
            largest = Some(largest.unwrap_or(Epx::ZERO).max(self.line_of(page, tab).most[usize::from(!is_sideways)]?));
        }
        largest
    }

    /// Writes the size of each box on its node, and which pane of each
    /// group shows.
    fn write_looks(&self, rt: &mut Runtime, page: &Page) {
        // A folded box too: it has no node, and its panes are to go.
        self.each(&mut |part| match &part.holds {
            Holds::Group(group) => show_group(rt, page, part.node, group),
            Holds::Split { is_sideways, parts } => {
                // With no `fill` box the last one takes what is left, or
                // the window would show a gap.
                let parts = || parts.iter().filter(|part| !part.is_folded(page));
                let count: usize = parts().count();
                let has_share: bool = parts().any(|part| matches!(part.size, Len::Fill(_)));
                for (at, inside) in parts().enumerate() {
                    let along: Sizing = match inside.size {
                        Len::Exact(size) if has_share || at + 1 < count => Sizing::Exact(size),
                        Len::Fill(share) => Sizing::Fill(share),
                        _ => Sizing::Fill(1.0),
                    };
                    let across: Sizing = Sizing::Fill(1.0);
                    let (width, height): (Sizing, Sizing) = if *is_sideways { (along, across) } else { (across, along) };
                    let [least_w, least_h]: [Epx; 2] = self.least(page, inside);
                    let (least_w, least_h): (Epx, Epx) = if *is_sideways { (least_w, Epx::ZERO) } else { (Epx::ZERO, least_h) };
                    write(rt, inside.node, PropKey::Width, width.into_value());
                    write(rt, inside.node, PropKey::Height, height.into_value());
                    write(rt, inside.node, PropKey::MinWidth, Value::VLen(least_w));
                    write(rt, inside.node, PropKey::MinHeight, Value::VLen(least_h));
                    // Its node may have been a pane window's first box.
                    write(rt, inside.node, PropKey::Overlay, Value::VBool(false));
                    let most: Option<Epx> = self.most(page, inside, *is_sideways);
                    let (key, other): (PropKey, PropKey) = if *is_sideways { (PropKey::MaxWidth, PropKey::MaxHeight) } else { (PropKey::MaxHeight, PropKey::MaxWidth) };
                    rt.clear_prop(inside.node, other);
                    match most {
                        Some(most) => write(rt, inside.node, key, Value::VLen(most)),
                        None => rt.clear_prop(inside.node, key),
                    }
                }
            }
        });
        // A pane window's first box is as large as its window, and lies on
        // the page's first box without making that one larger.
        //
        // Its window's size is in the page's epx. A written size shows at
        // the zoom of the box it lies on, so it is written smaller by that.
        let zoom: f32 = rt.resolved.zoom_of(NodeId::new(0));
        for window in &self.windows {
            let (frame, root): (NodeId, NodeId) = (window.frame, window.root.node);
            if frame == NO_NODE || root == NO_NODE {
                continue;
            }
            write(rt, frame, PropKey::Width, Sizing::Exact(window.place.w / zoom).into_value());
            write(rt, frame, PropKey::Height, Sizing::Exact(window.place.h / zoom).into_value());
            write(rt, frame, PropKey::Overlay, Value::VBool(true));
            // Its first box takes what the bar leaves. That box's node may
            // have been one of a split.
            write(rt, root, PropKey::Width, Sizing::Fill(1.0).into_value());
            write(rt, root, PropKey::Height, Sizing::Fill(1.0).into_value());
            write(rt, root, PropKey::MinWidth, Value::VLen(Epx::ZERO));
            write(rt, root, PropKey::MinHeight, Value::VLen(Epx::ZERO));
            rt.clear_prop(root, PropKey::MaxWidth);
            rt.clear_prop(root, PropKey::MaxHeight);
            write(rt, root, PropKey::Overlay, Value::VBool(false));
        }
        self.write_bars(rt, page);
        // A strip in a window's title bar stands on the bar's lower edge,
        // on the panes its tabs pick. The strip of every other group lies
        // as its line says: its node may have been in a bar before.
        let plan: &DockPlan = &page.docks[self.plan];
        if plan.has_tabs_in_bar {
            self.each(&mut |part| {
                // A group whose panes all hide has no node.
                let strip: NodeId = if part.group().is_some() && part.node != NO_NODE { strip_in(page, part.node) } else { NO_NODE };
                if strip == NO_NODE {
                    return;
                }
                if self.windows.iter().any(|window| window.strip_in_bar(page, plan).is_some_and(|(_, in_bar)| in_bar == strip)) {
                    write(rt, strip, PropKey::Valign, crate::prop::Valign::Bottom.into_value());
                } else {
                    rt.clear_prop(strip, PropKey::Valign);
                }
            });
        }
        // The `empty` blocks of groups with a pane, or that are gone.
        let (first, count): (u32, u32) = page.docks[self.plan].parts;
        for at in first..first + count {
            let empty: NodeId = page.dock_parts[at as usize].empty;
            if empty == NO_NODE {
                continue;
            }
            let is_shown: bool = self.find(&|part| part.group().is_some_and(|group| group.home == at && group.shown().is_none())).is_some();
            set_shown(rt, empty, is_shown);
        }
    }

    /// Lists where every box, pane, tab and bar sits, the ones of a host in
    /// the order they lie there.
    fn list_seats(&self, page: &Page, bars: &[NodeId], seats: &mut Vec<(NodeId, NodeId)>, split_bars: &mut Vec<SplitBar>) {
        let plan: &DockPlan = &page.docks[self.plan];
        // With every pane hidden there is no box at all.
        if self.root.node != NO_NODE {
            seats.push((plan.dock, self.root.node));
        }
        // On the page's first box, as a Popup is: no box around the Dock
        // cuts what lies beside the page.
        for window in self.windows.iter().filter(|window| window.frame != NO_NODE && window.root.node != NO_NODE) {
            seats.push((NodeId::new(0), window.frame));
            seats.push((window.frame, window.root.node));
            // The tabs of a window with one group sit in its title bar.
            if let Some(seat) = window.strip_in_bar(page, plan) {
                seats.push(seat);
            }
        }
        let mut free_bars = bars.iter().copied();
        self.each_open(page, &mut |part| match &part.holds {
            Holds::Split { parts, .. } => {
                let mut before: NodeId = NO_NODE;
                for inside in parts.iter().filter(|part| !part.is_folded(page)) {
                    if before != NO_NODE && let Some(bar) = free_bars.next() {
                        seats.push((part.node, bar));
                        split_bars.push(SplitBar { bar, before, after: inside.node, stack: part.node });
                    }
                    seats.push((part.node, inside.node));
                    before = inside.node;
                }
            }
            Holds::Group(group) => {
                let strip: NodeId = strip_in(page, part.node);
                if let Some(tabs) = crate::layout::rows_box(page, strip) {
                    seats.extend(group.tabs.iter().filter(|tab| tab.is_here()).map(|tab| (tabs, tab.tab)));
                }
                seats.extend(group.tabs.iter().filter(|tab| tab.is_here()).map(|tab| (part.node, tab.pane)));
                if group.home != NO_PART && page.dock_parts[group.home as usize].empty != NO_NODE {
                    seats.push((part.node, page.dock_parts[group.home as usize].empty));
                }
            }
        });
    }

    /// How many bars its splits have.
    fn bar_count(&self, page: &Page) -> usize {
        let mut count: usize = 0;
        self.each_open(page, &mut |part| {
            if let Holds::Split { parts, .. } = &part.holds {
                count += parts.iter().filter(|part| !part.is_folded(page)).count().saturating_sub(1);
            }
        });
        count
    }

    /// The layout as a program keeps it.
    fn saved(&self, page: &Page) -> SavedPart {
        let root: SavedBox = self.saved_box(page, &self.root, true);
        // After the Dock's own boxes: each pane window's, marked `window`.
        let windows = self.windows.iter().map(|window| {
            let of: SavedWindow = SavedWindow { width: window.place.w.0, height: window.place.h.0, x: window.at_desktop.map(|at| at.x), y: window.at_desktop.map(|at| at.y) };
            SavedBox { window: Some(of), ..self.saved_box(page, &window.root, true) }
        });
        let (is_sideways, mut boxes): (bool, Vec<SavedBox>) = match &self.root.holds {
            Holds::Split { is_sideways: true, .. } => (true, root.row),
            Holds::Split { is_sideways: false, .. } => (false, root.column),
            Holds::Group(_) => (true, vec![root]),
        };
        boxes.extend(windows);
        if is_sideways { SavedPart::Row(boxes) } else { SavedPart::Column(boxes) }
    }

    fn saved_box(&self, page: &Page, part: &Part, is_sideways: bool) -> SavedBox {
        let mut saved = SavedBox::default();
        match part.size {
            Len::Exact(size) if is_sideways => saved.width = Some(size.0),
            Len::Exact(size) => saved.height = Some(size.0),
            Len::Fill(share) => saved.fill = Some(share),
            Len::Unset | Len::Hug(_) => {}
        }
        match &part.holds {
            Holds::Split { is_sideways, parts } => {
                let inside: Vec<SavedBox> = parts.iter().map(|part| self.saved_box(page, part, *is_sideways)).collect();
                if *is_sideways { saved.row = inside } else { saved.column = inside }
            }
            Holds::Group(group) => {
                if stays(page, group.home) {
                    saved.name = Some(page.str(page.dock_parts[group.home as usize].name).to_string());
                }
                for tab in &group.tabs {
                    let name: &str = panes_of(page, &page.docks[self.plan]).find(|pane| pane.place == tab.place).map_or("", |pane| page.str(pane.name));
                    let text: String = match &tab.key {
                        Some(key) => format!("{name}:{}", key_text(key)),
                        None => name.to_string(),
                    };
                    if tab.is_hidden {
                        saved.hidden.push(text.clone());
                    }
                    saved.tabs.push(text);
                }
                saved.picked = (group.picked > 0 && group.picked < group.tabs.len()).then_some(group.picked);
            }
        }
        saved
    }

    /// The items whose panes keep their width because code said so
    /// (`Runtime::keep_pane_width`), each with its `repeat`'s place.
    ///
    /// Needed as a layout is put back: that makes every tab anew, and a saved
    /// layout does not say which ones these are (`keep_width_of`).
    fn items_that_keep_width(&self) -> Vec<(u16, ItemKey)> {
        let mut items: Vec<(u16, ItemKey)> = Vec::new();
        self.each(&mut |part| {
            let tabs = part.group().into_iter().flat_map(|group| &group.tabs).filter(|tab| tab.keeps_width);
            items.extend(tabs.filter_map(|tab| Some((tab.place, tab.key.clone()?))));
        });
        items
    }

    /// Has the panes of `items` keep their width, as `items_that_keep_width`
    /// gave them.
    fn keep_width_of(&mut self, items: &[(u16, ItemKey)]) {
        if items.is_empty() {
            return;
        }
        self.each_mut(&mut |part| {
            let Holds::Group(group) = &mut part.holds else { return };
            for tab in &mut group.tabs {
                tab.keeps_width |= items.iter().any(|(place, key)| *place == tab.place && tab.key.as_ref() == Some(key));
            }
        });
    }

    /// Puts back the layout `saved`. Names the file does not have are left
    /// out; a pane of the file it does not name goes where the file has it.
    ///
    /// Returns the boxes of each pane window `saved` has, with its window:
    /// the caller opens them (`open_window`), for a pane window's number
    /// and place are the page's.
    fn restore(&mut self, page: &Page, is_sideways: bool, saved: &[SavedBox]) -> Vec<(Part, SavedWindow)> {
        let mut placed: Vec<String> = Vec::new();
        let parts: Vec<Part> = saved.iter().filter(|inside| inside.window.is_none()).map(|inside| self.part_from_saved(page, inside, is_sideways, &mut placed)).collect();
        // Before the panes that `saved` does not name go home: a pane in a
        // pane window is named.
        let mut windows: Vec<(Part, SavedWindow)> = Vec::new();
        for inside in saved {
            let Some(window) = inside.window else { continue };
            let mut root: Part = self.part_from_saved(page, inside, is_sideways, &mut placed);
            let is_empty: bool = root.prune(&mut self.sharing(page)) || root.find(&|part| part.group().is_some_and(|group| !group.tabs.is_empty())).is_none();
            if !is_empty {
                root.size = Len::Fill(1.0);
                windows.push((root, window));
            }
        }
        let id: u32 = self.new_id();
        self.root = Part::new(id, Len::Fill(1.0), Holds::Split { is_sideways, parts });
        self.has_window_news |= !self.windows.is_empty();
        self.windows.clear();
        self.used.clear();
        let plan: DockPlan = page.docks[self.plan];
        let (first, count): (u32, u32) = plan.parts;
        for at in first..first + count {
            let part: DockPart = page.dock_parts[at as usize];
            if part.kind == Kind::Tabs {
                self.group_of_home(page, at);
            }
            for pane in &page.dock_panes[part.panes.0 as usize..(part.panes.0 + part.panes.1) as usize] {
                if pane.is_repeat || placed.iter().any(|name| name == page.str(pane.name)) {
                    continue;
                }
                let home: u32 = self.group_of_home(page, at);
                if let Some((_, group)) = self.group_mut(|part, _| part.id == home) {
                    group.tabs.push(written_tab(page, pane));
                }
            }
        }
        self.prune(page);
        self.is_changed = true;
        self.is_stale = true;
        windows
    }

    /// `placed`: every pane named so far. A pane named twice, in a file a
    /// person edited, is put at the first place.
    fn part_from_saved(&mut self, page: &Page, saved: &SavedBox, is_sideways: bool, placed: &mut Vec<String>) -> Part {
        let size: Len = match (if is_sideways { saved.width } else { saved.height }, saved.fill) {
            (Some(size), _) if size > 0.0 => Len::Exact(Epx(size)),
            (_, Some(share)) if share > 0.0 => Len::Fill(share),
            _ => Len::Fill(1.0),
        };
        let id: u32 = self.new_id();
        let plan: DockPlan = page.docks[self.plan];
        let holds: Holds = if !saved.row.is_empty() || !saved.column.is_empty() {
            let is_row: bool = !saved.row.is_empty();
            let inside: &[SavedBox] = if is_row { &saved.row } else { &saved.column };
            Holds::Split { is_sideways: is_row, parts: inside.iter().map(|inside| self.part_from_saved(page, inside, is_row, placed)).collect() }
        } else {
            let (first, count): (u32, u32) = plan.parts;
            let home: u32 = saved.name.as_ref().and_then(|name| (first..first + count).find(|at| page.dock_parts[*at as usize].kind == Kind::Tabs && page.str(page.dock_parts[*at as usize].name) == name)).unwrap_or(NO_PART);
            let mut group = Group { home, tabs: Vec::new(), picked: 0 };
            for (at, text) in saved.tabs.iter().enumerate() {
                let (name, key): (&str, Option<&str>) = text.split_once(':').map_or((text.as_str(), None), |(name, key)| (name, Some(key)));
                let Some(pane) = panes_of(page, &plan).find(|pane| pane.is_repeat == key.is_some() && page.str(pane.name) == name) else { continue };
                if placed.contains(text) {
                    continue;
                }
                placed.push(text.clone());
                if saved.picked == Some(at) {
                    group.picked = group.tabs.len();
                }
                let is_hidden: bool = saved.hidden.contains(text);
                group.tabs.push(match key {
                    Some(key) => DockTab { place: pane.place, key: Some(ItemKey::Str(key.to_string())), pane: NO_NODE, tab: NO_NODE, is_hidden, keeps_width: false },
                    None => DockTab { is_hidden, ..written_tab(page, pane) },
                });
            }
            Holds::Group(group)
        };
        Part::new(id, size, holds)
    }
}

/// Writes `value` on `node`, at once, when it is not what stands there.
fn write(rt: &mut Runtime, node: NodeId, key: PropKey, value: Value) {
    if rt.written_value(node, key) != Some(value) {
        rt.set_prop_raw_instant(node, key, value);
    }
}

fn set_shown(rt: &mut Runtime, node: NodeId, is_shown: bool) {
    let visibility: Visibility = if is_shown { Visibility::Visible } else { Visibility::Gone };
    write(rt, node, PropKey::Visibility, visibility.into_value());
}

/// Shows the picked pane of `group` and lights its tab. `node`: the group's
/// own, `NO_NODE` before it has one.
fn show_group(rt: &mut Runtime, page: &Page, node: NodeId, group: &Group) {
    let shown: Option<usize> = group.shown();
    for (at, tab) in group.tabs.iter().enumerate() {
        if tab.pane != NO_NODE {
            set_shown(rt, tab.pane, shown == Some(at));
            rt.light_tab(tab.tab, shown == Some(at));
        }
    }
    if node != NO_NODE {
        let strip: NodeId = strip_in(page, node);
        set_shown(rt, strip, shown.is_some());
        if shown.is_some() {
            rt.reveal_tab_of(strip);
        }
    }
}

impl Runtime {
    /// Makes the page's Docks as its file writes them: which panes show is
    /// known from the first look.
    pub(crate) fn make_docks(&mut self, page: &Page) {
        self.docks = (0..page.docks.len()).map(|plan| Dock::from_file(page, plan)).collect();
        let docks: Vec<Dock> = std::mem::take(&mut self.docks);
        for dock in &docks {
            dock.write_looks_of_panes(self, page);
        }
        self.docks = docks;
    }

    /// Carries the Docks of another runtime of the same page here, after a
    /// hot reload: a layout a person changed as they left it, the others as
    /// the new file writes them.
    pub(crate) fn carry_docks(&mut self, page: &Page, from: &[Dock]) {
        for (at, was) in from.iter().enumerate() {
            let Some(plan) = page.docks.get(at) else { continue };
            let is_same_shape: bool = {
                let (first, count): (u32, u32) = plan.parts;
                was.find(&|part| part.group().is_some_and(|group| group.home != NO_PART && !(first..first + count).contains(&group.home))).is_none()
            };
            if was.is_changed && is_same_shape {
                self.docks[at] = was.clone();
                self.docks[at].is_stale = true;
            } else {
                self.docks[at].on_strips = was.on_strips.clone();
                self.take_rows_of_dock(page, at, false);
            }
        }
    }

    /// `carry_docks` onto a page whose nodes have other numbers: the person's
    /// layout by the names of its panes, as one that was saved.
    pub(crate) fn carry_docks_by_name(&mut self, page: &Page, from: &Runtime, old_page: &Page, numbers: &NewNumbers) {
        for was in &from.docks {
            let new: Option<NodeId> = numbers.of(old_page.docks[was.plan].dock);
            if let Some(at) = new.and_then(|dock| self.dock_at(page, dock)) {
                self.docks[at].on_strips = was.on_strips.clone();
            }
        }
        for at in 0..self.docks.len() {
            self.take_rows_of_dock(page, at, false);
        }
        from.save_docks(old_page, &mut |name, part| match part {
            SavedPart::Row(boxes) => self.restore_dock(page, name, true, &boxes),
            SavedPart::Column(boxes) => self.restore_dock(page, name, false, &boxes),
            SavedPart::Width(_) | SavedPart::Height(_) | SavedPart::Fill(_) => {}
        });
    }

    /// Writes `key` on the strip of tabs of every group of the Dock `dock`, the
    /// ones a person makes later too: `prop::ZOOM` makes all its tabs larger.
    ///
    /// Needed because a strip has no name in the page's file: a Dock makes one
    /// for each group of panes, as the person moves them.
    pub fn set_dock_strips<T: crate::prop::PropValue>(&mut self, page: &Page, dock: impl NodeName, key: crate::prop::Key<T>, value: impl crate::prop::WriteAs<T>) {
        let value: Value = value.write_as().into_value();
        for strip in self.write_on_strips(page, dock.node(), key.key(), value) {
            self.set_prop_raw(strip, key.key(), value);
        }
    }

    /// `set_dock_strips` that lands at once, as `set_prop_instant` does: for a
    /// page that comes back into view.
    pub fn set_dock_strips_instant<T: crate::prop::PropValue>(&mut self, page: &Page, dock: impl NodeName, key: crate::prop::Key<T>, value: impl crate::prop::WriteAs<T>) {
        let value: Value = value.write_as().into_value();
        for strip in self.write_on_strips(page, dock.node(), key.key(), value) {
            self.set_prop_raw_instant(strip, key.key(), value);
        }
    }

    /// Keeps `value` for the strips the Dock `dock` makes later. Returns those
    /// it has.
    fn write_on_strips(&mut self, page: &Page, dock: NodeId, key: PropKey, value: Value) -> Vec<NodeId> {
        let Some(at) = self.dock_at(page, dock) else { return Vec::new() };
        let written: &mut Vec<(PropKey, Value)> = &mut self.docks[at].on_strips;
        written.retain(|(written, _)| *written != key);
        written.push((key, value));
        self.strips_of(page, at)
    }

    /// The strips of the groups made so far for `self.docks[at]`.
    fn strips_of(&self, page: &Page, at: usize) -> Vec<NodeId> {
        let groups: NodeId = page.docks[self.docks[at].plan].groups;
        self.row_slots(groups).iter().map(|group| strip_in(page, *group)).filter(|strip| *strip != NO_NODE).collect()
    }

    /// Hands a Dock the rows every `repeat` of it has now.
    fn take_rows_of_dock(&mut self, page: &Page, at: usize, keeps_absent: bool) {
        let lines: Vec<DockPane> = panes_of(page, &page.docks[self.docks[at].plan]).copied().filter(|pane| pane.is_repeat).collect();
        for line in lines {
            let rows: Vec<(ItemKey, NodeId)> = self.keyed_rows(line.node);
            if self.docks[at].take_rows(page, line, &rows, keeps_absent) {
                self.docks[at].tell_of_pane_windows();
            }
        }
    }

    /// Brings the Dock `dock` in step with the rows its `repeat` just got
    /// (`set_items`).
    pub(crate) fn take_dock_rows(&mut self, page: &Page, dock: NodeId, repeat: NodeId) {
        let Some(at) = self.dock_at(page, dock) else { return };
        let Some(line) = panes_of(page, &page.docks[self.docks[at].plan]).find(|pane| pane.node == repeat).copied() else { return };
        let rows: Vec<(ItemKey, NodeId)> = self.keyed_rows(repeat);
        if !self.docks[at].take_rows(page, line, &rows, false) {
            // The same panes, one of them with another name maybe: the bar
            // of its window is written before the next look.
            if !self.docks[at].windows.is_empty() {
                self.docks[at].is_stale = true;
                self.dirty = true;
            }
            return;
        }
        self.docks[at].tell_of_pane_windows();
        let docks: Vec<Dock> = std::mem::take(&mut self.docks);
        docks[at].write_looks_of_panes(self, page);
        self.docks = docks;
        self.dirty = true;
    }

    fn dock_at(&self, page: &Page, dock: NodeId) -> Option<usize> {
        self.docks.iter().position(|of| page.docks[of.plan].dock == dock)
    }

    /// Places the boxes of every Dock whose layout changed, before the look
    /// is made. Makes boxes only when the layout has more than ever before.
    ///
    /// Returns whether one changed.
    pub(crate) fn settle_docks(&mut self, page: &mut Page) -> bool {
        if !self.docks.iter().any(|dock| dock.is_stale) {
            return false;
        }
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        let (mut seats, mut bars): (Vec<(NodeId, NodeId)>, Vec<SplitBar>) = (std::mem::take(&mut self.dock_seats), std::mem::take(&mut self.dock_bars));
        seats.clear();
        bars.clear();
        for dock in &mut docks {
            let pool: NodeId = page.docks[dock.plan].bars;
            if dock.is_stale {
                dock.leave_folded(page);
                dock.give_nodes(self, page);
                let mut in_use: Vec<NodeId> = Vec::new();
                for _ in 0..dock.bar_count(page) {
                    let bar: NodeId = self.free_row(page, pool, &in_use);
                    in_use.push(bar);
                }
                self.show_rows(page, pool, &in_use);
                dock.write_looks(self, page);
                dock.is_stale = false;
            }
            let own: Vec<NodeId> = self.row_slots(pool).to_vec();
            dock.list_seats(page, &own, &mut seats, &mut bars);
        }
        (self.docks, self.dock_seats, self.dock_bars) = (docks, seats, bars);
        // Each box may have another node now.
        self.docks.iter_mut().for_each(|dock| dock.lit = NO_PART);
        self.light_bars_in_use(page);
        for at in 0..self.docks.len() {
            if !self.docks[at].on_strips.is_empty() {
                for strip in self.strips_of(page, at) {
                    for (key, value) in self.docks[at].on_strips.clone() {
                        write(self, strip, key, value);
                    }
                }
            }
        }
        self.dirty = true;
        true
    }

    /// Gives the bar of tabs of each Dock's group in use the state `selected`,
    /// and takes it from the one before (`DockPlan::is_bar_lit`).
    ///
    /// The bar's picked tab is brought into view again: what a `when selected`
    /// shows after the tabs takes room from them.
    fn light_bars_in_use(&mut self, page: &Page) {
        for at in 0..self.docks.len() {
            let dock: &Dock = &self.docks[at];
            if !page.docks[dock.plan].is_bar_lit || dock.lit == dock.active {
                continue;
            }
            let mut bars: Vec<(NodeId, bool)> = Vec::new();
            dock.each(&mut |part| {
                if part.group().is_some() && part.node != NO_NODE {
                    bars.push((strip_in(page, part.node), part.id == dock.active));
                }
            });
            self.docks[at].lit = self.docks[at].active;
            for (strip, is_in_use) in bars {
                self.set_state(strip, SELECTED, is_in_use);
                if is_in_use {
                    self.reveal_tab_of(strip);
                }
            }
        }
    }

    /// Picks the pane whose tab is `tab`, as a tap does or code, and puts
    /// its group in use.
    ///
    /// Returns whether the Dock's picked pane is another now: the one
    /// `picked_tab` gives, of the group in use.
    pub(crate) fn pick_dock_tab(&mut self, page: &Page, dock: NodeId, tab: NodeId) -> bool {
        let Some(at) = self.dock_at(page, dock) else { return false };
        let (is_shown_now, is_in_use_now): (bool, bool) = self.docks[at].pick(tab);
        self.light_bars_in_use(page);
        if !is_shown_now {
            return is_in_use_now;
        }
        self.docks[at].is_changed = true;
        let docks: Vec<Dock> = std::mem::take(&mut self.docks);
        let active: u32 = docks[at].active;
        if let Some(part) = docks[at].find(&|part| part.id == active)
            && let Some(group) = part.group()
        {
            show_group(self, page, part.node, group);
        }
        self.docks = docks;
        // The bar of a pane window names the pane its first group shows:
        // written before the next look (`settle_docks`).
        self.docks[at].is_stale |= !self.docks[at].windows.is_empty();
        self.dirty = true;
        is_in_use_now
    }

    /// The tabs of `tabs`, a Dock or the strip of one of its groups, as they
    /// lie, with the one that is picked. A Dock's: those of the group used
    /// last.
    ///
    /// Returns `None` when `tabs` is neither.
    pub(crate) fn dock_tabs(&self, page: &Page, tabs: NodeId) -> Option<(Vec<NodeId>, Option<NodeId>)> {
        if self.docks.is_empty() {
            return None;
        }
        let group: &Group = match page.nodes[tabs].kind {
            Kind::Dock => {
                let dock: &Dock = &self.docks[self.dock_at(page, tabs)?];
                dock.group(dock.active)?
            }
            Kind::Tabs if is_strip(page, tabs) => {
                let node: NodeId = page.nodes[tabs].parent;
                self.docks.iter().find_map(|dock| dock.find(&|part| part.node == node))?.group()?
            }
            _ => return None,
        };
        let rows: Vec<NodeId> = group.tabs.iter().filter(|tab| tab.is_here()).map(|tab| tab.tab).collect();
        Some((rows, group.shown().map(|at| group.tabs[at].tab)))
    }

    /// Hides the pane `pane` of a Dock with its tab, or shows it again where
    /// it was: code's writes of a pane's `visibility` end here
    /// (`write_prop_by_id`).
    ///
    /// Needed because a pane's own `visibility` is the Dock's to write, gone
    /// while another tab is picked: code's word beside it would leave a lit
    /// tab over an empty place.
    ///
    /// Gotcha: the boxes follow in the next frame (`settle_docks`), as after
    /// a drop.
    ///
    /// Returns whether `pane` is a pane of a Dock. Never while the Dock
    /// itself writes: its list is taken out of the runtime then.
    pub(crate) fn hide_dock_pane(&mut self, pane: NodeId, is_hidden: bool) -> bool {
        for dock in &mut self.docks {
            let Some((_, group)) = dock.group_mut(|_, group| group.tabs.iter().any(|tab| tab.pane == pane)) else { continue };
            let Some(tab) = group.tabs.iter_mut().find(|tab| tab.pane == pane) else { continue };
            if tab.is_hidden != is_hidden {
                tab.is_hidden = is_hidden;
                dock.is_changed = true;
                dock.is_stale = true;
                self.dirty = true;
            }
            return true;
        }
        false
    }

    /// Whether `pane`, a `Pane` of a Dock, is hidden: code hid it
    /// (`set_visible(pane, false)`), or its line says `visibility=gone` and
    /// nothing showed it yet.
    ///
    /// Needed for a key or a button that hides a pane and shows it again:
    /// the saved layout brings the answer back too, so a program keeps none
    /// of its own.
    ///
    /// Gotcha: a pane behind another tab is not hidden: its tab shows.
    pub fn is_pane_hidden(&self, pane: impl NodeName) -> bool {
        let pane: NodeId = pane.node();
        self.docks.iter().any(|dock| dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane && tab.is_hidden))).is_some())
    }

    /// Whether `pane`, a `Pane` of a Dock, is the one that shows in its
    /// place: its tab is the picked one, and it is not hidden.
    ///
    /// Needed by a program that makes what a pane holds when the pane first
    /// shows: twenty files open in tabs, one of them read.
    ///
    /// Answers for the layout as it is now, before the frame that draws it:
    /// right after `set_items`, `pick_tab` or `restore_layout`.
    pub fn is_pane_shown(&self, pane: impl NodeName) -> bool {
        let pane: NodeId = pane.node();
        self.docks.iter().any(|dock| dock.find(&|part| part.group().is_some_and(|group| group.shown().is_some_and(|at| group.tabs[at].pane == pane))).is_some())
    }

    /// Whether the next new pane of the `repeat` that made `pane` opens in the
    /// group `pane` is in: the group the person used last.
    ///
    /// Needed by a program whose next file takes the place of one that was
    /// only looked at: of two groups, each has such a file of its own.
    ///
    /// Returns false for a node that is no pane of a Dock.
    pub fn is_new_pane_beside(&self, page: &Page, pane: impl NodeName) -> bool {
        let pane: NodeId = pane.node();
        self.docks.iter().any(|dock| {
            let mut is_beside: bool = false;
            dock.each(&mut |part| {
                if let Some(tab) = part.group().and_then(|group| group.tabs.iter().find(|tab| tab.pane == pane)) {
                    is_beside = dock.group_for_new(page, tab.place) == Some(part.id);
                }
            });
            is_beside
        })
    }

    /// Has the next new pane of a `repeat` open in the window `pane` is in,
    /// beside a pane of that `repeat` whose key `is_beside` says yes to: in
    /// the group used last of those that show one, else of those that have
    /// one behind another tab, else in the empty group where the file writes
    /// the `repeat`.
    ///
    /// Needed by a program with lists of files in panes: a file pressed in
    /// one opens among the files there, not over a list, and not in another
    /// window, where a file was used last. A list that is a pane of the
    /// `repeat` too is one `is_beside` says no to.
    ///
    /// Returns false, with nothing changed, when that window has no such
    /// group: the program gives the new pane one (`move_pane_beside`).
    pub fn open_new_panes_in_window_of(&mut self, page: &Page, pane: impl NodeName, is_beside: impl Fn(&ItemKey) -> bool) -> bool {
        let pane: NodeId = pane.node();
        let mut has_group: bool = false;
        for dock in &mut self.docks {
            let places: Vec<u16> = panes_of(page, &page.docks[dock.plan]).filter(|line| line.is_repeat).map(|line| line.place).collect();
            for place in places {
                let Some(id) = dock.group_in_window_of(page, pane, place, &is_beside) else { continue };
                has_group = true;
                match dock.used.iter_mut().find(|(of, _)| *of == place) {
                    Some(entry) => entry.1 = id,
                    None => dock.used.push((place, id)),
                }
            }
        }
        has_group
    }

    /// Has the next new pane of each `repeat` of its Dock open in the group
    /// `pane` is in, after the tabs there.
    ///
    /// Needed where what a pane shows opens others: a press in a start page
    /// opens a project beside it, not in the group where a project was used
    /// last. Unlike `open_new_panes_in_window_of`, `pane` itself says the
    /// group, whether or not a pane of the `repeat` is there.
    ///
    /// Returns false, with nothing changed, for a node that is no pane of a
    /// Dock.
    pub fn open_new_panes_beside(&mut self, page: &Page, pane: impl NodeName) -> bool {
        let pane: NodeId = pane.node();
        for dock in &mut self.docks {
            let Some(id) = dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane))).map(|part| part.id) else { continue };
            let places: Vec<u16> = panes_of(page, &page.docks[dock.plan]).filter(|line| line.is_repeat).map(|line| line.place).collect();
            for place in places {
                match dock.used.iter_mut().find(|(of, _)| *of == place) {
                    Some(entry) => entry.1 = id,
                    None => dock.used.push((place, id)),
                }
            }
            return true;
        }
        false
    }

    /// Has `pane`, a pane of a Dock's `repeat`, keep its width as the one
    /// beside it closes, as a pane does whose line writes a `width=`: the room
    /// goes to another.
    ///
    /// Needed by a page that shows another page's list of files among the files
    /// that open and close: the items of a `repeat` share one line.
    ///
    /// Gotcha: holds while its item stays, wherever the pane is dragged, and
    /// through a layout that is put back. A group keeps its width when all its
    /// panes do.
    ///
    /// Returns `false` for a node that is no pane of a Dock.
    pub fn keep_pane_width(&mut self, pane: impl NodeName) -> bool {
        let pane: NodeId = pane.node();
        self.docks.iter_mut().any(|dock| {
            let found = dock.group_mut(|_, group| group.tabs.iter().any(|tab| tab.pane == pane));
            let Some(tab) = found.and_then(|(_, group)| group.tabs.iter_mut().find(|tab| tab.pane == pane)) else { return false };
            tab.keeps_width = true;
            true
        })
    }

    /// The tab of the pane at `place` with `key`, wherever it sits in the
    /// Dock `dock`.
    pub(crate) fn dock_tab(&self, page: &Page, dock: NodeId, place: u16, key: Option<&ItemKey>) -> Option<NodeId> {
        let dock: &Dock = &self.docks[self.dock_at(page, dock)?];
        let is_it = |tab: &&DockTab| -> bool { tab.place == place && tab.key.as_ref() == key && tab.tab != NO_NODE };
        dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| is_it(&tab))))?.group()?.tabs.iter().find(is_it).map(|tab| tab.tab)
    }

    /// Keeps in mind that code picked a pane whose item has not come.
    pub(crate) fn want_dock_tab(&mut self, page: &Page, dock: NodeId, place: u16, key: ItemKey) {
        if let Some(at) = self.dock_at(page, dock) {
            self.docks[at].wanted = Some((place, key));
        }
    }

    /// Notes that the person uses the group of a Dock that `node` is in: the
    /// tab keys act on it, and a new pane opens in it. A press on a tab of
    /// the group's strip notes nothing: the tab's pick at the lift does
    /// (`pick_dock_tab`), so a press on another tab does not say first the
    /// pane the group shows.
    ///
    /// Returns the tab of the pane in use when that pane is another now.
    pub(crate) fn note_dock_use(&mut self, page: &Page, node: NodeId) -> Option<NodeId> {
        if self.docks.is_empty() || self.resolved().seat.len() != page.nodes.len() {
            return None;
        }
        let mut at: NodeId = node;
        let mut is_on_tab: bool = false;
        while at != NO_NODE {
            is_on_tab |= page.nodes[at].kind == Kind::Tab;
            if is_on_tab && is_strip(page, at) {
                return None;
            }
            for dock in &mut self.docks {
                let found: Option<u32> = dock.find(&|part| part.node == at && part.group().is_some()).map(|part| part.id);
                if let Some(id) = found {
                    let was: Option<NodeId> = dock.tab_in_use();
                    dock.note_use(id);
                    let now: Option<NodeId> = dock.tab_in_use().filter(|now| was != Some(*now));
                    self.light_bars_in_use(page);
                    return now;
                }
            }
            at = self.resolved().placed_parent(page, at);
        }
        None
    }

    /// Notes how large the boxes of each Dock are in `rects`, the last
    /// layout's places: a box that comes or goes then changes no other than the
    /// one that gives or takes the room.
    pub(crate) fn note_dock_rooms(&mut self, page: &Page, rects: &[RectEpx]) {
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        for dock in &mut docks {
            let own: &[NodeId] = self.row_slots(page.docks[dock.plan].bars);
            let bar: NodeId = self.dock_bars.iter().find(|split| own.contains(&split.bar)).map_or(NO_NODE, |split| split.bar);
            dock.note_rooms(rects, &self.resolved, bar);
        }
        self.docks = docks;
    }

    /// Takes the size a bar gave `node` into its Dock's layout.
    ///
    /// Returns whether `node` is a box of a Dock.
    pub(crate) fn note_dock_size(&mut self, node: NodeId, value: Value) -> bool {
        let size: Len = match value {
            Value::VLen(size) => Len::Exact(size),
            Value::VFill(share) => Len::Fill(share),
            _ => return false,
        };
        for dock in &mut self.docks {
            if let Some(part) = dock.find_mut(&|part| part.node == node) {
                (part.size, part.own_size) = (size, None);
                dock.is_changed = true;
                return true;
            }
        }
        false
    }

    /// Moves `pane`, a pane of a Dock, into a pane window of its own, `size`
    /// large: the host shows it in another window of the program
    /// (`pane_windows`). The pane stays a pane of its page: its nodes, and
    /// what code reaches it by.
    ///
    /// Needed for a pane that goes to another monitor by a command; a
    /// pointer that drags its tab out of the Dock ends here too.
    ///
    /// Returns the window; `None`, with nothing moved, for a node that is no
    /// pane with a tab in a Dock, for the one pane of a pane window, and for
    /// a pane of a Dock whose line does not say
    /// `can_drag_pane_to_new_window=true`: that Dock is built with no box
    /// for a pane window.
    pub fn move_pane_to_window(&mut self, page: &Page, pane: impl NodeName, size: SizeEpx) -> Option<PaneWindowId> {
        let pane: NodeId = pane.node();
        let (dock, tab) = self.docks.iter().find_map(|dock| {
            let part: &Part = dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane && tab.tab != NO_NODE)))?;
            Some((page.docks[dock.plan].dock, part.group()?.tabs.iter().find(|tab| tab.pane == pane)?.tab))
        })?;
        self.move_to_pane_window(page, dock, crate::tab_drag::Dragged::Tab(tab), size, None)
    }

    /// Moves `pane`, a pane of a Dock, to the group of tabs `beside` is in, as
    /// its last tab, from wherever it is: another group, or a pane window. The
    /// pane that shows there goes on showing. A pane window whose last pane
    /// leaves closes.
    ///
    /// Needed for a program whose pane has a button that puts it back among
    /// others, while the panes it was with stay where they are:
    /// `close_pane_window` puts back all of them.
    ///
    /// Returns false, with nothing moved, for a node that is no pane of that
    /// Dock, and for a pane that is in that group already.
    pub fn move_pane_to_tabs_of(&mut self, page: &Page, pane: impl NodeName, beside: impl NodeName) -> bool {
        let (pane, beside): (NodeId, NodeId) = (pane.node(), beside.node());
        let is_moved: bool = self.docks.iter_mut().any(|dock| dock.move_to_tabs_of(page, pane, beside));
        self.dirty |= is_moved;
        is_moved
    }

    /// The strip that shows the tab of `pane`, a pane of a Dock.
    ///
    /// Needed by a page with boxes of its own over the end of a strip, as the
    /// buttons of a window over the tabs in its title bar: with `halign=left`
    /// and a `max_width`, the strip under them ends before they start.
    ///
    /// Gotcha: a strip is another group's once panes move
    /// (`Dock::give_nodes`), and keeps what code wrote on it. Write it anew for
    /// each strip that shows, in `after_layout`.
    ///
    /// Returns `None` for a node that is no pane, and before the frame that
    /// first shows it.
    pub fn strip_of_pane(&self, page: &Page, pane: impl NodeName) -> Option<NodeId> {
        let pane: NodeId = pane.node();
        let part: &Part = self.docks.iter().find_map(|dock| dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane && tab.is_here()))))?;
        Some(part.node).filter(|node| *node != NO_NODE).map(|node| strip_in(page, node)).filter(|strip| *strip != NO_NODE)
    }

    /// Moves `what`, a tab or a group of the Dock `dock`, into a pane window
    /// of its own. `held_at`: the point of that window under the pointer
    /// that dragged it out.
    ///
    /// Returns `None`, with nothing moved, for all a pane window holds: its
    /// window is the one it has.
    pub(crate) fn move_to_pane_window(&mut self, page: &Page, dock: NodeId, what: crate::tab_drag::Dragged, size: SizeEpx, held_at: Option<PointEpx>) -> Option<PaneWindowId> {
        let at: usize = self.dock_at(page, dock)?;
        let dock_now: &Dock = &self.docks[at];
        // A Dock whose line does not say that a pane may leave it is built
        // with no box for a pane window.
        if page.docks[dock_now.plan].windows == NO_NODE {
            return None;
        }
        let source: u32 = dock_now.group_dragged(page, what)?;
        if dock_now.root_of(source) > 0 && dock_now.is_all_of_its_root(source, what) {
            return None;
        }
        self.next_pane_window += 1;
        let id: PaneWindowId = PaneWindowId(self.next_pane_window);
        let place: RectEpx = RectEpx { x: self.free_pane_window_corner(), y: Epx::ZERO, w: size.w, h: size.h };
        self.drop_in_dock(page, dock, what, crate::tab_drag::TabDrop::Window { id, place, held_at, at_desktop: None });
        Some(id)
    }

    /// Where the next pane window lands that a pane from outside gets
    /// (`Runtime::drop_outside_pane_in_window`): where and as large as `place`
    /// says; with none, as large as the group of `dock` the person used last,
    /// or its largest one before they used any. `rects`: the last frame's.
    ///
    /// Returns `None` for a Dock whose line does not say
    /// `can_drag_pane_to_new_window=true`: it is built with no box for a
    /// pane window.
    pub(crate) fn new_pane_window_drop(&mut self, page: &Page, rects: &[RectEpx], dock: NodeId, place: Option<DesktopPlace>) -> Option<crate::tab_drag::TabDrop> {
        let at: usize = self.dock_at(page, dock)?;
        let dock_now: &Dock = &self.docks[at];
        if page.docks[dock_now.plan].windows == NO_NODE {
            return None;
        }
        let used: Option<NodeId> = dock_now.recent.iter().find_map(|id| dock_now.find(&|part| part.id == *id)).map(|part| part.node).filter(|node| *node != NO_NODE);
        let mut largest: SizeEpx = SizeEpx { w: Epx::ZERO, h: Epx::ZERO };
        dock_now.each(&mut |part| {
            if part.group().is_some() && part.node != NO_NODE && rects[part.node].w.0 * rects[part.node].h.0 > largest.w.0 * largest.h.0 {
                largest = rects[part.node].size();
            }
        });
        let size: SizeEpx = place.map(|place| place.size).unwrap_or_else(|| used.map_or(largest, |node| rects[node].size()));
        self.next_pane_window += 1;
        let id: PaneWindowId = PaneWindowId(self.next_pane_window);
        let at_desktop: Option<DesktopPoint> = place.map(|place| place.corner);
        let place: RectEpx = RectEpx { x: self.free_pane_window_corner(), y: Epx::ZERO, w: size.w, h: size.h };
        Some(crate::tab_drag::TabDrop::Window { id, place, held_at: None, at_desktop })
    }

    /// The left edge of the first place beside the page that no pane window
    /// of this page has.
    fn free_pane_window_corner(&self) -> Epx {
        let corner = |slot: u32| Epx(PANE_WINDOWS_APART_EPX * (slot + 1) as f32);
        let slot: u32 = (0..).find(|slot| !self.docks.iter().flat_map(|dock| &dock.windows).any(|window| window.place.x == corner(*slot))).expect("a place is free");
        corner(slot)
    }

    /// The pane windows of the page's Docks, as a host shows them: each in a
    /// window of the program that draws `place` of this page.
    ///
    /// Gotcha: a pane window none of whose panes shows is left out: every
    /// pane in it is hidden, or a layout was put back and the items of its
    /// panes have not come. The host gets no empty window, and hears when a
    /// pane shows (`take_pane_windows_news`).
    pub fn pane_windows(&self, page: &Page) -> Vec<PaneWindowLook> {
        let look = |dock: &Dock, window: &PaneWindow| {
            let pane: NodeId = window.root.find(&|part| part.group().is_some_and(|group| group.shown().is_some())).and_then(Part::group).and_then(|group| group.shown().map(|at| group.tabs[at].pane)).unwrap_or(NO_NODE);
            PaneWindowLook { id: window.id, dock: page.docks[dock.plan].dock, place: window.place, pane, at_desktop: window.at_desktop }
        };
        self.docks.iter().flat_map(|dock| dock.windows.iter().map(move |window| look(dock, window))).filter(|look| look.pane != NO_NODE).collect()
    }

    /// Whether a pane of this page shows in a pane window (`pane_windows`).
    ///
    /// Needed by code that asks at each frame, as a page that works on
    /// while its pane's window shows: `pane_windows` makes a list.
    pub fn has_pane_windows(&self) -> bool {
        self.docks.iter().any(|dock| dock.windows.iter().any(|window| window.root.find(&|part| part.group().is_some_and(|group| group.shown().is_some())).is_some()))
    }

    /// Whether a pane window came or went since the last call: the host
    /// reads `pane_windows` again.
    #[inline]
    pub fn take_pane_windows_news(&mut self) -> bool {
        if self.docks.is_empty() {
            return false;
        }
        let mut has_news: bool = false;
        for dock in &mut self.docks {
            has_news |= std::mem::take(&mut dock.has_window_news);
        }
        has_news
    }

    /// The point of the pane window `id` that is under the pointer that
    /// dragged its pane out of the Dock, once: the host opens the window
    /// there, and has it follow the pointer.
    pub fn take_held_pane_window(&mut self, id: PaneWindowId) -> Option<PointEpx> {
        self.docks.iter_mut().flat_map(|dock| &mut dock.windows).find(|window| window.id == id)?.held_at.take()
    }

    /// Says where on the desktop the host's window of the pane window `id`
    /// is now. Called as that window opens and moves.
    ///
    /// Needed for `save_layout`: the layout a program keeps says where each
    /// pane window's window was. It changes nothing a page shows.
    ///
    /// Returns false when the page has no such pane window.
    pub fn set_pane_window_desktop_place(&mut self, id: PaneWindowId, at: Option<DesktopPoint>) -> bool {
        let Some(window) = self.docks.iter_mut().flat_map(|dock| &mut dock.windows).find(|window| window.id == id) else { return false };
        window.at_desktop = at;
        true
    }

    /// Says where the boxes of the pane window `id` lie from now on: its
    /// window's size, and a corner beside the page that no other page of the
    /// host's window uses.
    ///
    /// Returns false when the page has no such pane window.
    pub fn set_pane_window_place(&mut self, id: PaneWindowId, place: RectEpx) -> bool {
        for dock in &mut self.docks {
            let Some(window) = dock.windows.iter_mut().find(|window| window.id == id) else { continue };
            if window.place != place {
                window.place = place;
                dock.is_stale = true;
                self.dirty = true;
            }
            return true;
        }
        false
    }

    /// Closes the pane window `id`: its panes go back into their Dock, each
    /// where a new pane of its line opens.
    ///
    /// Returns false when the page has no such pane window.
    pub fn close_pane_window(&mut self, page: &Page, id: PaneWindowId) -> bool {
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        let closed: Option<usize> = docks.iter_mut().position(|dock| dock.close_window(page, id));
        if let Some(at) = closed {
            docks[at].write_looks_of_panes(self, page);
            self.dirty = true;
        }
        self.docks = docks;
        closed.is_some()
    }

    fn pane_window(&self, id: PaneWindowId) -> Option<&PaneWindow> {
        self.docks.iter().flat_map(|dock| &dock.windows).find(|window| window.id == id)
    }

    /// The pane window `id` with its Dock, to change it: the Dock places its
    /// boxes again before the next look, and the host reads the pane
    /// windows again.
    fn pane_window_to_change(&mut self, id: PaneWindowId) -> Option<&mut PaneWindow> {
        let dock: &mut Dock = self.docks.iter_mut().find(|dock| dock.windows.iter().any(|window| window.id == id))?;
        dock.is_stale = true;
        self.dirty = true;
        dock.windows.iter_mut().find(|window| window.id == id)
    }

    /// The title bar the Dock draws on the pane window `id`: a row over its
    /// panes with the name of the pane that shows, and buttons that
    /// minimize, maximize and close the window.
    ///
    /// Needed by the host, which takes the system's title bar off its
    /// window: the bar's free room moves that window, and its buttons act on
    /// it.
    ///
    /// Returns `None` for a pane window whose bar is left to the system
    /// (`leave_pane_window_bar_to_system`), whose boxes are not placed yet,
    /// and for no pane window of this page.
    pub fn pane_window_bar(&self, page: &Page, id: PaneWindowId) -> Option<PaneWindowBar> {
        let dock: &Dock = self.docks.iter().find(|dock| dock.windows.iter().any(|window| window.id == id))?;
        let window: &PaneWindow = dock.windows.iter().find(|window| window.id == id && !window.is_bar_left_to_system)?;
        let bar: NodeId = window.bar(page);
        let tabs: NodeId = window.strip_in_bar(page, &page.docks[dock.plan]).map_or(NO_NODE, |(_, strip)| strip);
        (bar != NO_NODE).then(|| PaneWindowBar { bar, maximize: window.button(page, crate::prop::WindowAction::Maximize), tabs })
    }

    /// The pane window that `node` lies in, at the last frame: a pane of
    /// it, something in one, or a part of its title bar.
    ///
    /// Needed by a host whose window shows the pane window while the rest
    /// of the page shows nowhere: what lies in that window is still seen,
    /// and goes on.
    ///
    /// Returns `None` for a node that lies in the page itself.
    pub fn pane_window_of(&self, page: &Page, node: NodeId) -> Option<PaneWindowId> {
        if self.docks.iter().all(|dock| dock.windows.is_empty()) {
            return None;
        }
        let mut at: NodeId = node;
        while at != NO_NODE {
            if let Some(window) = self.docks.iter().flat_map(|dock| &dock.windows).find(|window| window.frame == at) {
                return Some(window.id);
            }
            at = self.placed_parent(page, at);
        }
        None
    }

    /// Whether `node` lies in a pane of a Dock that is not the one in use:
    /// the person pressed in another pane last, or picked its tab. False for
    /// a node that is in no pane.
    ///
    /// Needed by a host that shows other pages in panes: a key no control has
    /// goes to the page the person is in, not to the one beside it.
    pub fn is_in_pane_not_in_use(&self, page: &Page, node: NodeId) -> bool {
        let mut at: NodeId = node;
        while at != NO_NODE && !self.docks.is_empty() {
            for dock in &self.docks {
                let tab: Option<NodeId> = dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == at))).and_then(|part| part.group()).and_then(|group| group.tabs.iter().find(|tab| tab.pane == at)).map(|tab| tab.tab);
                if let Some(tab) = tab {
                    return dock.tab_in_use() != Some(tab);
                }
            }
            at = self.placed_parent(page, at);
        }
        false
    }

    /// The name of the pane window `id`: the words on the tab of the pane
    /// that its first group shows, as the file or code wrote them last.
    ///
    /// Needed by the host for the title of the pane's window: the taskbar
    /// and the list of open windows named every pane's window as the
    /// program, so two of them could not be told apart.
    ///
    /// The words are the first Label's of that tab that has any. A `when`
    /// write is not read (`text_of`).
    ///
    /// Returns `None` for a pane window whose panes all hide, for a tab
    /// with no Label that has words, and for no pane window of this page.
    pub fn pane_window_name<'a>(&self, page: &'a Page, id: PaneWindowId) -> Option<&'a str> {
        let tab: NodeId = self.pane_window(id)?.shown_tab()?;
        page.descendants(tab).filter(|inside| page.nodes[*inside].kind == Kind::Label).find_map(|label| self.text_of(page, label))
    }

    /// Hides the title bar the Dock draws on the pane window `id`: its
    /// host's window has the one the system draws.
    ///
    /// Needed where the host cannot take the system's title bar off, as on
    /// macOS and Linux: the window had two bars, each with its buttons.
    ///
    /// Returns false when the page has no such pane window.
    pub fn leave_pane_window_bar_to_system(&mut self, id: PaneWindowId) -> bool {
        let Some(window) = self.pane_window_to_change(id) else { return false };
        window.is_bar_left_to_system = true;
        true
    }

    /// Says whether the host's window of the pane window `id` is as large
    /// as its screen: the button of its bar that maximizes shows what a
    /// press does now.
    ///
    /// Returns false when the page has no such pane window.
    pub fn set_pane_window_maximized(&mut self, id: PaneWindowId, is_maximized: bool) -> bool {
        if self.pane_window(id).is_some_and(|window| window.is_maximized == is_maximized) {
            return true;
        }
        let Some(window) = self.pane_window_to_change(id) else { return false };
        window.is_maximized = is_maximized;
        true
    }

    /// Does what the `WindowButton` `button` says, when it is a button of a
    /// pane window's title bar: `close` closes that pane window, and its
    /// panes go back into their Dock. `minimize` and `maximize` are kept
    /// for the host, which has the window (`take_pane_window_ask`).
    ///
    /// Needed because such a button is in the page of the Dock, and acts on
    /// another window than that page's: a host that did to the page's
    /// window what the button says closed the whole program by a pane's
    /// close button.
    ///
    /// Returns false for a button of no pane window's bar: it acts on the
    /// window its page is in.
    pub fn press_pane_window_button(&mut self, page: &Page, button: NodeId) -> bool {
        let Some(action) = page.window_action(button) else { return false };
        let Some(id) = self.docks.iter().flat_map(|dock| &dock.windows).find(|window| window.has_in_bar(page, button)).map(|window| window.id) else { return false };
        if action == crate::prop::WindowAction::Close {
            return self.close_pane_window(page, id);
        }
        for dock in &mut self.docks {
            if let Some(window) = dock.windows.iter_mut().find(|window| window.id == id) {
                window.asked = Some(action);
                dock.has_window_news = true;
            }
        }
        self.dirty = true;
        true
    }

    /// What a press of a button of the pane window `id`'s title bar asks of
    /// the host's window, once: `Minimize` or `Maximize`.
    pub fn take_pane_window_ask(&mut self, id: PaneWindowId) -> Option<crate::prop::WindowAction> {
        self.docks.iter_mut().flat_map(|dock| &mut dock.windows).find(|window| window.id == id)?.asked.take()
    }

    /// The rectangle of the pane window `at` lies in: a Popup opened there
    /// stays inside it.
    pub(crate) fn pane_window_place_at(&self, at: PointEpx) -> Option<RectEpx> {
        pane_window_place_at(&self.docks, at)
    }

    /// The pane window whose boxes lie at `at` of the page's own epx.
    ///
    /// Needed by a host that asks which page a point is in: a pane window's
    /// boxes lie outside the page's own rectangle.
    pub fn pane_window_at(&self, at: PointEpx) -> Option<PaneWindowId> {
        self.docks.iter().flat_map(|dock| &dock.windows).find(|window| window.place.contains(at)).map(|window| window.id)
    }

    /// Moves the boxes of each pane window from where layout put them (the
    /// page's top left corner) to the window's place beside the page.
    ///
    /// Needed after layout, as a Popup's move is: no placement word puts a
    /// box outside the page, and a move costs no layout. A frame of the
    /// runtime calls it (`frame_retained`); a host that lays a page out with
    /// `layout` alone calls it on those rectangles.
    ///
    /// WARNING: reads the page's boxes as the runtime's last look has them:
    /// call it for rectangles of that look.
    #[cold]
    #[inline(never)]
    pub fn seat_pane_windows(&self, rects: &mut [RectEpx]) {
        for window in self.docks.iter().flat_map(|dock| &dock.windows) {
            let frame: NodeId = window.frame;
            if frame == NO_NODE || frame.index() >= rects.len() {
                continue;
            }
            let step: PointEpx = window.place.origin() - rects[frame.index()].origin();
            if step == PointEpx::ZERO {
                continue;
            }
            for node in self.resolved.tree.subtree(frame) {
                let rect: &mut RectEpx = &mut rects[node.index()];
                *rect = rect.moved(step);
            }
        }
    }

    /// Adds every Dock a person changed to a saved layout, by its name.
    pub(crate) fn save_docks(&self, page: &Page, save: &mut impl FnMut(&str, SavedPart)) {
        for dock in self.docks.iter().filter(|dock| dock.is_changed) {
            let name: StrId = page.nodes[page.docks[dock.plan].dock].name;
            if name != NO_STR {
                save(page.str(name), dock.saved(page));
            }
        }
    }

    /// Puts back the Dock named `name`.
    pub(crate) fn restore_dock(&mut self, page: &Page, name: &str, is_sideways: bool, saved: &[SavedBox]) {
        let Some(at) = page.find(name).and_then(|node| self.dock_at(page, node.node())) else { return };
        // A layout saved while the Dock's line let panes leave it: the
        // panes of its pane windows are in the Dock, where new ones open.
        let kept: Vec<SavedBox>;
        let saved: &[SavedBox] = if page.docks[self.docks[at].plan].windows == NO_NODE {
            kept = saved.iter().filter(|saved| saved.window.is_none()).cloned().collect();
            &kept
        } else {
            saved
        };
        let keep_width: Vec<(u16, ItemKey)> = self.docks[at].items_that_keep_width();
        let windows: Vec<(Part, SavedWindow)> = self.docks[at].restore(page, is_sideways, saved);
        for (root, window) in windows {
            self.next_pane_window += 1;
            let id: PaneWindowId = PaneWindowId(self.next_pane_window);
            // A size that is no window's: a person may edit the text.
            let side = |saved: f32, least: f32| Epx(if saved.is_finite() && saved >= least { saved } else { LEAST_PANE_EPX.0 * 8.0 });
            let place: RectEpx = RectEpx { x: self.free_pane_window_corner(), y: Epx::ZERO, w: side(window.width, LEAST_PANE_EPX.0), h: side(window.height, LEAST_PANE_EPX.0) };
            let at_desktop: Option<DesktopPoint> = window.x.zip(window.y).map(|(x, y)| DesktopPoint { x, y });
            self.docks[at].open_window(PaneWindow::new(id, root, place, None, at_desktop));
        }
        self.take_rows_of_dock(page, at, true);
        self.docks[at].keep_width_of(&keep_width);
        let docks: Vec<Dock> = std::mem::take(&mut self.docks);
        docks[at].write_looks_of_panes(self, page);
        self.docks = docks;
        self.dirty = true;
    }

    /// Puts every Dock a person changed back to what its file says.
    pub(crate) fn reset_docks(&mut self, page: &Page) {
        for at in 0..self.docks.len() {
            if !self.docks[at].is_changed {
                continue;
            }
            let keep_width: Vec<(u16, ItemKey)> = self.docks[at].items_that_keep_width();
            self.docks[at] = Dock::from_file(page, self.docks[at].plan);
            self.take_rows_of_dock(page, at, false);
            self.docks[at].keep_width_of(&keep_width);
            let docks: Vec<Dock> = std::mem::take(&mut self.docks);
            docks[at].write_looks_of_panes(self, page);
            self.docks = docks;
        }
        self.dirty = true;
    }
}

impl Dock {
    /// The pointer at `at` of the page holds the pane window at `root`
    /// again (`root_at`): its host moves that window with the pointer.
    ///
    /// Returns the pane window.
    pub(crate) fn hold_window_again(&mut self, root: usize, at: PointEpx) -> PaneWindowId {
        let window: &mut PaneWindow = &mut self.windows[root - 1];
        window.held_at = Some(PointEpx { x: at.x - window.place.x, y: at.y - window.place.y });
        self.has_window_news = true;
        window.id
    }

    /// A pane came or went: one of a pane window may show now, or none
    /// any more, and the host reads the pane windows again.
    pub(crate) fn tell_of_pane_windows(&mut self) {
        self.has_window_news |= !self.windows.is_empty();
    }

    /// Takes the pane window at `at` of `self.windows` out, for boxes that
    /// land elsewhere: its host closes its window.
    pub(crate) fn take_window(&mut self, at: usize) -> PaneWindow {
        self.has_window_news = true;
        self.windows.remove(at)
    }

    /// Adds the pane window `window`, which a drop just made.
    pub(crate) fn open_window(&mut self, window: PaneWindow) {
        self.windows.push(window);
        self.has_window_news = true;
    }

    /// Closes the pane window `id`: each of its panes goes back into the
    /// Dock itself, where a new pane of its line opens.
    ///
    /// Returns false when the Dock has no such window.
    fn close_window(&mut self, page: &Page, id: PaneWindowId) -> bool {
        let Some(at) = self.windows.iter().position(|window| window.id == id) else { return false };
        let window: PaneWindow = self.windows.remove(at);
        let used: Vec<(u16, u32)> = std::mem::take(&mut self.used);
        self.used = used.into_iter().filter(|(_, id)| self.find(&|part| part.id == *id).is_some()).collect();
        let mut tabs: Vec<DockTab> = Vec::new();
        window.root.each(&mut |part| tabs.extend(part.group().into_iter().flat_map(|group| group.tabs.iter().cloned())));
        for tab in tabs {
            // Its group in the Dock itself: where a pane of its line was
            // used last, else where the file writes the line.
            let into: u32 = match self.group_for_new(page, tab.place).filter(|id| self.root.find(&|part| part.id == *id).is_some()) {
                Some(id) => id,
                None => {
                    let home: u32 = home_of(page, &page.docks[self.plan], tab.place).unwrap_or(NO_PART);
                    self.group_of_home(page, home)
                }
            };
            if let Some((_, group)) = self.group_mut(|part, _| part.id == into) {
                group.tabs.push(tab);
            }
        }
        self.prune(page);
        (self.has_window_news, self.is_changed, self.is_stale) = (true, true, true);
        true
    }

    /// `Runtime::move_pane_to_tabs_of`, of this Dock.
    fn move_to_tabs_of(&mut self, page: &Page, pane: NodeId, beside: NodeId) -> bool {
        let group_of = |dock: &Dock, pane: NodeId| dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane))).map(|part| part.id);
        let (Some(from), Some(to)) = (group_of(self, pane), group_of(self, beside)) else { return false };
        if from == to {
            return false;
        }
        let Some((_, group)) = self.group_mut(|part, _| part.id == from) else { return false };
        let Some(at) = group.tabs.iter().position(|tab| tab.pane == pane) else { return false };
        let tab: DockTab = group.take(at);
        if let Some((_, group)) = self.group_mut(|part, _| part.id == to) {
            group.tabs.push(tab);
        }
        self.prune(page);
        self.used.retain(|(_, id)| *id != from);
        if self.group(self.active).is_none_or(|group| group.tabs.is_empty()) {
            self.active = to;
        }
        (self.is_changed, self.is_stale) = (true, true);
        true
    }

    /// How high the title bar of the Dock's pane windows is, as the lines
    /// of the pool's row say it.
    ///
    /// Needed before a pane has its window: the window opens as large as
    /// its panes were, with the bar, and with the dragged tab under the
    /// pointer.
    ///
    /// Returns the plain bar's height for a bar whose line writes no
    /// height in epx.
    pub(crate) fn pane_window_bar_height(&self, page: &Page, look: &Resolved) -> Epx {
        let windows: NodeId = page.docks[self.plan].windows;
        let bar: Option<NodeId> = if windows == NO_NODE { None } else { page.children(windows).flat_map(|frame| page.children(frame)).find(|inside| page.nodes[*inside].kind == Kind::Row) };
        match bar.and_then(|bar| look.placement.get(bar.index())).map(|placement| placement.height) {
            Some(Len::Exact(height)) => height,
            _ => PANE_WINDOW_BAR_HEIGHT_EPX,
        }
    }

    /// Shows or hides the title bar of each pane window, and writes on it
    /// the name of the pane that window shows (`PaneWindow::write_bar`).
    fn write_bars(&self, rt: &mut Runtime, page: &Page) {
        for window in &self.windows {
            window.write_bar(rt, page, &page.docks[self.plan]);
        }
    }

    /// Shows the picked pane of each group, for code that asks before the
    /// next frame places the boxes.
    pub(crate) fn write_looks_of_panes(&self, rt: &mut Runtime, page: &Page) {
        self.each(&mut |part| {
            if let Some(group) = part.group() {
                show_group(rt, page, NO_NODE, group);
            }
        });
    }
}
