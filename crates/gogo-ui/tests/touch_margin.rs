//! `touch_margin=`: a box that takes input takes the mouse and a finger
//! past its rectangle. What it draws and its place in the layout stay
//! as they are (`draw::hit`).

use gogo_ui::KeptFrame;
use gogo_ui::draw::hit;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::Page;
use gogo_ui::prop;
use gogo_ui::runtime::{HELD, HOVERED, Runtime, resolve};
use gogo_ui::{Epx, EventKind, Input, NodeId, Phase, PointEpx, Touch, compile};

/// A page compiled, with its runtime, in a frame 400 by 400.
struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let compiled = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let rt: Runtime = Runtime::new(&compiled.page);
        Fx { page: compiled.page, rt, input: Input::new() }
    }

    fn lay(&self) -> KeptFrame {
        KeptFrame::fresh(&self.page, resolve(&self.page, &self.rt), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance)
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node named `{name}`"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.lay().rects()[self.id(name)]
    }

    /// Name of the box that takes a pointer at (x, y); "" for a box with
    /// no name.
    fn at(&self, x: f32, y: f32) -> Option<String> {
        let frame: KeptFrame = self.lay();
        hit(&self.page, frame.frame(), PointEpx::new(x, y), false).map(|node| self.page.str(self.page.nodes[node].name).to_string())
    }

    fn touch(&mut self, phase: Phase, x: f32, y: f32, t: f64) -> Vec<(NodeId, EventKind)> {
        let frame: KeptFrame = self.lay();
        self.input.touch(&self.page, &mut self.rt, frame.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t, id: 1, ..Touch::PLAIN }).iter().map(|event| (event.node, event.kind)).collect()
    }

    fn hover(&mut self, x: f32, y: f32) {
        let frame: KeptFrame = self.lay();
        self.input.hover(&self.page, &mut self.rt, frame.frame(), PointEpx::new(x, y));
    }
}

fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|diag| diag.code.clone()).collect()
}

fn name(of: &str) -> Option<String> {
    Some(of.to_string())
}

/// Two buttons 52 tall and 14 apart, each with a margin of 7: `first`
/// at y 100 to 152, `second` at y 166 to 218, both at x 50 to 150.
const TWO: &str = "View v {\n Column c spacing=14, halign=left, valign=top, margin_left=50, margin_top=100 {\n  Button first 100x52, touch_margin=7\n  Button second 100x52, touch_margin=7\n }\n}";

/// The same page with no margin.
const TWO_PLAIN: &str = "View v {\n Column c spacing=14, halign=left, valign=top, margin_left=50, margin_top=100 {\n  Button first 100x52\n  Button second 100x52\n }\n}";

/// Two buttons with a margin of half the room between them take the
/// mouse all the way from 7 above the first to 7 under the second, each
/// on its side of the middle; nothing takes it further out. No box
/// moves or changes size for it.
///
/// Red when the walk that finds the box under a pointer reads no
/// margin.
#[test]
fn two_margins_that_meet_leave_no_room_between_two_buttons() {
    let fx: Fx = Fx::new(TWO);
    let plain: Fx = Fx::new(TWO_PLAIN);
    for of in ["c", "first", "second"] {
        assert_eq!(fx.rect(of), plain.rect(of), "`{of}` is where it is with no margin");
    }
    assert_eq!((fx.rect("first").y, fx.rect("first").h, fx.rect("second").y), (Epx(100.0), Epx(52.0), Epx(166.0)));

    let mut y: f32 = 93.0;
    while y < 225.0 {
        assert_eq!(fx.at(100.0, y), name(if y < 159.0 { "first" } else { "second" }), "at y {y}");
        y += 0.5;
    }
    assert_eq!(fx.at(100.0, 92.5), None, "more than 7 above the first");
    assert_eq!(fx.at(100.0, 225.0), None, "7 under the second: a rectangle holds its top edge, not its bottom one");
    assert_eq!(fx.at(45.0, 120.0), name("first"), "5 left of the first");
    assert_eq!(fx.at(42.5, 120.0), None, "more than 7 left of it");
    assert_eq!(fx.at(156.5, 120.0), name("first"), "6.5 right of it");
    assert_eq!(fx.at(157.0, 120.0), None, "7 right of it");
    // A corner: inside the margin on both sides.
    assert_eq!(fx.at(45.0, 95.0), name("first"));

    // With no margin the room between the two takes nothing.
    assert_eq!(plain.at(100.0, 155.0), None);
    assert_eq!(plain.at(100.0, 120.0), name("first"));
}

