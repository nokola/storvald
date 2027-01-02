//! `Dock` and `Pane`: panes in groups with tabs, the bars between them, the
//! layout a person makes, and that layout saved and put back.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NO_NODE, NodeId, Page, Value};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime, SELECTED};
use gogo_ui::{Epx, KeptFrame, MOUSE_ID, PointEpx, SavedBox, SavedLayout, SavedPart, Side, TabName, TabsName};

const DT: f32 = 1.0 / 60.0;

/// Files at the left, the open ones in the middle, two panes one over the
/// other at the right.
const WORK: &str = "View v {
    Dock work width=fill, height=fill, on:change=Picked, on:close=Closed {
        template Tab $title=\"\" {
            Row {
                Label title text=$title
                Button close width=10, height=10, text=\"x\", on:activate=Closed
            }
            when selected title.font_weight=bold
        }
        template TabBar height=30, spacing=2
        layout Row {
            Pane files title=\"Files\", width=200, min_width=100 {
                Panel tree width=fill, height=fill { Button add halign=left, valign=top, width=50, height=20, text=\"add\" }
            }
            Tabs editors {
                repeat open by $item.path {
                    Pane file title=$item.name { Label body text=$item.name }
                }
                empty { Label nothing text=\"nothing is open\" }
            }
            Column width=300 {
                Pane outline title=\"Outline\" { Panel lines width=fill, height=fill { } }
                Pane problems title=\"Problems\", height=100 { Panel found width=fill, height=fill { } }
            }
        }
    }
}
";

/// The enum a build writes for `WORK`'s Dock, by hand: a test's page is
/// compiled at run time.
#[derive(Clone, Debug, PartialEq)]
enum WorkPane {
    Files,
    File(ItemKey),
    Outline,
    Problems,
}

impl TabName for WorkPane {
    fn place(&self) -> u16 {
        match self {
            WorkPane::Files => 0,
            WorkPane::File(_) => 1,
            WorkPane::Outline => 2,
            WorkPane::Problems => 3,
        }
    }

    fn key(&self) -> Option<&ItemKey> {
        if let WorkPane::File(key) = self { Some(key) } else { None }
    }

    fn from_tab(place: u16, key: Option<ItemKey>) -> Option<WorkPane> {
        match place {
            0 => Some(WorkPane::Files),
            1 => key.map(WorkPane::File),
            2 => Some(WorkPane::Outline),
            3 => Some(WorkPane::Problems),
            _ => None,
        }
    }
}

fn file(path: &str) -> WorkPane {
    WorkPane::File(ItemKey::from(path))
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    view: RectEpx,
    t: f64,
}

impl Fx {
    /// The page of `src`, 1002 wide, with no frame made yet.
    fn loaded(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), view: RectEpx::new(0.0, 0.0, 1002.0, 401.0), t: 1.0 }
    }

    fn new(src: &str) -> Fx {
        let mut fx = Fx::loaded(src);
        fx.frame();
        fx
    }

    /// `WORK` with `paths` open.
    fn work(paths: &[&str]) -> Fx {
        let mut fx = Fx::new(WORK);
        fx.open(paths);
        fx.frame();
        fx
    }

    fn open(&mut self, paths: &[&str]) {
        let items: Vec<Item> = paths.iter().map(|path| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string())), ("name".to_string(), ItemValue::Str(path.to_string()))])).collect();
        let open: NodeId = self.id("open");
        self.rt.set_items(&mut self.page, open, &items).expect("the items fit");
    }

    fn frame(&mut self) {
        self.t += DT as f64;
        self.rt.tick(&mut self.page, DT);
        if self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), DT);
        }
        self.kept.frame_retained(&mut self.rt, &mut self.page, self.view, &FixedAdvance, &mut self.draws, None);
        // The frame that follows the changes is the one made from nothing.
        let mut afresh: Vec<RectEpx> = gogo_ui::layout(&self.page, &gogo_ui::resolve(&self.page, &self.rt), self.view, &FixedAdvance);
        self.rt.seat_pane_windows(&mut afresh);
        for node in (0..self.page.nodes.len()).map(NodeId::from_index) {
            assert_eq!(self.kept.rects()[node.index()], afresh[node.index()], "{:?} `{}`", self.page.nodes[node].kind, self.page.str(self.page.nodes[node].name));
        }
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect_of(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.rect_of(self.id(name))
    }

    fn dock(&self) -> TabsName<WorkPane> {
        TabsName::bind(&self.page, "work").expect("the Dock")
    }

    /// The node of the open file `path`.
    fn pane_of(&self, path: &str) -> NodeId {
        let key: ItemKey = ItemKey::from(path);
        self.rt.items(&self.page, self.id("open")).into_iter().find(|row| self.rt.item_key(&self.page, *row) == Some(&key)).unwrap_or_else(|| panic!("a pane for {path}"))
    }

    fn tab(&self, pane: NodeId) -> NodeId {
        self.page.children(pane).find(|child| self.page.nodes[*child].kind == Kind::Tab).expect("a pane has a tab")
    }

    /// Whether the last frame drew the text `text`.
    fn shows(&self, text: &str) -> bool {
        self.draws.iter().any(|draw| matches!(draw, Draw::Text { text: shown, .. } if self.page.str(*shown) == text))
    }

    fn touch(&mut self, phase: Phase, x: f32, y: f32) -> EventList {
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t: self.t, id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        self.frame();
        events
    }

    fn tap(&mut self, x: f32, y: f32) -> EventList {
        let mut events: EventList = self.touch(Phase::Down, x, y);
        events.extend(self.touch(Phase::Up, x, y));
        events
    }

    fn tap_tab(&mut self, pane: NodeId) -> EventList {
        let tab: RectEpx = self.rect_of(self.tab(pane));
        self.tap(tab.x.0 + 8.0, tab.y.0 + 3.0)
    }

    /// Presses the tab of `pane` with the mouse's middle button.
    ///
    /// Returns the tabs it asks to close.
    fn middle_click_tab(&mut self, pane: NodeId) -> Vec<NodeId> {
        let tab: RectEpx = self.rect_of(self.tab(pane));
        let mut closed: Vec<NodeId> = Vec::new();
        for phase in [Phase::Down, Phase::Up] {
            let touch = Touch { phase, at: PointEpx::new(tab.x.0 + 8.0, tab.y.0 + 3.0), t: self.t, id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::MIDDLE, ..Touch::PLAIN };
            let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, touch);
            closed.extend(events.into_iter().filter(|event| matches!(event.kind, EventKind::Close)).map(|event| event.node));
            self.frame();
        }
        closed
    }

    fn tabs_key(&mut self, key: Key, shift: bool) -> Option<EventList> {
        let events = self.input.tabs_key(&self.page, &mut self.rt, key, Mods { ctrl: true, shift, ..Mods::default() });
        self.frame();
        events
    }
}

/// The codes of `src`'s build, errors and warnings.
fn messages(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.into_iter().map(|diag| format!("{}: {}", diag.code, diag.message)).collect()
}

/// `WORK` as the file writes it: the panes side by side with a bar between
/// each two, each under its tab, the numbers kept and the middle taking the
/// rest.
#[test]
fn the_first_layout_is_the_files() {
    let fx = Fx::work(&["a.rs", "b.rs"]);
    assert_eq!(fx.rect("files"), RectEpx::new(0.0, 30.0, 200.0, 371.0));
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    assert_eq!(fx.rect_of(a), RectEpx::new(201.0, 30.0, 500.0, 371.0));
    assert_eq!(fx.rect("outline"), RectEpx::new(702.0, 30.0, 300.0, 270.0));
    assert_eq!(fx.rect("problems"), RectEpx::new(702.0, 331.0, 300.0, 70.0));
    // The tabs of a group lie side by side in its strip.
    let (tab_a, tab_b): (RectEpx, RectEpx) = (fx.rect_of(fx.tab(a)), fx.rect_of(fx.tab(b)));
    assert_eq!((tab_a.x.0, tab_a.y.0, tab_a.h.0), (201.0, 0.0, 30.0), "as tall as the strip");
    assert_eq!(tab_b.x, tab_a.right() + gogo_ui::Epx(2.0), "template TabBar's spacing");
    assert_eq!(fx.rect_of(fx.tab(fx.id("files"))).x.0, 0.0);
    // One file shows, and the other's tab.
    assert!(fx.rt.has(fx.tab(a), SELECTED) && !fx.rt.has(fx.tab(b), SELECTED));
    assert_eq!(fx.rect_of(b).w.0, 0.0, "a pane behind a tab is not laid out");
    assert!(!fx.shows("nothing is open"));
}

/// The group written as a `Tabs` stays with no pane in it, and shows its
/// `empty` block.
#[test]
fn an_empty_tabs_keeps_its_room() {
    let mut fx = Fx::new(WORK);
    assert!(fx.shows("nothing is open"));
    assert_eq!(fx.rect("outline").x.0, 702.0);
    fx.open(&["a.rs"]);
    fx.frame();
    assert!(!fx.shows("nothing is open"));
    fx.open(&[]);
    fx.frame();
    assert!(fx.shows("nothing is open"));
    assert_eq!(fx.rect("files").w.0, 200.0);
}

/// A tap on a tab shows its pane and says which; the picked pane is the one
/// of the group used last.
#[test]
fn a_tap_on_a_tab_shows_its_pane() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let b: NodeId = fx.pane_of("b.rs");
    let events: EventList = fx.tap_tab(b);
    let changes: Vec<WorkPane> = events.into_iter().filter(|event| matches!(event.kind, EventKind::Change(Value::VPick(1)))).filter_map(|event| fx.rt.tab_of(&fx.page, event.node)).filter_map(|(place, key)| WorkPane::from_tab(place, key)).collect();
    assert_eq!(changes, [file("b.rs")]);
    assert_eq!(fx.rect_of(b), RectEpx::new(201.0, 30.0, 500.0, 371.0));
    assert!(fx.rt.has(fx.tab(b), SELECTED));
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("b.rs")));
    // The same tab again changes nothing.
    assert!(!fx.tap_tab(b).into_iter().any(|event| matches!(event.kind, EventKind::Change(_))));
    // A press in another group makes that one the group in use.
    fx.tap(20.0, 40.0);
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(WorkPane::Files));
}

/// Code picks a pane by name, before its item came too.
#[test]
fn code_picks_a_pane() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let dock: TabsName<WorkPane> = fx.dock();
    assert!(fx.rt.pick_tab(&fx.page, dock, &file("b.rs")));
    assert!(!fx.rt.pick_tab(&fx.page, dock, &file("b.rs")));
    assert!(!fx.rt.pick_tab(&fx.page, dock, &file("c.rs")), "its item has not come");
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("c.rs")));
    assert_eq!(fx.rect_of(fx.pane_of("c.rs")).w.0, 500.0);
}

/// A pane that is gone gives its place to the one before it; a new one
/// opens beside the item before it in the list.
#[test]
fn panes_follow_their_items() {
    let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
    let dock: TabsName<WorkPane> = fx.dock();
    let shown = |fx: &Fx| -> Vec<&str> { ["a.rs", "b.rs", "c.rs"].into_iter().filter(|path| fx.rt.is_pane_shown(fx.pane_of(path))).collect() };
    assert_eq!(shown(&fx), ["a.rs"]);
    fx.rt.pick_tab(&fx.page, dock, &file("b.rs"));
    assert_eq!(shown(&fx), ["b.rs"], "before a frame draws it");
    fx.open(&["a.rs", "c.rs"]);
    fx.frame();
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")));
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let lefts: Vec<f32> = ["a.rs", "b.rs", "c.rs"].map(|path| fx.rect_of(fx.tab(fx.pane_of(path))).x.0).to_vec();
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")), "a pane that opens is not picked by itself");
    // One that opens before the picked pane leaves it picked.
    fx.open(&["0.rs", "a.rs", "b.rs", "c.rs"]);
    fx.frame();
    assert!(fx.rect_of(fx.tab(fx.pane_of("0.rs"))).x.0 < fx.rect_of(fx.tab(fx.pane_of("a.rs"))).x.0);
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")));
}

/// A new item opens in the group the person last used one of its `repeat`'s
/// panes in, and a group the file did not write goes with its last pane.
#[test]
fn a_new_pane_opens_where_the_last_one_was_used() {
    let tabs = |tabs: &[&str]| -> SavedBox { SavedBox { tabs: tabs.iter().map(|tab| tab.to_string()).collect(), ..SavedBox::default() } };
    let mut fx = Fx::loaded(WORK);
    let mut saved = SavedLayout::default();
    saved.parts.insert("work".to_string(), SavedPart::Row(vec![SavedBox { name: Some("editors".to_string()), ..tabs(&["file:a.rs"]) }, tabs(&["file:b.rs"]), SavedBox { width: Some(200.0), ..tabs(&["files", "outline", "problems"]) }]));
    fx.rt.restore_layout(&fx.page, &saved);
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    assert_eq!((fx.rect_of(fx.pane_of("a.rs")).w.0, fx.rect_of(fx.pane_of("b.rs")).w.0), (400.0, 400.0));
    // None was used yet: the next one opens where the file writes them.
    assert_eq!(["a.rs", "b.rs"].map(|path| fx.rt.is_new_pane_beside(&fx.page, fx.pane_of(path))), [true, false]);
    fx.tap_tab(fx.pane_of("b.rs"));
    // The files' own pane is used after it: the next file still opens by
    // the last one that was used.
    fx.tap_tab(fx.id("files"));
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let strip_of_b: f32 = fx.rect_of(fx.tab(fx.pane_of("b.rs"))).x.0;
    assert!(fx.rect_of(fx.tab(fx.pane_of("c.rs"))).x.0 > strip_of_b);
    let beside = |fx: &Fx| -> Vec<bool> { ["a.rs", "b.rs", "c.rs"].map(|path| fx.rt.is_new_pane_beside(&fx.page, fx.pane_of(path))).to_vec() };
    assert_eq!(beside(&fx), [false, true, true], "said before the next one opens");
    fx.tap_tab(fx.pane_of("a.rs"));
    assert_eq!(beside(&fx), [true, false, false]);
    assert!(!fx.rt.is_new_pane_beside(&fx.page, fx.id("work")), "no pane of the Dock");
    fx.open(&["a.rs"]);
    fx.frame();
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 801.0, "the other group gave its room");
}

/// Code puts a pane beside the one it was behind, as a drag does: each gets
/// half of the room, and the next new one opens in the new group.
#[test]
fn code_moves_a_pane_beside_another() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let room: RectEpx = fx.rect_of(fx.pane_of("a.rs"));
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    assert!(fx.rt.move_pane_beside(&fx.page, b, a, Side::Right));
    fx.frame();
    let (left, right): (RectEpx, RectEpx) = (fx.rect_of(fx.pane_of("a.rs")), fx.rect_of(fx.pane_of("b.rs")));
    assert!(left.x == room.x && right.x > left.right() && right.right() == room.right() && (left.w.0 - right.w.0).abs() <= 1.0, "{left:?} {right:?} in {room:?}");
    assert!([a, b].iter().all(|pane| fx.rt.is_pane_shown(*pane)));
    assert_eq!([a, b].map(|pane| fx.rt.is_new_pane_beside(&fx.page, pane)), [false, true]);
    assert!(!fx.rt.move_pane_beside(&fx.page, a, a, Side::Right) && !fx.rt.move_pane_beside(&fx.page, a, fx.id("work"), Side::Right), "beside nothing");

    // Under the other one, and the group it leaves closes.
    assert!(fx.rt.move_pane_beside(&fx.page, fx.pane_of("a.rs"), fx.pane_of("b.rs"), Side::Bottom));
    fx.frame();
    let (under, over): (RectEpx, RectEpx) = (fx.rect_of(fx.pane_of("a.rs")), fx.rect_of(fx.pane_of("b.rs")));
    assert!(under.y > over.bottom() && (under.x, under.w, under.h) == (over.x, over.w, over.h), "{over:?} {under:?}");
}

/// The Dock's `change` says which pane is in use whenever that is another
/// pane: a pick in a group, a tap on the picked tab of another group, a
/// press anywhere in another group's pane. A press on a tab says it once, as
/// the button goes down.
///
/// Red when a tap on another group's picked tab, or a press in its pane,
/// says nothing, or a press on a tab first says the pane its group showed.
#[test]
fn another_pane_in_use_is_said() {
    let tabs = |tabs: &[&str]| -> SavedBox { SavedBox { tabs: tabs.iter().map(|tab| tab.to_string()).collect(), ..SavedBox::default() } };
    let changes = |fx: &Fx, events: EventList| -> Vec<WorkPane> { events.into_iter().filter(|event| matches!(event.kind, EventKind::Change(Value::VPick(_)))).filter_map(|event| fx.rt.tab_of(&fx.page, event.node)).filter_map(|(place, key)| WorkPane::from_tab(place, key)).collect() };
    let mut fx = Fx::loaded(WORK);
    let mut saved = SavedLayout::default();
    saved.parts.insert("work".to_string(), SavedPart::Row(vec![SavedBox { name: Some("editors".to_string()), ..tabs(&["file:a.rs"]) }, tabs(&["file:b.rs", "file:c.rs"]), SavedBox { width: Some(200.0), ..tabs(&["files", "outline", "problems"]) }]));
    fx.rt.restore_layout(&fx.page, &saved);
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let tree: PointEpx = fx.rect("tree").center();
    let events: EventList = fx.touch(Phase::Down, tree.x.0, tree.y.0);
    fx.touch(Phase::Up, tree.x.0, tree.y.0);
    assert_eq!(changes(&fx, events), [WorkPane::Files], "a press in another group's pane");
    let events: EventList = fx.tap_tab(fx.pane_of("b.rs"));
    assert_eq!(changes(&fx, events), [file("b.rs")], "the picked tab of another group");
    let (x, y): (f32, f32) = tab_center(&fx, fx.pane_of("a.rs"));
    let pressed: EventList = fx.touch(Phase::Down, x, y);
    assert_eq!(changes(&fx, pressed), [file("a.rs")], "the one tab of another group");
    let lifted: EventList = fx.touch(Phase::Up, x, y);
    assert_eq!(changes(&fx, lifted), [], "a tab says it once");
    let inside: PointEpx = fx.rect_of(fx.pane_of("b.rs")).center();
    let pressed: EventList = fx.touch(Phase::Down, inside.x.0, inside.y.0);
    assert_eq!(changes(&fx, pressed), [file("b.rs")], "a press in another group's pane");
    let lifted: EventList = fx.touch(Phase::Up, inside.x.0, inside.y.0);
    assert_eq!(changes(&fx, lifted), []);
    let again: EventList = fx.touch(Phase::Down, inside.x.0, inside.y.0);
    fx.touch(Phase::Up, inside.x.0, inside.y.0);
    assert_eq!(changes(&fx, again), [], "the same pane again");
    let (x, y): (f32, f32) = tab_center(&fx, fx.pane_of("c.rs"));
    let pressed: EventList = fx.touch(Phase::Down, x, y);
    let lifted: EventList = fx.touch(Phase::Up, x, y);
    assert_eq!((changes(&fx, pressed), changes(&fx, lifted)), (vec![file("c.rs")], vec![]));
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("c.rs")));
}

/// Two numbers and no `fill`: the last box takes what is left.
#[test]
fn the_last_box_takes_what_is_left() {
    let fx = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane one title=\"1\", width=100 { } Pane two title=\"2\", width=100 { } } } }");
    assert_eq!((fx.rect("one").w.0, fx.rect("two").w.0), (100.0, 901.0));
}

/// The bars are Splitters: a drag sizes the group with the number, keeps
/// its panes' least size, and one between two rows moves down.
#[test]
fn a_bar_sizes_its_groups() {
    let mut fx = Fx::work(&["a.rs"]);
    fx.touch(Phase::Down, 200.0, 200.0);
    fx.touch(Phase::Move, 240.0, 200.0);
    assert_eq!(fx.rect("files").w.0, 240.0);
    fx.touch(Phase::Move, 20.0, 200.0);
    assert_eq!(fx.rect("files").w.0, 100.0, "the pane's min_width");
    fx.touch(Phase::Up, 150.0, 200.0);
    assert_eq!(fx.rect("files").w.0, 150.0);
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 550.0);
    fx.touch(Phase::Down, 800.0, 300.0);
    fx.touch(Phase::Up, 800.0, 250.0);
    assert_eq!(fx.rect("problems"), RectEpx::new(702.0, 281.0, 300.0, 120.0));
}

/// A window too small for the numbers takes from the groups down to their
/// least sizes, and gives it back.
#[test]
fn a_small_window_narrows_the_groups() {
    let mut fx = Fx::work(&["a.rs"]);
    fx.view = RectEpx::new(0.0, 0.0, 402.0, 401.0);
    fx.frame();
    let right: f32 = fx.rect("outline").right().0;
    assert_eq!(right, 402.0, "nothing is pushed out of the window");
    assert!(fx.rect("files").w.0 >= 100.0);
    fx.view = RectEpx::new(0.0, 0.0, 1002.0, 401.0);
    fx.frame();
    assert_eq!(fx.rect("files").w.0, 200.0);
}

/// What is in a pane does not widen it: it is cut.
#[test]
fn a_pane_cuts_what_does_not_fit() {
    let fx = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane files title=\"F\", width=100 { Label long text=\"a line that is much wider than the pane it is in\" } Pane rest title=\"R\" { } } } }");
    assert_eq!(fx.rect("files").w.0, 100.0);
    assert!(fx.rect("long").w.0 > 100.0);
    assert!(fx.draws.iter().any(|draw| matches!(draw, Draw::ClipPush(rect) if *rect == fx.rect("files"))));
}

/// Ctrl+Tab walks the tabs of the group in use and Ctrl+W asks to close its
/// pane.
#[test]
fn the_tab_keys_act_on_the_group_in_use() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let a: NodeId = fx.pane_of("a.rs");
    fx.tap_tab(a);
    let dock: TabsName<WorkPane> = fx.dock();
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")));
    fx.tabs_key(Key::Tab, false).expect("the Dock takes the key");
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("b.rs")));
    let events: EventList = fx.tabs_key(Key::Char('w'), false).expect("the Dock takes the key");
    let closed: Vec<NodeId> = events.into_iter().filter(|event| matches!(event.kind, EventKind::Close)).map(|event| event.node).collect();
    assert_eq!(closed, [fx.tab(fx.pane_of("b.rs"))]);
    // The group of `files` has one tab, which stays: both keys are for the
    // `Tabs` of the page around this one.
    fx.tap(20.0, 60.0);
    assert!(fx.tabs_key(Key::Tab, false).is_none());
    assert!(fx.tabs_key(Key::Char('w'), false).is_none());
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(WorkPane::Files));
}

