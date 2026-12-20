//! `on:double_click=`: the second of two taps in a row on one node, after
//! that tap's `activate`.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventKind, Input, MOUSE_ID, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{KeptFrame, PointEpx};
use std::time::Duration;

/// A page on the frame road a host draws by, and the input that taps it.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance, &mut draws, None);
    }

    fn items(&mut self, paths: &[&str]) {
        let rows: NodeId = self.page.find("rows").expect("a repeat named rows");
        let items: Vec<Item> = paths.iter().map(|path| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string()))])).collect();
        self.rt.set_items(&mut self.page, rows, &items).expect("each row has a key of its own");
        self.frame();
    }

    /// The row of the list or the tree `holder` with key `path`.
    fn row(&self, holder: &str, path: &str) -> NodeId {
        let holder: NodeId = self.page.find(holder).expect("the list");
        self.rt.list_rows(&self.page, holder).into_iter().find(|row| self.rt.item_key(&self.page, *row) == Some(&ItemKey::from(path))).expect("the row")
    }

    /// A mouse press on `node` at `t` seconds, lifted a moment after.
    ///
    /// Returns the handlers the page hears, in order.
    fn click_with(&mut self, node: NodeId, t: f64, mods: Mods) -> Vec<String> {
        self.press_with(node, t, Touch { id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, mods, ..Touch::PLAIN })
    }

    /// As `click_with`, of the pointer `by`.
    fn press_with(&mut self, node: NodeId, t: f64, by: Touch) -> Vec<String> {
        let r: RectEpx = self.kept.rects()[node.index()];
        let at: PointEpx = PointEpx::new(r.x.0 + 5.0, r.y.0 + r.h.0 / 2.0);
        let mut heard: Vec<String> = Vec::new();
        for (phase, t) in [(Phase::Down, t), (Phase::Up, t + 0.05)] {
            let touch = Touch { phase, at, t, ..by };
            let events = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, touch);
            for event in events.iter() {
                assert!(event.kind != EventKind::DoubleClick || event.node == node, "on the node that was clicked");
                heard.extend(self.page.handler_name(event).map(str::to_string));
            }
            self.frame();
        }
        heard
    }

    fn click(&mut self, node: NodeId, t: f64) -> Vec<String> {
        self.click_with(node, t, Mods::NONE)
    }
}

const BUTTONS: &str = "View v { Column {
    Button a text=\"A\", width=100, height=30, on:activate=Open, on:double_click=Keep
    Button b text=\"B\", width=100, height=30, on:activate=Other
} }";

/// The first click is heard at once, the second too, then the double click.
/// A third in a row is a first again.
#[test]
fn the_second_click_in_a_row_is_a_double_click() {
    let mut fx = Fx::new(BUTTONS);
    let a: NodeId = fx.page.find("a").unwrap();
    assert_eq!(fx.click(a, 1.0), ["Open"]);
    assert_eq!(fx.click(a, 1.2), ["Open", "Keep"]);
    assert_eq!(fx.click(a, 1.4), ["Open"]);
    assert_eq!(fx.click(a, 1.6), ["Open", "Keep"]);
}

/// Two clicks far apart in time, or with a click elsewhere between them,
/// are two clicks.
#[test]
fn two_clicks_apart_are_two_clicks() {
    let mut fx = Fx::new(BUTTONS);
    let (a, b): (NodeId, NodeId) = (fx.page.find("a").unwrap(), fx.page.find("b").unwrap());
    assert_eq!(fx.click(a, 1.0), ["Open"]);
    assert_eq!(fx.click(a, 2.0), ["Open"], "a second later");
    assert_eq!(fx.click(b, 2.1), ["Other"]);
    assert_eq!(fx.click(a, 2.2), ["Open"], "`b` was clicked between them");
    assert_eq!(fx.click(b, 3.0), ["Other"]);
    assert_eq!(fx.click(b, 3.1), ["Other"], "`b` wires no double click");
}

