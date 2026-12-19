//! `Splitter`: the bar between two panes of a Row or a Column, what a drag
//! and the keys do to the panes, and the layout a person made saved and put
//! back.

use gogo_ui::compile;
use gogo_ui::draw::{Draw, SPLITTER_LINE, Side, line_px_box};
use gogo_ui::input::{Buttons, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{FOCUSED, HELD, HOVERED, Runtime};
use gogo_ui::{Epx, KeptFrame, MOUSE_ID, MouseCursor, PointEpx, SavedLayout, SavedPart};

const DT: f32 = 1.0 / 60.0;

/// Files at the left, 100 to 300 wide, the rest is the preview's.
const FILES: &str = "View v {\n Row work width=fill, height=fill {\n  Column files width=200, min_width=100, max_width=300 { Button open width=fill, height=40, text=\"open\" }\n  Splitter bar on:edit=Sliding, on:change=Sized\n  Panel preview width=fill, min_width=80 { Button save width=fill, height=40, text=\"save\" }\n }\n}\n";

/// Three panes that share the room, and one bar between the first two.
const SHARES: &str = "View v {\n Row work width=fill, height=fill {\n  Panel left width=fill { }\n  Splitter bar on:change=Sized\n  Panel middle width=fill(2) { }\n  Panel right width=fill { }\n }\n}\n";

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
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), view: RectEpx::new(0.0, 0.0, 601.0, 400.0), t: 1.0 };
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
        self.kept.frame_retained(&mut self.rt, &mut self.page, self.view, &FixedAdvance, &mut self.draws, None);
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

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    /// The widths of `names`, rounded to a tenth.
    fn widths<const N: usize>(&self, names: [&str; N]) -> [f32; N] {
        names.map(|name| (self.rect(name).w.0 * 10.0).round() / 10.0)
    }

    fn touch_with_no_frame(&mut self, phase: Phase, x: f32, y: f32, tool: Tool) -> EventList {
        let id: u64 = if tool == Tool::Mouse { MOUSE_ID } else { 3 };
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t: self.t, id, tool, buttons: Buttons::PRIMARY, ..Touch::PLAIN })
    }

    fn touch(&mut self, phase: Phase, x: f32, y: f32) -> EventList {
        let events: EventList = self.touch_with_no_frame(phase, x, y, Tool::Mouse);
        self.frame();
        events
    }

    /// A drag of the mouse from `from` to `to`, both 100 down the page.
    fn drag(&mut self, from: f32, to: f32) -> EventList {
        self.touch(Phase::Down, from, 100.0);
        self.touch(Phase::Move, to, 100.0);
        self.touch(Phase::Up, to, 100.0)
    }

    fn key(&mut self, key: Key) -> EventList {
        self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, Mods::default())
    }

    fn hover(&mut self, x: f32, y: f32) -> MouseCursor {
        self.input.hover(&self.page, &mut self.rt, self.kept.frame(), PointEpx::new(x, y));
        self.input.mouse_cursor()
    }

    fn line_color(&self) -> Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA> {
        let bar: RectEpx = self.rect("bar");
        self.draws.iter().find_map(|draw| if let Draw::Line { rect, color, .. } = draw && *rect == bar { Some(*color) } else { None })
    }
}

fn sizes_of(events: EventList) -> Vec<(&'static str, f32)> {
    events
        .into_iter()
        .filter_map(|event| match event.kind {
            EventKind::Edit(Value::VNum(size)) => Some(("edit", size)),
            EventKind::Change(Value::VNum(size)) => Some(("change", size)),
            _ => None,
        })
        .collect()
}

/// The codes of `src`'s build, errors and warnings.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.into_iter().map(|diag| diag.code).collect()
}