/// The mouse's middle button asks to close the pane of an item, and nothing
/// of a pane the file writes out.
#[test]
fn the_middle_button_asks_to_close_an_items_pane() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let (a, files): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.id("files"));
    assert_eq!(fx.middle_click_tab(a), [fx.tab(a)]);
    assert!(fx.middle_click_tab(files).is_empty());
}

/// The same number as least and most size holds a pane: its bar goes
/// nowhere.
#[test]
fn a_held_pane_keeps_its_size() {
    let mut fx = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane files title=\"F\", width=100, min_width=100, max_width=100 { } Pane rest title=\"R\" { } } } }");
    for to in [60.0, 300.0] {
        fx.touch(Phase::Down, 100.0, 200.0);
        fx.touch(Phase::Move, to, 200.0);
        fx.touch(Phase::Up, to, 200.0);
        assert_eq!(fx.rect("files").w.0, 100.0);
    }
}

/// The layout a person made, as one value: put back before the files are
/// read, it waits for them and the first frame shows it.
#[test]
fn a_layout_is_saved_and_put_back() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    assert!(fx.rt.save_layout(&fx.page).is_empty(), "nothing was changed");
    fx.touch(Phase::Down, 200.0, 200.0);
    fx.touch(Phase::Up, 250.0, 200.0);
    fx.tap_tab(fx.pane_of("b.rs"));
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    let group = |tabs: &[&str]| -> Vec<String> { tabs.iter().map(|tab| tab.to_string()).collect() };
    let wanted: SavedPart = SavedPart::Row(vec![
        SavedBox { width: Some(250.0), tabs: group(&["files"]), ..SavedBox::default() },
        SavedBox { fill: Some(1.0), name: Some("editors".to_string()), tabs: group(&["file:a.rs", "file:b.rs"]), picked: Some(1), ..SavedBox::default() },
        SavedBox { width: Some(300.0), column: vec![SavedBox { fill: Some(1.0), tabs: group(&["outline"]), ..SavedBox::default() }, SavedBox { height: Some(100.0), tabs: group(&["problems"]), ..SavedBox::default() }], ..SavedBox::default() },
    ]);
    assert_eq!(saved.parts.get("work"), Some(&wanted));

    let mut next = Fx::loaded(WORK);
    next.rt.restore_layout(&next.page, &saved);
    next.frame();
    assert_eq!(next.rect("files").w.0, 250.0);
    assert_eq!(next.rt.save_layout(&next.page), saved, "places are kept for files that have not come");
    next.open(&["b.rs", "a.rs"]);
    next.frame();
    assert_eq!(next.rt.picked_tab(&next.page, next.dock()), Some(WorkPane::Files), "the first group is in use at the start");
    assert!(next.rt.has(next.tab(next.pane_of("b.rs")), SELECTED));
    assert!(next.rect_of(next.tab(next.pane_of("a.rs"))).x < next.rect_of(next.tab(next.pane_of("b.rs"))).x, "in the order that was saved");
    assert_eq!(next.rt.save_layout(&next.page), saved);
    // A file that is not there any more leaves its place.
    next.open(&["a.rs"]);
    next.frame();
    assert_eq!(next.rect_of(next.pane_of("a.rs")).w.0, 450.0);

    next.rt.reset_layout(&next.page);
    next.frame();
    assert_eq!(next.rect("files").w.0, 200.0);
    assert_eq!(next.rect_of(next.pane_of("a.rs")).w.0, 500.0, "the panes there are stay");
    assert!(next.rt.save_layout(&next.page).is_empty());
}

/// A saved layout may hold another shape than the file's: panes in one
/// group, a split of a split, names the file does not have. What it leaves
/// out goes where the file puts it.
#[test]
fn any_saved_shape_is_put_back() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let tabs = |tabs: &[&str]| -> SavedBox { SavedBox { tabs: tabs.iter().map(|tab| tab.to_string()).collect(), ..SavedBox::default() } };
    let mut saved = SavedLayout::default();
    saved.parts.insert("work".to_string(), SavedPart::Column(vec![
        SavedBox { height: Some(100.0), ..tabs(&["files", "gone", "file:b.rs", "files"]) },
        SavedBox { row: vec![SavedBox { width: Some(300.0), ..tabs(&["file:a.rs"]) }, tabs(&["problems"])], ..SavedBox::default() },
    ]));
    fx.rt.restore_layout(&fx.page, &saved);
    fx.frame();
    // `files` and b.rs share the group at the top, 100 high with its strip.
    assert_eq!((fx.rect("files").y.0, fx.rect("files").h.0), (30.0, 70.0));
    assert!(fx.rt.has(fx.tab(fx.id("files")), SELECTED));
    assert!(!fx.rt.has(fx.tab(fx.pane_of("b.rs")), SELECTED));
    let shown: Vec<f32> = ["files", "problems", "outline"].map(|name| fx.rect(name).w.0).to_vec();
    assert!(shown.iter().all(|width| *width > 0.0), "every pane of the file shows: {shown:?}");
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 300.0);
    assert_eq!(fx.rect("outline").right().0, 1002.0, "at the end: the file has it in its last box");
    assert!(fx.rect("outline").x > fx.rect("problems").x);
}

impl Fx {
    /// Hides or shows `pane` as code does.
    fn set_visible(&mut self, pane: NodeId, is_visible: bool) {
        self.rt.set_visible(&mut self.page, pane, is_visible);
        self.frame();
    }

    /// The bars that show.
    fn bars(&self) -> usize {
        (0..self.page.nodes.len()).map(NodeId::from_index).filter(|node| self.page.nodes[*node].kind == Kind::Splitter && self.rect_of(*node).w.0 > 0.0).count()
    }
}

/// A pane code hides goes with its tab, its place and its bar; shown again
/// all is as it was.
#[test]
fn a_hidden_pane_leaves_its_place_and_comes_back() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let before: Vec<RectEpx> = fx.kept.rects().to_vec();
    let files: NodeId = fx.id("files");
    assert!(!fx.rt.is_pane_hidden(files));
    assert_eq!(fx.bars(), 3);
    fx.set_visible(files, true);
    assert!(fx.rt.save_layout(&fx.page).is_empty(), "it was not hidden: nothing to save");
    fx.set_visible(files, false);
    assert!(fx.rt.is_pane_hidden(files));
    assert_eq!((fx.rect("files").w.0, fx.rect_of(fx.tab(files)).w.0), (0.0, 0.0));
    assert!(!fx.shows("Files"));
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")), RectEpx::new(0.0, 30.0, 701.0, 371.0));
    assert_eq!(fx.bars(), 2);
    fx.set_visible(files, true);
    assert_eq!(fx.kept.rects(), before);
    // `show` and a write of the property are the same.
    fx.rt.show(&mut fx.page, files, false);
    fx.frame();
    assert!(fx.rt.is_pane_hidden(files));
    fx.rt.set_prop(files, gogo_ui::prop::VISIBILITY, gogo_ui::page::Visibility::Visible);
    fx.frame();
    assert_eq!(fx.kept.rects(), before);
}

/// A box whose panes are all hidden folds, a split too, and the bar beside
/// it sizes the two that are left.
#[test]
fn a_split_of_hidden_panes_folds() {
    let mut fx = Fx::work(&["a.rs"]);
    let (outline, problems): (NodeId, NodeId) = (fx.id("outline"), fx.id("problems"));
    fx.set_visible(problems, false);
    assert_eq!(fx.rect("outline"), RectEpx::new(702.0, 30.0, 300.0, 371.0));
    fx.set_visible(outline, false);
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")), RectEpx::new(201.0, 30.0, 801.0, 371.0));
    fx.touch(Phase::Down, 200.0, 200.0);
    fx.touch(Phase::Up, 250.0, 200.0);
    assert_eq!(fx.rect("files").w.0, 250.0);
    fx.set_visible(problems, true);
    assert_eq!(fx.rect("problems"), RectEpx::new(702.0, 30.0, 300.0, 371.0), "the width its box had");
    fx.set_visible(outline, true);
    assert_eq!(fx.rect("problems").h.0, 70.0);
    // Every pane hidden: a Dock with nothing in it, and it comes back.
    fx.open(&[]);
    let mut none = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane files title=\"F\" { } Pane rest title=\"R\" { } } } }");
    let (files, rest): (NodeId, NodeId) = (none.id("files"), none.id("rest"));
    none.set_visible(files, false);
    none.set_visible(rest, false);
    assert_eq!((none.rect("files").w.0, none.rect("rest").w.0, none.bars()), (0.0, 0.0, 0));
    none.set_visible(files, true);
    assert_eq!(none.rect("files").w.0, 1002.0);
}

/// In a group with others a hidden pane gives its place to its neighbor, and
/// takes it back when it shows; picking it shows it. A pane behind a tab is
/// not hidden, and showing it picks nothing.
#[test]
fn a_hidden_pane_of_a_group_gives_way() {
    let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
    let dock: TabsName<WorkPane> = fx.dock();
    let [a, b, c]: [NodeId; 3] = ["a.rs", "b.rs", "c.rs"].map(|path| fx.pane_of(path));
    fx.rt.pick_tab(&fx.page, dock, &file("b.rs"));
    fx.frame();
    assert!(!fx.rt.is_pane_hidden(a), "behind a tab");
    fx.rt.show(&mut fx.page, a, false);
    assert!(fx.rt.is_pane_hidden(a), "behind a tab, its tab goes");
    fx.rt.show(&mut fx.page, a, true);
    fx.set_visible(b, false);
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")));
    assert_eq!(fx.rect_of(fx.tab(c)).x, fx.rect_of(fx.tab(a)).right() + gogo_ui::Epx(2.0), "no gap in the strip");
    // Ctrl+Tab passes over it.
    fx.tabs_key(Key::Tab, false).expect("the Dock takes the key");
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("c.rs")));
    // Shown again it stands where it was, and what is picked stays.
    fx.set_visible(b, true);
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("c.rs")));
    let lefts: Vec<f32> = fx.lefts(&["a.rs", "b.rs", "c.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
    // Picked while hidden: it shows.
    fx.set_visible(b, false);
    assert!(fx.rt.pick_tab(&fx.page, dock, &file("b.rs")));
    fx.frame();
    assert!(!fx.rt.is_pane_hidden(b));
    assert_eq!(fx.rect_of(b).w.0, 500.0);
    // With all of them hidden the `Tabs` shows its `empty` block.
    for pane in [a, b, c] {
        fx.set_visible(pane, false);
    }
    assert!(fx.shows("nothing is open"));
    assert!(fx.rect("nothing").x.0 >= 201.0, "in the place of the `Tabs`, which stays");
    // The keys go to a group that shows, once its own has folded.
    fx.tap(20.0, 60.0);
    fx.set_visible(a, true);
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(WorkPane::Files));
    let files: NodeId = fx.id("files");
    fx.set_visible(files, false);
    assert_eq!(fx.rt.picked_tab(&fx.page, dock), Some(file("a.rs")));
}

/// A hidden pane is saved with its place, and `visibility=gone` in the file
/// hides one until code shows it, also one a saved layout does not name.
#[test]
fn a_hidden_pane_is_saved() {
    let mut fx = Fx::work(&["a.rs"]);
    let files: NodeId = fx.id("files");
    fx.set_visible(files, false);
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    let Some(SavedPart::Row(boxes)) = saved.parts.get("work") else { panic!("{saved:?}") };
    assert_eq!(boxes[0], SavedBox { width: Some(200.0), tabs: vec!["files".to_string()], hidden: vec!["files".to_string()], ..SavedBox::default() });
    let mut next = Fx::loaded(WORK);
    next.rt.restore_layout(&next.page, &saved);
    next.open(&["a.rs"]);
    next.frame();
    assert_eq!(next.rect_of(next.pane_of("a.rs")).x.0, 0.0);
    assert_eq!(next.rt.save_layout(&next.page), saved);
    let files: NodeId = next.id("files");
    next.set_visible(files, true);
    assert_eq!(next.rect("files").w.0, 200.0);
    next.set_visible(files, false);
    next.rt.reset_layout(&next.page);
    next.frame();
    assert_eq!(next.rect("files").w.0, 200.0, "the file shows it");

    let hidden: String = WORK.replace("Pane outline title=\"Outline\"", "Pane outline title=\"Outline\", visibility=gone");
    let mut fx = Fx::new(&hidden);
    let outline: NodeId = fx.id("outline");
    assert!(fx.rt.is_pane_hidden(outline));
    assert_eq!(fx.rect("problems"), RectEpx::new(702.0, 30.0, 300.0, 371.0));
    assert!(fx.rt.save_layout(&fx.page).is_empty());
    let mut older = SavedLayout::default();
    older.parts.insert("work".to_string(), SavedPart::Row(vec![SavedBox { tabs: vec!["files".to_string()], ..SavedBox::default() }]));
    fx.rt.restore_layout(&fx.page, &older);
    fx.frame();
    assert!(fx.rt.is_pane_hidden(outline), "the file's word, for a pane the saved layout does not name");
    fx.set_visible(outline, true);
    assert!(fx.rect("outline").w.0 > 0.0);
}

/// A drag counts the tabs that show: beside a hidden one a drop that would
/// change nothing has no mark, and one past it goes past it. A tab hidden
/// while it is dragged drops nowhere.
#[test]
fn a_drag_passes_over_hidden_panes() {
    let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
    let [a, b, c]: [NodeId; 3] = ["a.rs", "b.rs", "c.rs"].map(|path| fx.pane_of(path));
    fx.set_visible(b, false);
    let left_of_c: (f32, f32) = (fx.rect_of(fx.tab(c)).x.0 + 2.0, 15.0);
    let from: (f32, f32) = tab_center(&fx, a);
    let (mark, _) = fx.drag(from, left_of_c);
    assert_eq!(mark, None, "it is there already");
    let right_of_a: (f32, f32) = (fx.rect_of(fx.tab(a)).right().0 - 2.0, 15.0);
    let (mark, _) = fx.drag(tab_center(&fx, c), right_of_a);
    assert_eq!(mark, None, "it is there already");
    let right_of_c: (f32, f32) = (fx.rect_of(fx.tab(c)).right().0 - 2.0, 15.0);
    let (mark, _) = fx.drag(from, right_of_c);
    assert!(mark.is_some());
    fx.set_visible(b, true);
    let lefts: Vec<f32> = fx.lefts(&["b.rs", "c.rs", "a.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
    // The one tab that shows has no side of its own group to go to.
    fx.set_visible(b, false);
    fx.set_visible(c, false);
    let (mark, _) = fx.drag(tab_center(&fx, a), (210.0, 200.0));
    assert_eq!(mark, None);
    let before: Vec<RectEpx> = fx.kept.rects().to_vec();
    let at: (f32, f32) = tab_center(&fx, a);
    fx.touch(Phase::Down, at.0, at.1);
    fx.touch(Phase::Move, 850.0, 150.0);
    assert!(fx.mark().is_some());
    fx.set_visible(a, false);
    fx.touch(Phase::Move, 850.0, 151.0);
    assert_eq!(fx.mark(), None);
    fx.touch(Phase::Up, 850.0, 151.0);
    fx.set_visible(a, true);
    assert_eq!(fx.kept.rects(), before);
    // Hidden in the same frame as the lift.
    fx.touch(Phase::Down, at.0, at.1);
    fx.touch(Phase::Move, 850.0, 150.0);
    fx.rt.set_visible(&mut fx.page, a, false);
    fx.touch(Phase::Up, 850.0, 150.0);
    fx.set_visible(a, true);
    assert_eq!(fx.kept.rects(), before);
}

/// What is hidden has no say in how the rest is sized: a drop halves the
/// place as it shows, and a bar goes to the least size of the panes that
/// show.
#[test]
fn a_hidden_pane_has_no_say_in_sizes() {
    let dock = |layout: &str| -> String { format!("View v {{ Dock work width=fill, height=fill {{ template Tab $title=\"\" {{ Label text=$title }} layout Row {{ {layout} }} }} }}") };
    let mut fx = Fx::new(&dock("Pane a title=\"A\", width=500 { } Pane c title=\"C\", width=300 { } Pane b title=\"B\" { }"));
    let (a, b): (NodeId, NodeId) = (fx.id("a"), fx.id("b"));
    fx.set_visible(b, false);
    assert_eq!(fx.rect("c").w.0, 501.0, "the last one that shows takes what is left");
    let (mark, _) = fx.drag(tab_center(&fx, a), (985.0, 200.0));
    assert_eq!(mark.map(|mark| mark.w.0), Some(250.5), "half of what shows, and no more, though it is wider");
    assert_eq!(fx.rect("a").w.0, 250.0, "it lies where the mark was, less half of the bar");
    assert_eq!(fx.rect("c").w.0, 751.0, "and the place it left goes to the pane beside that");

    let mut fx = Fx::new(&dock("Tabs t width=500 { Pane a title=\"A\", min_width=50 { } Pane b title=\"B\", min_width=400 { } } Pane c title=\"C\" { }"));
    let b: NodeId = fx.id("b");
    fx.set_visible(b, false);
    fx.touch(Phase::Down, 500.0, 200.0);
    fx.touch(Phase::Up, 60.0, 200.0);
    assert_eq!(fx.rect("a").w.0, 60.0);
    fx.set_visible(b, true);
    assert_eq!(fx.rect("a").w.0, 400.0, "its least size counts again");
}

/// A hot reload keeps a hidden pane hidden, and the same call again lays out
/// nothing.
#[test]
fn a_hidden_pane_stays_hidden_after_a_reload() {
    let mut fx = Fx::work(&["a.rs"]);
    let files: NodeId = fx.id("files");
    fx.set_visible(files, false);
    fx.frame();
    fx.set_visible(files, false);
    let stats = fx.rt.debug_layout_stats();
    assert!(!stats.full && stats.placed == 0, "{stats:?}");
    let mut page: Page = compile(WORK, &|_| None).page;
    let rt: Runtime = fx.rt.carried_to(&fx.page, &mut page).expect("the same node list");
    (fx.page, fx.rt, fx.kept) = (page, rt, KeptFrame::default());
    fx.frame();
    assert!(fx.rt.is_pane_hidden(files));
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).x.0, 0.0);
}

/// The middle of the tab of `pane`.
fn tab_center(fx: &Fx, pane: NodeId) -> (f32, f32) {
    let at: PointEpx = fx.rect_of(fx.tab(pane)).center();
    (at.x.0, at.y.0)
}

impl Fx {
    /// Drags from `from` to `to` with the mouse and lets go.
    ///
    /// Returns the mark before the lift, and what the lift raised.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) -> (Option<RectEpx>, EventList) {
        let mut events: EventList = self.touch(Phase::Down, from.0, from.1);
        events.extend(self.touch(Phase::Move, to.0, to.1));
        let mark: Option<RectEpx> = self.mark();
        events.extend(self.touch(Phase::Up, to.0, to.1));
        assert_eq!(self.mark(), None, "the mark goes with the lift");
        (mark, events)
    }

    fn mark(&self) -> Option<RectEpx> {
        self.rt.drop_mark(&self.page).map(|draw| if let Draw::Quad { rect, .. } | Draw::Line { rect, .. } = draw { rect } else { panic!("{draw:?}") })
    }

    fn lefts(&self, paths: &[&str]) -> Vec<f32> {
        paths.iter().map(|path| self.rect_of(self.tab(self.pane_of(path))).x.0).collect()
    }
}

/// A tab dragged along its strip goes between the two nearest, with a line
/// there while it is dragged, and no layout before the lift. The line is
/// one thickness in pixels wherever it sits: 3 at 1.25 pixels an epx
/// (`gogo_ui::draw::line_px_box`).
///
/// Red when the line is drawn as a plain quad: its two edges snap on their
/// own, 2 pixels or 3 by where it starts.
#[test]
fn a_tab_is_dragged_along_its_strip() {
    let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
    let (a, c): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("c.rs"));
    let (from, to): ((f32, f32), (f32, f32)) = (tab_center(&fx, a), tab_center(&fx, c));
    fx.touch(Phase::Down, from.0 - 4.0, from.1);
    fx.touch(Phase::Move, to.0 - 8.0, to.1);
    let line: RectEpx = fx.mark().expect("a line before c.rs");
    assert_eq!((line.w.0, line.h.0, line.center().x.0), (2.0, 30.0, fx.lefts(&["c.rs"])[0]));
    let drawn: Option<Draw> = fx.rt.drop_mark(&fx.page);
    assert!(matches!(drawn, Some(Draw::Line { side: gogo_ui::draw::Side::Left, .. })), "a line, its thickness from its left: {drawn:?}");
    assert_eq!(gogo_ui::draw::line_px_box(&line, gogo_ui::draw::Side::Left, 1.25)[2], 3.0);
    assert!(fx.rt.has(fx.tab(a), gogo_ui::runtime::HELD), "the tab looks held");
    let stats = fx.rt.debug_layout_stats();
    assert!(!stats.full && stats.placed == 0, "{stats:?}");
    fx.touch(Phase::Up, to.0 - 8.0, to.1);
    let lefts: Vec<f32> = fx.lefts(&["b.rs", "a.rs", "c.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
    assert!(!fx.rt.has(fx.tab(a), gogo_ui::runtime::HELD));
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("a.rs")));
    // To the end: after the last one.
    let (from, to): ((f32, f32), (f32, f32)) = (tab_center(&fx, fx.pane_of("b.rs")), tab_center(&fx, c));
    let end: gogo_ui::Epx = fx.rect_of(fx.tab(c)).right();
    let (mark, events) = fx.drag(from, (to.0 + 60.0, to.1));
    assert_eq!(mark.expect("a line").center().x, end);
    let lefts: Vec<f32> = fx.lefts(&["a.rs", "c.rs", "b.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
    let changes: usize = events.into_iter().filter(|event| matches!(event.kind, EventKind::Change(_))).count();
    assert_eq!(changes, 1, "b.rs did not show before");
}

/// A pane dropped in the middle of a group joins it, and its own group goes
/// when it was the last there.
#[test]
fn a_pane_joins_another_group() {
    let mut fx = Fx::work(&["a.rs"]);
    let (files, outline): (NodeId, NodeId) = (fx.id("files"), fx.id("outline"));
    let (mark, _) = fx.drag(tab_center(&fx, outline), (450.0, 200.0));
    assert_eq!(mark, Some(RectEpx::new(201.0, 30.0, 500.0, 371.0)), "the room under the tabs");
    assert_eq!(fx.rect_of(outline), RectEpx::new(201.0, 30.0, 500.0, 371.0));
    assert!(fx.lefts(&["a.rs"])[0] < fx.rect_of(fx.tab(outline)).x.0);
    assert_eq!(fx.rect("problems"), RectEpx::new(702.0, 30.0, 300.0, 371.0), "it has the column now");
    // The group the file writes as a `Tabs` stays when its last pane goes.
    fx.drag(tab_center(&fx, outline), (100.0, 200.0));
    fx.drag(tab_center(&fx, fx.pane_of("a.rs")), (100.0, 200.0));
    assert!(fx.shows("nothing is open"));
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 200.0);
    assert_eq!(fx.rect_of(files).w.0, 0.0, "behind the tabs of the others");
}