/// The mouse's two clicks may lie half a second apart, as in Windows and
/// macOS, or as far as the host says the system has it; a finger's two taps
/// keep gogo's shorter time.
///
/// Red when a calm double click, one that works in every other program, is
/// two clicks here.
#[test]
fn a_double_click_is_as_slow_as_the_system_says() {
    let mut fx = Fx::new(BUTTONS);
    let a: NodeId = fx.page.find("a").unwrap();
    assert_eq!((fx.click(a, 1.0), fx.click(a, 1.45)), (vec!["Open".to_string()], vec!["Open".to_string(), "Keep".to_string()]), "nobody said: half a second");
    fx.input.set_double_click_time(Duration::from_millis(900));
    assert_eq!((fx.click(a, 3.0).len(), fx.click(a, 3.85).len()), (1, 2), "the person set a longer one");
    fx.input.set_double_click_time(Duration::from_millis(200));
    assert_eq!((fx.click(a, 5.0).len(), fx.click(a, 5.25).len(), fx.click(a, 5.4).len()), (1, 1, 2), "or a shorter one");
    fx.input.set_double_click_time(Duration::from_millis(900));
    let mut tap = |t: f64| fx.press_with(a, t, Touch::PLAIN).len();
    assert_eq!((tap(7.0), tap(7.45), tap(7.75)), (1, 1, 2), "a finger's");
}

/// A `Tree` and a `List` hear it for their rows. A click with Ctrl held
/// picks a row and opens nothing, so two of them are no double click; nor
/// are clicks on two rows, or on one row that shows another item by then.
#[test]
fn a_list_hears_the_double_click_of_a_row() {
    for (holder, row) in [("Tree", "TreeItem level=0, leaf=true"), ("List", "ListItem")] {
        let mut fx = Fx::new(&format!("View v {{ {holder} files width=fill, height=fill, select=many, on:activate=Open, on:double_click=Keep {{ empty {{ }} repeat rows by $item.path {{ {row} {{ Label text=$item.path }} }} }} }}"));
        fx.items(&["a", "b"]);
        let (a, b): (NodeId, NodeId) = (fx.row("files", "a"), fx.row("files", "b"));
        assert_eq!(fx.click(a, 1.0), ["Open"], "{holder}");
        assert_eq!(fx.click(b, 1.1), ["Open"], "{holder}: another row");
        assert_eq!(fx.click(b, 1.2), ["Open", "Keep"], "{holder}");
        let ctrl: Mods = Mods::CTRL;
        assert_eq!(fx.click_with(a, 3.0, ctrl), [""; 0], "{holder}");
        assert_eq!(fx.click_with(a, 3.1, ctrl), [""; 0], "{holder}");
        assert_eq!(fx.click(a, 5.0), ["Open"], "{holder}");
        fx.items(&["c", "b"]);
        let c: NodeId = fx.row("files", "c");
        assert_eq!(fx.click(c, 5.1), ["Open"], "{holder}: the first row shows `c` now");
    }
}

/// The tabs of a `Tabs` and of a `Dock` too; their handlers carry which tab.
#[test]
fn a_tab_is_double_clicked() {
    let mut fx = Fx::new("View v { Tabs tabs width=fill, height=30, on:double_click=Keep { layout Row { Tab home { Label text=\"Home\" } Tab more { Label text=\"More\" } } } }");
    let more: NodeId = fx.page.find("more").unwrap();
    assert_eq!(fx.click(more, 1.0), [""; 0]);
    assert_eq!(fx.click(more, 1.1), ["Keep"]);

    use gogo_ui::emit::{WidgetCode, emit_rust_with};
    let dock: &str = "View v { Dock panes width=fill, height=fill, on:double_click=Keep { template Tab $title=\"\" { Label text=$title } layout Row { Tabs editors { repeat rows by $item.path { Pane file title=$item.path { Label text=$item.path } } } } } }";
    let c = compile(dock, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let rust: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &[] }).unwrap();
    assert!(rust.contains("Keep(Pane)") || rust.contains("Keep(PanesPane)"), "{rust}");
}

/// A box nobody taps refuses the line, and the words other toolkits use
/// are told the right one.
#[test]
fn the_build_says_where_it_goes() {
    let says = |src: &str| -> String { compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect() };
    assert!(says("View v { Column a on:double_click=Keep { Label text=\"a\" } }").starts_with("G0072: `on:double_click` fires only on a press surface"), "{}", says("View v { Column a on:double_click=Keep { Label text=\"a\" } }"));
    assert!(says("View v { Button a text=\"a\", on:dblclick=Keep }").contains("G0049: `on:dblclick` is spelled `on:double_click`"));
}