/// The bar stands between the panes, a line as tall as the Row. A drag
/// gives the pane with the number what it takes from the other, says the
/// size at each step and once at the end, and the bar stays under the mouse.
#[test]
fn a_drag_sizes_the_pane_with_the_number() {
    let mut fx = Fx::new(FILES);
    assert_eq!(fx.rect("bar"), RectEpx::new(200.0, 0.0, 1.0, 400.0));
    assert_eq!(fx.widths(["files", "preview"]), [200.0, 400.0]);
    assert!(sizes_of(fx.touch(Phase::Down, 203.0, 100.0)).is_empty(), "a press moves nothing");
    assert!(fx.rt.has(fx.id("bar"), HELD));
    assert_eq!(fx.widths(["files", "preview"]), [200.0, 400.0]);
    assert_eq!(sizes_of(fx.touch(Phase::Move, 243.0, 300.0)), [("edit", 240.0)]);
    assert_eq!(fx.widths(["files", "preview"]), [240.0, 360.0]);
    assert_eq!(fx.rect("bar").x, Epx(240.0));
    assert!(sizes_of(fx.touch(Phase::Move, 243.0, 310.0)).is_empty(), "a move along the bar says nothing");
    assert_eq!(sizes_of(fx.touch(Phase::Up, 243.0, 310.0)), [("change", 240.0)]);
    assert!(!fx.rt.has(fx.id("bar"), HELD));
    assert_eq!(fx.widths(["files", "preview"]), [240.0, 360.0]);
}

/// Two moves before one frame: the second does not start from the layout
/// of before the first.
#[test]
fn moves_between_two_frames_add_up_to_where_the_mouse_is() {
    let mut fx = Fx::new(FILES);
    fx.touch(Phase::Down, 200.0, 100.0);
    for x in [210.0, 230.0, 250.0] {
        fx.touch_with_no_frame(Phase::Move, x, 100.0, Tool::Mouse);
    }
    fx.frame();
    assert_eq!(fx.widths(["files", "preview"]), [250.0, 350.0]);
}

/// The bar stops where the limits of either pane are, and comes back with
/// the mouse from where it stopped.
#[test]
fn a_drag_stops_at_the_limits_of_both_panes() {
    let mut fx = Fx::new(FILES);
    fx.touch(Phase::Down, 200.0, 100.0);
    fx.touch(Phase::Move, 20.0, 100.0);
    assert_eq!(fx.widths(["files"]), [100.0], "its `min_width=`");
    fx.touch(Phase::Move, 500.0, 100.0);
    assert_eq!(fx.widths(["files"]), [300.0], "its `max_width=`");
    fx.touch(Phase::Move, 260.0, 100.0);
    assert_eq!(fx.widths(["files"]), [260.0]);
    // The other pane's: 80 is kept of 351.
    fx.touch(Phase::Up, 260.0, 100.0);
    fx.view.w = Epx(351.0);
    fx.frame();
    fx.drag(260.0, 340.0);
    assert_eq!(fx.widths(["files", "preview"]), [270.0, 80.0]);
    // A pane with no least size written keeps 40.
    let mut fx = Fx::new(SHARES);
    let bar: f32 = fx.rect("bar").x.0;
    fx.drag(bar, 0.0);
    assert_eq!(fx.widths(["left"]), [40.0]);
}

/// The number is at the other side of the bar, with the same rule.
#[test]
fn the_pane_with_the_number_may_stand_after_the_bar() {
    let mut fx = Fx::new("View v {\n Row work width=fill, height=fill {\n  Panel page width=fill { }\n  Splitter bar on:change=Sized\n  Panel notes width=200 { }\n }\n}\n");
    assert_eq!(fx.rect("bar").x, Epx(400.0));
    assert_eq!(sizes_of(fx.drag(400.0, 350.0)), [("change", 250.0)]);
    assert_eq!(fx.widths(["page", "notes"]), [350.0, 250.0]);
}