/// A pane dropped near a side of a group takes half of it: along the split
/// the group is in, and across it.
#[test]
fn a_pane_splits_a_group() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let (mark, _) = fx.drag(tab_center(&fx, b), (680.0, 200.0));
    assert_eq!(mark, Some(RectEpx::new(451.0, 0.0, 250.0, 401.0)));
    assert_eq!((fx.rect_of(a).x.0, fx.rect_of(a).w.0), (201.0, 249.5));
    assert_eq!((fx.rect_of(b).x.0, fx.rect_of(b).w.0), (451.5, 249.5));
    assert_eq!(fx.rect("outline").x.0, 702.0, "nobody else moved");
    // Under the files: half of their height.
    let (mark, _) = fx.drag(tab_center(&fx, b), (100.0, 390.0));
    assert_eq!(mark, Some(RectEpx::new(0.0, 200.5, 200.0, 200.5)));
    assert_eq!((fx.rect_of(b).x.0, fx.rect_of(b).w.0), (0.0, 200.0));
    assert_eq!(fx.rect("files").h, fx.rect_of(b).h);
    assert_eq!(fx.rect_of(a).w.0, 500.0, "its room is back");
    // A bar stands between the two, as between any.
    let bar: f32 = fx.rect("files").bottom().0;
    fx.touch(Phase::Down, 100.0, bar);
    fx.touch(Phase::Up, 100.0, bar - 50.0);
    assert_eq!(fx.rect_of(b).h.0 - fx.rect("files").h.0, 100.0);
}

/// A tree of files with a width, open files, and an outline with a width.
const ROW: &str = "View v {
    Dock work width=fill, height=fill {
        template Tab $title=\"\" { Label text=$title }
        layout Row {
            Pane files title=\"Files\", width=200, min_width=60 { }
            Tabs editors {
                repeat open by $item.path { Pane file title=$item.name { Label body text=$item.name } }
            }
            Pane outline title=\"Outline\", width=300, min_width=60 { }
        }
    }
}
";

impl Fx {
    /// `ROW` with room for many panes, `files` open in the order given.
    fn row(files: &[&str]) -> Fx {
        let mut fx = Fx::loaded(ROW);
        fx.view = RectEpx::new(0.0, 0.0, 3000.0, 401.0);
        fx.open(files);
        fx.frame();
        fx
    }

    /// Drags the tab of `pane` to the side `side` of the pane `beside`.
    ///
    /// Returns whether it landed there.
    fn put_beside(&mut self, pane: NodeId, side: Side, beside: NodeId) -> bool {
        let room: RectEpx = self.rect_of(beside);
        // Past the Dock's own edge, which has a mark of its own.
        let at: (f32, f32) = match side {
            Side::Left => (room.x.0 + 12.0, 200.0),
            Side::Right => (room.right().0 - 12.0, 200.0),
            Side::Top => (room.center().x.0, room.y.0 + 3.0),
            Side::Bottom => (room.center().x.0, room.bottom().0 - 3.0),
        };
        let (mark, _) = self.drag(tab_center(self, pane), at);
        mark.is_some()
    }

    /// The panes that show, from left to right, with the width of each.
    fn widths(&self, panes: &[NodeId]) -> Vec<(NodeId, f32)> {
        let mut shown: Vec<NodeId> = panes.iter().copied().filter(|pane| self.rect_of(*pane).w.0 > 0.0).collect();
        shown.sort_by(|a, b| self.rect_of(*a).x.0.total_cmp(&self.rect_of(*b).x.0));
        shown.into_iter().map(|pane| (pane, self.rect_of(pane).w.0)).collect()
    }

    fn width(&self, name: &str) -> f32 {
        let pane: NodeId = if name.ends_with(".rs") { self.pane_of(name) } else { self.id(name) };
        self.rect_of(pane).w.0
    }
}

/// A closed pane gives its room to the pane at its left, and all others keep
/// their width: also a tree of files that was dragged to where it is, whose box
/// has a share of the row and no width.
#[test]
fn a_closed_panes_room_goes_to_one_neighbor() {
    for files_box in [SavedBox { width: Some(700.0), ..SavedBox::default() }, SavedBox { fill: Some(0.7), ..SavedBox::default() }] {
        let mut fx = Fx::row(&["chat.rs", "test.rs"]);
        let tabs = |name: &str| vec![name.to_string()];
        let boxes: Vec<SavedBox> = vec![
            SavedBox { tabs: tabs("files"), ..files_box },
            SavedBox { name: Some("editors".to_string()), tabs: tabs("file:chat.rs"), fill: Some(1.1), ..SavedBox::default() },
            SavedBox { tabs: tabs("file:test.rs"), fill: Some(1.2), ..SavedBox::default() },
            SavedBox { tabs: tabs("outline"), width: Some(300.0), ..SavedBox::default() },
        ];
        let mut saved = SavedLayout::default();
        saved.parts.insert("work".to_string(), SavedPart::Row(boxes));
        fx.rt.restore_layout(&fx.page, &saved);
        fx.frame();
        let (files, chat, test): (f32, f32, f32) = (fx.width("files"), fx.width("chat.rs"), fx.width("test.rs"));
        assert!(files > 500.0 && test > 500.0);
        fx.open(&["chat.rs"]);
        fx.frame();
        assert_eq!((fx.width("files"), fx.width("outline")), (files, 300.0));
        assert!((fx.width("chat.rs") - chat - test - 1.0).abs() < 0.01, "its room and the bar's");
    }
}

/// Of two files beside a closed one, the left one takes its room. A layout that
/// was restored does not say which pane gave up room for which.
#[test]
fn the_pane_at_the_left_takes_the_room_first() {
    let mut fx = Fx::row(&["a.rs", "b.rs", "c.rs"]);
    let group = |path: &str, name: Option<&str>| SavedBox { name: name.map(str::to_string), tabs: vec![format!("file:{path}")], fill: Some(1.0), ..SavedBox::default() };
    let sized = |name: &str, width: f32| SavedBox { tabs: vec![name.to_string()], width: Some(width), ..SavedBox::default() };
    let mut saved = SavedLayout::default();
    saved.parts.insert("work".to_string(), SavedPart::Row(vec![sized("files", 200.0), group("a.rs", Some("editors")), group("b.rs", None), group("c.rs", None), sized("outline", 300.0)]));
    fx.rt.restore_layout(&fx.page, &saved);
    fx.frame();
    let (a, b, c): (f32, f32, f32) = (fx.width("a.rs"), fx.width("b.rs"), fx.width("c.rs"));
    assert!(a > 500.0 && b > 500.0 && c > 500.0);
    fx.open(&["a.rs", "c.rs"]);
    fx.frame();
    assert!((fx.width("a.rs") - a - b - 1.0).abs() < 0.01 && (fx.width("c.rs") - c).abs() < 0.01, "{} {}", fx.width("a.rs"), fx.width("c.rs"));
    assert_eq!((fx.width("files"), fx.width("outline")), (200.0, 300.0));
}

/// The outline is to be 37 wide and shows 60, its `min_width=`, as files lie
/// beside it. They close: it is 300 again, and the two files at the left keep
/// the one the width it had, the other all that is left.
#[test]
fn a_pane_held_at_its_least_width_grows_back() {
    let mut fx = Fx::row(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"]);
    let outline: NodeId = fx.id("outline");
    assert!(fx.put_beside(fx.pane_of("b.rs"), Side::Right, fx.pane_of("a.rs")));
    for path in ["c.rs", "d.rs", "e.rs"] {
        let pane: NodeId = fx.pane_of(path);
        assert!(fx.rt.move_pane_beside(&fx.page, pane, outline, Side::Right), "{path}");
        fx.frame();
    }
    let (a, b): (f32, f32) = (fx.width("a.rs"), fx.width("b.rs"));
    assert_eq!(fx.width("outline"), 60.0);
    let mut open: Vec<&str> = vec!["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"];
    while open.len() > 2 {
        open.pop();
        fx.open(&open);
        fx.frame();
    }
    assert_eq!(fx.width("outline"), 300.0);
    assert!((fx.width("a.rs") - a).abs() < 0.01 && fx.width("b.rs") >= b - 0.01, "{} {} {:?}", fx.width("a.rs"), fx.width("b.rs"), (a, b));
}

/// `w` opens at the left of `y` and takes half of it, then `v` at the left of
/// `w`. Both closed, in either order, `y` is as wide as before, and `x` at the
/// left never changes: `v` took its room from `w`, and that had it from `y`.
#[test]
fn room_goes_back_through_a_pane_that_closed_before() {
    for order in [["w.rs", "v.rs"], ["v.rs", "w.rs"]] {
        let mut open: Vec<&str> = vec!["x.rs", "y.rs", "w.rs", "v.rs"];
        let mut fx = Fx::row(&open);
        let [x, y, w, v]: [NodeId; 4] = ["x.rs", "y.rs", "w.rs", "v.rs"].map(|path| fx.pane_of(path));
        assert!(fx.put_beside(y, Side::Right, x));
        let before: (f32, f32) = (fx.width("x.rs"), fx.width("y.rs"));
        assert!(fx.put_beside(w, Side::Left, y) && fx.put_beside(v, Side::Left, w));
        assert!(fx.width("y.rs") < before.1 * 0.6);
        for closed in order {
            open.retain(|path| *path != closed);
            fx.open(&open);
            fx.frame();
            assert!((fx.width("x.rs") - before.0).abs() < 0.01, "{order:?}, {closed}: {} {before:?}", fx.width("x.rs"));
        }
        assert!((fx.width("y.rs") - before.1).abs() < 0.01, "{order:?}: {} {before:?}", fx.width("y.rs"));
    }
}

/// Panes that open beside another and close, in any order, leave every width as
/// it was: the room goes back to the pane that gave it, or where that one
/// closed before, to the one that stands in for it.
#[test]
fn closing_panes_undoes_opening_them() {
    const OPEN: [&str; 4] = ["a.rs", "b.rs", "c.rs", "d.rs"];
    // Where b, c and d open, each beside which pane.
    let layouts: [[(&str, Side); 3]; 4] = [
        [("a.rs", Side::Right), ("b.rs", Side::Right), ("c.rs", Side::Right)],
        [("a.rs", Side::Left), ("b.rs", Side::Left), ("b.rs", Side::Right)],
        [("files", Side::Right), ("b.rs", Side::Right), ("files", Side::Right)],
        [("outline", Side::Left), ("outline", Side::Right), ("files", Side::Left)],
    ];
    let orders: [[usize; 3]; 6] = [[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]];
    for (layout, order) in layouts.iter().flat_map(|layout| orders.map(|order| (layout, order))) {
        let mut fx = Fx::row(&OPEN);
        let before: [f32; 2] = [fx.width("files"), fx.width("outline")];
        for (path, (beside, side)) in OPEN[1..].iter().zip(layout) {
            let beside: NodeId = if beside.ends_with(".rs") { fx.pane_of(beside) } else { fx.id(beside) };
            let pane: NodeId = fx.pane_of(path);
            assert!(fx.put_beside(pane, *side, beside), "{path} {layout:?}");
        }
        assert!(fx.width("a.rs") > 100.0);
        let mut open: Vec<&str> = OPEN.to_vec();
        for closed in order {
            open.retain(|path| *path != OPEN[closed]);
            fx.open(&open);
            fx.frame();
        }
        let after: [f32; 2] = [fx.width("files"), fx.width("outline")];
        assert!(before.iter().zip(after).all(|(before, after)| (before - after).abs() < 0.01), "{layout:?} closed {order:?}: {before:?} {after:?}");
        assert!((fx.width("a.rs") - 2498.0).abs() < 0.01, "{layout:?} closed {order:?}: {}", fx.width("a.rs"));
    }
}

/// A pane between two that keep their width: the nearest other takes its room,
/// and the one in between moves over. An item's pane that code marked keeps its
/// width as one with a `width=` does.
#[test]
fn panes_that_keep_their_width_move_over() {
    let mut fx = Fx::row(&["a.rs", "tree.rs", "b.rs"]);
    let (tree, b): (NodeId, NodeId) = (fx.pane_of("tree.rs"), fx.pane_of("b.rs"));
    assert!(fx.rt.keep_pane_width(tree) && !fx.rt.keep_pane_width(fx.id("v")));
    assert!(fx.put_beside(tree, Side::Right, fx.pane_of("a.rs")) && fx.put_beside(b, Side::Right, tree));
    let tree_x: f32 = fx.rect_of(tree).x.0;
    let (a_width, b_width): (f32, f32) = (fx.width("a.rs"), fx.width("b.rs"));
    fx.open(&["a.rs", "tree.rs"]);
    fx.frame();
    // It gave half of its room to `b.rs`, and has it back.
    assert!((fx.width("tree.rs") - 2.0 * b_width - 1.0).abs() < 0.01 && (fx.width("a.rs") - a_width).abs() < 0.01);
    // A layout that is put back says nothing of the mark: the page need not
    // say it again.
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    fx.rt.restore_layout(&fx.page, &saved);
    // Now it has the width it is to keep, with a pane from the outline beside it.
    fx.open(&["a.rs", "tree.rs", "b.rs"]);
    fx.frame();
    assert!(fx.put_beside(fx.pane_of("b.rs"), Side::Left, fx.id("outline")));
    let (tree_width, b_width): (f32, f32) = (fx.width("tree.rs"), fx.width("b.rs"));
    fx.touch(Phase::Down, fx.rect("outline").x.0 - 0.5, 200.0);
    fx.touch(Phase::Up, fx.rect("outline").x.0 - 100.5, 200.0);
    let outline: f32 = fx.width("outline");
    fx.open(&["a.rs", "tree.rs"]);
    fx.frame();
    assert_eq!((fx.width("tree.rs"), fx.width("outline")), (tree_width, outline), "both keep what they have, the outline what it was given by hand");
    assert!((fx.width("a.rs") - a_width - (b_width - 100.0) - 1.0).abs() < 0.01, "{} {a_width} {b_width}", fx.width("a.rs"));
    assert!(fx.rect_of(tree).x.0 > tree_x - 100.0);
}

/// Panes opened, moved, sized and closed at random: a close changes the width
/// of one pane that holds files, and a pane with a width only ever grows back to
/// that. No room is left over.
#[test]
fn any_close_changes_one_pane() {
    const PATHS: [&str; 6] = ["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs"];
    for seed in 0..12_u32 {
        let mut random = random_from(seed);
        let mut open: Vec<&str> = PATHS[..3].to_vec();
        let mut fx = Fx::row(&open);
        // The width each of the two has by the file, or by hand.
        let mut own: [f32; 2] = [200.0, 300.0];
        for step in 0..60 {
            let what: String = format!("seed {seed}, step {step}");
            let sized: [NodeId; 2] = [fx.id("files"), fx.id("outline")];
            let all: Vec<NodeId> = sized.into_iter().chain(open.iter().map(|path| fx.pane_of(path))).collect();
            let before: Vec<(NodeId, f32)> = fx.widths(&all);
            match random(5) {
                0 | 1 if open.len() > 1 => {
                    let closed: &str = open.remove(random(open.len()));
                    let gone: NodeId = fx.pane_of(closed);
                    let had_place: bool = before.iter().any(|(pane, _)| *pane == gone);
                    fx.open(&open);
                    fx.frame();
                    let after: Vec<(NodeId, f32)> = fx.widths(&all);
                    let changed: Vec<(NodeId, f32, f32)> = before.iter().filter(|(pane, _)| *pane != gone).filter_map(|(pane, was)| after.iter().find(|(of, _)| of == pane).map(|(_, is)| (*pane, *was, *is))).filter(|(_, was, is)| (was - is).abs() > 0.05).collect();
                    assert!(changed.iter().all(|(_, was, is)| is > was), "{what}: {changed:?}");
                    assert!(changed.iter().filter(|(pane, ..)| !sized.contains(pane)).count() <= 1, "{what}: {changed:?}");
                    assert!(had_place || changed.is_empty(), "{what}: {changed:?}");
                    for (pane, _, is) in changed {
                        assert!(sized.iter().zip(own).all(|(of, own)| *of != pane || is <= own + 0.05), "{what}: wider than it was set");
                    }
                }
                2 if open.len() < PATHS.len() => {
                    open.push(PATHS.into_iter().find(|path| !open.contains(path)).expect("one is closed"));
                    fx.open(&open);
                    fx.frame();
                }
                3 => {
                    // A bar between two panes, moved by hand.
                    let at: usize = random(before.len() - 1);
                    let bar: f32 = fx.rect_of(before[at].0).right().0 + 0.5;
                    fx.touch(Phase::Down, bar, 200.0);
                    fx.touch(Phase::Up, bar + random(160) as f32 - 80.0, 200.0);
                    for (pane, own) in sized.iter().zip(&mut own) {
                        if before[at].0 == *pane || before[at + 1].0 == *pane {
                            *own = fx.rect_of(*pane).w.0;
                        }
                    }
                }
                _ => {
                    let pane: NodeId = fx.pane_of(open[random(open.len())]);
                    let beside: NodeId = before[random(before.len())].0;
                    if fx.rect_of(pane).w.0 > 0.0 && pane != beside && fx.rect_of(beside).w.0 > 260.0 {
                        fx.put_beside(pane, [Side::Left, Side::Right][random(2)], beside);
                    }
                }
            }
            let right: f32 = all.iter().filter(|pane| fx.rect_of(**pane).w.0 > 0.0).map(|pane| fx.rect_of(*pane).right().0).fold(0.0, f32::max);
            assert!((right - 3000.0).abs() < 0.1 || open.len() < 2, "{what}: no room is left over, {right}");
        }
    }
}

/// Panes dropped on all four sides of others, moved and closed at random, until
/// no file is open: the tree and the outline are as wide as the file has them,
/// whatever was split and joined in between.
#[test]
fn closing_every_file_gives_every_width_back() {
    const PATHS: [&str; 6] = ["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs"];
    for seed in 0..30_u32 {
        let mut random = random_from(seed);
        let mut open: Vec<&str> = PATHS.to_vec();
        let mut fx = Fx::row(&open);
        while !open.is_empty() {
            for _ in 0..3 {
                let all: Vec<NodeId> = [fx.id("files"), fx.id("outline")].into_iter().chain(open.iter().map(|path| fx.pane_of(path))).filter(|pane| fx.rect_of(*pane).w.0 > 0.0).collect();
                let pane: NodeId = fx.pane_of(open[random(open.len())]);
                let beside: NodeId = all[random(all.len())];
                let side: Side = [Side::Left, Side::Right, Side::Top, Side::Bottom][random(4)];
                // Room for the least sizes: a box cut off says nothing.
                let room: RectEpx = fx.rect_of(beside);
                if fx.rect_of(pane).w.0 > 0.0 && pane != beside && room.w.0 > 130.0 && room.h.0 > 120.0 {
                    fx.put_beside(pane, side, beside);
                }
            }
            open.remove(random(open.len()));
            fx.open(&open);
            fx.frame();
        }
        let (files, outline): (RectEpx, RectEpx) = (fx.rect("files"), fx.rect("outline"));
        assert!((files.w.0 - 200.0).abs() < 0.05 && (outline.w.0 - 300.0).abs() < 0.05, "seed {seed}: {files:?} {outline:?}");
    }
}

/// A `Tabs` whose last pane goes leaves no empty place while a file is open
/// beside it: that file's group has the room, and the next file opens there. With
/// no file open, the `empty` block shows.
///
/// Red when closing one of two files side by side leaves "nothing is open" beside
/// the other, or when the middle of the Dock is gone once all are closed.
#[test]
fn an_emptied_tabs_goes_while_files_are_open_beside_it() {
    let source: String = ROW.replace("by $item.path { Pane file title=$item.name { Label body text=$item.name } }", "by $item.path { Pane file title=$item.name { Label body text=$item.name } }\n                empty { Label nothing text=\"nothing is open\" }");
    let two = || -> Fx {
        let mut fx = Fx::loaded(&source);
        fx.view = RectEpx::new(0.0, 0.0, 3000.0, 401.0);
        fx.open(&["chat.rs", "test.rs"]);
        fx.frame();
        let (chat, test): (NodeId, NodeId) = (fx.pane_of("chat.rs"), fx.pane_of("test.rs"));
        assert!(fx.put_beside(test, Side::Right, chat));
        fx
    };
    for (closed, left) in [("chat.rs", "test.rs"), ("test.rs", "chat.rs")] {
        let mut fx: Fx = two();
        let both: f32 = fx.width("chat.rs") + fx.width("test.rs") + 1.0;
        assert_ne!(closed, left);
        fx.open(&[left]);
        fx.frame();
        assert!(!fx.shows("nothing is open"), "{closed} closed");
        assert_eq!((fx.width("files"), fx.width(left), fx.width("outline")), (200.0, both, 300.0), "{closed} closed");
        // What is saved then comes back the same.
        let saved: SavedLayout = fx.rt.save_layout(&fx.page);
        let mut next = Fx::loaded(&source);
        next.view = fx.view;
        next.rt.restore_layout(&next.page, &saved);
        next.open(&[left]);
        next.frame();
        assert_eq!((next.width(left), next.shows("nothing is open")), (both, false));
        fx.open(&[left, "new.rs"]);
        fx.frame();
        assert!(fx.rect_of(fx.tab(fx.pane_of("new.rs"))).x > fx.rect_of(fx.tab(fx.pane_of(left))).x, "the next file opens in its group");
        fx.open(&[]);
        fx.frame();
        assert!(fx.shows("nothing is open"));
        assert_eq!((fx.width("files"), fx.width("outline")), (200.0, 300.0));
    }

    // Dragged away in place of closed.
    let mut fx: Fx = two();
    let (chat, test): (NodeId, NodeId) = (fx.pane_of("chat.rs"), fx.pane_of("test.rs"));
    assert!(fx.put_beside(chat, Side::Right, test));
    assert!(!fx.shows("nothing is open") && fx.rect_of(chat).x > fx.rect_of(test).x);
    assert_eq!(fx.width("chat.rs") + fx.width("test.rs") + 1.0, 3000.0 - 200.0 - 300.0 - 2.0);

    // A file over the list of files does not count: that one would be as wide as
    // the window.
    let files: NodeId = fx.id("files");
    assert!(fx.put_beside(chat, Side::Top, files));
    fx.open(&["chat.rs"]);
    fx.frame();
    assert!(fx.shows("nothing is open"));
    assert_eq!((fx.width("files"), fx.width("chat.rs")), (200.0, 200.0));
}

/// A list of files halved by a file dropped beside it is as wide as before once
/// that file's group stands in for the emptied `Tabs`, though the file stays open.
#[test]
fn a_list_gets_its_width_back_as_a_tabs_goes() {
    let mut fx = Fx::row(&["chat.rs", "test.rs"]);
    let (files, test): (NodeId, NodeId) = (fx.id("files"), fx.pane_of("test.rs"));
    assert!(fx.put_beside(test, Side::Right, files));
    assert_eq!((fx.width("files"), fx.width("test.rs")), (99.5, 99.5));
    fx.open(&["test.rs"]);
    fx.frame();
    assert_eq!((fx.width("files"), fx.width("test.rs")), (200.0, 3000.0 - 200.0 - 300.0 - 2.0));
}

/// A pane whose line gives it a width has that width where it is dropped, and the
/// mark shows it: beside another pane, and at the Dock's own edge. Beside a narrow
/// one it takes half, as any pane does.
///
/// Red when a list of files dragged to the right of a chat is half as wide as the
/// chat.
#[test]
fn a_pane_with_a_width_keeps_it_where_it_is_dropped() {
    let mut fx = Fx::row(&["chat.rs"]);
    let (files, outline, chat): (NodeId, NodeId, NodeId) = (fx.id("files"), fx.id("outline"), fx.pane_of("chat.rs"));
    let before: f32 = fx.width("chat.rs");
    let right: f32 = fx.rect_of(chat).right().0;
    let (mark, _) = fx.drag(tab_center(&fx, files), (right - 12.0, 200.0));
    assert_eq!(mark.map(|mark| (mark.x.0, mark.w.0)), Some((right - 200.0, 200.0)));
    assert_eq!(fx.widths(&[files, outline, chat]), [(chat, before), (files, 200.0), (outline, 300.0)], "the same widths in another order");
    // At the Dock's left edge.
    let (mark, _) = fx.drag(tab_center(&fx, files), (3.0, 200.0));
    assert_eq!(mark.map(|mark| (mark.x.0, mark.w.0.round())), Some((0.0, 200.0)));
    assert_eq!(fx.widths(&[files, outline, chat]).into_iter().map(|(pane, width)| (pane, width.round())).collect::<Vec<_>>(), [(files, 200.0), (chat, before), (outline, 300.0)]);
    // Half of 300 is less.
    let (mark, _) = fx.drag(tab_center(&fx, files), (2988.0, 200.0));
    assert_eq!(mark.map(|mark| mark.w.0), Some(150.0));
    assert_eq!((fx.width("files"), fx.width("outline")), (149.5, 149.5));
}

/// Numbers that look random and are the same in every run: each call gives one
/// below `below`.
fn random_from(seed: u32) -> impl FnMut(usize) -> usize {
    let mut state: u32 = seed * 7919 + 1;
    move |below: usize| -> usize {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % below
    }
}

/// What code writes on a Dock's strips, a zoom, is on each: on one made by a
/// drop too, from its first frame.
#[test]
fn every_strip_has_what_code_wrote_on_them() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let dock: NodeId = fx.id("work");
    fx.rt.set_dock_strips(&fx.page, dock, gogo_ui::prop::ZOOM, 2.0);
    (0..12).for_each(|_| fx.frame());
    assert_eq!((fx.rect_of(a).y.0, fx.rect("files").y.0, fx.rect("outline").y.0), (60.0, 60.0, 60.0), "every strip is 30 high, twice");
    fx.drag(tab_center(&fx, b), (680.0, 200.0));
    fx.frame();
    assert_eq!(fx.rect_of(b).y.0, 60.0, "a group made by the drop");
    assert!(fx.rect_of(b).x > fx.rect_of(a).x);
}

