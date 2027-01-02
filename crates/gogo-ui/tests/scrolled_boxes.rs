//! A box that was scrolled stays within what it holds: also after it grew, or
//! what is in it got smaller.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, Input, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NodeId, Page};
use gogo_ui::runtime::{Item, ItemValue, Runtime};
use gogo_ui::{Epx, KeptFrame, PointEpx, Visibility, prop};

const DT: f32 = 1.0 / 60.0;

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    /// The size of the window.
    size: (f32, f32),
}

impl Fx {
    /// `src` in a window `size` large, with 20 items in a `repeat rows`.
    fn new(src: &str, size: (f32, f32)) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let mut page: Page = c.page;
        let mut rt = Runtime::new(&page);
        if let Some(rows) = page.find("rows") {
            let items: Vec<Item> = (0..20).map(|row| Item::Record(vec![("id".to_string(), ItemValue::Int(row)), ("name".to_string(), ItemValue::Str(format!("row {row}")))])).collect();
            rt.set_items(&mut page, rows, &items).unwrap();
        }
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), size };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, DT);
        if self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), DT);
        }
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, self.size.0, self.size.1), &FixedAdvance, &mut self.draws, None);
    }

    /// One frame in a window of another size.
    fn resize(&mut self, width: f32, height: f32) {
        self.size = (width, height);
        self.frame();
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn scroll_to(&mut self, x: f32, y: f32) {
        let held: NodeId = self.id("held");
        self.rt.set_scroll(held, PointEpx::new(x, y));
        self.frame();
        self.frame();
    }

    fn offset(&self) -> (f32, f32) {
        let offset: PointEpx = self.rt.scroll_of(self.id("held"));
        (offset.x.0, offset.y.0)
    }

    fn touch(&mut self, phase: Phase, x: f32, y: f32, t: f64) {
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t, id: 3, tool: Tool::Finger, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        self.frame();
    }
}

/// A strip of tabs is scrolled to its end in a narrow window, and the window
/// grows: in that frame the tabs take the room, the first one where the strip
/// starts once all fit.
///
/// Red when the first tab stays out of view at the left with room at the right,
/// and no press can reach it.
#[test]
fn tabs_that_fit_again_are_all_in_view() {
    let src = "View v { Dock work width=fill, height=fill {\n template TabBar height=30 END\n template Tab $title=\"\" { Label text=$title, width=100 }\n layout Row { Tabs held { Pane a title=\"a\" { } Pane b title=\"b\" { } Pane c title=\"c\" { } Pane d title=\"d\" { } } }\n } }\n";
    for end in ["", "{ Button plus text=\"+\", width=20, height=20 }"] {
        let mut fx = Fx::new(&src.replace("END", end), (200.0, 300.0));
        let tab = |fx: &Fx, pane: &str| -> RectEpx { fx.kept.rects()[fx.page.children(fx.id(pane)).find(|child| fx.page.nodes[*child].kind == Kind::Tab).expect("its tab")] };
        let strip: NodeId = fx.rt.strip_of_pane(&fx.page, fx.id("a")).expect("its strip");
        fx.rt.set_scroll(strip, PointEpx::new(1000.0, 0.0));
        fx.frame();
        fx.frame();
        assert!(tab(&fx, "a").right() < Epx::ZERO && tab(&fx, "d").right() <= Epx(200.0), "scrolled to the last one");
        fx.resize(700.0, 300.0);
        assert_eq!((fx.rt.scroll_of(strip), tab(&fx, "a").x), (PointEpx::ZERO, Epx::ZERO), "all fit: `{end}`");
    }
}

