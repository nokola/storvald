//! `Tabs` and `Tab`: a strip of tabs, one picked; what the build asks of
//! one, the pick, the keys, the close request, and the code a build
//! writes for it.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, Event, EventKind, EventList, Input, Key, Mods, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page, Value};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime, SELECTED};
use gogo_ui::{KeptFrame, PointEpx, TabName, TabsName};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

/// A strip with a written tab, tabs from data, and a template.
const STRIP: &str = "View v {
    Column width=fill, height=fill {
        Tabs tabs width=fill, height=36, on:change=TabPicked, on:close=TabClosed {
            template Tab $title=\"\" {
                Row spacing=6 {
                    Label title text=$title
                    Button close text=\"x\", on:activate=TabClosed
                }
                when selected title.font_weight=bold
            }
            layout Row spacing=2 {
                Tab home title=\"Home\"
                repeat projects by $item.id {
                    Tab open title=$item.title
                }
            }
        }
    }
}
";

/// The mouse picks a tab as its button goes down, once: the lift sends no
/// second `change`, also when the page picked another tab in between. A drag
/// that began on the picked tab is no `reselect`. A finger picks as it lifts.
///
/// Red when what a tab shows waits for the lift, when a tab "+" takes the pick
/// back from the tab it opened, or when a finger that scrolls the strip picks
/// the tab it landed on.
#[test]
fn the_mouse_picks_a_tab_as_its_button_goes_down() {
    let strip: String = STRIP.replace("on:close=TabClosed {\n", "on:close=TabClosed, on:reselect=TabReselected, on:activate=TabPressed, on:reorder=TabMoved {\n");
    let mut fx = Fx::new(&strip, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    let on = |fx: &Fx, row: NodeId| -> PointEpx {
        let r: RectEpx = fx.rect(row);
        PointEpx::new(r.x.0 + 4.0, r.y.0 + r.h.0 / 2.0)
    };
    let sample = |fx: &mut Fx, tool: gogo_ui::Tool, phase: Phase, at: PointEpx, t: f64| -> Vec<String> {
        let id: u64 = if tool == gogo_ui::Tool::Mouse { gogo_ui::MOUSE_ID } else { 1 };
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t, id, tool, ..Touch::PLAIN });
        fx.frame();
        fx.heard(&events).into_iter().map(|(name, ..)| name).collect()
    };
    let (mouse, finger) = (gogo_ui::Tool::Mouse, gogo_ui::Tool::Finger);
    let at: PointEpx = on(&fx, rows[2]);
    assert_eq!(sample(&mut fx, mouse, Phase::Down, at, 1.0), ["TabPicked"]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(8))), "before the lift");
    // Held for longer than a double click may take.
    assert_eq!(sample(&mut fx, mouse, Phase::Up, at, 4.0), ["TabPressed"]);

    // The page picks another tab while the button is down.
    let at: PointEpx = on(&fx, rows[1]);
    assert_eq!(sample(&mut fx, mouse, Phase::Down, at, 10.0), ["TabPicked"]);
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Home);
    fx.frame();
    assert_eq!(sample(&mut fx, mouse, Phase::Up, at, 10.1), ["TabPressed"]);
    assert_eq!(fx.picked(), Some(Tab::Home), "the lift takes the pick back from nobody");

    // The picked tab dragged to the strip's end: no press on the picked tab.
    let at: PointEpx = on(&fx, rows[1]);
    assert_eq!(sample(&mut fx, mouse, Phase::Down, at, 20.0), ["TabPicked"]);
    assert_eq!(sample(&mut fx, mouse, Phase::Up, at, 20.1), ["TabPressed"]);
    assert!(sample(&mut fx, mouse, Phase::Down, at, 30.0).is_empty(), "it is picked already");
    let end: RectEpx = fx.rect(rows[2]);
    let to: PointEpx = PointEpx::new(end.right().0 - 2.0, at.y.0);
    assert!(sample(&mut fx, mouse, Phase::Move, to, 30.2).is_empty());
    assert_eq!(sample(&mut fx, mouse, Phase::Up, to, 30.4), ["TabMoved"]);

    // A finger.
    let at: PointEpx = on(&fx, rows[2]);
    assert!(sample(&mut fx, finger, Phase::Down, at, 40.0).is_empty());
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))), "it may scroll the strip");
    assert_eq!(sample(&mut fx, finger, Phase::Up, at, 40.1), ["TabPicked", "TabPressed"]);
}