/// In a Column the bar moves up and down, and sizes the `height=`.
#[test]
fn a_bar_in_a_column_moves_up_and_down() {
    let mut fx = Fx::new("View v {\n Column work width=fill, height=fill {\n  Panel code height=fill { }\n  Splitter bar thickness=3\n  Panel output height=100 { }\n }\n}\n");
    assert_eq!(fx.rect("bar"), RectEpx::new(0.0, 297.0, 601.0, 3.0));
    assert_eq!(fx.hover(50.0, 298.0), MouseCursor::ResizeRow);
    fx.touch(Phase::Down, 50.0, 298.0);
    fx.touch(Phase::Move, 90.0, 248.0);
    fx.touch(Phase::Up, 90.0, 248.0);
    assert_eq!(fx.rect("output").h, Epx(150.0));
    assert_eq!(fx.rect("code").h, Epx(247.0));
}

/// Between two `fill` panes the bar trades their shares: the third pane
/// stays as it is, and a wider window gives each its share.
#[test]
fn two_fill_panes_trade_their_shares() {
    let mut fx = Fx::new(SHARES);
    assert_eq!(fx.widths(["left", "middle", "right"]), [150.0, 300.0, 150.0]);
    assert_eq!(sizes_of(fx.drag(150.0, 210.0)), [("change", 210.0)]);
    assert_eq!(fx.widths(["left", "middle", "right"]), [210.0, 240.0, 150.0]);
    fx.drag(210.0, 225.0);
    assert_eq!(fx.widths(["left", "middle", "right"]), [225.0, 225.0, 150.0]);
    fx.view.w = Epx(1201.0);
    fx.frame();
    assert_eq!(fx.widths(["left", "middle", "right"]), [450.0, 450.0, 300.0]);
}

/// A pane with a number takes from its neighbor alone, with a third pane
/// that shares the rest, and at every step.
#[test]
fn a_bar_moves_no_pane_but_its_two() {
    let mut fx = Fx::new("View v {\n Row work width=fill, height=fill {\n  Panel files width=100 { }\n  Splitter bar\n  Panel one width=fill { }\n  Panel two width=fill { }\n }\n}\n");
    assert_eq!(fx.widths(["files", "one", "two"]), [100.0, 250.0, 250.0]);
    fx.touch(Phase::Down, 100.0, 100.0);
    for x in [120.0, 150.0, 190.0] {
        fx.touch_with_no_frame(Phase::Move, x - 5.0, 100.0, Tool::Mouse);
        fx.touch(Phase::Move, x, 100.0);
        assert_eq!(fx.widths(["files", "one", "two"]), [x, 350.0 - x, 250.0]);
    }
    // The neighbor stands at its least size, larger than its share: the
    // room it gets is its own all the same.
    let mut fx = Fx::new("View v {\n Row work width=fill, height=fill {\n  Panel files width=200 { }\n  Splitter bar\n  Panel one width=fill, min_width=150 { }\n  Panel two width=fill(4) { }\n }\n}\n");
    assert_eq!(fx.widths(["files", "one", "two"]), [200.0, 150.0, 250.0]);
    fx.drag(200.0, 150.0);
    assert_eq!(fx.widths(["files", "one", "two"]), [150.0, 200.0, 250.0]);
}

/// The bar is taken 4 epx beside its line with the mouse, 12 with a
/// finger, over what the panes hold there; a press further off is the
/// pane's.
#[test]
fn a_bar_is_taken_beside_its_line() {
    for (x, tool, is_bar) in [(196.5, Tool::Mouse, true), (204.5, Tool::Mouse, true), (194.0, Tool::Mouse, false), (207.0, Tool::Mouse, false), (190.0, Tool::Finger, true), (212.0, Tool::Finger, true), (185.0, Tool::Finger, false)] {
        let mut fx = Fx::new(FILES);
        fx.touch_with_no_frame(Phase::Down, x, 20.0, tool);
        assert_eq!(fx.rt.has(fx.id("bar"), HELD), is_bar, "{tool:?} at {x}");
        let is_button: bool = fx.rt.has(fx.id("open"), HELD) || fx.rt.has(fx.id("save"), HELD);
        assert_eq!(is_button, !is_bar, "{tool:?} at {x}: the button there");
    }
}