/// A box scrolled to its end that grows shows more above, and no empty room
/// below: a Scroll, a List, one that makes the rows in view alone, and a
/// Document.
///
/// Red when it shows empty room under its last row until the person scrolls.
#[test]
fn a_box_that_grows_shows_no_room_past_its_end() {
    let text: String = (0..20).map(|line| format!("line {line}")).collect::<Vec<String>>().join("\n");
    for held in [
        "Scroll held allow=vertical { Column width=fill { Rectangle width=fill, height=800, color=red } }",
        "List held { empty { } repeat rows by $item.id { ListItem height=40 { Label text=$item.name } } }",
        "List held row_height=40 { empty { } repeat rows by $item.id { ListItem { Label text=$item.name } } }",
        "Document held text=\"\", font_size=20",
    ] {
        let mut fx = Fx::new(&format!("View v {{ {held} }}").replace(" { ", " {\n"), (300.0, 200.0));
        if held.starts_with("Document") {
            let held: NodeId = fx.id("held");
            fx.rt.set_text(&mut fx.page, held, &text);
            fx.frame();
        }
        fx.scroll_to(0.0, 1.0e5);
        let (at_200, most): ((f32, f32), PointEpx) = (fx.offset(), fx.kept.scroll_range(&fx.page, fx.id("held")));
        assert!(at_200.1 > 100.0 && at_200.1 == most.y.0, "{held}: at its end {at_200:?}");
        fx.resize(300.0, 250.0);
        assert_eq!(fx.offset(), (0.0, at_200.1 - 50.0), "{held}: still at its end");
        fx.resize(300.0, 2000.0);
        assert_eq!(fx.offset(), (0.0, 0.0), "{held}: all of it fits");
    }
}

/// What a box holds gets smaller: the box goes back to its new end.
#[test]
fn a_box_whose_content_gets_smaller_goes_back() {
    let mut fx = Fx::new("View v {\n Scroll held width=200, height=200, allow=vertical {\n  Rectangle r width=100, height=800, color=red\n }\n}\n", (300.0, 300.0));
    fx.scroll_to(0.0, 600.0);
    let held: NodeId = fx.id("r");
    fx.rt.set_prop(held, prop::HEIGHT, Epx(500.0));
    fx.frame();
    assert_eq!(fx.offset(), (0.0, 300.0));
    fx.rt.set_prop(held, prop::HEIGHT, Epx(900.0));
    fx.frame();
    assert_eq!(fx.offset(), (0.0, 300.0), "and stays as it gets larger");
}

/// A box that is hidden and shown again stands where it was scrolled to.
///
/// Red when a person comes back to a tab and its text is at the top.
#[test]
fn a_hidden_box_keeps_its_place() {
    let mut fx = Fx::new("View v {\n Column side width=200, height=200 {\n  Scroll held width=200, height=200, allow=vertical {\n   Rectangle r width=100, height=800, color=red\n  }\n }\n}\n", (300.0, 300.0));
    fx.scroll_to(0.0, 600.0);
    for (node, of) in [("held", "the box"), ("side", "what it is in")] {
        let node: NodeId = fx.id(node);
        fx.rt.set_visibility(&mut fx.page, node, Visibility::Gone);
        fx.frame();
        fx.resize(310.0, 300.0);
        assert_eq!(fx.offset(), (0.0, 600.0), "{of} is gone");
        fx.rt.set_visibility(&mut fx.page, node, Visibility::Visible);
        fx.frame();
        fx.resize(300.0, 300.0);
        assert_eq!(fx.offset(), (0.0, 600.0), "{of} shows again");
    }
}

/// A finger holds the box past its end while the window changes: the box stays
/// under the finger, and springs back once the finger is up.
#[test]
fn a_box_under_a_finger_is_the_fingers() {
    let mut fx = Fx::new("View v {\n Scroll held allow=vertical {\n  Rectangle r width=100, height=800, color=red\n }\n}\n", (300.0, 200.0));
    fx.scroll_to(0.0, 600.0);
    fx.touch(Phase::Down, 50.0, 180.0, 1.0);
    fx.touch(Phase::Move, 50.0, 140.0, 1.1);
    fx.touch(Phase::Move, 50.0, 80.0, 1.2);
    let pulled: f32 = fx.offset().1;
    assert!(pulled > 600.0, "past its end: {pulled}");
    fx.resize(310.0, 200.0);
    assert_eq!(fx.offset().1, pulled);
    fx.touch(Phase::Up, 50.0, 80.0, 2.0);
    for _ in 0..120 {
        fx.frame();
    }
    assert_eq!(fx.offset(), (0.0, 600.0));
}