/// A page that writes no touch margin is not marked, and one that does
/// marks the boxes that write one, alone.
///
/// Needed because the mark is what keeps the walk of a page with no
/// margin the walk it always had.
#[test]
fn the_build_marks_the_boxes_that_write_a_margin_alone() {
    let plain: Fx = Fx::new(TWO_PLAIN);
    assert!(!plain.page.has_touch_margin);
    assert!(plain.page.nodes.iter().all(|node| !node.has_touch_margin));

    let fx: Fx = Fx::new("View v {\n Column c halign=left, valign=top {\n  Button first 100x52, touch_margin_top=7\n  Button second 100x52\n  Button third 100x52 {\n   when held touch_margin=20\n  }\n }\n}");
    assert!(fx.page.has_touch_margin);
    let marked: Vec<&str> = fx.page.nodes.iter().filter(|node| node.has_touch_margin).map(|node| fx.page.str(node.name)).collect();
    assert_eq!(marked, ["first", "third"]);
}

/// A side's own word wins over `touch_margin=`, and a side alone grows
/// that side alone.
#[test]
fn a_side_has_a_word_of_its_own() {
    let fx: Fx = Fx::new("View v {\n Button wide 100x52, halign=left, valign=top, margin_left=50, margin_top=100, touch_margin=10, touch_margin_left=0\n Button low 100x52, halign=left, valign=top, margin_left=50, margin_top=250, touch_margin_bottom=12\n}");
    assert_eq!(fx.at(47.0, 120.0), None, "left of `wide`: its left side says 0");
    assert_eq!(fx.at(155.0, 120.0), name("wide"), "5 right of it");
    assert_eq!(fx.at(100.0, 92.0), name("wide"), "8 above it");
    assert_eq!(fx.at(100.0, 311.0), name("low"), "9 under `low`");
    assert_eq!(fx.at(100.0, 247.0), None, "above `low`: only its bottom grows");
    assert_eq!(fx.at(153.0, 270.0), None, "right of `low`");
}

/// A press that lands in a button's margin presses the button, and
/// fires it when it lifts there. A press that slides out of the margin
/// lets go and fires nothing.
///
/// Red when a press's "is the finger still on the box" test reads the
/// rectangle alone (`draw::drawn_contains`).
#[test]
fn a_press_in_the_margin_presses_the_button_and_fires_it() {
    let mut fx: Fx = Fx::new(TWO);
    let first: NodeId = fx.id("first");
    fx.touch(Phase::Down, 100.0, 155.0, 1.0);
    assert!(fx.rt.has(first, HELD), "pressed 3 under the first button");
    let lifted: Vec<(NodeId, EventKind)> = fx.touch(Phase::Up, 100.0, 156.0, 1.1);
    assert!(lifted.iter().any(|(node, kind)| *node == first && matches!(kind, EventKind::Activate)), "{lifted:?}");

    fx.touch(Phase::Down, 100.0, 155.0, 2.0);
    fx.touch(Phase::Move, 100.0, 97.0, 2.1);
    assert!(fx.rt.has(first, HELD), "slid to the margin above: still on the button");
    fx.touch(Phase::Move, 100.0, 60.0, 2.2);
    let lifted: Vec<(NodeId, EventKind)> = fx.touch(Phase::Up, 100.0, 60.0, 2.3);
    assert!(!lifted.iter().any(|(_, kind)| matches!(kind, EventKind::Activate)), "lifted far above: nothing fires: {lifted:?}");
}

/// The mouse over a button's margin hovers the button.
#[test]
fn the_mouse_in_the_margin_hovers_the_button() {
    let mut fx: Fx = Fx::new(TWO);
    let (first, second): (NodeId, NodeId) = (fx.id("first"), fx.id("second"));
    fx.hover(100.0, 157.0);
    assert!(fx.rt.has(first, HOVERED) && !fx.rt.has(second, HOVERED));
    fx.hover(100.0, 160.0);
    assert!(!fx.rt.has(first, HOVERED) && fx.rt.has(second, HOVERED), "past the middle: the second");
    fx.hover(100.0, 300.0);
    assert!(!fx.rt.has(first, HOVERED) && !fx.rt.has(second, HOVERED));
}