/// What lies over the panes takes its own presses.
#[test]
fn a_button_over_the_panes_is_not_the_bars() {
    let mut fx = Fx::new("View v {\n Layers all width=fill, height=fill {\n  Row work width=fill, height=fill {\n   Panel files width=200 { }\n   Splitter bar\n   Panel page width=fill { }\n  }\n  Button over text=\"x\", width=60, height=60, halign=left, valign=top, margin_left=170, margin_top=50\n }\n}\n");
    fx.touch(Phase::Down, 200.0, 80.0);
    assert!(fx.rt.has(fx.id("over"), HELD) && !fx.rt.has(fx.id("bar"), HELD));
}

/// The mouse shows the system's resize cursor at once; the line lights
/// after 0.3 s over it, and not while the mouse crosses. A held line is
/// lit at once.
#[test]
fn the_line_lights_when_the_mouse_rests_on_it() {
    let mut fx = Fx::new(FILES);
    let accent = gogo_ui::page::palette_color("accent");
    assert_eq!(fx.line_color(), Some(SPLITTER_LINE));
    assert_eq!(fx.hover(202.0, 100.0), MouseCursor::ResizeColumn);
    assert!(fx.frame(), "the page asks for the frames until the line lights");
    fx.frames(0.2);
    assert_eq!(fx.line_color(), Some(SPLITTER_LINE), "not yet");
    assert_eq!(fx.hover(201.0, 130.0), MouseCursor::ResizeColumn);
    fx.frames(0.15);
    assert!(fx.rt.has(fx.id("bar"), HOVERED));
    assert_eq!(fx.line_color(), accent, "a move along the bar did not start the wait again");
    assert!(!fx.frame(), "and then it rests");
    assert_eq!(fx.hover(300.0, 130.0), MouseCursor::Arrow);
    fx.frame();
    assert_eq!(fx.line_color(), Some(SPLITTER_LINE));
    // Across it, with no rest.
    fx.hover(200.0, 100.0);
    fx.frame();
    fx.hover(260.0, 100.0);
    fx.frames(0.5);
    assert!(!fx.rt.has(fx.id("bar"), HOVERED));
    fx.touch(Phase::Down, 200.0, 100.0);
    assert_eq!(fx.line_color(), accent);
}

/// The bar's line is a stroke (`Draw::Line`, measured from its left in a
/// Row): 2 pixels thick at 1.5 pixels an epx wherever it is dragged to.
///
/// Red when the line is drawn as a plain quad: its two edges snap on their
/// own, 2 pixels at 200 epx and 1 at 201.
#[test]
fn the_line_is_one_thickness_in_pixels_wherever_it_is_dragged() {
    let mut fx = Fx::new(FILES);
    for to in [200.0, 201.0, 202.0] {
        let from: f32 = fx.rect("bar").x.0;
        fx.drag(from, to);
        let bar: RectEpx = fx.rect("bar");
        let side: Option<Side> = fx.draws.iter().find_map(|draw| if let Draw::Line { rect, side, .. } = draw && *rect == bar { Some(*side) } else { None });
        assert_eq!(side, Some(Side::Left), "a line at {bar:?}");
        assert_eq!(line_px_box(&bar, Side::Left, 1.5)[2], 2.0, "at {bar:?}");
    }
}

/// A line's own words, a style's and the theme's accent change its looks.
#[test]
fn a_bar_is_dressed_as_any_node() {
    let mut fx = Fx::new("theme { accent = #FF0000 }\nstyle Quiet for=Splitter, color=#101010, thickness=2 { when held color=#202020 }\nView v {\n Row work width=fill, height=fill {\n  Panel files width=200 { }\n  Splitter bar .Quiet\n  Panel page width=fill { }\n }\n}\n");
    assert_eq!(fx.rect("bar").w, Epx(2.0));
    assert_eq!(fx.line_color().map(|color| color.0), Some([0x10, 0x10, 0x10, 0xFF]));
    fx.hover(200.0, 100.0);
    fx.frames(0.4);
    assert_eq!(fx.line_color().map(|color| color.0), Some([0xFF, 0, 0, 0xFF]));
    fx.touch(Phase::Down, 200.0, 100.0);
    assert_eq!(fx.line_color().map(|color| color.0), Some([0x20, 0x20, 0x20, 0xFF]));
}