/// A press gives a tab no fill of its own: with the mouse it looks picked from
/// the moment the button goes down, and under a finger as before until the lift.
/// A `when held` that the file writes still does.
///
/// Red when a lighter rectangle flashes around a tab as it is pressed.
#[test]
fn a_press_paints_nothing_over_a_tab() {
    use gogo_ui::prop::BACKGROUND;
    let press = |src: &str, tool: gogo_ui::Tool| {
        let mut fx = Fx::new(src, &[7, 8]);
        let row: NodeId = fx.rows()[2];
        let fill = |fx: &Fx| fx.kept.look().get(&fx.page, row, BACKGROUND);
        let r: RectEpx = fx.rect(row);
        let sample = |fx: &mut Fx, phase: Phase, t: f64| {
            let id: u64 = if tool == gogo_ui::Tool::Mouse { gogo_ui::MOUSE_ID } else { 1 };
            fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(r.x.0 + 4.0, r.y.0 + r.h.0 / 2.0), t, id, tool, ..Touch::PLAIN });
            fx.frame();
        };
        let before = fill(&fx);
        sample(&mut fx, Phase::Down, 1.0);
        assert!(fx.rt.has(row, gogo_ui::runtime::HELD));
        let pressed = fill(&fx);
        sample(&mut fx, Phase::Up, 1.1);
        (before, pressed, fill(&fx))
    };
    // The file says how a picked tab looks: a bold title, and no fill.
    for tool in [gogo_ui::Tool::Mouse, gogo_ui::Tool::Finger] {
        assert_eq!(press(STRIP, tool), (None, None, None), "{tool:?}");
    }
    // gogo's own look of a picked tab, a fill.
    let plain: String = STRIP.replace("when selected title.font_weight=bold", "");
    let (before, pressed, after) = press(&plain, gogo_ui::Tool::Mouse);
    assert!(before.is_none() && after.is_some() && pressed == after, "picked at once, and nothing over it: {pressed:?} {after:?}");
    let (before, pressed, after) = press(&plain, gogo_ui::Tool::Finger);
    assert!(before.is_none() && pressed.is_none() && after.is_some(), "picked by the lift");
    let own: String = STRIP.replace("when selected title", "when held background=#112233\n                when selected title");
    let (_, pressed, after) = press(&own, gogo_ui::Tool::Mouse);
    assert!(pressed.is_some() && after.is_none(), "the file's own");
}

/// The hand over a tab and over its close button, the arrow beside the last
/// one.
///
/// Red when nothing says that a tab can be pressed, or when the mouse's cursor
/// changes back and forth along a strip.
#[test]
fn the_mouse_shows_a_hand_over_a_tab() {
    let mut fx = Fx::new(STRIP, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    let mut cursor_at = |at: PointEpx| -> gogo_ui::MouseCursor {
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
        fx.input.mouse_cursor()
    };
    let (tab, last): (RectEpx, RectEpx) = (fx.kept.rects()[rows[1].index()], fx.kept.rects()[rows[2].index()]);
    let close: NodeId = fx.page.descendants(rows[1]).find(|d| fx.page.nodes[*d].kind == gogo_ui::Kind::Button).unwrap();
    let close: RectEpx = fx.kept.rects()[close.index()];
    assert_eq!(cursor_at(PointEpx::new(tab.x.0 + 4.0, tab.y.0 + tab.h.0 / 2.0)), gogo_ui::MouseCursor::Hand, "over the tab");
    assert_eq!(cursor_at(PointEpx::new(close.x.0 + close.w.0 / 2.0, close.y.0 + close.h.0 / 2.0)), gogo_ui::MouseCursor::Hand, "over its close button");
    assert_eq!(cursor_at(PointEpx::new(last.right().0 + 20.0, tab.y.0 + tab.h.0 / 2.0)), gogo_ui::MouseCursor::Arrow, "past the last tab");
}

/// The enum a build writes for `STRIP`'s Tabs, by hand: a test's page is
/// compiled at run time.
#[derive(Clone, Debug, PartialEq)]
enum Tab {
    Home,
    Open(ItemKey),
}

impl TabName for Tab {
    fn place(&self) -> u16 {
        match self {
            Tab::Home => 0,
            Tab::Open(_) => 1,
        }
    }

    fn key(&self) -> Option<&ItemKey> {
        match self {
            Tab::Home => None,
            Tab::Open(key) => Some(key),
        }
    }

    fn from_tab(place: u16, key: Option<ItemKey>) -> Option<Tab> {
        match place {
            0 => Some(Tab::Home),
            1 => key.map(Tab::Open),
            _ => None,
        }
    }
}

fn record(id: i64, title: &str) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string()))])
}

/// A page whose Tabs is named `tabs` and whose repeat is named
/// `projects`, drawn through the kept frame a host uses.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    tabs: TabsName<Tab>,
    projects: NodeId,
}