/// A pane dropped at the Dock's own edge lies beside everything: a third of it
/// wide, or as large as it was when its line gives it a size.
#[test]
fn a_pane_dropped_at_the_edge_lies_beside_everything() {
    let mut fx = Fx::work(&["a.rs"]);
    let (mark, _) = fx.drag(tab_center(&fx, fx.id("outline")), (450.0, 398.0));
    assert!((mark.expect("a tint at the bottom").h.0 - 401.0 / 3.0).abs() < 0.01);
    let mut fx = Fx::work(&["a.rs"]);
    let problems: NodeId = fx.id("problems");
    let (mark, _) = fx.drag(tab_center(&fx, problems), (450.0, 398.0));
    let mark: RectEpx = mark.expect("a tint at the bottom");
    assert_eq!((mark.x.0, mark.w.0, mark.bottom().0), (0.0, 1002.0, 401.0));
    assert!((mark.h.0 - 100.0).abs() < 0.01, "its `height=`");
    let rect: RectEpx = fx.rect_of(problems);
    assert_eq!((rect.x.0, rect.w.0, rect.bottom().0), (0.0, 1002.0, 401.0));
    assert!((rect.h.0 + 30.0 - mark.h.0).abs() < 0.01, "as large as the tint said");
    assert_eq!(fx.rect("outline").x.0, 702.0);
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    let mut next = Fx::loaded(WORK);
    next.rt.restore_layout(&next.page, &saved);
    next.open(&["a.rs"]);
    next.frame();
    assert_eq!(next.rect("problems"), rect, "and it comes back");
}

/// The empty room of a strip drags the whole group: it keeps its tabs, and
/// the room it had goes to the others.
#[test]
fn a_group_is_dragged_by_its_strip() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    fx.tap_tab(b);
    // To the left of the files.
    let (mark, _) = fx.drag((600.0, 15.0), (3.0, 200.0));
    assert!((mark.expect("a tint at the left").w.0 - 334.0).abs() < 0.01);
    assert_eq!(fx.rect_of(b).x.0, 0.0);
    assert!(fx.rect_of(fx.tab(a)).x < fx.rect_of(fx.tab(b)).x);
    assert!(fx.rt.has(fx.tab(b), SELECTED), "its pick goes with it");
    assert!(!fx.shows("nothing is open"), "nothing of it stays where it was");
    // It is the file's `Tabs` still: with no pane it shows its `empty`.
    fx.open(&[]);
    fx.frame();
    assert!(fx.shows("nothing is open"));
    // Joined to another, its tabs lie after the ones there.
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    fx.drag((600.0, 15.0), (850.0, 120.0));
    let outline: f32 = fx.rect_of(fx.tab(fx.id("outline"))).x.0;
    let lefts: Vec<f32> = fx.lefts(&["a.rs", "b.rs"]);
    assert!(outline < lefts[0] && lefts[0] < lefts[1], "{outline} {lefts:?}");
    assert!(fx.shows("nothing is open"), "the `Tabs` of the file stays");
}

/// Where a drop would change nothing there is no mark, and a lift there
/// changes nothing; so do Escape and a drag that is cancelled.
#[test]
fn a_drop_with_no_mark_changes_nothing() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let (a, files): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.id("files"));
    let before: Vec<RectEpx> = fx.kept.rects().to_vec();
    for (from, to) in [(a, (450.0, 200.0)), (files, (100.0, 200.0)), (files, (190.0, 200.0)), (a, (450.0, 600.0))] {
        let (mark, _) = fx.drag(tab_center(&fx, from), to);
        assert_eq!(mark, None, "to {to:?}");
        assert_eq!(fx.kept.rects(), &before[..], "to {to:?}");
    }
    assert!(fx.rt.save_layout(&fx.page).is_empty());
    for is_escape in [true, false] {
        let from: (f32, f32) = tab_center(&fx, files);
        fx.touch(Phase::Down, from.0, from.1);
        fx.touch(Phase::Move, 450.0, 200.0);
        assert!(fx.mark().is_some());
        if is_escape {
            assert!(fx.input.cancel_drag(&mut fx.rt));
            assert!(!fx.input.cancel_drag(&mut fx.rt), "nothing is dragged any more");
            fx.touch(Phase::Move, 460.0, 200.0);
            fx.touch(Phase::Up, 460.0, 200.0);
        } else {
            fx.touch(Phase::Cancel, 450.0, 200.0);
        }
        assert_eq!(fx.mark(), None);
        assert!(!fx.rt.has(fx.tab(files), gogo_ui::runtime::HELD));
        assert_eq!(fx.kept.rects(), &before[..]);
    }
    // A click that shook picks the tab all the same.
    let b: (f32, f32) = tab_center(&fx, fx.pane_of("b.rs"));
    let (mark, _) = fx.drag((b.0 - 3.0, b.1), (b.0 + 3.0, b.1));
    assert_eq!(mark, None, "between its neighbors it is already");
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("b.rs")));
}

/// A tab that did not show is dragged out of its group: the group shows again
/// what it showed before the press, which picked that tab. Put to another
/// place of its strip, the tab stays picked.
///
/// Red when a person who drags the tab of c.rs beside a.rs, which they look at,
/// finds b.rs at the place of a.rs.
#[test]
fn a_group_shows_again_what_it_showed_before_a_drag() {
    // Beside its own group, then into another one, each at the lift.
    for to in [(680.0, 200.0), (100.0, 200.0)] {
        let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
        let [a, b, c]: [NodeId; 3] = ["a.rs", "b.rs", "c.rs"].map(|path| fx.pane_of(path));
        let from: (f32, f32) = tab_center(&fx, c);
        fx.touch(Phase::Down, from.0, from.1);
        assert!(fx.rt.has(fx.tab(c), SELECTED) && !fx.rt.is_pane_shown(a), "the press shows it");
        fx.touch(Phase::Move, to.0, to.1);
        fx.touch(Phase::Up, to.0, to.1);
        assert_eq!([a, b, c].map(|pane| fx.rt.is_pane_shown(pane)), [true, false, true], "dropped at {to:?}");
        assert!(fx.rt.has(fx.tab(a), SELECTED) && !fx.rt.has(fx.tab(b), SELECTED));
        assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("c.rs")), "the one in use");
    }
    // Along its strip.
    let mut fx = Fx::work(&["a.rs", "b.rs", "c.rs"]);
    let (from, to): ((f32, f32), (f32, f32)) = (tab_center(&fx, fx.pane_of("c.rs")), tab_center(&fx, fx.pane_of("a.rs")));
    fx.drag(from, (to.0 - 8.0, to.1));
    assert!(fx.rt.is_pane_shown(fx.pane_of("c.rs")));
    // Into a window of its own, while the button is still down.
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let from: (f32, f32) = tab_center(&fx, fx.pane_of("c.rs"));
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, 450.0, -200.0);
    assert!(fx.rt.pane_window_of(&fx.page, fx.pane_of("c.rs")).is_some());
    assert_eq!(["a.rs", "b.rs"].map(|path| fx.rt.is_pane_shown(fx.pane_of(path))), [true, false]);
}

/// The item of the tab that is dragged goes: the drag ends.
#[test]
fn a_dragged_tab_whose_item_goes_drops_nowhere() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let from: (f32, f32) = tab_center(&fx, fx.pane_of("b.rs"));
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, 100.0, 200.0);
    assert!(fx.mark().is_some());
    fx.open(&["a.rs"]);
    fx.frame();
    fx.touch(Phase::Move, 110.0, 200.0);
    assert_eq!(fx.mark(), None);
    fx.touch(Phase::Up, 110.0, 200.0);
    assert_eq!(fx.rect("files").w.0, 200.0);
    // The panes lie as after a press on that tab, with no drag.
    let mut pressed = Fx::work(&["a.rs", "b.rs"]);
    pressed.tap_tab(pressed.pane_of("b.rs"));
    pressed.open(&["a.rs"]);
    pressed.frame();
    assert_eq!(fx.rt.save_layout(&fx.page), pressed.rt.save_layout(&pressed.page));
    // Another item takes its row at once: that one is not dragged.
    let from: (f32, f32) = tab_center(&fx, fx.pane_of("a.rs"));
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, 100.0, 200.0);
    assert!(fx.mark().is_some());
    fx.open(&["b.rs"]);
    fx.frame();
    fx.touch(Phase::Move, 110.0, 200.0);
    assert_eq!(fx.mark(), None);
    fx.touch(Phase::Up, 110.0, 200.0);
    assert_eq!(fx.rect_of(fx.pane_of("b.rs")).w.0, 500.0);
}

/// Panes of one size each, with no `fill`: the last one took what was left,
/// and half of THAT goes to a pane dropped beside it.
#[test]
fn half_of_what_was_left_goes_to_a_dropped_pane() {
    let mut fx = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane one title=\"one\", width=500 { } Pane two title=\"two\", width=100 { } Pane three title=\"three\", width=100 { } } } }");
    let one: NodeId = fx.id("one");
    fx.drag(tab_center(&fx, one), (980.0, 200.0));
    assert_eq!((fx.rect("two").x.0, fx.rect("two").w.0), (0.0, 100.0));
    assert_eq!((fx.rect("three").w.0, fx.rect("one").w.0), (700.5, 199.5), "the place `one` left goes to `three`");
}

/// A split that is left in a split of the same way becomes part of it: a
/// bar moves the two panes beside it and no other.
#[test]
fn a_row_left_in_a_row_is_one_row() {
    let mut fx = Fx::new("View v { Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title } layout Row { Pane one title=\"one\" { } Column { Pane two title=\"two\" { } Pane three title=\"three\" { } } } } }");
    let three: NodeId = fx.id("three");
    let two: RectEpx = fx.rect("two");
    fx.drag(tab_center(&fx, three), (two.right().0 - 12.0, two.center().y.0));
    let (two, three): (RectEpx, RectEpx) = (fx.rect("two"), fx.rect("three"));
    assert_eq!((two.y, two.h), (three.y, three.h), "side by side");
    assert!((fx.rect("one").w.0 - 500.0).abs() < 1.0 && (two.w.0 - three.w.0).abs() < 0.01);
    let bar: f32 = fx.rect("one").right().0;
    fx.touch(Phase::Down, bar, 200.0);
    fx.touch(Phase::Up, bar - 100.0, 200.0);
    assert!((fx.rect("two").w.0 - two.w.0 - 100.0).abs() < 0.1);
    assert!((fx.rect("three").w.0 - three.w.0).abs() < 0.1, "the third stands still");
}

/// A finger that moves at once scrolls the strip; one that held the tab
/// still drags it.
#[test]
fn a_finger_drags_a_tab_it_held() {
    for held_sec in [0.1, 0.6] {
        let mut fx = Fx::work(&["a.rs", "b.rs"]);
        let outline: NodeId = fx.id("outline");
        let from: (f32, f32) = tab_center(&fx, outline);
        let mut t: f64 = fx.t;
        let mut finger = |fx: &mut Fx, phase: Phase, at: (f32, f32), after: f64| {
            t += after;
            fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(at.0, at.1), t, id: 1, tool: Tool::Finger, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
            fx.frame();
        };
        finger(&mut fx, Phase::Down, from, 0.0);
        finger(&mut fx, Phase::Move, (450.0, 200.0), held_sec);
        assert_eq!(fx.mark().is_some(), held_sec > 0.5);
        finger(&mut fx, Phase::Up, (450.0, 200.0), 0.1);
        assert_eq!(fx.rect_of(outline).x.0, if held_sec > 0.5 { 201.0 } else { 702.0 });
    }
}

/// A hot reload keeps the layout a person made; with none made, an edit of
/// the file's layout shows at once.
#[test]
fn a_hot_reload_keeps_the_layout() {
    let saved_file: String = WORK.replace("width=200, min_width=100", "width=260, min_width=100");
    let reload = |fx: &mut Fx| {
        let mut page: Page = compile(&saved_file, &|_| None).page;
        let rt: Runtime = fx.rt.carried_to(&fx.page, &mut page).expect("the same node list");
        (fx.page, fx.rt, fx.kept) = (page, rt, KeptFrame::default());
        fx.frame();
    };
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    reload(&mut fx);
    assert_eq!(fx.rect("files").w.0, 260.0);
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 440.0);

    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    fx.touch(Phase::Down, 200.0, 200.0);
    fx.touch(Phase::Up, 150.0, 200.0);
    fx.tap_tab(fx.pane_of("b.rs"));
    reload(&mut fx);
    assert_eq!(fx.rect("files").w.0, 150.0);
    assert!(fx.rt.has(fx.tab(fx.pane_of("b.rs")), SELECTED));
    assert_eq!(fx.rect_of(fx.pane_of("b.rs")).w.0, 550.0);
}

/// Handing the same items again moves nothing, and a frame after it does
/// no layout.
#[test]
fn the_same_items_again_move_nothing() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    fx.frame();
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let stats = fx.rt.debug_layout_stats();
    assert!(!stats.full && stats.placed == 0, "{stats:?}");
}

/// A step of the bar inside the right column lays out that column alone.
#[test]
fn a_bar_step_lays_out_its_own_split() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    fx.frame();
    fx.touch(Phase::Down, 850.0, 300.0);
    fx.touch(Phase::Move, 850.0, 280.0);
    assert_eq!(fx.rect("problems").h.0, 90.0, "the bar moved");
    let stats = fx.rt.debug_layout_stats();
    assert!(!stats.full && stats.roots == 1 && stats.placed < 30, "{stats:?} of {} nodes", fx.page.nodes.len());
}

/// A Dock that fills a widget's `slot` is the page's own: a widget with a
/// frame around it needs no Dock in its body.
#[test]
fn a_dock_fills_a_widgets_slot() {
    let body: &str = WORK.strip_prefix("View v {").and_then(|rest| rest.trim_end().strip_suffix('}')).expect("one View");
    let mut fx = Fx::new(&format!("widget Frame {{ Panel around width=fill, height=fill, padding=10 {{ slot body width=fill, height=fill }} }}\nView v {{ Frame frame width=fill, height=fill {{ slot body {{ {body} }} }} }}"));
    fx.open(&["a.rs"]);
    fx.frame();
    assert_eq!(fx.rect("files"), RectEpx::new(10.0, 40.0, 200.0, 351.0));
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).x.0, 211.0);
    let files: NodeId = fx.id("files");
    fx.set_visible(files, false);
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).x.0, 10.0);
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    assert!(saved.parts.contains_key("work"), "{saved:?}");
}

/// What the build refuses, and that it says what to write.
#[test]
fn the_build_refuses_what_a_dock_cannot_be() {
    let dock = |body: &str| -> String { format!("View v {{ Dock work {{ template Tab $title=\"\" {{ Label text=$title }} {body} }} }}") };
    let refused = [
        ("View v { Dock work { layout Row { Pane a { } } } }".to_string(), "template Tab"),
        ("View v { Dock { template Tab { Label text=\"x\" } layout Row { Pane a { } } } }".to_string(), "needs a name"),
        (dock("Pane a { }"), "`layout` block"),
        (dock("layout Row { }"), "no `Pane`"),
        (dock("layout Row { Pane a { } Splitter Pane b { } }"), "bars by itself"),
        (dock("layout Row { Pane a height=20 { } }"), "`width=`"),
        (dock("layout Row { Pane a width=hug { } }"), "number"),
        (dock("layout Row { Pane { } }"), "needs a name"),
        (dock("layout Row { Pane a name=\"x\" { } }"), "no word of a Pane"),
        (dock("layout Row { Pane a visibility=space_only { } }"), "keeps no room"),
        (dock("layout Row { Tabs t { repeat r by $item.id { Pane a visibility=gone { } } } }"), "hide every one"),
        (dock("layout Row { Tabs t background=#FFFFFF { Pane a { } } }"), "template TabBar"),
        (dock("layout Row { Tabs { Pane a { } } }"), "needs a name"),
        (dock("layout Row { Tabs t { Tab a } }"), "write a `Pane`"),
        (dock("layout Row { repeat r by $item.id { Pane a { } } }"), "in a `Tabs`"),
        (dock("layout Row { Tabs t { repeat r { Pane a { } } } }"), "needs `by`"),
        (dock("layout Row { Label text=\"x\" }"), "inside a `Pane`"),
        (dock("template Tabs height=30 layout Row { Pane a { } }"), "`template TabBar`"),
        (dock("template TabBar { Tab a } layout Row { Pane a { } }"), "stands after the last tab"),
        (dock("template TabBar { repeat r { Button b text=\"x\" } } layout Row { Pane a { } }"), "stands after the last tab"),
        (dock("template TabBar $a=\"\" { } layout Row { Pane a { } }"), "takes no parameters"),
        (dock("template Splitter { Button b text=\"x\" } layout Row { Pane a { } }"), "holds nothing"),
        ("View v { Pane a { } }".to_string(), "of a `Dock`"),
    ];
    // A `when` has no say in it: the Dock keeps what is hidden.
    let by_when: Vec<String> = messages("View v { Dock work { template Tab $title=\"\" { Label text=$title } layout Row { Pane a title=\"A\" { } } }\n when screen.portrait { a.visibility = gone } }");
    assert!(by_when.iter().any(|message| message.contains("`visibility=` is not a Pane word")), "{by_when:#?}");
    for (src, says) in &refused {
        let messages: Vec<String> = messages(src);
        assert!(messages.iter().any(|message| message.starts_with("G7028") && message.contains(says)), "{src}\nwanted `{says}` in {messages:#?}");
    }
    assert!(messages(WORK).is_empty(), "{:#?}", messages(WORK));
}

/// The corner of the first pane window's boxes, beside the page.
const APART: f32 = gogo_ui::dock::PANE_WINDOWS_APART_EPX;

/// How high the title bar is that a Dock draws on a pane window.
const BAR: f32 = 36.0;

