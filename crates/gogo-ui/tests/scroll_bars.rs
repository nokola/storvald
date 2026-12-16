//! Scroll bars: they lie over the content, come and go over time, and the
//! mouse drags them.

use gogo_ui::compile;
use gogo_ui::draw::{Draw, SCROLL_GRABBER};
use gogo_ui::input::{Buttons, EventList, Input, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx, SCROLL_BAR_EPX};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::runtime::{HOVERED, Item, ItemKey, ItemValue, Runtime, SELECTED};
use gogo_ui::{Epx, KeptFrame, MOUSE_ID, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
const DT: f32 = 1.0 / 60.0;

/// A List 200 x 200 of 20 rows 40 high: 800 of content, 600 to scroll.
/// `words` go on the List, `after` behind it in the page.
fn list(words: &str, after: &str) -> String {
    format!("View v {{\n Layers all width=fill, height=fill {{\n  List list width=200, height=200, halign=left, valign=top, spacing=0{words} {{\n   empty {{ }}\n   repeat rows by $item.id {{\n    ListItem height=40 {{ Label text=$item.name }}\n   }}\n  }}\n{after} }}\n}}\n")
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    t: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let mut page: Page = c.page;
        let mut rt = Runtime::new(&page);
        if let Some(rows) = page.find("rows") {
            let items: Vec<Item> = (0..20).map(|row| Item::Record(vec![("id".to_string(), ItemValue::Int(row)), ("name".to_string(), ItemValue::Str(format!("row {row}")))])).collect();
            rt.set_items(&mut page, rows, &items).unwrap();
        }
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), t: 1.0 };
        fx.frame();
        fx
    }

    /// One frame of the road a host draws by. Returns whether the page asks
    /// for the next one.
    fn frame(&mut self) -> bool {
        self.t += DT as f64;
        let mut is_moving: bool = self.rt.tick(&mut self.page, DT);
        if self.kept.rects().len() == self.page.nodes.len() {
            is_moving |= self.input.tick(&self.page, &mut self.rt, self.kept.frame(), DT);
        }
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        is_moving | self.rt.is_moving()
    }

    fn frames(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT).round() as u32 {
            self.frame();
        }
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn row(&self, row: i64) -> NodeId {
        self.rt.row_for_key(&self.page, self.id("list"), &ItemKey::Int(row)).expect("a row")
    }

    fn row_width(&self) -> Epx {
        self.kept.rects()[self.row(0).index()].w
    }

    /// The row in `state`, and no other.
    fn only_row(&self, state: u16) -> Option<i64> {
        let mut rows = (0..20).filter(|row| self.rt.has(self.row(*row), state));
        let found: Option<i64> = rows.next();
        assert_eq!(rows.next(), None);
        found
    }

    fn hover(&mut self, x: f32, y: f32) {
        self.input.hover(&self.page, &mut self.rt, self.kept.frame(), PointEpx::new(x, y));
    }

    fn touch(&mut self, phase: Phase, x: f32, y: f32, tool: Tool) -> EventList {
        let id: u64 = if tool == Tool::Mouse { MOUSE_ID } else { 3 };
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t: self.t, id, tool, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        self.frame();
        events
    }

    /// The bars drawn: where, and how much of their color they have.
    fn bars(&self) -> Vec<(RectEpx, u8)> {
        let [r, g, b, _] = SCROLL_GRABBER.0;
        self.draws.iter().filter_map(|draw| if let Draw::Quad { rect, color, .. } = draw && color.0[..3] == [r, g, b] { Some((*rect, color.0[3])) } else { None }).collect()
    }

    fn scrolled(&self) -> f32 {
        self.rt.scroll_of(self.id("list")).y.0
    }
}