impl Fx {
    fn new(src: &str, ids: &[i64]) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let projects: NodeId = page.find("projects").expect("a repeat named projects");
        let tabs: TabsName<Tab> = TabsName::bind(&page, "tabs").expect("a Tabs named tabs");
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), tabs, projects };
        fx.frame();
        fx.set(ids);
        fx
    }

    /// Hands the repeat its items: one a project id.
    fn set(&mut self, ids: &[i64]) {
        let items: Vec<Item> = ids.iter().map(|id| record(*id, &format!("project {id}"))).collect();
        self.rt.set_items(&mut self.page, self.projects, &items).unwrap();
        self.frame();
    }

    /// One frame of the road a host draws by.
    fn frame(&mut self) {
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut draws, None);
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    /// The tabs as they lie.
    fn rows(&self) -> Vec<NodeId> {
        self.rt.tab_rows(&self.page, self.tabs)
    }

    /// Which tabs hold `selected`.
    fn picks(&self) -> Vec<bool> {
        self.rows().iter().map(|row| self.rt.has(*row, SELECTED)).collect()
    }

    fn picked(&self) -> Option<Tab> {
        self.rt.picked_tab(&self.page, self.tabs)
    }

    /// A press and a lift at `at`, with `buttons` down.
    fn click(&mut self, at: PointEpx, buttons: Buttons) -> EventList {
        self.click_when(at, buttons, 1.0)
    }

    /// `click` at the time `t`, in seconds.
    fn click_when(&mut self, at: PointEpx, buttons: Buttons, t: f64) -> EventList {
        let mut events: EventList = EventList::new();
        for (phase, t) in [(Phase::Down, t), (Phase::Up, t + 0.05)] {
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }

    /// A tap on the left part of the tab `row`, clear of its close button.
    fn tap(&mut self, row: NodeId) -> EventList {
        let r: RectEpx = self.rect(row);
        self.click(PointEpx::new(r.x.0 + 4.0, r.y.0 + r.h.0 / 2.0), Buttons::PRIMARY)
    }

    fn key(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    /// The handler names of `events`, each with what its event is.
    fn heard(&self, events: &EventList) -> Vec<(String, EventKind, NodeId)> {
        events.iter().filter_map(|ev: &Event| self.page.handler_name(ev).map(|name| (name.to_string(), ev.kind, ev.node))).collect()
    }
}

/// The tab a page starts on, a tap on another, and what the page hears.
#[test]
fn one_tab_is_picked_and_a_tap_picks_another() {
    let mut fx = Fx::new(STRIP, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    assert_eq!(rows.len(), 3, "the written tab, then one a project");
    assert_eq!(fx.picks(), vec![true, false, false], "the first written tab is picked at the start");
    assert_eq!(fx.picked(), Some(Tab::Home));

    let events: EventList = fx.tap(rows[2]);
    assert_eq!(fx.picks(), vec![false, false, true]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(8))));
    let heard = fx.heard(&events);
    assert_eq!(heard.len(), 1, "a change, and the tab names no `on:activate=`: {heard:?}");
    assert_eq!(heard[0], ("TabPicked".to_string(), EventKind::Change(Value::VPick(1)), rows[2]), "the change is on the Tab, with the place of its `Tab` line");
    assert_eq!(fx.rt.item_key(&fx.page, rows[2]), Some(&ItemKey::Int(8)), "and the Tab's row has the key");

    // A tap on the picked tab picks nothing anew.
    let again: EventList = fx.tap(rows[2]);
    assert!(fx.heard(&again).is_empty(), "{:?}", fx.heard(&again));
    // Back to the written one.
    let events: EventList = fx.tap(rows[0]);
    assert_eq!(fx.heard(&events)[0].1, EventKind::Change(Value::VPick(0)));
    assert_eq!(fx.picked(), Some(Tab::Home));
}

/// The pick stays with its key through a new list of items, and goes to
/// the tab before when its item is gone.
#[test]
fn the_pick_follows_its_key_and_falls_back_to_the_tab_before() {
    let mut fx = Fx::new(STRIP, &[7, 8, 9]);
    assert!(fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(8))));
    fx.frame();
    assert_eq!(fx.picks(), vec![false, false, true, false]);
    // Another order: the pick is where key 8 is.
    fx.set(&[9, 8, 7]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(8))));
    assert_eq!(fx.picks(), vec![false, false, true, false]);
    fx.set(&[8, 9, 7]);
    assert_eq!(fx.picks(), vec![false, true, false, false]);
    // Its item goes away: the tab before it (Home here).
    fx.set(&[9, 7]);
    assert_eq!(fx.picked(), Some(Tab::Home));
    assert_eq!(fx.picks(), vec![true, false, false]);
    // The last project picked and closed: the one before it.
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(7)));
    fx.set(&[9]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(9))));
    // A tab picked before its row is there is picked when it comes.
    assert!(!fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(42))), "no such row yet");
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(9))), "the tab picked now stays");
    fx.set(&[9, 42]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(42))));
}

/// Ctrl+Tab and Ctrl+Shift+Tab pick the next tab and the one before,
/// around the ends; Ctrl+W and the mouse's middle button ask to close.
#[test]
fn the_keys_and_the_middle_button_of_a_tabs() {
    let mut fx = Fx::new(STRIP, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    let events: EventList = fx.key(Key::Tab, Mods::CTRL);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))));
    assert_eq!(fx.heard(&events), vec![("TabPicked".to_string(), EventKind::Change(Value::VPick(1)), rows[1])]);
    fx.key(Key::Tab, Mods::CTRL);
    fx.key(Key::Tab, Mods::CTRL);
    assert_eq!(fx.picked(), Some(Tab::Home), "past the last tab: the first");
    fx.key(Key::Tab, Mods { shift: true, ctrl: true, alt: false });
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(8))), "before the first tab: the last");
    fx.key(Key::TabBack, Mods::CTRL);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))));

    // Ctrl+W: the picked tab's close request. Nothing closes by itself.
    let events: EventList = fx.key(Key::Char('w'), Mods::CTRL);
    assert_eq!(fx.heard(&events), vec![("TabClosed".to_string(), EventKind::Close, rows[1])]);
    assert_eq!(fx.rows().len(), 3);
    // The middle button on a tab that is not picked: that tab's request,
    // and the pick stays.
    let r: RectEpx = fx.rect(rows[2]);
    let events: EventList = fx.click(PointEpx::new(r.x.0 + 4.0, r.y.0 + r.h.0 / 2.0), Buttons::MIDDLE);
    assert_eq!(fx.heard(&events), vec![("TabClosed".to_string(), EventKind::Close, rows[2])]);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))));
    // The template's own close button reports the same handler, on a
    // node inside its tab.
    let close: NodeId = fx.page.descendants(rows[2]).find(|d| fx.page.nodes[*d].kind == gogo_ui::Kind::Button).unwrap();
    let r: RectEpx = fx.rect(close);
    let events: EventList = fx.click(PointEpx::new(r.x.0 + r.w.0 / 2.0, r.y.0 + r.h.0 / 2.0), Buttons::PRIMARY);
    let heard = fx.heard(&events);
    assert_eq!((heard[0].0.as_str(), heard[0].1), ("TabClosed", EventKind::Activate));
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))), "a press on the button is the button's, not the tab's");
    // A plain Tab still walks the keyboard's cursor, and Ctrl+W with no
    // Ctrl is a letter.
    assert!(fx.key(Key::Char('w'), Mods::NONE).is_empty());
}