/// Tab goes to the bar, the arrows along the Row move it by 10, Home and
/// End to the limits. Each says the size once, and two before one frame
/// count as two.
#[test]
fn keys_move_the_bar() {
    let mut fx = Fx::new(FILES);
    fx.key(Key::Tab);
    fx.key(Key::Tab);
    assert!(fx.rt.has(fx.id("bar"), FOCUSED));
    assert_eq!(sizes_of(fx.key(Key::Right)), [("change", 210.0)]);
    assert_eq!(sizes_of(fx.key(Key::Right)), [("change", 220.0)]);
    fx.frame();
    assert_eq!(fx.widths(["files", "preview"]), [220.0, 380.0]);
    assert_eq!(sizes_of(fx.key(Key::Left)), [("change", 210.0)]);
    fx.frame();
    assert!(sizes_of(fx.key(Key::Up)).is_empty(), "no arrow across the bar");
    assert!(fx.rt.has(fx.id("bar"), FOCUSED));
    assert_eq!(sizes_of(fx.key(Key::End)), [("change", 300.0)]);
    fx.frame();
    assert!(sizes_of(fx.key(Key::Right)).is_empty(), "at its limit");
    assert_eq!(sizes_of(fx.key(Key::Home)), [("change", 100.0)]);
    fx.frame();
    assert_eq!(fx.widths(["files"]), [100.0]);
    // A press on the bar leaves the keyboard where it was.
    let mut fx = Fx::new(FILES);
    fx.key(Key::Tab);
    fx.drag(200.0, 240.0);
    assert!(fx.rt.has(fx.id("open"), FOCUSED));
    // And the arrows from a button go past the bar, which is nearer.
    fx.view.h = Epx(40.0);
    fx.frame();
    fx.key(Key::Right);
    assert!(fx.rt.has(fx.id("save"), FOCUSED));
}

/// A cancelled drag puts the size back and reports no change, as does a
/// press that moves nothing; neither is then saved.
#[test]
fn a_cancelled_drag_puts_the_size_back() {
    let mut fx = Fx::new(FILES);
    fx.touch(Phase::Down, 200.0, 100.0);
    fx.touch(Phase::Move, 260.0, 100.0);
    assert!(sizes_of(fx.touch(Phase::Cancel, 260.0, 100.0)).is_empty());
    assert_eq!(fx.widths(["files"]), [200.0]);
    assert!(fx.rt.save_layout(&fx.page).is_empty());
    fx.touch(Phase::Down, 200.0, 100.0);
    fx.touch(Phase::Move, 260.0, 100.0);
    fx.touch(Phase::Move, 200.0, 100.0);
    assert!(sizes_of(fx.touch(Phase::Up, 200.0, 100.0)).is_empty());
    assert!(fx.rt.save_layout(&fx.page).is_empty());
    // A page that is hidden under the mouse (`cancel_press`).
    fx.drag(200.0, 240.0);
    fx.touch(Phase::Down, 240.0, 100.0);
    fx.touch(Phase::Move, 280.0, 100.0);
    fx.input.cancel_press(&fx.page, &mut fx.rt);
    fx.frame();
    assert_eq!(fx.widths(["files"]), [240.0]);
    assert!(!fx.input.is_pressed() && !fx.rt.has(fx.id("bar"), HELD));
    assert_eq!(fx.rt.save_layout(&fx.page).parts.len(), 1, "the drag before it stands");
}