/// Where two margins hold one place, the box whose rectangle is nearer
/// takes it; as near as each other, the one drawn later.
#[test]
fn of_two_margins_the_nearer_box_takes_the_place() {
    // 14 apart with margins of 12: from y 154 to 164 both hold a place.
    let fx: Fx = Fx::new(&TWO.replace("touch_margin=7", "touch_margin=12"));
    assert_eq!(fx.at(100.0, 155.0), name("first"), "3 from the first, 11 from the second");
    assert_eq!(fx.at(100.0, 158.5), name("first"));
    assert_eq!(fx.at(100.0, 159.5), name("second"));
    assert_eq!(fx.at(100.0, 163.0), name("second"), "11 from the first, 3 from the second");
    assert_eq!(fx.at(100.0, 159.0), name("second"), "7 from each: the one drawn later");
}

/// A margin never reaches into the rectangle of a box beside it: a
/// place a button draws on is that button's.
#[test]
fn a_box_beside_keeps_its_own_rectangle() {
    // `second`'s margin of 30 reaches 16 into `first`'s rectangle.
    let fx: Fx = Fx::new(&TWO.replacen("touch_margin=7", "touch_margin=0", 1).replacen("touch_margin=7", "touch_margin=30", 1));
    assert_eq!(fx.at(100.0, 150.0), name("first"), "on the first button, inside the second's margin");
    assert_eq!(fx.at(100.0, 137.0), name("first"));
    assert_eq!(fx.at(100.0, 155.0), name("second"), "in the room between them");
    // The other order: the box that reaches is drawn first.
    let fx: Fx = Fx::new(&TWO.replacen("touch_margin=7", "touch_margin=30", 1).replacen("touch_margin=7", "touch_margin=0", 1));
    assert_eq!(fx.at(100.0, 170.0), name("second"), "on the second button, inside the first's margin");
    assert_eq!(fx.at(100.0, 160.0), name("first"));
}

/// A margin takes its place from a box it sits on, as the button itself
/// does: a surface a button floats over, and a parent that takes input.
#[test]
fn a_margin_takes_from_the_box_its_button_sits_on() {
    let fx: Fx = Fx::new("View v {\n Layers l width=fill, height=fill {\n  Panel ground interactive=true, width=fill, height=fill\n  Button float 100x52, halign=left, valign=top, margin_left=50, margin_top=100, touch_margin=10\n }\n}");
    assert_eq!(fx.at(100.0, 158.0), name("float"), "6 under the button, over the ground");
    assert_eq!(fx.at(100.0, 165.0), name("ground"), "13 under it");
    assert_eq!(fx.at(100.0, 120.0), name("float"));

    let fx: Fx = Fx::new("View v {\n Panel plate interactive=true, width=300, height=300, halign=left, valign=top {\n  Button inside 100x52, halign=left, valign=top, margin_left=50, margin_top=100, touch_margin=10\n }\n}");
    assert_eq!(fx.at(100.0, 158.0), name("inside"), "6 under the button, on the plate it is in");
    assert_eq!(fx.at(100.0, 200.0), name("plate"));
}

/// A box drawn over a margin takes the place it draws on, as it would
/// over the button.
#[test]
fn a_box_drawn_over_a_margin_takes_its_own_rectangle() {
    let fx: Fx = Fx::new("View v {\n Layers l width=fill, height=fill {\n  Button under 100x52, halign=left, valign=top, margin_left=50, margin_top=100, touch_margin=30\n  Button over 100x20, halign=left, valign=top, margin_left=50, margin_top=160\n }\n}");
    assert_eq!(fx.at(100.0, 165.0), name("over"), "on the upper button, inside the lower one's margin");
    assert_eq!(fx.at(100.0, 156.0), name("under"), "between them");
}