/// `on:reselect=`: a press on the picked tab, or Enter there, before its
/// `activate`. A press that picks is a `change` alone, also when it is the
/// first click of a double click, and so are the tab keys.
///
/// Red when a page that goes back to a tab's first page at `reselect` loses
/// what is open there as the person comes to that tab.
#[test]
fn a_press_on_the_picked_tab_is_told_apart() {
    let strip: String = STRIP.replace("on:close=TabClosed {\n", "on:close=TabClosed, on:reselect=TabReselected, on:activate=TabPressed {\n");
    let mut fx = Fx::new(&strip, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    let tap = |fx: &mut Fx, row: NodeId, t: f64| -> Vec<String> {
        let r: RectEpx = fx.rect(row);
        let events: EventList = fx.click_when(PointEpx::new(r.x.0 + 4.0, r.y.0 + r.h.0 / 2.0), Buttons::PRIMARY, t);
        assert!(events.iter().all(|event| event.kind != EventKind::Reselect || event.node == row), "on the tab, which says which one it is");
        fx.heard(&events).into_iter().map(|(name, ..)| name).collect()
    };
    assert_eq!(tap(&mut fx, rows[0], 1.0), ["TabReselected", "TabPressed"], "the tab the page starts on");
    assert_eq!(tap(&mut fx, rows[2], 2.0), ["TabPicked", "TabPressed"]);
    assert_eq!(tap(&mut fx, rows[2], 2.2), ["TabPressed"], "the second click of a double click");
    assert_eq!(tap(&mut fx, rows[2], 4.0), ["TabReselected", "TabPressed"]);
    assert_eq!(tap(&mut fx, rows[2], 4.2), ["TabReselected", "TabPressed"], "each press on the picked tab");
    // A key picks: the press after it is on the picked tab.
    fx.key(Key::Tab, Mods::CTRL);
    assert_eq!(fx.picked(), Some(Tab::Home));
    assert_eq!(tap(&mut fx, rows[0], 6.0), ["TabReselected", "TabPressed"]);
    // Enter, with the keyboard on the tab, as a press.
    fx.key(Key::Tab, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[0]), "from its close button");
    let events: EventList = fx.key(Key::Enter, Mods::NONE);
    assert_eq!(fx.heard(&events).into_iter().map(|(name, ..)| name).collect::<Vec<_>>(), ["TabReselected", "TabPressed"]);

    let rust: String = gogo_ui::emit::emit_rust(&compile(&strip, &|_| None).page, "strip").unwrap();
    assert!(rust.contains("TabReselected(Tab),"), "the handler carries the tab");
    for (src, wanted) in [("View v { Button b text=\"b\", on:reselect=Again }", "G0072"), ("View v { Tabs tabs on:reselected=Again { layout Row { Tab a { Label text=\"a\" } } } }", "`on:reselected` is spelled `on:reselect`")] {
        let said: String = messages(src);
        assert!(said.contains(wanted), "{said}");
    }
}

/// `on:reorder=`: the mouse drags a tab of the `repeat` to another place,
/// with a line there, and the lift raises the tab with its new place. A tab
/// the file writes keeps its own, and with no such line none drags.
#[test]
fn a_tab_is_dragged_to_another_place() {
    let reorder: String = STRIP.replace("on:close=TabClosed {\n", "on:close=TabClosed, on:reorder=TabMoved {\n").replace("Tab home title=\"Home\"\n", "Tab home title=\"Home\"\n                Tab news title=\"News\"\n").replace("title=$item.title", "title=\"p\"");
    let standing: String = reorder.replace("layout Row", "layout Column").replace("height=36", "height=fill");
    for (src, is_down) in [(&reorder, false), (&standing, true)] {
        let mut fx: Fx = Fx::new(src, &[7, 8, 9]);
        let rows: Vec<NodeId> = fx.rows();
        // The near or the far part of a tab, along the way the tabs lie.
        let at = |fx: &Fx, row: NodeId, part: f32| -> PointEpx {
            let r: RectEpx = fx.rect(row);
            if is_down { PointEpx { x: r.x + gogo_ui::Epx(3.0), y: r.y + r.h * part } } else { PointEpx { x: r.x + r.w * part, y: r.y + gogo_ui::Epx(3.0) } }
        };
        let drag = |fx: &mut Fx, from: PointEpx, to: PointEpx| -> (bool, EventList) {
            let mut events: EventList = EventList::new();
            let mut has_mark: bool = false;
            for (phase, at) in [(Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
                events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t: 1.0, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN }));
                fx.frame();
                has_mark |= fx.rt.drop_mark(&fx.page).is_some();
            }
            assert!(fx.rt.drop_mark(&fx.page).is_none());
            (has_mark, events)
        };
        // `rows`: Home, News, 7, 8, 9. Each drag: the tab, where to, and the
        // place it is told.
        for (from, (to, part), place) in [(4, (2, 0.1), Some(0)), (2, (4, 0.9), Some(2)), (2, (3, 0.9), Some(1)), (3, (0, 0.1), Some(0)), (3, (2, 0.9), None), (0, (4, 0.9), None)] {
            let (start, end): (PointEpx, PointEpx) = (at(&fx, rows[from], 0.1), at(&fx, rows[to], part));
            let (has_mark, events) = drag(&mut fx, start, end);
            assert_eq!(has_mark, place.is_some(), "{from} to {to}");
            let moved: Vec<(String, EventKind, NodeId)> = fx.heard(&events).into_iter().filter(|(_, kind, _)| matches!(kind, EventKind::Reorder(_))).collect();
            let wanted: Vec<(String, EventKind, NodeId)> = place.map(|place| ("TabMoved".to_string(), EventKind::Reorder(place), rows[from])).into_iter().collect();
            assert_eq!(moved, wanted, "{from} to {to}");
            assert_eq!(fx.rows(), rows, "the page's code moves it");
        }
    }
    let mut fx: Fx = Fx::new(STRIP, &[7, 8]);
    let (from, to): (RectEpx, RectEpx) = (fx.rect(fx.rows()[2]), fx.rect(fx.rows()[1]));
    for (phase, at) in [(Phase::Down, from.center()), (Phase::Move, to.center())] {
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t: 1.0, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
    }
    assert!(fx.rt.drop_mark(&fx.page).is_none(), "nobody would hear of it");
}