/// With no mouse near, no bar. The mouse over the List brings it in over
/// some frames; it stays while the mouse does, with no frame asked for;
/// after the mouse left it rests, then goes over more frames. No row is
/// another width at any time.
#[test]
fn a_bar_comes_and_goes_over_time_and_moves_nothing() {
    let mut fx = Fx::new(&list("", ""));
    fx.frames(0.2);
    assert_eq!(fx.bars(), []);
    assert_eq!(fx.row_width(), Epx(200.0), "no room is held");
    assert!(!fx.frame(), "a page with no bar is still");

    fx.hover(100.0, 100.0);
    fx.frame();
    fx.frame();
    let first: u8 = fx.bars()[0].1;
    fx.frame();
    let second: u8 = fx.bars()[0].1;
    fx.frames(0.2);
    let (rect, full): (RectEpx, u8) = fx.bars()[0];
    assert!(0 < first && first < second && second < full && full < 128, "it fades in, and is see-through: {first} {second} {full}");
    assert_eq!(rect, RectEpx::new(190.0, 0.0, SCROLL_BAR_EPX.0, 50.0), "a quarter shows: a quarter of the height");
    assert_eq!(fx.row_width(), Epx(200.0));
    assert!(!fx.frame(), "it stays with no frame asked for");
    fx.frames(3.0);
    assert_eq!(fx.bars(), [(rect, full)]);

    fx.input.unhover(&fx.page, &mut fx.rt);
    fx.frames(0.4);
    assert_eq!(fx.bars(), [(rect, full)], "it rests");
    fx.frames(0.5);
    let leaving: u8 = fx.bars()[0].1;
    assert!(0 < leaving && leaving < full, "it fades out: {leaving}");
    fx.frames(0.7);
    assert_eq!(fx.bars(), []);
    assert!(!fx.frame(), "and the page is still again");
}

/// A scroll shows the bar where nothing hovers: thin after a finger. A List
/// with nothing to scroll shows none, and is still under the mouse.
#[test]
fn a_scroll_shows_the_bar() {
    let mut fx = Fx::new(&list("", ""));
    let node: NodeId = fx.id("list");
    fx.rt.set_scroll(node, PointEpx::new(0.0, 300.0));
    fx.frames(0.2);
    assert_eq!(fx.bars()[0].0, RectEpx::new(190.0, 75.0, 10.0, 50.0), "half way");
    fx.frames(1.5);
    assert_eq!(fx.bars(), []);

    fx.touch(Phase::Down, 100.0, 150.0, Tool::Finger);
    for y in [130.0, 110.0, 90.0, 80.0] {
        fx.touch(Phase::Move, 100.0, y, Tool::Finger);
    }
    fx.frames(0.2);
    assert_eq!((fx.bars()[0].0.w, fx.bars()[0].0.right()), (Epx(4.0), Epx(200.0)), "a finger's is thin");

    let mut short = Fx::new(&list("", "").replace("height=200", "height=900"));
    short.hover(100.0, 100.0);
    short.frame();
    short.frame();
    assert!(!short.frame(), "nothing to show: no frame is asked for");
    assert_eq!(short.bars(), []);
}

/// The mouse drags the bar by its grabber: the content follows the mouse
/// to both ends, the row under the bar is neither lit nor picked, and the
/// bar is denser under the mouse, most while held. Let go, the List is as
/// any List.
#[test]
fn the_mouse_drags_the_bar() {
    let mut fx = Fx::new(&list(", select=one", ""));
    fx.hover(100.0, 20.0);
    fx.frames(0.2);
    let rest: u8 = fx.bars()[0].1;
    assert_eq!(fx.only_row(HOVERED), Some(0));
    fx.hover(195.0, 20.0);
    fx.frame();
    let over: u8 = fx.bars()[0].1;
    assert_eq!(fx.only_row(HOVERED), None, "the mouse is on the bar, not on the row under it");

    // 50 long in 200: 150 of travel for 600 of content.
    fx.touch(Phase::Down, 195.0, 20.0, Tool::Mouse);
    assert_eq!(fx.scrolled(), 0.0, "pressed where it was: nothing jumps");
    assert!(fx.input.is_pressed());
    let held: u8 = fx.bars()[0].1;
    assert!(rest < over && over < held, "{rest} {over} {held}");
    fx.touch(Phase::Move, 195.0, 95.0, Tool::Mouse);
    assert_eq!(fx.scrolled(), 300.0);
    assert_eq!(fx.bars()[0].0.y, Epx(75.0), "in the same frame");
    // Away from the bar, and past the end.
    fx.touch(Phase::Move, 20.0, 5000.0, Tool::Mouse);
    assert_eq!(fx.scrolled(), 600.0);
    fx.touch(Phase::Move, 20.0, 35.0, Tool::Mouse);
    assert_eq!(fx.scrolled(), 60.0);
    let events: EventList = fx.touch(Phase::Up, 20.0, 35.0, Tool::Mouse);
    assert!(events.is_empty() && !fx.input.is_pressed());
    fx.frame();
    assert_eq!(fx.only_row(SELECTED), None, "nothing is picked");
    assert_eq!(fx.only_row(HOVERED), Some(2), "the mouse is over the row it was let go on");

    // Beside the grabber: its middle comes under the mouse.
    fx.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    assert_eq!(fx.scrolled(), 600.0);
    fx.touch(Phase::Up, 195.0, 175.0, Tool::Mouse);
    fx.touch(Phase::Down, 100.0, 20.0, Tool::Mouse);
    fx.touch(Phase::Up, 100.0, 20.0, Tool::Mouse);
    assert_eq!(fx.only_row(SELECTED), Some(15), "a press on a row picks it as ever");
}

