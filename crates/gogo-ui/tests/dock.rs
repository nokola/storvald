//! `Dock` and `Pane`: panes in groups with tabs, the bars between them, the
//! layout a person makes, and that layout saved and put back.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NodeId, Page, Value};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime, SELECTED};
use gogo_ui::{KeptFrame, MOUSE_ID, PointEpx, SavedBox, SavedLayout, SavedPart, TabName, TabsName};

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
            when selected title.bold=true
        }
        template Tabs height=30, spacing=2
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
        let afresh: Vec<RectEpx> = gogo_ui::layout(&self.page, &gogo_ui::resolve(&self.page, &self.rt), self.view, &FixedAdvance);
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
        self.touch(Phase::Down, x, y);
        self.touch(Phase::Up, x, y)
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
    assert_eq!(tab_b.x, tab_a.right() + gogo_ui::Epx(2.0), "template Tabs' spacing");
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
    fx.rt.pick_tab(&fx.page, dock, &file("b.rs"));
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
    fx.tap_tab(fx.pane_of("b.rs"));
    // The files' own pane is used after it: the next file still opens by
    // the last one that was used.
    fx.tap_tab(fx.id("files"));
    fx.open(&["a.rs", "b.rs", "c.rs"]);
    fx.frame();
    let strip_of_b: f32 = fx.rect_of(fx.tab(fx.pane_of("b.rs"))).x.0;
    assert!(fx.rect_of(fx.tab(fx.pane_of("c.rs"))).x.0 > strip_of_b);
    fx.open(&["a.rs"]);
    fx.frame();
    assert_eq!(fx.rect_of(fx.pane_of("a.rs")).w.0, 801.0, "the other group gave its room");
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
        (dock("layout Row { Pane a visibility=gone { } }"), "while its tab is picked"),
        (dock("layout Row { Tabs t background=#FFFFFF { Pane a { } } }"), "template Tabs"),
        (dock("layout Row { Tabs { Pane a { } } }"), "needs a name"),
        (dock("layout Row { Tabs t { Tab a } }"), "write a `Pane`"),
        (dock("layout Row { repeat r by $item.id { Pane a { } } }"), "in a `Tabs`"),
        (dock("layout Row { Tabs t { repeat r { Pane a { } } } }"), "needs `by`"),
        (dock("layout Row { Label text=\"x\" }"), "inside a `Pane`"),
        ("View v { Pane a { } }".to_string(), "of a `Dock`"),
    ];
    for (src, says) in &refused {
        let messages: Vec<String> = messages(src);
        assert!(messages.iter().any(|message| message.starts_with("G7028") && message.contains(says)), "{src}\nwanted `{says}` in {messages:#?}");
    }
    assert!(messages(WORK).is_empty(), "{:#?}", messages(WORK));
}