/// A Tabs page with `body` as the Tabs' body.
/// `on:drag_out=`: the mouse drags a tab of the `repeat` far out of the
/// strip, and the page hears the tab with the pointer's place, once, while
/// the mouse is still down. The drag is over with it: no mark shows, and the
/// lift picks and moves nothing: the strip shows again what it showed before
/// the press. Near the strip the tab stays in it. The one
/// tab of a `repeat` leaves too; a tab the file writes never does. Where the
/// host's windows follow the pointer, the tab leaves at the strip's edge,
/// and along the strip it stays.
///
/// Red when a tab cannot leave its strip, leaves at a shake of the hand, or
/// is told twice; or when a tab whose window follows the pointer comes loose
/// far from where the person took it.
#[test]
fn a_tab_is_dragged_out_of_its_strip() {
    let src: String = STRIP.replace("on:close=TabClosed {\n", "on:close=TabClosed, on:reorder=TabMoved, on:drag_out=TabDraggedOut {\n");
    let touch = |fx: &mut Fx, phase: Phase, at: PointEpx| -> Vec<(String, EventKind, NodeId)> {
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t: 1.0, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        fx.frame();
        fx.heard(&events)
    };
    for ids in [&[7_i64, 8][..], &[7][..]] {
        let mut fx: Fx = Fx::new(&src, ids);
        let rows: Vec<NodeId> = fx.rows();
        let picked_before: Option<Tab> = fx.picked();
        let (strip, tab): (RectEpx, RectEpx) = (fx.rect(fx.tabs.node()), fx.rect(rows[1]));
        let start: PointEpx = PointEpx { x: tab.x + gogo_ui::Epx(3.0), y: tab.y + gogo_ui::Epx(3.0) };
        let under = |by: f32| PointEpx { x: start.x, y: strip.bottom() + gogo_ui::Epx(by) };
        assert!(touch(&mut fx, Phase::Down, start).iter().all(|(_, kind, _)| !matches!(kind, EventKind::DragOut(_))));
        assert_eq!(touch(&mut fx, Phase::Move, under(10.0)), [], "near the strip: the hand shook");
        let far: PointEpx = under(40.0);
        assert_eq!(touch(&mut fx, Phase::Move, far), [("TabPicked".to_string(), EventKind::Change(Value::VPick(0)), rows[0]), ("TabDraggedOut".to_string(), EventKind::DragOut(far), rows[1])]);
        assert!(fx.rt.drop_mark(&fx.page).is_none());
        // The pointer holds nothing: it moves on and lifts over another tab.
        let over_home: PointEpx = fx.rect(rows[0]).center();
        assert_eq!(touch(&mut fx, Phase::Move, under(80.0)), []);
        assert_eq!(touch(&mut fx, Phase::Move, over_home), []);
        assert_eq!(touch(&mut fx, Phase::Up, over_home), []);
        assert_eq!((fx.rows(), fx.picked()), (rows, picked_before), "the page's code takes the tab out");
    }
    // The tab the file writes.
    let mut fx: Fx = Fx::new(&src, &[7, 8]);
    let home: RectEpx = fx.rect(fx.rows()[0]);
    touch(&mut fx, Phase::Down, home.center());
    let heard = touch(&mut fx, Phase::Move, PointEpx { x: home.center().x, y: home.bottom() + gogo_ui::Epx(60.0) });
    assert_eq!(heard, []);

    // A host whose windows follow the pointer.
    let mut fx: Fx = Fx::new(&src, &[7, 8]);
    fx.input.set_can_windows_follow_pointer(true);
    let rows: Vec<NodeId> = fx.rows();
    let (strip, tab): (RectEpx, RectEpx) = (fx.rect(fx.tabs.node()), fx.rect(rows[1]));
    let start: PointEpx = tab.center();
    touch(&mut fx, Phase::Down, start);
    let along: PointEpx = PointEpx { x: start.x + gogo_ui::Epx(30.0), y: strip.bottom() - gogo_ui::Epx(1.0) };
    assert!(touch(&mut fx, Phase::Move, along).iter().all(|(_, kind, _)| !matches!(kind, EventKind::DragOut(_))), "along the strip the tab stays in it");
    let out: PointEpx = PointEpx { x: along.x, y: strip.bottom() + gogo_ui::Epx(6.0) };
    assert_eq!(touch(&mut fx, Phase::Move, out).last(), Some(&("TabDraggedOut".to_string(), EventKind::DragOut(out), rows[1])), "just out of the strip");

    for (src, part) in [("View v { Button b text=\"b\", on:drag_out=Out }", "G0072"), ("View v { Label l text=\"b\", on:drag_out=Out }", "G0072"), ("View v { Tabs tabs on:drag_out=Out { layout Row { Tab a { Label text=\"a\" } } } }", "G9020")] {
        let text: String = messages(src);
        assert!(text.contains(part) && text.contains("drag_out"), "wanted {part}\n{src}\n{text}");
    }
}