/// A finger on the bar's place drags the content, never the bar; a plate
/// over the List takes the mouse there; a disabled List's bar holds still.
#[test]
fn what_takes_no_bar() {
    let mut fx = Fx::new(&list("", ""));
    fx.touch(Phase::Down, 197.0, 150.0, Tool::Finger);
    for y in [130.0, 100.0] {
        fx.touch(Phase::Move, 197.0, y, Tool::Finger);
    }
    assert!((1.0..80.0).contains(&fx.scrolled()), "as far as the finger went: {}", fx.scrolled());

    let mut covered = Fx::new(&list("", "  Panel plate width=300, height=300, halign=left, valign=top, interactive=true\n"));
    covered.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    assert_eq!(covered.scrolled(), 0.0);

    let mut disabled = Fx::new(&list(", disabled=true", ""));
    disabled.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    assert_eq!(disabled.scrolled(), 0.0);
}

/// `bars=never` shows none and takes no press; `bars=always` is there with
/// no mouse and holds its room; `bars=reserve` holds its room and comes and
/// goes.
#[test]
fn bars_says_when_a_bar_shows() {
    let mut never = Fx::new(&list(", bars=never", ""));
    never.hover(195.0, 100.0);
    never.frames(0.3);
    never.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    assert_eq!((never.bars(), never.scrolled()), (vec![], 0.0));

    let mut always = Fx::new(&list(", bars=always", ""));
    assert_eq!(always.bars().len(), 1);
    assert_eq!(always.row_width(), Epx(190.0));
    assert!(!always.frame());

    let mut reserve = Fx::new(&list(", bars=reserve", ""));
    assert_eq!((reserve.bars(), reserve.row_width()), (vec![], Epx(190.0)));
    reserve.hover(100.0, 100.0);
    reserve.frames(0.2);
    assert_eq!((reserve.bars().len(), reserve.row_width()), (1, Epx(190.0)));
}

/// A box that scrolls both ways has two bars that do not meet, and each
/// drags its own way; a strip too low for a thick bar has a thin one.
#[test]
fn a_bar_for_each_way() {
    let mut fx = Fx::new("View v {\n Scroll list width=200, height=200, halign=left, valign=top, allow=both {\n  Rectangle r width=400, height=800, color=#FF0000FF\n }\n}\n");
    fx.hover(100.0, 100.0);
    fx.frames(0.2);
    let bars: Vec<RectEpx> = fx.bars().into_iter().map(|bar| bar.0).collect();
    assert_eq!(bars, [RectEpx::new(0.0, 190.0, 95.0, 10.0), RectEpx::new(190.0, 0.0, 10.0, 47.5)]);
    fx.touch(Phase::Down, 10.0, 195.0, Tool::Mouse);
    fx.touch(Phase::Move, 200.0, 195.0, Tool::Mouse);
    assert_eq!(fx.rt.scroll_of(fx.id("list")), PointEpx::new(200.0, 0.0));

    let mut strip = Fx::new("View v {\n Scroll list width=200, height=40, halign=left, valign=top, allow=horizontal {\n  Rectangle r width=400, height=40, color=#FF0000FF\n }\n}\n");
    strip.hover(100.0, 10.0);
    strip.frames(0.2);
    assert_eq!(strip.bars()[0].0, RectEpx::new(0.0, 36.0, 100.0, 4.0));
}