/// A pane moves into a pane window of its own: its boxes lie beside the page,
/// as large as the window, with its tab over it, and a point there finds the
/// pane. The Dock itself goes on without it. Closed, the window gives the pane
/// back where a new pane of its line opens.
///
/// Red when a pane in another window is cut by the boxes around its Dock,
/// makes the page larger, or is lost when its window closes.
#[test]
fn a_pane_moves_into_a_window_of_its_own() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let before: RectEpx = fx.rect("v");
    assert!(!fx.rt.take_pane_windows_news());
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
    fx.frame();
    assert!(fx.rt.take_pane_windows_news() && !fx.rt.take_pane_windows_news(), "said once");
    let place: RectEpx = RectEpx::new(APART, 0.0, 600.0, 300.0);
    assert_eq!(fx.rt.pane_windows(&fx.page), vec![gogo_ui::dock::PaneWindowLook { id: window, dock: fx.id("work"), place, pane: b, at_desktop: None }]);
    assert_eq!(fx.rect_of(b), RectEpx::new(APART, BAR, 600.0, 300.0 - BAR), "under its window's bar, in all the rest of its window");
    let tab: RectEpx = fx.rect_of(fx.tab(b));
    assert!(tab.x.0 >= APART && tab.y.0 >= 0.0 && tab.bottom().0 == BAR, "its tab is in the bar, on the pane: {tab:?}");
    assert_eq!((fx.rect("v"), fx.rect_of(a)), (before, RectEpx::new(201.0, 30.0, 500.0, 371.0)), "the page is as large as it was, and a.rs shows in the Dock");
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("b.rs")), "the pane in use");
    let found: Option<NodeId> = gogo_ui::hit(&fx.page, fx.kept.frame(), PointEpx::new(APART + 300.0, 150.0), true);
    assert!(found.is_some_and(|node| fx.page.is_under(node, b)), "a point in the window finds the pane: {found:?}");
    assert!(fx.draws.iter().any(|draw| matches!(draw, Draw::Text { rect, .. } if rect.x.0 >= APART)), "its words are drawn there");

    // The window is sized: its boxes follow.
    assert!(fx.rt.set_pane_window_place(window, RectEpx::new(APART, 0.0, 800.0, 500.0)));
    fx.frame();
    assert_eq!(fx.rect_of(b), RectEpx::new(APART, BAR, 800.0, 500.0 - BAR));

    // Its one pane has no other window to go to.
    assert_eq!(fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(100.0, 100.0)), None);

    assert!(fx.rt.close_pane_window(&fx.page, window));
    fx.frame();
    assert!(fx.rt.take_pane_windows_news() && fx.rt.pane_windows(&fx.page).is_empty());
    assert!(fx.rt.pick_tab(&fx.page, fx.dock(), &file("b.rs")));
    fx.frame();
    assert_eq!(fx.rect_of(b), RectEpx::new(201.0, 30.0, 500.0, 371.0), "back among the open files");
    let lefts: Vec<f32> = fx.lefts(&["a.rs", "b.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < 700.0, "{lefts:?}");
}

/// A pane window has the Dock's own places: a pane dragged into it joins its
/// group, one dropped at its side lies beside, and its last pane dragged back
/// into the Dock closes it.
///
/// Red when a pane window holds one group of tabs and no more.
#[test]
fn panes_are_arranged_in_a_pane_window() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("a window");
    fx.frame();
    // Into the middle of the window: behind a tab of its group.
    fx.drag(tab_center(&fx, a), (APART + 300.0, 165.0));
    assert_eq!(fx.rect_of(a), RectEpx::new(APART, BAR, 600.0, 300.0 - BAR));
    assert!(fx.rect_of(fx.tab(b)).x < fx.rect_of(fx.tab(a)).x);
    // To its right side: half of it, a bar between.
    let (mark, _) = fx.drag(tab_center(&fx, a), (APART + 590.0, 165.0));
    assert!(mark.is_some_and(|mark| mark.x.0 > APART + 290.0), "{mark:?}");
    let (left, right): (RectEpx, RectEpx) = (fx.rect_of(b), fx.rect_of(a));
    assert!(left.x.0 == APART && left.right() < right.x && right.right().0 == APART + 600.0, "{left:?} {right:?}");
    assert_eq!(fx.rt.pane_windows(&fx.page).len(), 1);
    // Two groups: each has its tabs over its panes again, under the bar.
    let (tab_b, tab_a): (RectEpx, RectEpx) = (fx.rect_of(fx.tab(b)), fx.rect_of(fx.tab(a)));
    assert!(tab_b.y.0 == BAR && tab_a.y.0 == BAR && tab_b.bottom() == left.y && tab_a.x >= right.x, "{tab_b:?} {tab_a:?}");
    // Both back into the Dock: the window closes with its last pane. That
    // one's tab takes the window along, and the host lands the window where
    // the person lets go of it.
    fx.drag(tab_center(&fx, a), (450.0, 200.0));
    assert_eq!(fx.rt.pane_windows(&fx.page).len(), 1);
    let window = fx.rt.pane_windows(&fx.page)[0].id;
    let from: (f32, f32) = tab_center(&fx, b);
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, 450.0, 200.0);
    assert!(fx.rt.take_held_pane_window(window).is_some(), "the window follows the pointer");
    fx.touch(Phase::Up, 450.0, 200.0);
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), window, PointEpx::new(450.0, 200.0)));
    fx.frame();
    assert!(fx.rt.pane_windows(&fx.page).is_empty());
    assert_eq!(fx.rect_of(b), RectEpx::new(201.0, 30.0, 500.0, 371.0));
}

/// `WORK` with a Dock whose line lets its panes go into windows of their
/// own: only such a Dock is built with the boxes of pane windows.
fn work_page_with_pane_windows() -> String {
    WORK.replace("Dock work width=fill", "Dock work can_drag_pane_to_new_window=true, width=fill")
}

/// `work_page_with_pane_windows` with `paths` open.
fn work_with_pane_windows(paths: &[&str]) -> Fx {
    let mut fx = Fx::new(&work_page_with_pane_windows());
    fx.open(paths);
    fx.frame();
    fx
}

/// A tab dragged out of a Dock that says `can_drag_pane_to_new_window=true` gets a pane
/// window, as large as the group it left, with the middle of its tab under
/// the pointer: a host opens a window there and moves it with the pointer.
/// The one pane of a pane window stays in it, and a Dock without the word
/// keeps its panes.
///
/// Red when a tab dragged off the program's window to another monitor does
/// nothing, or when a pane leaves a Dock whose file never said it may.
#[test]
fn a_tab_dragged_out_of_its_dock_gets_a_pane_window() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let b: NodeId = fx.pane_of("b.rs");
    let tab: RectEpx = fx.rect_of(fx.tab(b));
    let from: (f32, f32) = tab_center(&fx, b);
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, from.0, -20.0);
    assert!(fx.rt.pane_windows(&fx.page).is_empty(), "20 epx over the Dock: the hand shook");
    fx.touch(Phase::Move, from.0, -30.0);
    let windows = fx.rt.pane_windows(&fx.page);
    assert_eq!(windows.len(), 1, "30 epx over it: the pane has a window");
    assert_eq!((windows[0].pane, windows[0].place), (b, RectEpx::new(APART, 0.0, 500.0, 401.0 - 30.0 + BAR)), "its pane as large as it was among the open files: the bar takes the room of the strip");
    assert_eq!(fx.mark(), None, "the drag is over");
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), Some(PointEpx::new(tab.w.0 / 2.0, BAR - tab.h.0 / 2.0)), "the middle of its tab, which stands on the lower edge of the window's bar, is under the pointer");
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), None, "said once");
    assert!(fx.touch(Phase::Up, from.0, -30.0).is_empty());
    assert_eq!(fx.rt.pane_windows(&fx.page).len(), 1);

    // All its window shows: dragged, its tab takes the window along. The
    // pointer holds that window again, and no other is made.
    let from: (f32, f32) = tab_center(&fx, b);
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, from.0, from.1 + 30.0);
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), None, "30 epx from the tab's middle is 15 from the tab: the hand shook");
    fx.touch(Phase::Move, from.0, from.1 + 45.0);
    assert!(fx.rt.take_pane_windows_news(), "the host hears of it");
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), Some(PointEpx::new(from.0 - APART, from.1 + 45.0)), "the point of the window under the pointer");
    assert_eq!(fx.mark(), None, "the drag is over");
    fx.touch(Phase::Up, from.0, from.1 + 45.0);
    assert_eq!(fx.rt.pane_windows(&fx.page), windows);

    let mut plain = Fx::work(&["a.rs", "b.rs"]);
    let from: (f32, f32) = tab_center(&plain, plain.pane_of("b.rs"));
    plain.drag(from, (from.0, -60.0));
    assert!(plain.rt.pane_windows(&plain.page).is_empty(), "a Dock that does not say `can_drag_pane_to_new_window=true` keeps its panes");
    // Such a Dock is built with no box for a pane window: code moves no
    // pane of it out, and a layout saved with one puts the pane in the Dock.
    let plain_b: NodeId = plain.pane_of("b.rs");
    assert_eq!(plain.rt.move_pane_to_window(&plain.page, plain_b, gogo_ui::SizeEpx::new(600.0, 300.0)), None);
    assert!(plain.page.nodes.len() < fx.page.nodes.len(), "it has fewer nodes: {} and {}", plain.page.nodes.len(), fx.page.nodes.len());
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    plain.rt.restore_layout(&plain.page, &saved);
    plain.frame();
    plain.frame();
    assert!(plain.rt.pane_windows(&plain.page).is_empty() && plain.rect_of(plain_b).x.0 < APART, "b.rs is in the Dock: {:?}", plain.rect_of(plain_b));
}

/// The list of a DropDown in a pane window opens inside that window's
/// rectangle.
///
/// Red when a list opened in a pane's own window shows in the program's
/// first window instead: gogo moved it into the page.
#[test]
fn a_list_opened_in_a_pane_window_stays_in_it() {
    let mut fx = Fx::new(
        "View v {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title=\"\" { Label title text=$title }
        template TabBar height=30
        layout Row {
            Pane files title=\"Files\", width=200 { Label inFiles text=\"files\" }
            Pane sizes title=\"Sizes\" {
                Panel room width=fill, height=fill {
                    DropDown size value=small, halign=right, valign=bottom, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Larger than all the others\" }
                }
            }
        }
    }
}
",
    );
    let place: RectEpx = RectEpx::new(APART, 0.0, 300.0, 200.0);
    fx.rt.move_pane_to_window(&fx.page, fx.id("sizes"), place.size()).expect("a window");
    fx.frame();
    let at: PointEpx = fx.rect("size").center();
    assert!(place.contains(at), "{at:?}");
    // No `Fx::frame` from here: it compares with a layout that seats no list.
    for phase in [Phase::Down, Phase::Up] {
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t: fx.t, id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        for _ in 0..2 {
            fx.rt.tick(&mut fx.page, DT);
            fx.kept.frame_retained(&mut fx.rt, &mut fx.page, fx.view, &FixedAdvance, &mut fx.draws, None);
        }
    }
    assert!(fx.rt.is_menu_open());
    let row: RectEpx = fx.rect("large");
    assert!(row.w > gogo_ui::Epx(20.0) && row.x >= place.x && row.right() <= place.right() && row.y >= place.y && row.bottom() <= place.bottom(), "{row:?}");
}

/// In a page that shows twice as large, a pane window is still as large as
/// its window: the host says that size in the page's epx.
///
/// Red when a pane in its own window is laid out twice as wide as the
/// window, and half of it is cut off.
#[test]
fn a_pane_window_of_a_zoomed_page_is_as_large_as_its_window() {
    let mut fx = Fx::loaded(&work_page_with_pane_windows());
    fx.rt.set_prop_instant(NodeId::new(0), gogo_ui::prop::ZOOM, 2.0);
    fx.frame();
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let b: NodeId = fx.pane_of("b.rs");
    fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("a window");
    fx.frame();
    let pane: RectEpx = fx.rect_of(b);
    assert_eq!((pane.x.0, pane.w.0, pane.bottom().0), (APART, 600.0, 300.0), "{pane:?}");
}

/// Where the host's windows follow the pointer, a tab has its window as soon
/// as the pointer takes it out of its strip, as far out as a press may
/// shake: along the strip it goes to another place there, with a line. The
/// one tab of a pane window takes that window along at the first step of
/// its drag.
///
/// Red when a tab has to be dragged past the edge of the whole window
/// before it is seen to leave: 200 epx and more along a wide strip.
#[test]
fn a_tab_dragged_out_of_its_strip_gets_a_window_that_follows_the_pointer() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    fx.input.set_can_windows_follow_pointer(true);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let tab: RectEpx = fx.rect_of(fx.tab(b));
    let from: (f32, f32) = tab_center(&fx, b);
    fx.touch(Phase::Down, from.0, from.1);
    // Along its strip, over the first half of the tab before it.
    fx.touch(Phase::Move, fx.rect_of(fx.tab(a)).x.0 + 2.0, from.1);
    assert!(fx.mark().is_some_and(|line| line.w.0 <= 3.0) && fx.rt.pane_windows(&fx.page).is_empty(), "a line before a.rs, and no window: {:?}", fx.mark());
    // Under its strip, which is as tall as its tabs.
    fx.touch(Phase::Move, from.0, tab.bottom().0 + 3.0);
    assert!(fx.rt.pane_windows(&fx.page).is_empty(), "3 epx under the strip: the hand shook");
    fx.touch(Phase::Move, from.0, tab.bottom().0 + 5.0);
    let windows = fx.rt.pane_windows(&fx.page);
    assert_eq!(windows.len(), 1, "5 epx under it: the pane has a window");
    assert_eq!((windows[0].pane, windows[0].place), (b, RectEpx::new(APART, 0.0, 500.0, 401.0 - 30.0 + BAR)));
    assert_eq!(fx.mark(), None, "the drag is over: the host moves the window");
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), Some(PointEpx::new(tab.w.0 / 2.0, BAR - tab.h.0 / 2.0)), "the middle of its tab is under the pointer");
    fx.touch(Phase::Up, from.0, tab.bottom().0 + 5.0);
    assert_eq!((fx.rt.pane_windows(&fx.page).len(), fx.rect_of(a)), (1, RectEpx::new(201.0, 30.0, 500.0, 371.0)), "a.rs stays in the Dock");

    // The one tab of that window: the window follows the pointer at once.
    let from: (f32, f32) = tab_center(&fx, b);
    fx.touch(Phase::Down, from.0, from.1);
    fx.touch(Phase::Move, from.0 + 4.0, from.1);
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), None, "4 epx: a press that shook");
    fx.touch(Phase::Move, from.0 + 5.0, from.1);
    assert_eq!(fx.rt.take_held_pane_window(windows[0].id), Some(PointEpx::new(from.0 + 5.0 - APART, from.1)), "still on its tab, and the window is held");
    fx.touch(Phase::Up, from.0 + 5.0, from.1);
    assert_eq!(fx.rt.pane_windows(&fx.page), windows, "the same window, and no other");
}

/// A pane window let go over the tabs of another pane window, which sit in
/// that window's title bar, lands among them: one pane alone goes between
/// the two tabs nearest the pointer, as its tab dragged there would, and a
/// line shows where.
///
/// Red when a file's window let go on the tabs of another file's window
/// stays a window: nothing happens.
#[test]
fn a_pane_window_let_go_over_tabs_in_a_title_bar_lands_between_them() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let size = gogo_ui::SizeEpx::new(600.0, 300.0);
    let of_b = fx.rt.move_pane_to_window(&fx.page, b, size).expect("a window");
    let of_a = fx.rt.move_pane_to_window(&fx.page, a, size).expect("a second window");
    fx.frame();
    // The first half of b.rs's tab, in the bar of its window.
    let tab_b: RectEpx = fx.rect_of(fx.tab(b));
    assert!(tab_b.x.0 == APART && tab_b.bottom().0 == BAR, "{tab_b:?}");
    let before_b: PointEpx = PointEpx::new(tab_b.x.0 + 2.0, tab_b.center().y.0);
    assert!(fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), of_a, Some(before_b)), "a drop there lands");
    assert!(fx.mark().is_some_and(|line| line.w.0 <= 3.0 && line.bottom().0 <= BAR), "a line in the bar, before b.rs: {:?}", fx.mark());
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_a, before_b));
    fx.frame();
    assert_eq!(fx.rt.pane_windows(&fx.page).iter().map(|window| window.id).collect::<Vec<_>>(), vec![of_b], "one window holds both");
    let (tab_a, tab_b): (RectEpx, RectEpx) = (fx.rect_of(fx.tab(a)), fx.rect_of(fx.tab(b)));
    assert!(tab_a.x < tab_b.x && tab_a.bottom().0 == BAR && tab_b.bottom().0 == BAR, "a.rs before b.rs, both in the bar: {tab_a:?} {tab_b:?}");
    assert_eq!(fx.rect_of(a), RectEpx::new(APART, BAR, 600.0, 300.0 - BAR), "a.rs shows");
}

/// A pane window let go over the Dock lands there, as a group dragged by its
/// strip does; over another pane window it joins that one; anywhere else it
/// stays a window.
///
/// Red when a pane in its own window can come back into the Dock only by
/// closing that window, or when two panes cannot share one window.
#[test]
fn a_pane_window_let_go_over_the_dock_lands_there() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let size = gogo_ui::SizeEpx::new(600.0, 300.0);
    let of_b = fx.rt.move_pane_to_window(&fx.page, b, size).expect("a window");
    let of_a = fx.rt.move_pane_to_window(&fx.page, a, size).expect("a second window");
    fx.frame();
    assert_eq!(fx.rt.pane_windows(&fx.page).len(), 2);
    assert!(!fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_a, PointEpx::new(450.0, 3000.0)), "beside every window: it stays one");
    // Over the other pane window: behind its tab.
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_a, PointEpx::new(APART + 300.0, 165.0)));
    fx.frame();
    let windows = fx.rt.pane_windows(&fx.page);
    assert_eq!(windows.iter().map(|window| window.id).collect::<Vec<_>>(), vec![of_b], "one window holds both");
    assert!(fx.rect_of(fx.tab(a)).x > fx.rect_of(fx.tab(b)).x && fx.rect_of(a).x.0 == APART, "{:?}", fx.rect_of(a));
    // Over the open files of the Dock: both panes are back.
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_b, PointEpx::new(450.0, 200.0)));
    fx.frame();
    assert!(fx.rt.take_pane_windows_news() && fx.rt.pane_windows(&fx.page).is_empty());
    let lefts: Vec<f32> = fx.lefts(&["c.rs", "b.rs", "a.rs"]);
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2] && lefts[2] < 700.0, "after the tab that stayed: {lefts:?}");
    // One with a `width=` of its own is as wide as its window was.
    let files: NodeId = fx.id("files");
    let of_files = fx.rt.move_pane_to_window(&fx.page, files, gogo_ui::SizeEpx::new(160.0, 300.0)).expect("a window");
    fx.frame();
    let room: RectEpx = fx.rect_of(fx.pane_of("a.rs"));
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_files, PointEpx { x: room.right() - Epx(12.0), y: Epx(200.0) }));
    fx.frame();
    assert_eq!((fx.rect_of(files).w.0, fx.rect_of(files).right()), (160.0, room.right()));
}

/// A pane window with two groups side by side lands whole: beside a place
/// of the Dock its groups lie as they did, and behind a place's tabs its
/// panes are tabs there. While its window is held over the Dock, the Dock
/// shows the mark of where it lands.
///
/// Red when a window that holds a file beside a terminal comes back into
/// the Dock only by its close button, or when a person who moves a pane's
/// window over the Dock sees nothing of where it goes.
#[test]
fn a_pane_window_with_two_groups_lands_whole_under_its_mark() {
    // b.rs and a.rs side by side in one pane window; c.rs stays in the Dock.
    let two_groups = || {
        let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
        let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
        let size = gogo_ui::SizeEpx::new(600.0, 300.0);
        let of_b = fx.rt.move_pane_to_window(&fx.page, b, size).expect("a window");
        let of_a = fx.rt.move_pane_to_window(&fx.page, a, size).expect("a second window");
        fx.frame();
        assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), of_a, PointEpx::new(APART + 580.0, 165.0)), "into the right half of the other window");
        fx.frame();
        assert!(fx.rect_of(a).x > fx.rect_of(b).x && fx.rect_of(b).x.0 == APART && fx.rect_of(b).w.0 > 0.0, "side by side: {:?} {:?}", fx.rect_of(b), fx.rect_of(a));
        (fx, of_b, a, b)
    };
    let (mut fx, window, a, b) = two_groups();
    let c: NodeId = fx.pane_of("c.rs");
    let files: RectEpx = fx.rect_of(c);

    // Held over the right of the open files: a tint of that half.
    let over_right: PointEpx = PointEpx::new(files.right().0 - 20.0, 200.0);
    assert!(fx.rt.drop_mark(&fx.page).is_none());
    assert!(fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), window, Some(over_right)));
    let Some(Draw::Quad { rect: mark, .. }) = fx.rt.drop_mark(&fx.page) else { panic!("a tint shows where it lands") };
    assert!(mark.x.0 > files.x.0 + 200.0 && mark.right() == files.right(), "the right half of {files:?}: {mark:?}");
    // Off the Dock and its windows, and let go of: no mark.
    assert!(!fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), window, Some(PointEpx::new(450.0, 3000.0))));
    assert!(fx.rt.drop_mark(&fx.page).is_none());
    assert!(fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), window, Some(over_right)));
    assert!(!fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), window, None));
    assert!(fx.rt.drop_mark(&fx.page).is_none());

    // Let go there: c.rs, b.rs, a.rs side by side in the Dock.
    assert!(fx.rt.show_pane_window_landing(&fx.page, fx.kept.rects(), window, Some(over_right)));
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), window, over_right));
    fx.frame();
    assert!(fx.rt.drop_mark(&fx.page).is_none(), "the mark goes with the drop");
    assert!(fx.rt.take_pane_windows_news() && fx.rt.pane_windows(&fx.page).is_empty());
    let (of_c, of_b, of_a): (RectEpx, RectEpx, RectEpx) = (fx.rect_of(c), fx.rect_of(b), fx.rect_of(a));
    assert!(of_c.x < of_b.x && of_b.x < of_a.x && of_a.right() <= files.right() && of_b.w.0 > 0.0 && of_a.w.0 > 0.0, "{of_c:?} {of_b:?} {of_a:?}");

    // Let go over the middle of the open files: tabs behind c.rs.
    let (mut fx, window, a, b) = two_groups();
    let c: NodeId = fx.pane_of("c.rs");
    let files: RectEpx = fx.rect_of(c);
    assert!(fx.rt.drop_pane_window_at(&fx.page, fx.kept.rects(), window, files.center()));
    fx.frame();
    assert!(fx.rt.pane_windows(&fx.page).is_empty());
    let lefts: Vec<f32> = [c, b, a].iter().map(|pane| fx.rect_of(fx.tab(*pane)).x.0).collect();
    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "one strip, in the order of the window's groups: {lefts:?}");
    assert_eq!(fx.rect_of(b), files, "the pane that showed first in the window shows");
}