fn tabs_page(body: &str) -> String {
    format!("View v {{\n    Tabs tabs width=fill, height=36 {{\n{body}\n    }}\n}}\n")
}

/// The build errors of a `Tabs`, each with a way out in its text.
#[test]
fn a_tabs_written_wrong_is_refused_with_a_way_out() {
    let refused = |src: String, part: &str| {
        let text: String = messages(&src);
        assert!(text.contains("G9020") && text.contains(part), "wanted G9020 with `{part}`\n{src}\n{text}");
    };
    refused(tabs_page("Tab home { Label text=\"a\" }"), "in a `layout` block");
    refused(tabs_page("layout Row { Tab a { Label text=\"a\" } }\nlayout Column { Tab b { Label text=\"b\" } }"), "one `layout` block");
    refused(tabs_page("layout Row { Tab a { Label text=\"a\" } }\nLabel text=\"beside\""), "in a Tabs' body");
    refused("View v { Tabs width=fill, height=36 { layout Row { Tab a { Label text=\"a\" } } } }".to_string(), "needs a name");
    refused(tabs_page("layout Row { Tab { Label text=\"a\" } }"), "a `Tab` needs a name");
    refused(tabs_page("layout Row { Tab a { Label text=\"a\" }\nLabel text=\"x\" }"), "the block holds the tabs");
    refused(tabs_page("layout Row { }"), "holds no tab");
    refused(tabs_page("layout Row { Tab a selected=true { Label text=\"a\" }\nTab b selected=true { Label text=\"b\" } }"), "one tab is picked at the start");
    refused(tabs_page("layout Row { repeat xs by $item.id { Tab x { Label text=$item.title } }\nrepeat ys by $item.id { Tab y { Label text=$item.title } } }"), "at most one `repeat`");
    refused(tabs_page("layout Row { repeat xs { Tab x { Label text=$item.title } } }"), "needs `by`");
    refused(tabs_page("layout Row { repeat xs by $item.id { Tab { Label text=$item.title } } }"), "the `Tab` of a `repeat` needs a name");
    refused(tabs_page("layout Row { repeat xs by $item.id { Label text=$item.title } }"), "its row is one `Tab` line");
    refused(tabs_page("layout Row { repeat xs by $item.id { Tab x selected=true { Label text=$item.title } } }"), "would pick every row");
    refused("View v { Column { Tab lost { Label text=\"a\" } } }".to_string(), "is a tab of a `Tabs`");
    // A close request has a handler only on a Tabs and on a Tab.
    let text: String = messages("View v { Button b text=\"x\", on:close=Gone }");
    assert!(text.contains("G0072"), "{text}");
    // Tabs the file writes out have the file's order.
    refused("View v { Tabs tabs on:reorder=Moved { layout Row { Tab a { Label text=\"a\" } } } }".to_string(), "with no `repeat`");
    let text: String = messages("View v { Dock work on:reorder=Moved { template Tab $title=\"\" { Label text=$title } layout Row { Pane a title=\"a\" { } } } }");
    assert!(text.contains("G0072") && text.contains("moves its panes by itself"), "{text}");
    let text: String = messages("View v { List l on:reorder=Moved { repeat xs by $item.id { ListItem { Label text=\"a\" } } } }");
    assert!(text.contains("G0072") && text.contains("`on:reorder` is a `Tabs`'"), "{text}");
    // What a List's line takes and a Tabs' does not.
    for word in ["select=one", "layout=Row"] {
        let text: String = messages(&format!("View v {{ Tabs tabs {word} {{ layout Row {{ Tab a {{ Label text=\"a\" }} }} }} }}"));
        assert!(!text.is_empty(), "`{word}` on a Tabs' line is refused");
    }
}