/// A parent that clips cuts a margin where it cuts the picture, and a
/// box that is not shown has no margin.
#[test]
fn a_clipping_parent_cuts_the_margin_and_a_hidden_box_has_none() {
    let fx: Fx = Fx::new("View v {\n Panel window 100x52, clip_contents=true, halign=left, valign=top, margin_left=50, margin_top=100 {\n  Button inside width=fill, height=fill, touch_margin=10\n }\n}");
    assert_eq!(fx.at(100.0, 120.0), name("inside"));
    assert_eq!(fx.at(100.0, 155.0), None, "3 under the button, outside the window that clips it");

    // `space_only`: the first button keeps its room and shows nothing.
    let fx: Fx = Fx::new(&TWO.replacen("touch_margin=7", "touch_margin=7, visibility=space_only", 1));
    assert_eq!(fx.rect("second").y, Epx(166.0));
    assert_eq!(fx.at(100.0, 97.0), None, "above the first button, which is not shown");
    assert_eq!(fx.at(100.0, 157.0), None, "under it, more than 7 from the second");
    assert_eq!(fx.at(100.0, 160.0), name("second"));
}

/// A `when` can write a margin: a button that is hard to leave once the
/// mouse is on it.
#[test]
fn a_when_can_grow_a_margin() {
    let mut fx: Fx = Fx::new("View v {\n Button sticky 100x52, halign=left, valign=top, margin_left=50, margin_top=100 {\n  when hovered touch_margin=20\n }\n}");
    let sticky: NodeId = fx.id("sticky");
    assert_eq!(fx.at(100.0, 165.0), None, "not hovered: no margin");
    fx.hover(100.0, 120.0);
    assert!(fx.rt.has(sticky, HOVERED));
    assert_eq!(fx.at(100.0, 165.0), name("sticky"), "hovered: 13 under it is still the button");
    fx.hover(100.0, 165.0);
    assert!(fx.rt.has(sticky, HOVERED));
    fx.hover(100.0, 180.0);
    assert!(!fx.rt.has(sticky, HOVERED), "28 under it");
}

/// Code can write a margin, also on a page whose file writes none.
///
/// Red when the walk reads a margin only of the boxes the build marked.
#[test]
fn code_can_write_a_margin() {
    let mut fx: Fx = Fx::new(TWO_PLAIN);
    assert_eq!(fx.at(100.0, 155.0), None);
    let first: NodeId = fx.id("first");
    fx.rt.set_prop(first, prop::TOUCH_MARGIN, Epx(7.0));
    assert_eq!(fx.at(100.0, 155.0), name("first"));
    fx.rt.set_prop(first, prop::TOUCH_MARGIN_BOTTOM, Epx(0.0));
    assert_eq!(fx.at(100.0, 155.0), None, "its bottom side written back to 0");
    assert_eq!(fx.at(100.0, 95.0), name("first"), "its top keeps the 7");
}

/// A walk that asks what is drawn at a place (`any`) reads no margin: a
/// margin draws nothing.
#[test]
fn a_margin_draws_nothing() {
    let fx: Fx = Fx::new(TWO);
    let frame: KeptFrame = fx.lay();
    let drawn: Option<NodeId> = hit(&fx.page, frame.frame(), PointEpx::new(100.0, 155.0), true);
    assert_ne!(drawn, Some(fx.id("first")));
    assert_ne!(drawn, Some(fx.id("second")));
}

/// A margin under zero, and a margin on a box that takes no input, are
/// build errors (G0090): each would build and do nothing.
#[test]
fn a_margin_that_would_do_nothing_is_refused() {
    assert!(codes("View v { Button b text=\"x\", touch_margin=-4 }").contains(&"G0090".to_string()));
    assert!(codes("View v { Button b text=\"x\", touch_margin_left=-1 }").contains(&"G0090".to_string()));
    assert!(codes("View v { Label l text=\"x\", touch_margin=7 }").contains(&"G0090".to_string()));
    assert!(codes("View v { Panel p 20x20, touch_margin_top=7 }").contains(&"G0090".to_string()));
    for fine in [
        "View v { Button b text=\"x\", touch_margin=0 }",
        "View v { Panel p 20x20, interactive=true, touch_margin=7 }",
        "View v { Check c touch_margin=7 }",
        "View v { Slider s width=100, touch_margin=7 }",
        "style Big touch_margin=7\nView v { Button b .Big text=\"x\" }",
    ] {
        assert!(!codes(fine).contains(&"G0090".to_string()), "{fine}");
    }
}