/// A window too narrow for the sizes takes room from the pane with the
/// number, down to its least; the size is back with the room.
#[test]
fn a_narrow_window_narrows_the_pane_and_forgets_nothing() {
    let mut fx = Fx::new(FILES);
    fx.drag(200.0, 290.0);
    fx.view.w = Epx(301.0);
    fx.frame();
    assert_eq!(fx.widths(["files", "preview"]), [220.0, 80.0]);
    assert_eq!(fx.rt.save_layout(&fx.page).parts["files"], SavedPart::Width(290.0));
    fx.view.w = Epx(601.0);
    fx.frame();
    assert_eq!(fx.widths(["files", "preview"]), [290.0, 310.0]);
}

/// The layout a person made is saved by the panes' names, with nothing
/// they did not change, and another run of the page opens with it on its
/// first frame.
#[test]
fn a_layout_is_saved_and_put_back() {
    let mut fx = Fx::new(FILES);
    assert!(fx.rt.save_layout(&fx.page).is_empty(), "nobody moved a bar");
    // A size code wrote is the code's to write again.
    let files: NodeId = fx.id("files");
    fx.rt.set_prop_raw(files, PropKey::Width, Epx(180.0));
    fx.frame();
    assert!(fx.rt.save_layout(&fx.page).is_empty());
    fx.drag(180.0, 250.0);
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    assert_eq!(saved.parts.into_iter().collect::<Vec<_>>(), [("files".to_string(), SavedPart::Width(250.0))]);

    let c = compile(FILES, &|_| None);
    let mut rt = Runtime::new(&c.page);
    let saved = SavedLayout { parts: [("files".to_string(), SavedPart::Width(250.0)), ("gone".to_string(), SavedPart::Width(90.0)), ("preview".to_string(), SavedPart::Width(90.0))].into() };
    rt.restore_layout(&c.page, &saved);
    let mut next = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), view: fx.view, t: 1.0 };
    next.frame();
    assert_eq!(next.widths(["files", "preview"]), [250.0, 350.0]);
    assert_eq!(next.rt.save_layout(&next.page).parts.len(), 1, "a pane that is gone and one that is `fill` now are left out");
    next.rt.reset_layout(&next.page);
    next.frame();
    assert_eq!(next.widths(["files", "preview"]), [200.0, 400.0]);
    assert!(next.rt.save_layout(&next.page).is_empty());

    // Shares, and what a second layout does not name is the file's again.
    let mut fx = Fx::new(SHARES);
    fx.drag(150.0, 210.0);
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    let mut next = Fx::new(SHARES);
    next.rt.restore_layout(&next.page, &saved);
    next.frame();
    assert_eq!(next.widths(["left", "middle", "right"]), [210.0, 240.0, 150.0]);
    next.rt.restore_layout(&next.page, &SavedLayout::default());
    next.frame();
    assert_eq!(next.widths(["left", "middle", "right"]), [150.0, 300.0, 150.0]);
}

/// A size a person chose stays through a hot reload, and is still theirs.
#[test]
fn a_hot_reload_keeps_the_layout() {
    let mut fx = Fx::new(FILES);
    fx.drag(200.0, 250.0);
    let mut page: Page = compile(&FILES.replace("text=\"save\"", "text=\"keep\""), &|_| None).page;
    let rt: Runtime = fx.rt.carried_to(&fx.page, &mut page).expect("the same node list");
    fx.page = page;
    fx.rt = rt;
    fx.kept = KeptFrame::default();
    fx.frame();
    assert_eq!(fx.widths(["files"]), [250.0]);
    assert_eq!(fx.rt.save_layout(&fx.page).parts.len(), 1);
}

/// A pane that is hidden takes its bar with it, from the first frame and
/// while the page runs; shown again, both are back.
#[test]
fn a_hidden_pane_hides_its_bar() {
    let mut fx = Fx::new(FILES);
    let files: NodeId = fx.id("files");
    fx.rt.set_prop_raw(files, PropKey::Visibility, gogo_ui::prop::PropValue::into_value(gogo_ui::prop::Visibility::Gone));
    fx.frame();
    assert!(gogo_ui::resolve(&fx.page, &fx.rt).gone(&fx.page, fx.id("bar")), "a look made anew");
    assert_eq!(fx.rect("preview"), RectEpx::new(0.0, 0.0, 601.0, 400.0));
    assert_eq!(fx.line_color(), None);
    assert_eq!(fx.hover(2.0, 100.0), MouseCursor::Arrow);
    fx.rt.clear_prop(files, PropKey::Visibility);
    fx.frame();
    assert_eq!(fx.widths(["files", "bar", "preview"]), [200.0, 1.0, 400.0]);
    assert!(fx.line_color().is_some());
}