/// A written tab with `selected=true` is the one picked at the start,
/// and a Tabs laid as a column picks with the same keys.
#[test]
fn the_start_tab_is_the_one_that_says_so() {
    let src: String = tabs_page("layout Column { Tab a { Label text=\"a\" }\nTab b selected=true { Label text=\"b\" }\nTab c { Label text=\"c\" } }");
    let c = compile(&src, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    let mut kept = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    let tabs: NodeId = page.find("tabs").unwrap();
    let rows: Vec<NodeId> = rt.tab_rows(&page, tabs);
    assert_eq!(rows.iter().map(|row| rt.has(*row, SELECTED)).collect::<Vec<bool>>(), vec![false, true, false]);
    assert!(kept.rects()[rows[1].index()].y > kept.rects()[rows[0].index()].y, "a column of tabs");
    let mut input = Input::default();
    input.key(&mut page, &mut rt, kept.frame(), &FixedAdvance, Key::Tab, Mods::CTRL);
    assert_eq!(rt.picked_tab_row(&page, tabs), Some(rows[2]));
}

/// A tab picked out of view is in view in the frame that picks it: the
/// strip pans in that frame, not one later.
///
/// Red when the frame is drawn with the rectangles from before the pan.
#[test]
fn the_picked_tab_is_brought_into_view_in_the_frame_that_picks_it() {
    let ids: Vec<i64> = (1..=30).collect();
    let mut fx = Fx::new(STRIP, &ids);
    let strip: RectEpx = fx.rect(fx.tabs.node());
    let rows: Vec<NodeId> = fx.rows();
    let last: NodeId = *rows.last().unwrap();
    assert!(fx.rect(last).x.0 > strip.x.0 + strip.w.0, "30 tabs do not fit: the last lies past the strip's end");
    assert!(fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(30))));
    fx.frame();
    let shown: RectEpx = fx.rect(last);
    assert!(shown.x.0 >= strip.x.0 - 0.01 && shown.x.0 + shown.w.0 <= strip.x.0 + strip.w.0 + 0.01, "in view in the frame that picked it: {shown:?} in {strip:?}");
    assert!(fx.rt.scroll_of(fx.tabs.node()).x.0 > 0.0);
    // And back to the first.
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Home);
    fx.frame();
    assert_eq!(fx.rt.scroll_of(fx.tabs.node()).x.0, 0.0);
    // Ctrl+Shift+Tab from the first tab: the last, in view.
    fx.key(Key::Tab, Mods { shift: true, ctrl: true, alt: false });
    let shown: RectEpx = fx.rect(last);
    assert!(shown.x.0 + shown.w.0 <= strip.x.0 + strip.w.0 + 0.01, "{shown:?}");
}

/// The picked tab lies over its neighbours: where two tabs overlap
/// (`spacing=` below 0), a press there is the picked tab's.
#[test]
fn the_picked_tab_lies_over_its_neighbours() {
    let src: String = STRIP.replace("layout Row spacing=2", "layout Row spacing=-10");
    let mut fx = Fx::new(&src, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    let (first, second): (RectEpx, RectEpx) = (fx.rect(rows[1]), fx.rect(rows[2]));
    assert!(second.x.0 < first.x.0 + first.w.0, "the tabs overlap: {first:?} {second:?}");
    let shared = PointEpx::new(second.x.0 + 3.0, second.y.0 + 2.0);
    let top_tab = |fx: &Fx| -> NodeId {
        let mut at: NodeId = gogo_ui::draw::hit(&fx.page, fx.kept.frame(), shared, true).expect("a node where the tabs overlap");
        while fx.page.nodes[at].kind != gogo_ui::Kind::Tab {
            at = fx.page.nodes[at].parent;
        }
        at
    };
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(7)));
    fx.frame();
    assert_eq!(top_tab(&fx), rows[1], "the picked tab, though the file writes it first");
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(8)));
    fx.frame();
    assert_eq!(top_tab(&fx), rows[2]);
}

/// A Tabs takes a template a layout, as a List does: side tabs show
/// another body than a strip's, and a `when` turns the Tabs.
#[test]
fn a_tabs_takes_a_template_a_layout() {
    let src = "arrangement wide\nView v {
    Tabs tabs width=fill, height=fill {
        template Tab for_layout=Row, $title=\"\" { Label strip text=$title }
        template Tab for_layout=Column, $title=\"\" { Row { Label mark text=\">\"\nLabel side text=$title } }
        layout Row {
            Tab home title=\"Home\"
            Tab files title=\"Files\"
        }
    }
}
when wide {
    tabs.layout = Column
}
";
    let c = compile(src, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    let mut kept = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    let tabs: NodeId = page.find("tabs").unwrap();
    let rows: Vec<NodeId> = rt.tab_rows(&page, tabs);
    let shown = |page: &Page, kept: &KeptFrame, row: NodeId| -> Vec<String> { page.descendants(row).filter(|d| page.nodes[*d].kind == gogo_ui::Kind::Label && kept.rects()[d.index()].w.0 > 0.0).map(|d| page.str(page.nodes[d].name).rsplit('/').next().unwrap().to_string()).collect() };
    assert_eq!(shown(&page, &kept, rows[1]), vec!["strip"]);
    assert!(kept.rects()[rows[1].index()].x > kept.rects()[rows[0].index()].x, "a strip");
    rt.go_instant_id(gogo_ui::ArrangementId::new(0));
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    assert_eq!(shown(&page, &kept, rows[1]), vec!["mark", "side"]);
    assert!(kept.rects()[rows[1].index()].y > kept.rects()[rows[0].index()].y, "tabs down the side");
    assert!(rt.has(rows[0], SELECTED), "the pick stays through the turn");
}