/// A Dock whose line says `on:pane_from_outside=` shows its mark under a pane
/// of another page, hears the drop, and puts the pane its page then makes
/// where the mark was. A Dock without the word takes nothing.
///
/// Red when a file of one project let go over another project's panes does
/// nothing, or opens at the end of the tabs and not where the mark showed.
#[test]
fn a_pane_from_outside_lands_where_the_dock_showed_its_mark() {
    let mut fx = Fx::new(&WORK.replace("on:close=Closed {", "on:close=Closed, on:pane_from_outside=Arrived {"));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let dock: NodeId = fx.id("work");
    let files: RectEpx = fx.rect_of(fx.pane_of("a.rs"));
    let over_right: PointEpx = PointEpx::new(files.right().0 - 20.0, 200.0);

    // Held there: a tint of the right half of the open files.
    assert!(fx.rt.show_outside_pane_landing(&fx.page, fx.kept.rects(), Some(over_right)));
    let Some(Draw::Quad { rect: mark, .. }) = fx.rt.drop_mark(&fx.page) else { panic!("a tint shows where it lands") };
    assert!(mark.x.0 > files.x.0 + 200.0 && mark.right() == files.right(), "the right half of {files:?}: {mark:?}");
    assert!(!fx.rt.show_outside_pane_landing(&fx.page, fx.kept.rects(), Some(PointEpx::new(450.0, 3000.0))), "beside the Dock");
    assert!(fx.rt.drop_mark(&fx.page).is_none());
    assert!(fx.rt.show_outside_pane_landing(&fx.page, fx.kept.rects(), Some(over_right)));
    assert!(!fx.rt.show_outside_pane_landing(&fx.page, fx.kept.rects(), None));
    assert!(fx.rt.drop_mark(&fx.page).is_none());

    // Let go there: the Dock hears it, and nothing has moved.
    assert!(fx.rt.drop_outside_pane(&fx.page, fx.kept.rects(), PointEpx::new(450.0, 3000.0)).is_none());
    assert!(fx.rt.show_outside_pane_landing(&fx.page, fx.kept.rects(), Some(over_right)));
    let event = fx.rt.drop_outside_pane(&fx.page, fx.kept.rects(), over_right).expect("the Dock takes it");
    assert_eq!((event.node, event.kind, fx.page.handler_name(&event)), (dock, EventKind::PaneFromOutside, Some("Arrived")));
    assert!(fx.rt.drop_mark(&fx.page).is_none(), "the mark goes with the drop");
    // The page's code makes its panes for what came, then puts them there:
    // side by side with the files that were open, c.rs in front of d.rs.
    fx.open(&["a.rs", "b.rs", "c.rs", "d.rs"]);
    let (c, d): (NodeId, NodeId) = (fx.pane_of("c.rs"), fx.pane_of("d.rs"));
    assert!(fx.rt.land_panes_from_outside(&fx.page, &[c, d]));
    fx.frame();
    fx.frame();
    let (of_a, of_d): (RectEpx, RectEpx) = (fx.rect_of(fx.pane_of("a.rs")), fx.rect_of(d));
    assert!(of_d.x.0 > files.x.0 + 200.0 && of_d.right() == files.right() && of_a.x == files.x && of_a.right() <= of_d.x, "a.rs keeps the left half, d.rs shows in the right: {of_a:?} {of_d:?}");
    assert!(fx.rect_of(fx.tab(c)).x < fx.rect_of(fx.tab(d)).x && fx.rect_of(fx.tab(c)).x.0 > of_a.right().0 - 1.0, "c.rs is a tab in front of d.rs there");
    assert!(!fx.rt.land_panes_from_outside(&fx.page, &[c]), "no drop waits any more");

    // Without the word: no mark, no event.
    let mut plain = Fx::work(&["a.rs", "b.rs"]);
    assert!(!plain.rt.show_outside_pane_landing(&plain.page, plain.kept.rects(), Some(over_right)));
    assert!(plain.rt.drop_outside_pane(&plain.page, plain.kept.rects(), over_right).is_none());
}

/// A pane of another page let go outside every window of the program: a Dock
/// that takes panes from outside, and lets its own leave it, puts the pane its
/// page then makes into a pane window, where the host said on the desktop and
/// as large; with nothing said, as large as the group used last. A Dock that
/// keeps its panes takes nothing.
///
/// Red when a file dragged out of a project's tree onto the desktop does
/// nothing, or opens as a tab in the program's own window.
#[test]
fn a_pane_from_outside_lands_in_a_window_of_its_own() {
    let at: gogo_ui::dock::DesktopPoint = gogo_ui::dock::DesktopPoint { x: 2100, y: 80 };
    let size: gogo_ui::SizeEpx = gogo_ui::SizeEpx::new(480.0, 270.0);
    let place = gogo_ui::dock::DesktopPlace { corner: at, size };
    let takes = |src: &str| src.replace("on:close=Closed {", "on:close=Closed, on:pane_from_outside=Arrived {");
    let mut fx = Fx::new(&takes(&work_page_with_pane_windows()));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let files: RectEpx = fx.rect_of(fx.pane_of("a.rs"));
    let event = fx.rt.drop_outside_pane_in_window(&fx.page, fx.kept.rects(), Some(place)).expect("the Dock takes it");
    assert_eq!((event.node, event.kind, fx.page.handler_name(&event)), (fx.id("work"), EventKind::PaneFromOutside, Some("Arrived")));
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    let c: NodeId = fx.pane_of("c.rs");
    assert!(fx.rt.land_panes_from_outside(&fx.page, &[c]));
    fx.frame();
    fx.frame();
    let windows = fx.rt.pane_windows(&fx.page);
    assert_eq!(windows.iter().map(|window| (window.pane, window.at_desktop)).collect::<Vec<_>>(), [(c, Some(at))]);
    assert_eq!(windows[0].place.size(), size, "as large as the host said");
    assert!(windows[0].place.contains(fx.rect_of(c).center()), "c.rs shows there");
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w, files.w, "the files that were open stay where they are");

    // A host that says no place: as large as the files that are open.
    let mut anywhere = Fx::new(&takes(&work_page_with_pane_windows()));
    anywhere.open(&["a.rs", "b.rs"]);
    anywhere.frame();
    anywhere.rt.drop_outside_pane_in_window(&anywhere.page, anywhere.kept.rects(), None).expect("the Dock takes it");
    anywhere.open(&["a.rs", "b.rs", "c.rs"]);
    let c: NodeId = anywhere.pane_of("c.rs");
    assert!(anywhere.rt.land_panes_from_outside(&anywhere.page, &[c]));
    anywhere.frame();
    let windows = anywhere.rt.pane_windows(&anywhere.page);
    assert!(windows[0].at_desktop.is_none() && windows[0].place.w == files.w && windows[0].place.h.0 >= files.h.0, "{:?} {files:?}", windows[0].place);

    let mut keeps = Fx::new(&takes(WORK));
    keeps.open(&["a.rs"]);
    keeps.frame();
    assert!(keeps.rt.drop_outside_pane_in_window(&keeps.page, keeps.kept.rects(), Some(place)).is_none(), "no pane leaves this Dock");
}

/// A list in a pane of a Dock has a row with the key a pane has: the Dock's
/// row of that key is the pane, and the list's is its own.
///
/// Red when a page that lists its notes in one pane, and opens them in others,
/// puts a note's page into a row of the list.
#[test]
fn a_docks_rows_are_its_panes_not_those_of_a_list_in_one() {
    let src: &str = "View v {
    Dock work width=fill, height=fill {
        template Tab $title=\"\" { Label title text=$title }
        layout Row {
            Pane side title=\"Names\", width=200 {
                List names width=fill, height=fill {
                    empty { }
                    repeat rows by $item.name { ListItem name { Label text=$item.name } }
                }
            }
            Tabs editors {
                repeat open by $item.name { Pane note title=$item.name { Label body text=$item.name } }
                empty { Label nothing text=\"Nothing is open\" }
            }
        }
    }
}
";
    let compiled = gogo_ui::compile(src, &|_| None);
    assert!(compiled.diags.is_empty(), "{:#?}", compiled.diags);
    let (mut page, key) = (compiled.page, ItemKey::Str("c".to_string()));
    let mut rt = gogo_ui::Runtime::new(&page);
    let item = Item::Record(vec![("name".to_string(), ItemValue::Str("c".to_string()))]);
    let node = |page: &gogo_ui::Page, name: &str| page.find(name).unwrap_or_else(|| panic!("no `{name}`"));
    for repeat in ["rows", "open"] {
        let repeat: NodeId = node(&page, repeat);
        rt.set_items(&mut page, repeat, std::slice::from_ref(&item)).expect("one item");
    }
    let kind_of = |list: &str| rt.row_for_key(&page, node(&page, list), &key).map(|row| page.nodes[row.index()].kind);
    assert_eq!((kind_of("work"), kind_of("names")), (Some(gogo_ui::Kind::Pane), Some(gogo_ui::Kind::ListItem)));
}

/// The open files are closed, and a pane that keeps its width lies beside
/// their empty place. A pane from outside let go over that place shows there.
///
/// Red when a file dragged out of a project's tree onto "Press a file to open
/// it" is open and shows nowhere: the page makes its pane in the group used
/// last, and the empty one went with that.
#[test]
fn a_pane_from_outside_lands_in_an_empty_group() {
    let mut fx = Fx::new(&WORK.replace("on:close=Closed {", "on:close=Closed, on:pane_from_outside=Arrived {"));
    fx.open(&["a.rs", "tree"]);
    fx.frame();
    let (a, tree): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("tree"));
    assert!(fx.rt.keep_pane_width(tree));
    assert!(fx.rt.move_pane_beside(&fx.page, tree, a, Side::Right));
    fx.frame();
    let of_a: RectEpx = fx.rect_of(a);
    fx.open(&["tree"]);
    fx.frame();
    let beside: RectEpx = fx.rect_of(fx.pane_of("tree"));
    assert!(beside.x.0 > of_a.x.0 + 50.0, "the place of a.rs is empty beside it: {beside:?}");

    for at in [PointEpx::new(of_a.x.0 + 4.0, 200.0), of_a.center()] {
        fx.open(&["tree"]);
        fx.frame();
        fx.rt.drop_outside_pane(&fx.page, fx.kept.rects(), at).expect("the Dock takes it");
        fx.open(&["tree", "c.rs"]);
        let c: NodeId = fx.pane_of("c.rs");
        assert!(fx.rt.land_panes_from_outside(&fx.page, &[c]));
        fx.frame();
        fx.frame();
        let of_c: RectEpx = fx.rect_of(c);
        assert!(of_c.w.0 > 50.0 && of_c.x == of_a.x && of_c.right() <= fx.rect_of(fx.pane_of("tree")).x, "c.rs at the left of the tree: {of_c:?}");
    }
}

/// The label beside a pointer that drags something: under it to the right,
/// and whole inside the window near an edge, or with the pointer outside. A
/// long name is cut.
///
/// Red when a person who drags a file near the right edge of the window, or
/// out of it, no longer sees what they hold.
#[test]
fn the_label_of_a_drag_stays_in_the_window() {
    let mut fx = Fx::work(&["a.rs"]);
    let room: RectEpx = RectEpx::new(0.0, 0.0, 900.0, 600.0);
    let label = gogo_ui::DragPlate::new(&mut fx.page, fx.rt.resolved(), &gogo_ui::DragLabel { name: "main.rs", hint: "", icon: None }, &FixedAdvance);
    let plate = |label: &gogo_ui::DragPlate, x: f32, y: f32| -> RectEpx {
        let mut plate: RectEpx = RectEpx::ZERO;
        label.draws(PointEpx::new(x, y), room, |draws| {
            let [_, Draw::Quad { rect, .. }, ..] = draws else { panic!("a plate under the words") };
            plate = *rect;
        });
        plate
    };
    let free: RectEpx = plate(&label, 300.0, 200.0);
    assert!(free.x.0 > 300.0 && free.y.0 > 200.0 && free.x.0 < 330.0 && free.y.0 < 230.0, "beside the pointer, not under it: {free:?}");
    for (x, y) in [(895.0, 200.0), (300.0, 598.0), (-400.0, 200.0), (2000.0, 3000.0)] {
        let rect: RectEpx = plate(&label, x, y);
        assert!(rect.x.0 >= 0.0 && rect.y.0 >= 0.0 && rect.right() <= room.right() && rect.bottom() <= room.bottom() && rect.w == free.w, "{x} {y}: {rect:?}");
    }
    // Each line: its words, where it is, how large they are.
    let lines = |fx: &Fx, label: &gogo_ui::DragPlate| -> Vec<(String, RectEpx, Epx)> {
        let mut lines = Vec::new();
        label.draws(PointEpx::new(300.0, 200.0), room, |draws| lines = draws.iter().filter_map(|draw| if let Draw::Text { text, rect, font_size, .. } = draw { Some((fx.page.str(*text).to_string(), *rect, *font_size)) } else { None }).collect());
        lines
    };
    assert!(matches!(&lines(&fx, &label)[..], [(name, ..)] if name == "main.rs"));
    let long = gogo_ui::DragPlate::new(&mut fx.page, fx.rt.resolved(), &gogo_ui::DragLabel { name: &"a long title ".repeat(20), hint: "", icon: None }, &FixedAdvance);
    assert!(plate(&long, 300.0, 200.0).w.0 <= 260.0);

    let with_hint = gogo_ui::DragPlate::new(&mut fx.page, fx.rt.resolved(), &gogo_ui::DragLabel { name: "main.rs", hint: "Esc to cancel", icon: None }, &FixedAdvance);
    let [(name, of_name, large), (hint, of_hint, small)] = &lines(&fx, &with_hint)[..] else { panic!("two lines") };
    assert_eq!((name.as_str(), hint.as_str()), ("main.rs", "Esc to cancel"));
    let around: RectEpx = plate(&with_hint, 300.0, 200.0);
    assert!(of_hint.y >= of_name.bottom() && of_hint.bottom() < around.bottom() && of_hint.x == of_name.x && small < large, "under the name, smaller: {of_name:?} {of_hint:?}");
    assert!(around.w > free.w && around.h > free.h, "the plate holds both");

    // The icon is left of the name, level with it, and both lines start after
    // it.
    let icon: gogo_ui::ImageKey = gogo_ui::ImageKey::from_index(3);
    let with_icon = gogo_ui::DragPlate::new(&mut fx.page, fx.rt.resolved(), &gogo_ui::DragLabel { name: "main.rs", hint: "Esc to cancel", icon: Some(icon) }, &FixedAdvance);
    let icon_in = |draws: &[Draw]| -> RectEpx { draws.iter().find_map(|draw| if let Draw::Image { rect, image, .. } = draw { (*image == icon).then_some(*rect) } else { None }).expect("the icon") };
    let mut of_icon: RectEpx = RectEpx::ZERO;
    with_icon.draws(PointEpx::new(300.0, 200.0), room, |draws| of_icon = icon_in(draws));
    let [(_, of_name, _), (_, of_hint, _)] = &lines(&fx, &with_icon)[..] else { panic!("two lines") };
    assert!(of_icon.w.0 == 16.0 && of_icon.right() < of_name.x && of_hint.x == of_name.x && of_icon.center().y == of_name.center().y, "{of_icon:?} {of_name:?} {of_hint:?}");
    assert_eq!(plate(&with_icon, 300.0, 200.0).w - around.w, of_name.x - of_icon.x, "the plate is wider by the icon's room");
}

/// What a person drags as a window of its own: a title bar with the icon and
/// the name at its left, and the hint in the middle of the page under it. A
/// name that is longer than the window is cut inside it.
///
/// Red when a file dragged onto the desktop is a window nobody can tell from
/// another, or its name runs out of it.
#[test]
fn a_dragged_row_is_drawn_as_a_window() {
    let mut fx = Fx::work(&["a.rs"]);
    let size = gogo_ui::SizeEpx::new(480.0, 270.0);
    let window: RectEpx = RectEpx::new(0.0, 0.0, 480.0, 270.0);
    for name in ["main.rs".to_string(), "a long title ".repeat(20)] {
        let plate = gogo_ui::DragPlate::new(&mut fx.page, fx.rt.resolved(), &gogo_ui::DragLabel { name: &name, hint: "Esc to cancel", icon: Some(gogo_ui::ImageKey::from_index(3)) }, &FixedAdvance);
        plate.window_draws(size, |draws| {
            let [Draw::Quad { rect: all, .. }, Draw::Quad { rect: bar, .. }, Draw::Image { rect: of_icon, .. }, Draw::Text { rect: of_name, .. }, Draw::Text { rect: of_hint, .. }] = draws else { panic!("{draws:?}") };
            assert_eq!(*all, window);
            assert!(bar.y.0 == 0.0 && bar.w == window.w && bar.h.0 == 36.0, "{bar:?}");
            assert!(of_icon.x.0 < 20.0 && of_icon.right() < of_name.x && of_name.right() < window.right(), "{of_icon:?} {of_name:?}");
            assert!(of_icon.center().y == bar.center().y && of_name.center().y == bar.center().y);
            let middle: PointEpx = of_hint.center();
            assert!(middle.x == window.center().x && middle.y.0 == (36.0 + 270.0) / 2.0, "{of_hint:?}");
        });
    }
}

/// A pane window has a title bar the Dock draws: a row over its panes, as
/// wide as the window, with the window's tabs and three buttons. The tabs
/// of a window with one group sit in the bar, and take a tap there; split
/// into two groups, each has its tabs over its panes. Its close button
/// closes the pane window, the other two ask the host for what its window
/// does. Where the system draws the window's title bar, the host says so
/// and the Dock's is gone.
///
/// Red when a pane's window has no bar to take it by once the host took the
/// system's off, when the bar repeats the pane's name over the strip of
/// tabs, when its close button closes the program's own window, and when a
/// window on macOS shows two title bars.
#[test]
fn a_pane_window_has_a_title_bar() {
    use gogo_ui::prop::WindowAction;
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
    assert_eq!(fx.rt.pane_window_bar(&fx.page, window), None, "its boxes are placed at the next frame");
    fx.frame();
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the pane window has a bar");
    assert_eq!(fx.rect_of(bar.bar), RectEpx::new(APART, 0.0, 600.0, BAR), "over all its window's width");
    // The window's tabs sit in the bar, before its buttons, and stand on
    // the pane they pick.
    let strip: RectEpx = fx.rect_of(bar.tabs);
    assert_eq!((strip.x.0, strip.bottom().0, strip.right().0), (APART, BAR, APART + 600.0 - 3.0 * 46.0), "the strip has what the three buttons leave: {strip:?}");
    let tab: RectEpx = fx.rect_of(fx.tab(b));
    assert!(tab.x.0 >= APART && tab.bottom().0 == BAR && tab.right() < strip.right(), "{tab:?}");
    assert_eq!(fx.rect_of(b).y.0, BAR, "no second row between the bar and the pane");
    assert_eq!(fx.draws.iter().filter(|draw| matches!(draw, Draw::Text { rect, text, .. } if rect.x.0 >= APART && fx.page.str(*text) == "b.rs" && rect.y.0 < BAR)).count(), 1, "the pane's name is drawn once in the bar, on its tab");
    let buttons: Vec<NodeId> = fx.page.children(bar.bar).filter(|child| fx.page.nodes[*child].kind == Kind::WindowButton).collect();
    let actions: Vec<Option<WindowAction>> = buttons.iter().map(|button| fx.page.window_action(*button)).collect();
    assert_eq!(actions, vec![Some(WindowAction::Minimize), Some(WindowAction::Maximize), Some(WindowAction::Close)]);
    assert_eq!(bar.maximize, buttons[1]);
    assert_eq!(fx.rect_of(buttons[2]).right().0, APART + 600.0, "the close button ends the bar");

    // A second pane joins the window's group: its tab is in the bar too,
    // and a tap on a tab there picks its pane.
    fx.drag(tab_center(&fx, a), (APART + 300.0, BAR + 150.0));
    assert!(fx.rect_of(fx.tab(a)).bottom().0 == BAR && fx.rect_of(a).y.0 == BAR, "a.rs shows, its tab in the bar");
    fx.tap_tab(b);
    assert_eq!(fx.rt.picked_tab(&fx.page, fx.dock()), Some(file("b.rs")), "a tap on the other tab of the window");
    // Dropped at the window's right side, a.rs has a group of its own: no
    // one strip is the window's, and each group has its tabs over its
    // panes, under a bar that holds the buttons alone.
    fx.drag(tab_center(&fx, a), (APART + 590.0, BAR + 150.0));
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the bar stays");
    assert_eq!(bar.tabs, NO_NODE, "no strip in the bar");
    assert!(fx.rect_of(fx.tab(a)).y.0 == BAR && fx.rect_of(fx.tab(b)).y.0 == BAR && fx.rect_of(b).y.0 == BAR + 30.0, "the tabs under the bar, the panes under the tabs");
    // Back behind b.rs: one group, and its tabs are in the bar again.
    let behind: RectEpx = fx.rect_of(b);
    fx.drag(tab_center(&fx, a), (behind.x.0 + behind.w.0 / 2.0, behind.y.0 + behind.h.0 / 2.0));
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the bar stays");
    assert!(bar.tabs != NO_NODE && fx.rect_of(fx.tab(a)).bottom().0 == BAR && fx.rect_of(fx.tab(b)).bottom().0 == BAR, "one group again");
    fx.tap_tab(b);

    // Minimize and maximize are the host's: it has the window.
    fx.rt.take_pane_windows_news();
    let middle = |fx: &Fx, node: NodeId| -> (f32, f32) {
        let rect: RectEpx = fx.rect_of(node);
        (rect.x.0 + rect.w.0 / 2.0, rect.y.0 + rect.h.0 / 2.0)
    };
    let (x, y): (f32, f32) = middle(&fx, buttons[1]);
    let events: EventList = fx.tap(x, y);
    let pressed: Vec<NodeId> = events.iter().filter(|event| matches!(event.kind, EventKind::Activate)).map(|event| event.node).collect();
    assert_eq!(pressed, vec![buttons[1]], "a tap on the button is heard as on any other");
    assert!(fx.rt.press_pane_window_button(&fx.page, buttons[1]));
    assert!(fx.rt.take_pane_windows_news(), "the host hears that the pane window asks");
    assert_eq!((fx.rt.take_pane_window_ask(window), fx.rt.take_pane_window_ask(window)), (Some(WindowAction::Maximize), None), "asked once");
    assert_eq!(fx.rt.pane_windows(&fx.page).len(), 1, "the pane window is as it was");

    // The host's window is as large as its screen: the button shows it.
    let sign: NodeId = fx.page.children(bar.maximize).find(|child| fx.page.nodes[*child].kind == Kind::Rectangle).expect("the button's sign");
    assert_eq!(fx.rect_of(sign).w.0, 10.0, "the sign of a window that grows");
    assert!(fx.rt.set_pane_window_maximized(window, true));
    fx.frame();
    assert_eq!(fx.rect_of(sign).w.0, 7.0, "the sign of a window that goes back to its size");
    assert!(fx.rt.set_pane_window_maximized(window, false));
    fx.frame();
    assert_eq!(fx.rect_of(sign).w.0, 10.0);

    // A button of the page's own does to the page's window what it says.
    assert!(!fx.rt.press_pane_window_button(&fx.page, fx.id("add")));

    // Where the system draws the window's title bar, the Dock's is gone.
    assert!(fx.rt.leave_pane_window_bar_to_system(window));
    fx.frame();
    assert_eq!(fx.rt.pane_window_bar(&fx.page, window), None);
    assert_eq!(fx.rect_of(b), RectEpx::new(APART, 30.0, 600.0, 270.0), "the panes have all of the window");
    assert!(!fx.shows("×"), "no button of the bar is drawn");

    // The close button closes the pane window, and no other window.
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let b: NodeId = fx.pane_of("b.rs");
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("a window");
    fx.frame();
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the pane window has a bar");
    let close: NodeId = fx.page.children(bar.bar).find(|child| fx.page.window_action(*child) == Some(WindowAction::Close)).expect("a close button");
    assert!(fx.rt.press_pane_window_button(&fx.page, close));
    fx.frame();
    assert!(fx.rt.pane_windows(&fx.page).is_empty(), "the pane window is closed");
    assert!(fx.rt.pick_tab(&fx.page, fx.dock(), &file("b.rs")));
    fx.frame();
    assert_eq!(fx.rect_of(b), RectEpx::new(201.0, 30.0, 500.0, 371.0), "b.rs is back among the open files");
}