/// A pane cuts what does not fit it, and its content does not stop the
/// bar.
#[test]
fn a_pane_goes_smaller_than_what_it_holds() {
    let src: &str = "View v {\n Row work width=fill, height=fill {\n  Column files width=200 { Label name text=\"a name longer than the pane it is in, by far\" }\n  Splitter bar\n  Panel page width=fill { Rectangle wide width=590, height=10 }\n }\n}\n";
    let mut fx = Fx::new(src);
    assert_eq!(fx.widths(["files", "page"]), [200.0, 400.0]);
    fx.drag(200.0, 0.0);
    assert_eq!(fx.widths(["files", "page"]), [40.0, 560.0]);
    let clips: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::ClipPush(rect) = draw { Some(*rect) } else { None }).collect();
    assert_eq!(clips, [fx.rect("files"), fx.rect("page")]);
}

/// A bar that is switched off moves nothing, shows the arrow, and lets no
/// press through to the pane under it.
#[test]
fn a_disabled_bar_stands_still() {
    let mut fx = Fx::new(&FILES.replace("Splitter bar on:edit", "Splitter bar disabled=true, on:edit"));
    assert_eq!(fx.hover(200.0, 100.0), MouseCursor::Arrow);
    assert!(sizes_of(fx.drag(200.0, 260.0)).is_empty());
    assert_eq!(fx.widths(["files"]), [200.0]);
}

/// What cannot work is refused, with the Splitter's code, a Splitter in a
/// Toolbar too (its tools are no panes); a pane that cannot be saved is
/// warned of.
///
/// Red when a Splitter that cannot work builds: in a Toolbar it would lie
/// across, as in a Column.
#[test]
fn a_splitter_that_cannot_work_is_refused() {
    let row = |body: &str| format!("View v {{\n Row work width=fill, height=fill {{\n{body}\n }}\n}}\n");
    let cases: [(&str, &str); 9] = [
        ("Panel a width=200 { }\n Splitter\n Panel b width=200 { }", "G7026"),
        ("Panel a width=200 { }\n Splitter\n Panel b { }", "G7026"),
        ("Panel a width=200 { }\n Splitter", "G7026"),
        ("Splitter\n Panel a width=fill { }", "G7026"),
        ("Panel a width=200 { }\n Splitter\n Splitter\n Panel b width=fill { }", "G7026"),
        ("Panel a width=200 { }\n Splitter\n gap 8\n Panel b width=fill { }", "G7026"),
        ("Panel a width=200 { }\n Splitter { Label text=\"x\" }\n Panel b width=fill { }", "G7026"),
        ("Panel a width=200 { }\n Splitter width=8\n Panel b width=fill { }", "G2002"),
        ("Panel width=200 { }\n Splitter\n Panel b width=fill { }", "G7027"),
    ];
    for (body, code) in cases {
        assert!(codes(&row(body)).iter().any(|found| found == code), "{body}: {:?}", codes(&row(body)));
    }
    assert_eq!(codes("View v {\n Layers l { Panel a width=200 { }\n Splitter\n Panel b width=fill { } }\n}\n"), ["G7026"]);
    assert_eq!(codes("View v {\n Toolbar t width=fill, overflow=wrap { Panel a width=200 { }\n Splitter\n Panel b width=fill { } }\n}\n"), ["G7026"]);
    assert!(codes(FILES).is_empty(), "{:?}", codes(FILES));
    // A floor beside an exact size is a pane's alone.
    assert_eq!(codes(&row("Panel a width=200, min_width=100 { }\n Panel b width=fill { }")), ["G1019"]);
}