/// The Rust a build writes for a Tabs: the enum of its tabs, the typed
/// name, and handlers that carry the tab.
#[test]
fn a_build_writes_the_tabs_enum_and_handlers_that_carry_the_tab() {
    let c = compile(STRIP, &|_| None);
    let rust: String = gogo_ui::emit::emit_rust(&c.page, "strip").unwrap();
    for part in [
        "pub enum Tab {\n        Home,\n        Open(gogo_ui::ItemKey),\n    }",
        "impl gogo_ui::TabName for Tab {",
        "pub tabs: gogo_ui::TabsName<Tab>,",
        "TabPicked(Tab),\n        TabClosed(Tab),",
        "const TAKES_TAB: &'static [&'static str] = &[\"TabPicked\", \"TabClosed\"];",
        "\"TabClosed\" => <Tab as gogo_ui::TabName>::from_tab(tab_place, tab_key).map(Handler::TabClosed),",
    ] {
        assert!(rust.contains(part), "missing `{part}` in\n{}", rust.lines().filter(|l| !l.contains(": &[")).collect::<Vec<_>>().join("\n"));
    }
    assert!(!rust.contains("Handler::Home") && !rust.contains("        Home,\n        TabPicked"), "a Tab's name is which tab it is, no handler");

    // The enum's name comes from the Tabs' name.
    for (name, wanted) in [("tabs", "Tab"), ("side", "SideTab"), ("fileTabs", "FileTab"), ("main_tab", "MainTab"), ("Tabs", "Tab")] {
        assert_eq!(gogo_ui::emit::tabs_enum_name(name), wanted, "`Tabs {name}`");
    }
    // A Tabs with no repeat: an enum with no key to hold, `Copy`; a value
    // an event carries comes after the tab.
    let src = "View v { Tabs side width=120, height=fill, on:change=SidePicked { layout Column { Tab text { Slider size min=0, max=10, on:change=Sized }\nTab photos { Label text=\"p\" } } } }";
    let c = compile(src, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let rust: String = gogo_ui::emit::emit_rust(&c.page, "side").unwrap();
    assert!(rust.contains("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n    pub enum SideTab {\n        Text,\n        Photos,\n    }"), "{rust}");
    assert!(rust.contains("Sized(SideTab, f64)") || rust.contains("Sized(SideTab, f32)"), "{rust}");
    assert!(rust.contains(".map(|tab| Handler::Sized(tab, "), "{rust}");

    // Two Tabs that would make one enum, and an enum another type has.
    let two = "View v { Column { Tabs fileTabs { layout Row { Tab a { Label text=\"a\" } } }\nTabs file { layout Row { Tab b { Label text=\"b\" } } } } }";
    let c = compile(two, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let why: String = gogo_ui::emit::emit_rust(&c.page, "two").unwrap_err();
    assert!(why.contains("two `Tabs` on the page make the enum `FileTab`"), "{why}");
    let two = "View v { Tabs tabs { layout Row { Tab file_open { Label text=\"a\" }\nTab fileOpen { Label text=\"b\" } } } }";
    let c = compile(two, &|_| None);
    let why: String = gogo_ui::emit::emit_rust(&c.page, "two").unwrap_err();
    assert!(why.contains("both become `Tab::FileOpen`"), "{why}");
}

/// The pick is carried over a hot reload: the tab picked before the
/// file's edit is picked after it.
#[test]
fn the_pick_is_carried_over_a_hot_reload() {
    let mut fx = Fx::new(STRIP, &[7, 8, 9]);
    fx.rt.pick_tab(&fx.page, fx.tabs, &Tab::Open(ItemKey::Int(8)));
    fx.frame();
    let mut fresh: Page = compile(&STRIP.replace("spacing=2", "spacing=4"), &|_| None).page;
    let rt: Runtime = fx.rt.carried_to(&fx.page, &mut fresh).unwrap_or_else(|why| panic!("{why:?}"));
    fx.page = fresh;
    fx.rt = rt;
    fx.kept = KeptFrame::default();
    fx.frame();
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(8))));
    assert_eq!(fx.picks(), vec![false, false, true, false]);
}

/// The keyboard's cursor walks the tabs with the arrows, as in a List,
/// and Enter picks the tab it is on.
#[test]
fn the_arrows_walk_the_tabs_and_enter_picks() {
    let mut fx = Fx::new(STRIP, &[7, 8]);
    let rows: Vec<NodeId> = fx.rows();
    fx.key(Key::Tab, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[0]), "Tab lands on the first tab");
    // The nearest box that takes the keyboard, as in a List: the tab's
    // own close button, then the next tab.
    fx.key(Key::Right, Mods::NONE);
    let on_button: NodeId = fx.input.focused().expect("the cursor");
    assert_eq!(fx.page.nodes[on_button].kind, gogo_ui::Kind::Button);
    assert!(fx.page.is_under(on_button, rows[0]), "the close button of the first tab");
    fx.key(Key::Right, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[1]), "the arrow moves the cursor to the next tab");
    assert_eq!(fx.picked(), Some(Tab::Home), "and picks nothing");
    let events: EventList = fx.key(Key::Enter, Mods::NONE);
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))));
    assert_eq!(fx.heard(&events), vec![("TabPicked".to_string(), EventKind::Change(Value::VPick(1)), rows[1])]);
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[0]));
    // End and Home go to the last and the first tab, and pick nothing;
    // a page key is no key of a strip.
    fx.key(Key::End, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[2]), "End goes to the last tab");
    fx.key(Key::PageUp, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[2]));
    fx.key(Key::Home, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(rows[0]), "Home goes to the first tab");
    assert_eq!(fx.picked(), Some(Tab::Open(ItemKey::Int(7))));
}