/// A pane window has the name of the pane its first group shows, as that
/// pane's tab says it: a host gives its window that title. Another pane
/// picked, or the item named anew, and the name follows.
///
/// Red when the taskbar names every pane's window as the program, so two
/// of them cannot be told apart.
#[test]
fn a_pane_window_has_the_name_of_the_pane_it_shows() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
    fx.frame();
    assert_eq!(fx.rt.pane_window_name(&fx.page, window), Some("b.rs"));
    // A second pane in the window, in front of the first.
    fx.drag(tab_center(&fx, a), (APART + 300.0, BAR + 150.0));
    assert_eq!(fx.rt.pane_window_name(&fx.page, window), Some("a.rs"));
    fx.tap_tab(b);
    assert_eq!(fx.rt.pane_window_name(&fx.page, window), Some("b.rs"), "a tap on the other tab of the window");
    let items: Vec<Item> = [("a.rs", "a.rs"), ("b.rs", "lib.rs")].iter().map(|(path, name)| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string())), ("name".to_string(), ItemValue::Str(name.to_string()))])).collect();
    let open: NodeId = fx.id("open");
    fx.rt.set_items(&mut fx.page, open, &items).expect("the items fit");
    fx.frame();
    assert_eq!(fx.rt.pane_window_name(&fx.page, window), Some("lib.rs"), "the item's new name");
}

/// A Dock whose windows' title bar the file writes. `{under}`: whether the
/// bar stays under a title bar the system draws.
const WRITTEN_BAR: &str = "View v {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title=\"\" { Label title text=$title }
        template TitleBar $title=\"\", $path=\"none\", height=40, show_under_system_title_bar_macos_linux={under} {
            Label name text=$title, width=fill, valign=center
            Label where text=$path, valign=center
            WindowButton close action=close, text=\"x\", width=30, height=fill
        }
        template TabBar height=30
        layout Row {
            Pane files title=\"Files\", width=200 { }
            Tabs editors {
                repeat open by $item.path { Pane file title=$item.name, path=$item.path { } }
            }
        }
    }
}";

/// A Dock's file writes the title bar of its pane windows
/// (`template TitleBar`): the bar has the template's height and holds what
/// its block writes, and each `$param` is the word of the pane the window
/// shows, from that pane's line: a text, a field of its item, or what the
/// template says for a word the line leaves out. Another pane picked, or an
/// item named anew, and the bar follows. Under a title bar the system
/// draws, the bar is gone or stays with no `WindowButton`, as its line says.
///
/// Red when a pane's window shows the plain bar where the program's other
/// windows have their own, or a bar with the name of a pane it does not
/// show.
#[test]
fn a_docks_file_writes_its_pane_windows_title_bar() {
    use gogo_ui::prop::WindowAction;
    let mut fx = Fx::new(&WRITTEN_BAR.replace("{under}", "false"));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let (a, b): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"));
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
    fx.frame();
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the pane window has a bar");
    assert_eq!(fx.rect_of(bar.bar), RectEpx::new(APART, 0.0, 600.0, 40.0), "as high as the template's line says");
    assert_eq!(fx.rect_of(b), RectEpx::new(APART, 70.0, 600.0, 230.0), "the pane is under the bar and its strip");
    let words = |fx: &Fx, bar: NodeId| -> Vec<String> { fx.page.children(bar).filter(|child| fx.page.nodes[*child].kind == Kind::Label).map(|label| fx.rt.text_of(&fx.page, label).unwrap_or_default().to_string()).collect() };
    assert_eq!(words(&fx, bar.bar), ["b.rs", "b.rs"], "the pane's `title=` and its `path=`, fields of its item");
    assert_eq!(bar.maximize, gogo_ui::NO_NODE, "the template writes no button that maximizes");

    // Another pane shows in the window, then its item has another name.
    fx.drag(tab_center(&fx, a), (APART + 300.0, 150.0));
    assert_eq!(words(&fx, bar.bar), ["a.rs", "a.rs"]);
    fx.tap_tab(b);
    assert_eq!(words(&fx, bar.bar), ["b.rs", "b.rs"], "a tap on the other tab of the window");
    let items: Vec<Item> = [("a.rs", "a.rs"), ("b.rs", "lib.rs")].iter().map(|(path, name)| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string())), ("name".to_string(), ItemValue::Str(name.to_string()))])).collect();
    let open: NodeId = fx.id("open");
    fx.rt.set_items(&mut fx.page, open, &items).expect("the items fit");
    fx.frame();
    assert_eq!(words(&fx, bar.bar), ["lib.rs", "b.rs"]);
    assert!(fx.shows("lib.rs"));

    // A pane the file writes out: its text, and for the word it leaves out
    // what the template says.
    let files = fx.rt.move_pane_to_window(&fx.page, fx.id("files"), gogo_ui::SizeEpx::new(300.0, 300.0)).expect("the pane \"Files\" has a tab");
    fx.frame();
    let files_bar = fx.rt.pane_window_bar(&fx.page, files).expect("the second pane window has a bar");
    assert!(files_bar.bar != bar.bar, "a bar a window");
    assert_eq!((words(&fx, files_bar.bar), words(&fx, bar.bar)), (vec!["Files".to_string(), "none".to_string()], vec!["lib.rs".to_string(), "b.rs".to_string()]));

    // The bar's own button closes its window, and no other.
    let close: NodeId = fx.page.children(files_bar.bar).find(|child| fx.page.window_action(*child) == Some(WindowAction::Close)).expect("the template's close button");
    assert!(fx.rt.press_pane_window_button(&fx.page, close));
    fx.frame();
    assert_eq!(fx.rt.pane_windows(&fx.page).iter().map(|look| look.id).collect::<Vec<_>>(), vec![window]);
    assert_eq!(words(&fx, bar.bar), ["lib.rs", "b.rs"], "the other window's bar is as it was");

    // Where the system draws the window's title bar: gone, as the line says.
    assert!(fx.rt.leave_pane_window_bar_to_system(window));
    fx.frame();
    assert_eq!((fx.rt.pane_window_bar(&fx.page, window), fx.rect_of(b)), (None, RectEpx::new(APART, 30.0, 600.0, 270.0)));

    // Or a row under the system's, with the window's buttons the system's.
    let mut fx = Fx::new(&WRITTEN_BAR.replace("{under}", "true"));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let b: NodeId = fx.pane_of("b.rs");
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("a window");
    fx.frame();
    let bar: NodeId = fx.rt.pane_window_bar(&fx.page, window).expect("the pane window has a bar").bar;
    let close: NodeId = fx.page.children(bar).find(|child| fx.page.window_action(*child) == Some(WindowAction::Close)).expect("the template's close button");
    assert_eq!(fx.rect_of(close).w.0, 30.0);
    assert!(fx.rt.leave_pane_window_bar_to_system(window));
    fx.frame();
    assert_eq!(fx.rt.pane_window_bar(&fx.page, window), None, "the system's bar moves the window");
    assert_eq!((fx.rect_of(bar), fx.rect_of(close).w.0, fx.rect_of(b)), (RectEpx::new(APART, 0.0, 600.0, 40.0), 0.0, RectEpx::new(APART, 70.0, 600.0, 230.0)), "the row stays, its button is gone");
}

/// A Dock's `template TitleBar` says where the tabs of a pane's window sit:
/// a `PaneTabs` line in its block. A window with one group of tabs then has
/// one row on top, the tabs standing on the pane, and the bar's other boxes
/// keep their places. Without the line the strip stays over its panes, under
/// the bar. Where the system draws the window's title bar and the Dock's is
/// gone, the strip is over its panes again.
///
/// Red when a pane's window shows its pane's name twice, in the bar and on
/// the tab under it, or when its tabs sit in a bar that does not show.
#[test]
fn a_written_title_bar_says_where_the_windows_tabs_sit() {
    let with_tabs = |under: &str| -> String { WRITTEN_BAR.replace("{under}", under).replace("Label name text=$title, width=fill, valign=center", "PaneTabs") };
    assert!(with_tabs("false") != WRITTEN_BAR.replace("{under}", "false"), "the line is in the page");
    let floated = |src: &str| -> (Fx, NodeId, gogo_ui::dock::PaneWindowId) {
        let mut fx = Fx::new(src);
        fx.open(&["a.rs", "b.rs"]);
        fx.frame();
        let b: NodeId = fx.pane_of("b.rs");
        let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
        fx.frame();
        (fx, b, window)
    };
    let (mut fx, b, window) = floated(&with_tabs("false"));
    let bar = fx.rt.pane_window_bar(&fx.page, window).expect("the pane window has a bar");
    let (strip, close): (RectEpx, RectEpx) = (fx.rect_of(bar.tabs), fx.rect_of(fx.page.children(bar.bar).find(|child| fx.page.window_action(*child).is_some()).expect("the template's button")));
    assert_eq!((fx.rect_of(bar.bar), fx.rect_of(b)), (RectEpx::new(APART, 0.0, 600.0, 40.0), RectEpx::new(APART, 40.0, 600.0, 260.0)), "one row over the pane");
    assert!(strip.x.0 == APART && strip.bottom().0 == 40.0 && strip.right() < close.x && close.right().0 == APART + 600.0, "the tabs, the pane's path, the button: {strip:?} {close:?}");
    assert_eq!(fx.rect_of(fx.tab(b)).bottom().0, 40.0, "the tab stands on its pane");
    // The system draws the window's title bar, and the Dock's is gone: the
    // strip is over its panes.
    assert!(fx.rt.leave_pane_window_bar_to_system(window));
    fx.frame();
    assert_eq!((fx.rect_of(fx.tab(b)).y.0, fx.rect_of(b)), (0.0, RectEpx::new(APART, 30.0, 600.0, 270.0)));

    // A bar that stays as a row under the system's keeps the tabs.
    let (mut fx, b, window) = floated(&with_tabs("true"));
    assert!(fx.rt.leave_pane_window_bar_to_system(window));
    fx.frame();
    assert_eq!((fx.rect_of(fx.tab(b)).bottom().0, fx.rect_of(b)), (40.0, RectEpx::new(APART, 40.0, 600.0, 260.0)));

    // No line: the bar as the block writes it, and the strip under it.
    let (fx, b, window) = floated(&WRITTEN_BAR.replace("{under}", "false"));
    assert_eq!(fx.rt.pane_window_bar(&fx.page, window).expect("a bar").tabs, NO_NODE);
    assert_eq!((fx.rect_of(fx.tab(b)).y.0, fx.rect_of(b).y.0), (40.0, 70.0));
}

/// The build refuses a `template TitleBar` of a Dock that cannot work, and
/// says how to write it.
#[test]
fn the_build_refuses_a_title_bar_template_that_cannot_work() {
    let refused = |from: &str, to: &str, says: &str| {
        let src: String = WRITTEN_BAR.replace("{under}", "false").replace(from, to);
        assert!(src != WRITTEN_BAR.replace("{under}", "false"), "`{from}` is in the page");
        let found: Vec<String> = messages(&src);
        assert!(found.iter().any(|message| message.contains("G7028") && message.contains(says)), "{to}: {found:#?}");
    };
    refused(", show_under_system_title_bar_macos_linux=false", "", "says whether the bar shows on macOS and Linux");
    refused("$path=\"none\"", "$width=\"none\"", "a word a `Pane` takes itself");
    refused("template TabBar height=30", "template TabBar height=30\n        template TitleBar show_under_system_title_bar_macos_linux=true { }", "a second `template TitleBar`");
    // `PaneTabs`: once, with no name and no block, and in no other place.
    refused("Label where text=$path, valign=center", "PaneTabs\n            PaneTabs", "a second `PaneTabs`");
    refused("Label where text=$path, valign=center", "PaneTabs tabs", "takes no name and holds nothing");
    refused("Label where text=$path, valign=center", "PaneTabs { Label text=\"x\" }", "takes no name and holds nothing");
    refused("Pane files title=\"Files\", width=200 { }", "Pane files title=\"Files\", width=200 { PaneTabs }", "outside a Dock's `template TitleBar`");
}

/// A layout that is saved names each pane window after the Dock's own
/// boxes, with its window's size and place on the desktop. Put back, the
/// pane window is there again, and the host hears of it.
///
/// Red when a pane that was in a window of its own is back in the Dock at
/// the program's next start.
#[test]
fn a_pane_window_is_saved_and_put_back() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let b: NodeId = fx.pane_of("b.rs");
    let window = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("a window");
    assert!(fx.rt.set_pane_window_desktop_place(window, Some(gogo_ui::dock::DesktopPoint { x: 2100, y: -40 })));
    fx.frame();
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    let Some(SavedPart::Row(boxes)) = saved.parts.get("work") else { panic!("{saved:?}") };
    let of_window: &SavedBox = boxes.last().expect("the Dock has boxes");
    assert_eq!(of_window.window, Some(gogo_ui::SavedWindow { width: 600.0, height: 300.0, x: Some(2100), y: Some(-40) }));
    assert_eq!((of_window.tabs.as_slice(), boxes.iter().filter(|inside| inside.window.is_some()).count()), (["file:b.rs".to_string()].as_slice(), 1));

    let mut again = Fx::new(&work_page_with_pane_windows());
    again.rt.restore_layout(&again.page, &saved);
    again.open(&["a.rs", "b.rs"]);
    again.frame();
    again.frame();
    assert!(again.rt.take_pane_windows_news(), "the host hears of the pane window");
    let windows = again.rt.pane_windows(&again.page);
    let b: NodeId = again.pane_of("b.rs");
    assert_eq!(windows.len(), 1);
    assert_eq!((windows[0].place, windows[0].pane, windows[0].at_desktop), (RectEpx::new(APART, 0.0, 600.0, 300.0), b, Some(gogo_ui::dock::DesktopPoint { x: 2100, y: -40 })));
    assert_eq!(again.rect_of(b), RectEpx::new(APART, BAR, 600.0, 300.0 - BAR));
    assert_eq!(again.rect_of(again.pane_of("a.rs")), RectEpx::new(201.0, 30.0, 500.0, 371.0), "a.rs has the Dock's place for open files alone");
    assert_eq!(again.rt.save_layout(&again.page), saved, "saved again, it is the same");

    // A layout from before pane windows has none.
    let mut plain = work_with_pane_windows(&["a.rs"]);
    plain.rt.restore_layout(&plain.page, &saved);
    plain.frame();
    assert!(plain.rt.pane_windows(&plain.page).is_empty(), "its file b.rs is not open: no pane shows, so the host has no window to open");
}

/// A pane window says each of its panes as its page knows it: a row of a
/// `repeat` by its key, a pane the file writes by itself by its node.
///
/// Red when a host that hands the panes of a held window to another page
/// leaves out a pane the file writes, as the tree of a project: let go over
/// another project's panes, it stayed in its window.
#[test]
fn a_pane_window_says_its_panes_as_their_page_knows_them() {
    use gogo_ui::dock::OutsidePane;
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let (b, files): (NodeId, NodeId) = (fx.pane_of("b.rs"), fx.id("files"));
    let of_row = fx.rt.move_pane_to_window(&fx.page, b, gogo_ui::SizeEpx::new(600.0, 300.0)).expect("b.rs has a tab in the Dock");
    let of_written = fx.rt.move_pane_to_window(&fx.page, files, gogo_ui::SizeEpx::new(300.0, 300.0)).expect("the pane \"Files\" has a tab in the Dock");
    fx.frame();
    assert_eq!(fx.rt.pane_window_panes(of_row), [OutsidePane::Row(ItemKey::from("b.rs"))]);
    assert_eq!(fx.rt.pane_window_panes(of_written), [OutsidePane::Written(files)]);
}

/// A new pane opens in the window of the pane it was asked for, though a row
/// was used last in another: in the group used last that shows a row the
/// program says yes to. One that shows another row, such as a list of files,
/// is passed over while there is any other.
///
/// Red when a file pressed in a list of files opens in another window, where a
/// file was used last, or over a list, which then is out of view.
#[test]
fn a_new_pane_opens_in_the_window_it_was_asked_for() {
    let size = gogo_ui::SizeEpx::new(600.0, 300.0);
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs"]);
    let is_file = |key: &ItemKey| *key != ItemKey::from("list");
    let (a, b, files): (NodeId, NodeId, NodeId) = (fx.pane_of("a.rs"), fx.pane_of("b.rs"), fx.id("files"));
    let window = fx.rt.move_pane_to_window(&fx.page, b, size).expect("b.rs has a tab in the Dock");
    fx.frame();
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let in_window = |fx: &Fx, name: &str| fx.rt.pane_window_of(&fx.page, fx.pane_of(name));
    assert_eq!(in_window(&fx, "c.rs"), Some(window), "where a row was used last");

    // Asked for in the window of the pane "Files", which is the Dock's.
    assert!(fx.rt.open_new_panes_in_window_of(&fx.page, files, is_file));
    fx.open(&["a.rs", "b.rs", "c.rs", "d.rs"]);
    fx.frame();
    let d: NodeId = fx.pane_of("d.rs");
    assert_eq!(in_window(&fx, "d.rs"), None, "in the Dock");
    assert!(fx.rt.is_new_pane_beside(&fx.page, a) && fx.rt.is_new_pane_beside(&fx.page, d), "among the open files there");

    // "Files" alone in a window of its own: no row has a tab there.
    let alone = fx.rt.move_pane_to_window(&fx.page, files, size).expect("it has a tab in the Dock");
    fx.frame();
    assert_eq!(fx.rt.pane_window_of(&fx.page, files), Some(alone));
    assert!(!fx.rt.open_new_panes_in_window_of(&fx.page, files, is_file));
    assert!(fx.rt.is_new_pane_beside(&fx.page, d), "nothing changed");

    // A row beside it in that window: the next one opens there.
    assert!(fx.rt.move_pane_beside(&fx.page, d, files, Side::Right));
    fx.frame();
    assert!(fx.rt.open_new_panes_in_window_of(&fx.page, files, is_file));
    fx.open(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"]);
    fx.frame();
    assert_eq!(in_window(&fx, "e.rs"), Some(alone));
    assert!(fx.rt.is_new_pane_beside(&fx.page, d));

    // A second list, a row, shows over `d.rs` and `e.rs` and was used last:
    // with no other group there it is covered, and with one it is not.
    fx.open(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "list"]);
    fx.frame();
    let list: NodeId = fx.pane_of("list");
    fx.rt.pick_tab(&fx.page, fx.dock(), &file("list"));
    fx.frame();
    assert!(fx.rt.is_pane_shown(list) && in_window(&fx, "list") == Some(alone));
    assert!(fx.rt.open_new_panes_in_window_of(&fx.page, list, is_file));
    assert!(fx.rt.is_new_pane_beside(&fx.page, d), "behind the list there are files");
    let e: NodeId = fx.pane_of("e.rs");
    assert!(fx.rt.move_pane_beside(&fx.page, e, list, Side::Right));
    fx.frame();
    assert!(fx.rt.pick_tab(&fx.page, fx.dock(), &file("list")));
    fx.frame();
    for from in [list, files] {
        assert!(fx.rt.open_new_panes_in_window_of(&fx.page, from, is_file));
        assert!(fx.rt.is_new_pane_beside(&fx.page, e) && !fx.rt.is_new_pane_beside(&fx.page, list), "the list stays in view");
    }
}

