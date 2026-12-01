//! `Runtime::draw_run`: where a node's commands sit in the draw list of
//! the last frame.
//!
//! Needed by a host that draws something of its own at a node's place
//! in the paint order: a child page of TurboDot is drawn right after the
//! commands of the box it sits in, so what the file writes after that box
//! is drawn over it.
use gogo_ui::layout::{FixedAdvance, Rect};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, KeptFrame, NodeId, Page, PropKey, Runtime, Value, compile, has_errors};

const VIEW: Rect = Rect { x: 0.0, y: 0.0, w: 400.0, h: 800.0 };

/// Three plates in a row of the file, the middle one with a plate inside
/// it, and an empty box between the last two.
const PAGE: &str = "View page {
    Panel first width=100, height=100, background=#FF0000FF
    Panel middle width=100, height=100, background=#00FF00FF {
        Panel inner width=10, height=10, background=#0000FFFF
    }
    Panel empty width=100, height=100
    Panel last width=100, height=100, background=#FFFF00FF
}
";

/// One page run the way a host runs it.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new() -> Fx {
        let c = compile(PAGE, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() }
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).expect("a node of that name")
    }

    /// Colors of the plates in `name`'s run, in the list's order.
    fn plates_of(&self, name: &str) -> Vec<[u8; 4]> {
        let run = self.rt.draw_run(&self.page, self.node(name)).expect("the node is drawn");
        self.draws[run].iter().filter_map(plate).collect()
    }
}

/// The color of a plate's command.
fn plate(draw: &Draw) -> Option<[u8; 4]> {
    if let Draw::Quad { color, .. } = draw { Some(color.0) } else { None }
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];

/// A node's run holds its own commands and those of what is inside it,
/// and nothing else; a box that draws nothing has an empty run at its
/// place in the list.
#[test]
fn a_node_s_run_is_its_own_commands_and_those_inside_it() {
    let mut fx = Fx::new();
    assert_eq!(fx.rt.draw_run(&fx.page, fx.node("middle")), None, "no frame yet: no list");
    fx.frame();
    assert_eq!(fx.plates_of("first"), [RED]);
    assert_eq!(fx.plates_of("middle"), [GREEN, BLUE]);
    assert_eq!(fx.plates_of("inner"), [BLUE]);
    let empty = fx.rt.draw_run(&fx.page, fx.node("empty")).expect("the empty box is drawn");
    assert!(empty.is_empty(), "a box with nothing to draw has no command");
    let before: Vec<[u8; 4]> = fx.draws[..empty.end].iter().filter_map(plate).collect();
    let after: Vec<[u8; 4]> = fx.draws[empty.end..].iter().filter_map(plate).collect();
    assert_eq!((before, after), (vec![RED, GREEN, BLUE], vec![YELLOW]), "its place is between what the file writes before it and after it");
}

/// A node that is gone, or under a box that is gone, has no run. Back
/// in view it has one again, at its place.
#[test]
fn a_node_that_is_not_drawn_has_no_run() {
    let mut fx = Fx::new();
    fx.frame();
    let (middle, inner, empty): (NodeId, NodeId, NodeId) = (fx.node("middle"), fx.node("inner"), fx.node("empty"));
    fx.rt.set_visible(&mut fx.page, middle, false);
    fx.rt.set_visible(&mut fx.page, empty, false);
    fx.frame();
    assert_eq!(fx.rt.draw_run(&fx.page, middle), None, "gone itself");
    assert_eq!(fx.rt.draw_run(&fx.page, inner), None, "under a box that is gone");
    assert_eq!(fx.rt.draw_run(&fx.page, empty), None, "an empty box that is gone");
    assert_eq!(fx.plates_of("last"), [YELLOW], "what is still drawn keeps its run");

    fx.rt.set_visible(&mut fx.page, middle, true);
    fx.rt.set_visible(&mut fx.page, empty, true);
    fx.frame();
    assert_eq!(fx.plates_of("middle"), [GREEN, BLUE]);
    assert_eq!(fx.plates_of("inner"), [BLUE]);
    assert!(fx.rt.draw_run(&fx.page, empty).is_some());
}

/// The runs follow a frame that draws only what changed: a plate that
/// starts to draw one command more moves the runs after it.
#[test]
fn the_runs_follow_a_frame_that_draws_only_what_changed() {
    let mut fx = Fx::new();
    fx.frame();
    let last_before = fx.rt.draw_run(&fx.page, fx.node("last")).expect("drawn");
    // The empty box gets a plate of its own: one command more before
    // the last plate.
    let empty: NodeId = fx.node("empty");
    fx.rt.set_prop(empty, PropKey::Background, Value::VColor(Color_Straight_Srgb_4xU8_RGBA([9, 9, 9, 255])));
    fx.frame();
    assert!(!fx.rt.debug_draw_stats().full, "the frame drew only what changed");
    assert_eq!(fx.plates_of("empty"), [[9, 9, 9, 255]]);
    let last_after = fx.rt.draw_run(&fx.page, fx.node("last")).expect("drawn");
    assert_eq!(last_after.start, last_before.start + 1, "the last plate's run moved by the one command");
    assert_eq!(fx.plates_of("last"), [YELLOW]);
    assert_eq!(fx.plates_of("middle"), [GREEN, BLUE], "a run copied from the frame before is still right");
}

/// A frame drawn with the `above_children` split keeps no runs: the list
/// it makes leaves one node out, so a run of the frame before would
/// point at other commands.
#[test]
fn a_frame_drawn_with_the_split_has_no_runs() {
    let mut fx = Fx::new();
    fx.frame();
    assert!(fx.rt.draw_run(&fx.page, fx.node("first")).is_some());
    let mut above: Vec<Draw> = Vec::new();
    fx.rt.tick(&mut fx.page, 0.0);
    let last: NodeId = fx.node("last");
    fx.kept.frame_retained(&mut fx.rt, &fx.page, VIEW, &FixedAdvance, &mut fx.draws, Some((last, &mut above)));
    assert_eq!(fx.rt.draw_run(&fx.page, fx.node("first")), None);
    fx.frame();
    assert_eq!(fx.plates_of("first"), [RED], "the next frame without the split has them again");
}
