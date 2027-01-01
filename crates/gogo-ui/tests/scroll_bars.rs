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

    fx.touch(Phase::Down, 100.0, 20.0, Tool::Mouse);
    fx.touch(Phase::Up, 100.0, 20.0, Tool::Mouse);
    assert_eq!(fx.only_row(SELECTED), Some(2), "a press on a row picks it as ever");
}

/// A press beside the grabber scrolls a page towards the mouse, in a glide, and
/// one page alone when it is let go. Pressed again before the glide ends, it
/// goes a page further. The grabber never leaves for where the mouse is.
///
/// Red when a press on the bar throws the reader to another place of a long
/// text.
#[test]
fn a_press_beside_the_grabber_scrolls_a_page_towards_it() {
    // 200 high: a page is 152, and 48 of it stay in view.
    let mut fx = Fx::new(&list(", select=one", ""));
    fx.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    let mut before: f32 = fx.scrolled();
    for _ in 0..3 {
        assert!(fx.frame());
        assert!(fx.scrolled() > before && fx.scrolled() < 152.0, "on its way: {} {before}", fx.scrolled());
        before = fx.scrolled();
    }
    fx.touch(Phase::Up, 195.0, 175.0, Tool::Mouse);
    fx.frames(0.3);
    assert_eq!(fx.scrolled(), 152.0);
    assert_eq!(fx.only_row(SELECTED), None, "nothing is picked");
    for _ in 0..2 {
        fx.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
        fx.frame();
        fx.touch(Phase::Up, 195.0, 175.0, Tool::Mouse);
    }
    fx.frames(0.3);
    assert_eq!(fx.scrolled(), 152.0 * 3.0, "two more");
    // Up again, from the track over the grabber.
    fx.touch(Phase::Down, 195.0, 5.0, Tool::Mouse);
    fx.touch(Phase::Up, 195.0, 5.0, Tool::Mouse);
    fx.frames(0.3);
    assert_eq!(fx.scrolled(), 152.0 * 2.0);
    fx.frames(2.0);
    assert!(!fx.frame(), "at rest");
}

/// Held, it goes on page after page until the grabber is under the mouse, and
/// stays there. It follows a mouse that moves on, and never turns back.
///
/// Red when a held press runs past the mouse to the end of the text.
#[test]
fn a_press_held_beside_the_grabber_scrolls_until_it_is_there() {
    let mut fx = Fx::new(&list("", ""));
    fx.touch(Phase::Down, 195.0, 95.0, Tool::Mouse);
    fx.frames(0.35);
    assert_eq!(fx.scrolled(), 152.0, "a short press is one page");
    fx.frames(1.0);
    // 50 long in 200: its start goes a quarter of what the content goes.
    assert_eq!(fx.scrolled(), 304.0, "from 76 to 126: under the mouse");
    fx.touch(Phase::Move, 195.0, 20.0, Tool::Mouse);
    fx.frames(0.5);
    assert_eq!(fx.scrolled(), 304.0, "it never turns back");
    fx.touch(Phase::Move, 195.0, 190.0, Tool::Mouse);
    fx.frames(1.0);
    assert_eq!(fx.scrolled(), 600.0, "on to the mouse, and no further than the end");
    assert!(fx.input.is_pressed());
    fx.touch(Phase::Up, 195.0, 190.0, Tool::Mouse);
    fx.frames(1.0);
    assert_eq!((fx.scrolled(), fx.input.is_pressed()), (600.0, false));
}