/// `can_drag=false` on a Pane: its tab goes nowhere, and neither does its
/// group by the strip's empty room. A tab let go before it lands after it.
///
/// Red when a person drags the pane a program always has first, as a start
/// page, to another place or out of the window.
#[test]
fn a_pane_that_cannot_be_dragged_keeps_its_place() {
    const HOME: &str = "View v {
    Dock work can_drag_pane_to_new_window=true, width=fill, height=fill {
        template Tab $title=\"\" { Label title text=$title, width=60 }
        template TabBar height=30
        layout Row {
            Tabs all {
                Pane home title=\"Home\", can_drag=false { Label one text=\"home\" }
                repeat open by $item.path { Pane file title=$item.name { Label body text=$item.name } }
            }
            Pane side title=\"Side\", width=300 { Label two text=\"side\" }
        }
    }
}";
    let mut fx = Fx::new(HOME);
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let (home, a, b, side): (NodeId, NodeId, NodeId, NodeId) = (fx.id("home"), fx.pane_of("a.rs"), fx.pane_of("b.rs"), fx.id("side"));
    let order = |fx: &Fx| -> Vec<NodeId> {
        let mut panes: Vec<(NodeId, f32)> = [home, a, b, side].map(|pane| (pane, fx.rect_of(fx.tab(pane)).x.0)).to_vec();
        panes.sort_by(|a, b| a.1.total_cmp(&b.1));
        panes.into_iter().map(|(pane, _)| pane).collect()
    };
    assert_eq!(order(&fx), [home, a, b, side]);

    let (at_home, at_side): ((f32, f32), (f32, f32)) = (tab_center(&fx, home), tab_center(&fx, side));
    assert_eq!(fx.drag(at_home, (at_side.0 + 100.0, at_side.1)).0, None, "no mark: it does not drag");
    fx.drag(at_home, (at_home.0, -60.0));
    fx.drag((400.0, 15.0), (at_side.0, 200.0));
    fx.frame();
    assert!(fx.rt.pane_windows(&fx.page).is_empty(), "and it has no window of its own");
    assert_eq!(order(&fx), [home, a, b, side]);

    // Another tab let go on its left half: right after it.
    let at_b: (f32, f32) = tab_center(&fx, b);
    let (mark, _) = fx.drag(at_b, (2.0, at_b.1));
    assert_eq!(mark.expect("a line").center().x.0, fx.rect_of(fx.tab(home)).right().0);
    fx.frame();
    assert_eq!(order(&fx), [home, b, a, side]);

    let said: String = messages(&HOME.replace("can_drag=false", "can_drag=maybe")).concat();
    assert!(said.contains("G0078"), "{said}");
}

/// `on:reselect=` on a Dock: a press on the tab of the pane in use. A press on
/// a picked tab of another group puts that pane in use, which is a `change`.
///
/// Red when a page with a Dock of pages cannot go back to the first page of
/// the one whose tab is pressed again.
#[test]
fn a_dock_hears_a_press_on_the_tab_in_use() {
    let mut fx = Fx::new(&WORK.replace("on:close=Closed {\n        template", "on:close=Closed, on:reselect=Again {\n        template"));
    fx.open(&["a.rs"]);
    fx.frame();
    let (a, files): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.id("files"));
    let kinds = |events: EventList| -> Vec<bool> { events.iter().filter_map(|event| match event.kind { EventKind::Reselect => Some(true), EventKind::Change(_) => Some(false), _ => None }).collect() };
    let _ = fx.tap_tab(a);
    let events: EventList = fx.tap_tab(files);
    assert_eq!(kinds(events), [false], "another group's pane comes into use");
    let events: EventList = fx.tap_tab(files);
    assert_eq!(kinds(events), [false; 0], "the second click of a double click");
    let events: EventList = fx.tap_tab(files);
    assert_eq!(events.iter().find(|event| event.kind == EventKind::Reselect).map(|event| event.node), Some(fx.tab(files)));
    assert_eq!(kinds(events), [true]);
}

/// `move_pane_to_tabs_of`: one pane of a pane window goes behind the tabs of
/// the pane that is named, and the other one stays in the window. The last one
/// closes it. From another group of the Dock it goes there as well.
///
/// Red when a tab's button that puts its pane back takes the others along, or
/// takes the place of what the person looks at.
#[test]
fn one_pane_goes_to_the_tabs_of_another() {
    let mut fx = work_with_pane_windows(&["a.rs", "b.rs", "c.rs"]);
    let [a, b, c]: [NodeId; 3] = ["a.rs", "b.rs", "c.rs"].map(|path| fx.pane_of(path));
    let files: NodeId = fx.id("files");
    let window = fx.rt.move_pane_to_window(&fx.page, a, gogo_ui::SizeEpx { w: Epx(400.0), h: Epx(300.0) }).expect("a window");
    fx.frame();
    assert!(fx.rt.move_pane_beside(&fx.page, b, a, Side::Right));
    fx.frame();
    let place = |fx: &Fx, pane: NodeId| fx.rt.pane_window_of(&fx.page, pane);
    assert_eq!([a, b, c].map(|pane| place(&fx, pane)), [Some(window), Some(window), None]);

    assert!(fx.rt.move_pane_to_tabs_of(&fx.page, a, c));
    fx.frame();
    assert_eq!([a, b, c].map(|pane| place(&fx, pane)), [None, Some(window), None]);
    assert!(fx.rect_of(fx.tab(a)).x > fx.rect_of(fx.tab(c)).x && fx.rt.is_pane_shown(c), "after the tab there, which stays picked");
    assert_eq!(fx.rt.strip_of_pane(&fx.page, a), fx.rt.strip_of_pane(&fx.page, c));
    assert_ne!(fx.rt.strip_of_pane(&fx.page, a), fx.rt.strip_of_pane(&fx.page, b));
    assert_eq!(fx.rt.strip_of_pane(&fx.page, fx.tab(a)), None, "no pane");
    assert!(!fx.rt.move_pane_to_tabs_of(&fx.page, a, c), "it is there");
    assert!(!fx.rt.move_pane_to_tabs_of(&fx.page, a, fx.tab(b)), "a tab is no pane");

    let _ = fx.rt.take_pane_windows_news();
    assert!(fx.rt.move_pane_to_tabs_of(&fx.page, b, files));
    fx.frame();
    assert!(fx.rt.take_pane_windows_news() && fx.rt.pane_windows(&fx.page).is_empty(), "its host closes the empty window");
    assert_eq!(fx.rt.strip_of_pane(&fx.page, b), fx.rt.strip_of_pane(&fx.page, files));
    assert!(fx.rt.move_pane_to_tabs_of(&fx.page, b, c), "from a group of the Dock");
    fx.frame();
    assert_eq!(fx.rt.strip_of_pane(&fx.page, b), fx.rt.strip_of_pane(&fx.page, c));
}

/// `open_new_panes_beside`: a new pane of a `repeat` opens in the group of the
/// pane that is named, though another group had such a pane used last, and
/// though the named one is no pane of the `repeat`.
///
/// Red when what a press in a start page opens takes the place of what the
/// person has beside it.
#[test]
fn a_new_pane_opens_beside_the_one_named() {
    let mut fx = Fx::work(&["a.rs"]);
    let (a, files): (NodeId, NodeId) = (fx.pane_of("a.rs"), fx.id("files"));
    let _ = fx.tap_tab(a);
    assert!(fx.rt.open_new_panes_beside(&fx.page, files));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let b: NodeId = fx.pane_of("b.rs");
    assert_eq!(fx.rt.strip_of_pane(&fx.page, b), fx.rt.strip_of_pane(&fx.page, files));
    assert_ne!(fx.rt.strip_of_pane(&fx.page, b), fx.rt.strip_of_pane(&fx.page, a));
    assert!(!fx.rt.open_new_panes_beside(&fx.page, fx.tab(a)), "no pane");
}

/// Code gives one strip a `max_width` and `halign=left`: it ends before its
/// group does, and its tabs stay clear of what a page lays over the group's
/// corner.
///
/// Red when the tabs of a title bar run under the window's own buttons.
#[test]
fn a_strip_ends_before_what_lies_over_its_end() {
    let mut fx = Fx::work(&["a.rs", "b.rs"]);
    let a: NodeId = fx.pane_of("a.rs");
    let strip: NodeId = fx.rt.strip_of_pane(&fx.page, a).expect("a strip");
    let before = fx.rect_of(strip);
    fx.rt.set_prop_instant(strip, gogo_ui::prop::HALIGN, gogo_ui::prop::Halign::Left);
    fx.rt.set_prop_instant(strip, gogo_ui::prop::MAX_WIDTH, before.w - Epx(120.0));
    fx.frame();
    let after = fx.rect_of(strip);
    assert_eq!((after.x, after.w), (before.x, before.w - Epx(120.0)));
}

/// A `Menu` in a Dock's `template Tab`: a right click on a tab opens it, for
/// that tab.
///
/// Red when a right click on a pane's tab does nothing.
#[test]
fn a_right_click_on_a_docks_tab_opens_its_menu() {
    let mut fx = Fx::new(&WORK.replace("            when selected title.font_weight=bold\n", "            Menu { MenuItem text=\"Move out\", on:activate=Closed }\n            when selected title.font_weight=bold\n"));
    fx.open(&["a.rs", "b.rs"]);
    fx.frame();
    let at: (f32, f32) = tab_center(&fx, fx.pane_of("b.rs"));
    for (phase, buttons) in [(Phase::Down, Buttons::SECONDARY), (Phase::Up, Buttons::NONE)] {
        fx.t += 0.05;
        let touch = Touch { phase, at: PointEpx::new(at.0, at.1), t: fx.t, id: MOUSE_ID, tool: Tool::Mouse, buttons, ..Touch::PLAIN };
        let _ = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, touch);
    }
    assert!(fx.rt.is_menu_open());
}

/// A `TitleBar` laid over a strip of tabs: what is under its free room is what
/// the person points at, a tab with its menu.
///
/// Red when a right click on a tab in a window's title bar opens no menu.
#[test]
fn the_free_room_of_a_title_bar_covers_nothing() {
    let dock: &str = WORK.trim_start_matches("View v {\n").trim_end().trim_end_matches('}');
    let bar: &str = "TitleBar bar width=fill, height=30, valign=top, show_under_system_title_bar_macos_linux=true {\n gap fill\n Label end text=\"end\"\n }\n";
    let fx = Fx::new(&format!("View v {{\n Layers width=fill, height=fill {{\n{dock}{bar} }}\n}}\n"));
    let at = |x: f32| gogo_ui::hit(&fx.page, fx.kept.frame(), PointEpx::new(x, 15.0), true).expect("a box");
    let tab: NodeId = fx.tab(fx.id("files"));
    let is_in = |node: NodeId, around: NodeId| std::iter::successors(Some(node), |node| Some(fx.page.declared_parent(*node)).filter(|parent| *parent != gogo_ui::NO_NODE)).any(|node| node == around);
    let center: f32 = fx.rect_of(tab).center().x.0;
    assert!(is_in(at(center), tab));
    assert_eq!(at(fx.rect_of(fx.id("end")).center().x.0), fx.id("end"), "what the bar holds is over the tabs");
}

/// A `when` in `template Tab` that changes the template's own box changes that
/// of the tab it is about: in each group of a Dock, and in a Tabs whose tabs are
/// written out.
///
/// Red when a picked tab keeps the look of the others, because the box of
/// another tab, which has the same name, got its line.
#[test]
fn a_when_in_a_tabs_template_changes_its_own_tabs_box() {
    const TEMPLATE: &str = "template Tab $title=\"\" { Row sheet corner_radius=8, background=#111111 { Label words text=$title }  when selected sheet.background=#2222FF }";
    let of_a_dock: String = format!("View v {{ Dock work width=fill, height=fill {{ {TEMPLATE}\n layout Row {{ Tabs left {{ Pane a title=\"A\" {{ }}\n Pane b title=\"B\" {{ }} }}\n Tabs right {{ Pane c title=\"C\" {{ }}\n Pane d title=\"D\" {{ }} }} }} }} }}");
    let of_tabs: String = format!("View v {{ Tabs strip width=fill, height=30 {{ {TEMPLATE}\n layout Row {{ Tab a title=\"A\"\n Tab b title=\"B\"\n Tab c title=\"C\" }} }} }}");
    for (src, picked) in [(of_a_dock, vec![true, false, true, false]), (of_tabs, vec![true, false, false])] {
        let fx: Fx = Fx::new(&src);
        let sheets: Vec<NodeId> = fx.page.node_ids().filter(|node| fx.page.str(fx.page.nodes[*node].name).rsplit('/').next() == Some("sheet")).collect();
        let lit: Vec<bool> = sheets.iter().map(|sheet| fx.kept.look().get(&fx.page, *sheet, gogo_ui::prop::BACKGROUND).expect("it has one").0[2] == 0xFF).collect();
        assert_eq!(lit, picked, "{src}");
    }
}

/// `WORK` whose bars of tabs hold a button after the last tab, in the group in
/// use alone.
fn work_with_buttons(paths: &[&str]) -> Fx {
    const BAR: &str = "template TabBar height=30, spacing=2, padding_left=10, on:zoom=Zoomed {
            Row more visibility=gone { Button plus text=\"+\", width=20, height=20, valign=center, on:activate=Plus }
            when selected {
                background = #2222FF
                more.visibility = visible
            }
        }";
    let mut fx = Fx::new(&WORK.replace("template TabBar height=30, spacing=2", BAR));
    fx.open(paths);
    fx.frame();
    fx
}

impl Fx {
    fn press_at(&mut self, at: PointEpx) -> EventList {
        self.tap(at.x.0, at.y.0)
    }

    /// The bar of the group whose tab `tab` is, its button, and the button's
    /// rectangle when it shows.
    fn bar_of(&self, tab: NodeId) -> (NodeId, NodeId, Option<RectEpx>) {
        let bar: NodeId = self.rt.strip_of_pane(&self.page, self.page.nodes[tab].parent).expect("the bar its tab is in");
        let plus: NodeId = self.page.descendants(bar).find(|node| self.page.str(self.page.nodes[*node].name).ends_with("plus")).expect("each bar has its button");
        let rect: RectEpx = self.kept.rects()[plus.index()];
        (bar, plus, (rect.w > Epx::ZERO).then_some(rect))
    }
}

/// What a `template TabBar` holds stands after the last tab of each bar, and
/// `when selected` there follows the group in use: the bar pressed last shows its
/// button and its color, the others neither. A press on the button is heard.
///
/// Red when the button lies elsewhere, shows in two bars at once, stays in the
/// bar left, or cannot be pressed.
#[test]
fn a_bar_of_tabs_holds_boxes_after_its_last_tab() {
    let mut fx = work_with_buttons(&["a.rs", "b.rs"]);
    let (files, b): (NodeId, NodeId) = (fx.tab(fx.id("files")), fx.tab(fx.pane_of("b.rs")));
    let is_lit = |fx: &Fx, tab: NodeId| fx.kept.look().get(&fx.page, fx.bar_of(tab).0, gogo_ui::prop::BACKGROUND).is_some();
    // At the start the first group is in use.
    let after = |fx: &Fx, tab: NodeId| { let tab: RectEpx = fx.rect_of(tab); RectEpx { x: tab.right(), y: Epx(5.0), w: Epx(20.0), h: Epx(20.0) } };
    assert_eq!((fx.bar_of(files).2, fx.bar_of(b).2), (Some(after(&fx, files)), None));
    assert_eq!((is_lit(&fx, files), is_lit(&fx, b)), (true, false));

    // A press in another group's pane puts that group in use.
    let body: RectEpx = fx.rect_of(fx.pane_of("a.rs"));
    fx.press_at(body.center());
    fx.frame();
    assert_eq!((fx.bar_of(files).2, fx.bar_of(b).2), (None, Some(after(&fx, b))));
    assert_eq!((is_lit(&fx, files), is_lit(&fx, b)), (false, true));

    let events: EventList = fx.press_at(fx.bar_of(b).2.expect("it shows").center());
    let heard: Vec<NodeId> = events.iter().filter(|event| event.kind == EventKind::Activate).map(|event| event.node).collect();
    assert_eq!(heard, [fx.bar_of(b).1]);

    // So does a press on the tab a group shows already.
    fx.tap_tab(fx.id("files"));
    fx.frame();
    assert_eq!((fx.bar_of(files).2, fx.bar_of(b).2), (Some(after(&fx, files)), None));
    fx.press_at(body.center());

    // Another tab opens before the button, and one that goes takes it back.
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let c: NodeId = fx.tab(fx.pane_of("c.rs"));
    assert_eq!(fx.bar_of(c).2, Some(after(&fx, c)));
    fx.open(&["a.rs"]);
    fx.frame();
    let a: NodeId = fx.tab(fx.pane_of("a.rs"));
    assert_eq!(fx.bar_of(a).2, Some(after(&fx, a)));
}

/// `gap fill` before a bar's button pushes it to the bar's right end, however
/// many tabs there are. The free room between them is the bar's own still: a
/// press there takes hold of all its tabs.
///
/// Red when the button stands beside the last tab, or when the room before it
/// takes the press.
#[test]
fn a_gap_in_a_bar_pushes_its_button_to_the_right_end() {
    const BAR: &str = "template TabBar height=30, spacing=2 {
            gap fill
            Button plus text=\"+\", width=20, height=20, valign=center, on:activate=Plus
        }";
    let mut fx = Fx::new(&WORK.replace("template TabBar height=30, spacing=2", BAR));
    let many: Vec<String> = (0..20).map(|at| format!("file_{at}.rs")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for paths in [&["a.rs"][..], &["a.rs", "b.rs"], &many] {
        fx.open(paths);
        fx.frame();
        let tab: NodeId = fx.tab(fx.pane_of(paths[0]));
        let (bar, _, button): (NodeId, NodeId, Option<RectEpx>) = fx.bar_of(tab);
        assert_eq!(button.expect("it shows").right(), fx.rect_of(bar).right(), "{} tabs", paths.len());
    }
    fx.open(&["a.rs"]);
    fx.frame();
    let tab: NodeId = fx.tab(fx.pane_of("a.rs"));
    let (bar, _, button): (NodeId, NodeId, Option<RectEpx>) = fx.bar_of(tab);
    let free: PointEpx = PointEpx { x: (fx.rect_of(tab).right() + button.expect("it shows").x) / 2.0, y: Epx(15.0) };
    assert_eq!(gogo_ui::hit(&fx.page, fx.kept.frame(), free, false), Some(bar));
}

/// A button that every bar shows puts its own group in use as it is pressed: the
/// code that hears the press asks for the pane in use, and opens the new one
/// there.
///
/// Red when the tab the button opens lands in the group used before.
#[test]
fn a_press_on_a_bars_button_puts_its_group_in_use() {
    let mut fx = Fx::new(&WORK.replace("template TabBar height=30, spacing=2", "template TabBar height=30, spacing=2 { Button plus text=\"+\", width=20, height=20, on:activate=Plus }"));
    fx.open(&["a.rs"]);
    fx.frame();
    let (files, a): (NodeId, NodeId) = (fx.tab(fx.id("files")), fx.tab(fx.pane_of("a.rs")));
    let in_use = |fx: &Fx| fx.rt.picked_tab(&fx.page, fx.dock());
    for (tab, pane) in [(a, file("a.rs")), (files, WorkPane::Files), (a, file("a.rs"))] {
        let at: RectEpx = fx.bar_of(tab).2.expect("each bar shows it");
        let events: EventList = fx.press_at(at.center());
        assert!(events.iter().any(|event| event.kind == EventKind::Activate && event.node == fx.bar_of(tab).1));
        assert_eq!(in_use(&fx), Some(pane));
    }
}

/// With more tabs than fit, the button is at the right end of the bar, and the
/// tabs scroll in the room it leaves: none shows under it or takes its press, the
/// picked one is in view, and the last one can be scrolled to. The button stays
/// while they move.
///
/// Red when the button scrolls away with the tabs, when a tab lies under it, or
/// when the last tab cannot be reached.
#[test]
fn a_bars_button_stays_in_view_with_more_tabs_than_fit() {
    let paths: Vec<String> = (0..20).map(|at| format!("file_{at}.rs")).collect();
    let mut fx = work_with_buttons(&paths.iter().map(String::as_str).collect::<Vec<&str>>());
    let first: NodeId = fx.tab(fx.pane_of("file_0.rs"));
    fx.tap_tab(fx.pane_of("file_0.rs"));
    fx.frame();
    let (bar, plus, at): (NodeId, NodeId, Option<RectEpx>) = fx.bar_of(first);
    let (whole, at): (RectEpx, RectEpx) = (fx.rect_of(bar), at.expect("it shows"));
    assert_eq!(at.right(), whole.right(), "at the bar's end");
    let node_at = |fx: &Fx, at: PointEpx| gogo_ui::hit(&fx.page, fx.kept.frame(), at, false);
    let is_cut = |fx: &Fx| fx.draws.iter().any(|draw| matches!(draw, Draw::ClipPush(rect) if (rect.right() - at.x).0.abs() < 0.01));
    assert!(is_cut(&fx), "the tabs are cut where the button starts");

    let last: NodeId = fx.tab(fx.pane_of("file_19.rs"));
    let dock: TabsName<WorkPane> = fx.dock();
    fx.rt.pick_tab(&fx.page, dock, &file("file_19.rs"));
    fx.frame();
    fx.frame();
    assert_eq!(fx.bar_of(first).2, Some(at), "it stays");
    let shown: RectEpx = fx.rect_of(last);
    assert!((shown.right() - at.x).0.abs() < 0.01 && fx.rect_of(first).right() < whole.x, "the picked one is in view, whole, beside the button: {shown:?} {at:?}");
    assert_eq!(fx.kept.scroll_range(&fx.page, bar).x, fx.rt.scroll_of(bar).x, "and nothing more to scroll");
    // Back a little: the tab that lies there now is not pressed through it.
    let offset: PointEpx = fx.rt.scroll_of(bar);
    fx.rt.set_scroll(bar, PointEpx { x: offset.x - Epx(30.0), y: Epx::ZERO });
    fx.frame();
    assert_eq!((fx.bar_of(first).2, node_at(&fx, at.center())), (Some(at), Some(plus)));
    assert!(fx.rect_of(last).right() > at.x && node_at(&fx, PointEpx { x: at.x + Epx(1.0), y: whole.y + Epx(2.0) }) != Some(last), "a tab is cut at the button, over and under it too");

    // The group no longer in use gives the tabs the room again.
    let tree: RectEpx = fx.rect("files");
    fx.press_at(tree.center());
    fx.frame();
    assert_eq!(fx.bar_of(first).2, None);
}