/// Code that moves the box ends the glide: what code shows stays in view.
///
/// Red when a chat that goes to its last words is pulled back to where a press
/// was going.
#[test]
fn code_that_scrolls_ends_a_pages_glide() {
    let mut fx = Fx::new(&list("", ""));
    fx.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    fx.frame();
    let list: NodeId = fx.id("list");
    fx.rt.set_scroll(list, PointEpx { x: Epx::ZERO, y: Epx(500.0) });
    fx.frames(1.0);
    assert_eq!(fx.scrolled(), 500.0);
    fx.touch(Phase::Up, 195.0, 175.0, Tool::Mouse);
    fx.frames(0.5);
    assert_eq!(fx.scrolled(), 500.0);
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
    covered.frames(0.2);
    assert_eq!(covered.scrolled(), 0.0);

    let mut disabled = Fx::new(&list(", disabled=true", ""));
    disabled.touch(Phase::Down, 195.0, 175.0, Tool::Mouse);
    disabled.frames(0.2);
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
    never.frames(0.2);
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

/// `scrollbar_side=` moves a bar to the other side of its box, and the bar
/// that goes the other way makes room for it there. The mouse drags it
/// there.
#[test]
fn scrollbar_side_places_a_bar() {
    let both = |side: &str| Fx::new(&format!("View v {{\n Scroll list width=200, height=200, halign=left, valign=top, allow=both, scrollbar_side={side} {{\n  Rectangle r width=400, height=800, color=#FF0000FF\n }}\n}}\n"));
    let shown = |fx: &mut Fx| -> Vec<RectEpx> {
        fx.hover(100.0, 100.0);
        fx.frames(0.2);
        fx.bars().into_iter().map(|bar| bar.0).collect()
    };
    let mut top: Fx = both("top");
    assert_eq!(shown(&mut top), [RectEpx::new(0.0, 0.0, 95.0, 10.0), RectEpx::new(190.0, 10.0, 10.0, 47.5)]);
    top.touch(Phase::Down, 10.0, 5.0, Tool::Mouse);
    top.touch(Phase::Move, 200.0, 5.0, Tool::Mouse);
    assert_eq!(top.rt.scroll_of(top.id("list")), PointEpx::new(200.0, 0.0));
    assert_eq!(shown(&mut both("left")), [RectEpx::new(10.0, 190.0, 95.0, 10.0), RectEpx::new(0.0, 0.0, 10.0, 47.5)]);
    for (side, same) in [("bottom", "right"), ("right", "bottom")] {
        assert_eq!(shown(&mut both(side)), shown(&mut both(same)), "{side}: where it is with no word");
    }

    let mut left = Fx::new(&list(", scrollbar_side=left", ""));
    assert_eq!(shown(&mut left), [RectEpx::new(0.0, 0.0, 10.0, 50.0)]);
    left.touch(Phase::Down, 5.0, 25.0, Tool::Mouse);
    left.touch(Phase::Move, 5.0, 100.0, Tool::Mouse);
    assert_eq!(left.scrolled(), 300.0);
}

/// The room `bars=reserve` holds is on the bar's side: a List's rows start
/// after it, a Document's words too, and a Scroll's content under it. A box
/// that scrolls both ways goes on until the end of its content is past
/// both bars.
#[test]
fn the_room_held_is_on_the_bars_side() {
    let rows = Fx::new(&list(", bars=reserve, scrollbar_side=left", ""));
    let row: RectEpx = rows.kept.rects()[rows.row(0).index()];
    assert_eq!((row.x, row.w), (Epx(10.0), Epx(190.0)));

    let words_at = |words: &str| -> f32 {
        let fx = Fx::new(&format!("View v {{\n Document list width=200, height=100, halign=left, valign=top{words} {{\n  Label r text=\"over the text\"\n }}\n}}\n"));
        fx.kept.rects()[fx.id("r").index()].x.0
    };
    assert_eq!((words_at(", bars=reserve, scrollbar_side=left"), words_at(", bars=reserve"), words_at(", scrollbar_side=left")), (10.0, 0.0, 0.0));

    let mut both = Fx::new("View v {\n Scroll list width=200, height=200, halign=left, valign=top, allow=both, bars=reserve, scrollbar_side=top {\n  Rectangle r width=400, height=800, color=#FF0000FF\n }\n}\n");
    let content = |fx: &Fx| fx.kept.rects()[fx.id("r").index()];
    assert_eq!((content(&both).x, content(&both).y), (Epx(0.0), Epx(10.0)));
    let list: NodeId = both.id("list");
    both.rt.set_scroll(list, PointEpx::new(1.0e6, 1.0e6));
    both.frame();
    both.frame();
    assert_eq!((content(&both).right(), content(&both).bottom()), (Epx(190.0), Epx(200.0)), "its end is past the bars");
}

/// A strip of ten tabs 60 wide in 200, 36 high: `words` go on the Tabs.
fn strip(words: &str) -> Fx {
    let tabs: String = (0..10).map(|tab| format!("   Tab t{tab} width=60, height=36 {{ Label text=\"tab {tab}\" }}\n")).collect();
    let mut fx = Fx::new(&format!("View v {{\n Tabs list width=200, height=36, halign=left, valign=top{words} {{\n  layout Row spacing=0 {{\n{tabs}  }}\n }}\n}}\n"));
    fx.hover(100.0, 20.0);
    fx.frames(0.2);
    fx
}

/// The bar of a strip of tabs is at its top with no word written, and at the
/// bottom where the file says so.
#[test]
fn a_strip_of_tabs_has_its_bar_at_the_top() {
    let place = |words: &str| strip(words).bars()[0].0;
    assert_eq!(place(""), RectEpx::new(0.0, 0.0, 200.0 / 3.0, 4.0));
    assert_eq!(place(", scrollbar_side=bottom"), RectEpx::new(0.0, 32.0, 200.0 / 3.0, 4.0));
}

/// A press on the bar of a strip picks the tab under the bar, which stays
/// lit; a drag from its grabber moves the strip and picks none. A bar in room of
/// its own takes the press, as it does on a List.
#[test]
fn a_press_on_a_strips_bar_is_for_the_tab_under_it() {
    let picked = |fx: &Fx| -> Vec<usize> { (0..10).filter(|tab| fx.rt.has(fx.id(&format!("t{tab}")), SELECTED)).collect() };
    let along = |fx: &Fx| fx.rt.scroll_of(fx.id("list")).x.0;
    let mut fx = strip("");
    assert_eq!(picked(&fx), [0]);
    fx.hover(150.0, 1.0);
    fx.frame();
    assert!(fx.rt.has(fx.id("t2"), HOVERED), "the tab a press picks is lit");
    let mut events: Vec<String> = fx.touch(Phase::Down, 150.0, 1.0, Tool::Mouse).iter().map(|event| format!("{:?}", event.kind)).collect();
    fx.touch(Phase::Move, 151.0, 2.0, Tool::Mouse);
    assert_eq!(along(&fx), 0.0, "a hand that shakes is no drag");
    events.extend(fx.touch(Phase::Up, 151.0, 2.0, Tool::Mouse).iter().map(|event| format!("{:?}", event.kind)));
    assert_eq!((picked(&fx), along(&fx), fx.input.is_pressed()), (vec![2], 0.0, false));
    let mut under = strip("");
    let mut of_the_tab: Vec<String> = Vec::new();
    for phase in [Phase::Down, Phase::Up] {
        of_the_tab.extend(under.touch(phase, 150.0, 20.0, Tool::Mouse).iter().map(|event| format!("{:?}", event.kind)));
    }
    assert_eq!(events, of_the_tab, "what a press on the tab says, and no more");

    // From the grabber, which goes from 0 to 66.7: 60 further is 180 of tabs.
    fx.touch(Phase::Down, 10.0, 1.0, Tool::Mouse);
    fx.touch(Phase::Move, 40.0, 1.0, Tool::Mouse);
    fx.touch(Phase::Move, 70.0, 30.0, Tool::Mouse);
    assert!((along(&fx) - 180.0).abs() < 0.01, "{}", along(&fx));
    let events: EventList = fx.touch(Phase::Up, 70.0, 30.0, Tool::Mouse);
    assert_eq!((picked(&fx), events.is_empty(), fx.input.is_pressed()), (vec![2], true, false));

    fx.touch(Phase::Down, 100.0, 1.0, Tool::Mouse);
    fx.touch(Phase::Cancel, 100.0, 1.0, Tool::Mouse);
    assert_eq!((picked(&fx), fx.input.is_pressed()), (vec![2], false), "a press that is taken back presses nothing");

    let mut held = strip(", bars=always");
    held.touch(Phase::Down, 190.0, 1.0, Tool::Mouse);
    held.touch(Phase::Up, 190.0, 1.0, Tool::Mouse);
    held.frames(0.3);
    assert_eq!((picked(&held), along(&held)), (vec![0], 152.0), "in room of its own the bar takes the press");
}

/// A side the box never has a bar at does not build. A List's `layout` says
/// which way it goes, and a Document's `wrap=`, so they take any.
#[test]
fn a_side_with_no_bar_does_not_build() {
    let error = |kind: &str, words: &str| -> Vec<String> {
        let body: &str = match kind {
            "Tree" => "empty { }\n repeat rows by $item.id { TreeItem { Label text=$item.name } }",
            "Document" => "",
            _ => "Column c { Label text=\"x\" }",
        };
        compile(&format!("View v {{\n {kind} list height=100, {words} {{ {body} }}\n}}\n"), &|_| None).diags.iter().map(|diag| format!("{} {}", diag.code, diag.message)).collect()
    };
    for (kind, words, says) in [
        ("Scroll", "scrollbar_side=top", "allow=horizontal"),
        ("Scroll", "allow=vertical, scrollbar_side=bottom", "scrolls down only"),
        ("Scroll", "allow=horizontal, scrollbar_side=left", "scrolls sideways only"),
        ("Tree", "scrollbar_side=top", "this Tree scrolls down only"),
    ] {
        let found: Vec<String> = error(kind, words);
        assert!(found.len() == 1 && found[0].starts_with("G1023") && found[0].contains(says), "{kind} {words}: {found:?}");
    }
    for (kind, words) in [("Scroll", "scrollbar_side=left"), ("Scroll", "allow=both, scrollbar_side=top"), ("Scroll", "allow=horizontal, scrollbar_side=bottom"), ("Tree", "scrollbar_side=right"), ("Document", "scrollbar_side=left"), ("Document", "scrollbar_side=top")] {
        assert_eq!(error(kind, words), [""; 0], "{kind} {words}");
    }
    assert!(!gogo_ui::has_errors(&compile(&list(", scrollbar_side=top", ""), &|_| None).diags));
    let wrong: Vec<String> = error("Scroll", "scrollbar_side=start");
    assert!(wrong[0].contains("top/bottom/left/right"), "{wrong:?}");
    let not_there: Vec<String> = compile("View v {\n Column c scrollbar_side=top { Label text=\"x\" }\n}\n", &|_| None).diags.iter().map(|diag| diag.message.clone()).collect();
    assert!(not_there[0].contains("does not scroll"), "{not_there:?}");
}
