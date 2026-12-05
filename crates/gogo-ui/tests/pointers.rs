//! Several pointers at once, and what a pointer's sample carries.
//!
//! Each finger has its own press. A node holds one finger at a time: a
//! second finger on a held node does nothing, and a Scroll a finger pans
//! is held by that finger. A node with `on:pointer_multi=` gets every
//! finger that touches it, and both fingers once two are down on it or on
//! nodes inside it. Focus and the text caret stay single. A mouse
//! is one pointer with a set of buttons. `on:pointer=` hears a press
//! with the whole sample; `on:hover=` hears a pointer that presses
//! nothing; `on:wheel=` hears the wheel.
use gogo_ui::KeptFrame;
use gogo_ui::input::{Buttons, EventKind, EventList, HoverPhase, Input, Mods, Phase, PointerSample, PxPoint, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, Rect};
use gogo_ui::page::{NodeId, Value};
use gogo_ui::runtime::{DISABLED, HELD, HOVERED, Runtime, resolve};
use gogo_ui::{MOUSE_ID, Page, compile};

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let page = c.page;
        let rt = Runtime::new(&page);
        Fx { page, rt, input: Input::new() }
    }
    fn lay(&self) -> KeptFrame {
        KeptFrame::fresh(&self.page, resolve(&self.page, &self.rt), Rect::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance)
    }
    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap()
    }
    fn rect(&self, name: &str) -> Rect {
        self.lay().rects()[self.id(name).index()]
    }
    fn sample(&mut self, t: Touch) -> EventList {
        let f = self.lay();
        self.input.touch(&self.page, &mut self.rt, f.frame(), &FixedAdvance, t)
    }
    fn finger(&mut self, phase: Phase, x: f32, y: f32, t: f64, id: u64) -> EventList {
        self.sample(Touch { phase, x, y, t, id, ..Touch::PLAIN })
    }
    fn mouse(&mut self, phase: Phase, x: f32, y: f32, t: f64, buttons: Buttons) -> EventList {
        self.sample(Touch::mouse(phase, x, y, t, buttons))
    }
    /// Mouse moves to (`x`, `y`) with no button down.
    fn hover(&mut self, x: f32, y: f32) -> EventList {
        let f = self.lay();
        self.input.hover(&self.page, &mut self.rt, f.frame(), x, y)
    }
    /// Mouse leaves the window.
    fn unhover(&mut self) -> EventList {
        self.input.unhover(&self.page, &mut self.rt)
    }
    fn tick(&mut self, dt: f32) -> bool {
        let f = self.lay();
        self.input.tick(&self.page, &mut self.rt, f.frame(), dt)
    }
}

fn kinds(events: &EventList) -> Vec<String> {
    events
        .iter()
        .map(|e| match e.kind {
            EventKind::Activate => "activate".to_string(),
            EventKind::Press => "press".to_string(),
            EventKind::Release => "release".to_string(),
            EventKind::Autorepeat => "autorepeat".to_string(),
            EventKind::Change(_) => "change".to_string(),
            EventKind::Edit(_) => "edit".to_string(),
            EventKind::Pointer(phase, _) => format!("pointer:{phase:?}"),
            EventKind::Hover(phase, _) => format!("hover:{phase:?}"),
            EventKind::Wheel { notches, .. } => format!("wheel:{notches}"),
            EventKind::Key { .. } => "key".to_string(),
            EventKind::ArrangementSettled(_) => "arrangement_settled".to_string(),
        })
        .collect()
}

const TWO_BUTTONS: &str = "View v { Button b width=100, height=40, halign=left, valign=top; Button c width=100, height=40, halign=right, valign=top }";

/// Two fingers on two buttons: both are held, and each button activates
/// when its own finger lifts.
#[test]
fn two_fingers_press_two_buttons_at_once() {
    let mut fx = Fx::new(TWO_BUTTONS);
    let (b, c) = (fx.id("b"), fx.id("c"));
    fx.finger(Phase::Down, 10.0, 10.0, 0.0, 1);
    fx.finger(Phase::Down, 390.0, 10.0, 0.1, 2);
    assert!(fx.rt.has(b, HELD) && fx.rt.has(c, HELD), "each finger holds its own button");
    let lifted_c = fx.finger(Phase::Up, 390.0, 10.0, 0.2, 2);
    assert_eq!(kinds(&lifted_c), ["activate"]);
    assert_eq!(lifted_c[0].node, c);
    assert!(fx.rt.has(b, HELD) && !fx.rt.has(c, HELD), "the other finger still holds its button");
    let lifted_b = fx.finger(Phase::Up, 10.0, 10.0, 0.3, 1);
    assert_eq!(kinds(&lifted_b), ["activate"]);
    assert_eq!(lifted_b[0].node, b);
    assert!(!fx.input.is_pressed());
}

/// A finger drags a slider while another taps a button: the slider keeps
/// its drag, the button activates.
#[test]
fn a_slider_drag_goes_on_while_another_finger_taps() {
    let mut fx = Fx::new("View v { Column col halign=left, valign=top { Slider s width=300, height=40, min=0, max=100, value=0; Button b width=100, height=40 } }");
    let slider: Rect = fx.rect("s");
    let button: Rect = fx.rect("b");
    let y: f32 = slider.y + slider.h / 2.0;
    fx.finger(Phase::Down, slider.x + 10.0, y, 0.0, 1);
    fx.finger(Phase::Move, slider.x + 100.0, y, 0.1, 1);
    let tapped = {
        let mut events = fx.finger(Phase::Down, button.x + 10.0, button.y + 10.0, 0.2, 2);
        events.extend(fx.finger(Phase::Up, button.x + 10.0, button.y + 10.0, 0.3, 2));
        events
    };
    assert_eq!(kinds(&tapped), ["activate"]);
    let moved = fx.finger(Phase::Move, slider.x + 200.0, y, 0.4, 1);
    assert_eq!(kinds(&moved), ["edit"], "the drag goes on after the other finger's tap");
    let lifted = fx.finger(Phase::Up, slider.x + 200.0, y, 0.5, 1);
    assert_eq!(kinds(&lifted), ["change"]);
}

const LIST: &str = "View v { Scroll s width=200, height=200, halign=left, valign=top { Column c { Button a width=200, height=100; Button b width=200, height=100; Button d width=200, height=100; Button e width=200, height=100 } } }";

/// A Scroll that a finger pans is held by that finger: a second finger on
/// a button inside it presses that button and cannot take the Scroll.
#[test]
fn a_panned_scroll_is_not_taken_by_a_second_finger() {
    let mut fx = Fx::new(LIST);
    let (s, b) = (fx.id("s"), fx.id("b"));
    fx.finger(Phase::Down, 50.0, 50.0, 0.0, 1);
    fx.finger(Phase::Move, 50.0, 20.0, 0.02, 1);
    let panned: f32 = fx.rt.scroll[s][1];
    assert!(panned > 0.0, "the first finger pans");
    // Button `b` is at 100 to 200 of the content, so at 100 - panned on screen.
    let on_b: f32 = 150.0 - panned;
    fx.finger(Phase::Down, 150.0, on_b, 0.03, 2);
    assert!(fx.rt.has(b, HELD), "the second finger presses the button under it");
    fx.finger(Phase::Move, 150.0, on_b - 40.0, 0.04, 2);
    assert_eq!(fx.rt.scroll[s][1], panned, "its drag does not move the Scroll the first finger pans");
    fx.finger(Phase::Move, 50.0, 10.0, 0.05, 1);
    assert_eq!(fx.rt.scroll[s][1], panned + 10.0, "the first finger still pans");
}

/// Two lists flicked by two fingers both glide: one glide per Scroll.
#[test]
fn two_scrolls_glide_at_once() {
    let rows = "Button width=150, height=100; Button width=150, height=100; Button width=150, height=100; Button width=150, height=100; Button width=150, height=100; Button width=150, height=100";
    let mut fx = Fx::new(&format!("View v {{ Scroll left width=150, height=200, halign=left, valign=top {{ Column {{ {rows} }} }}; Scroll right width=150, height=200, halign=right, valign=top {{ Column {{ {rows} }} }} }}"));
    let (left, right) = (fx.id("left"), fx.id("right"));
    for (finger, x) in [(1u64, 50.0f32), (2, 350.0)] {
        fx.finger(Phase::Down, x, 150.0, 0.0, finger);
        fx.finger(Phase::Move, x, 120.0, 0.01, finger);
        fx.finger(Phase::Move, x, 80.0, 0.02, finger);
        fx.finger(Phase::Up, x, 60.0, 0.03, finger);
    }
    let before: ([f32; 2], [f32; 2]) = (fx.rt.scroll[left], fx.rt.scroll[right]);
    assert!(fx.tick(0.016), "something glides");
    assert!(fx.rt.scroll[left][1] > before.0[1], "the first list glides on");
    assert!(fx.rt.scroll[right][1] > before.1[1], "and so does the second");
    // A press on one stops that one only.
    fx.finger(Phase::Down, 50.0, 100.0, 0.1, 1);
    let held: f32 = fx.rt.scroll[left][1];
    let other: f32 = fx.rt.scroll[right][1];
    fx.tick(0.016);
    assert_eq!(fx.rt.scroll[left][1], held, "the caught list stands");
    assert!(fx.rt.scroll[right][1] > other, "the other still glides");
}

const PAD: &str = "View v { Layers l { Panel pad width=200, height=200, halign=left, valign=top, margin_left=20, margin_top=30, interactive=true, on:pointer=track, on:hover=over, on:wheel=turned, mouse_buttons=any; Button b width=100, height=40, halign=right, valign=bottom } }";

/// Phase and sample of the first `Pointer` event.
fn pointer_of(events: &EventList) -> (Phase, PointerSample) {
    events.iter().find_map(|e| if let EventKind::Pointer(phase, sample) = e.kind { Some((phase, sample)) } else { None }).unwrap_or_else(|| panic!("no pointer event in {events:?}"))
}

/// Phase and sample of the first `Hover` event.
fn hover_of(events: &EventList) -> (HoverPhase, PointerSample) {
    events.iter().find_map(|e| if let EventKind::Hover(phase, sample) = e.kind { Some((phase, sample)) } else { None }).unwrap_or_else(|| panic!("no hover event in {events:?}"))
}

/// `on:pointer=` hands on everything the host said about the sample, the
/// place in the box's own space, and the move since the last sample.
#[test]
fn a_pointer_sample_carries_what_the_device_said() {
    let mut fx = Fx::new(PAD);
    let pen = Touch { phase: Phase::Down, x: 70.0, y: 90.0, t: 2.5, id: 7, tool: Tool::Pen, buttons: Buttons::PRIMARY.with(Buttons::SECONDARY), pressure: 0.25, tilt: 30.0, tilt_toward: 135.0, mods: Mods::SHIFT, window_px: None };
    let (phase, down) = pointer_of(&fx.sample(pen));
    assert_eq!((phase, down.x, down.y, down.dx, down.dy), (Phase::Down, 50.0, 60.0, 0.0, 0.0), "place in the box's own space");
    assert_eq!((down.finger, down.tool, down.pressure, down.tilt, down.tilt_toward, down.time), (7, Tool::Pen, 0.25, 30.0, 135.0, 2.5));
    assert_eq!((down.x_window, down.y_window, down.started_on_descendant), (70.0, 90.0, false), "the place the host gave, and a touch on the box itself");
    assert!(down.buttons.has(Buttons::SECONDARY) && down.buttons.has(Buttons::PRIMARY) && !down.buttons.has(Buttons::MIDDLE));
    assert_eq!(down.mods, Mods::SHIFT);
    let (phase, moved) = pointer_of(&fx.sample(Touch { phase: Phase::Move, x: 75.0, y: 88.0, t: 2.6, pressure: 0.5, ..pen }));
    assert_eq!((phase, moved.dx, moved.dy, moved.pressure, moved.time), (Phase::Move, 5.0, -2.0, 0.5, 2.6));
    assert_eq!((moved.x_window, moved.y_window), (75.0, 88.0));
    let (phase, lifted) = pointer_of(&fx.sample(Touch { phase: Phase::Up, x: 300.0, y: 500.0, t: 2.7, ..pen }));
    assert_eq!((phase, lifted.x, lifted.y), (Phase::Up, 280.0, 470.0), "the pointer stays with the box wherever it lifts");
}

/// A pixel place whose way into epx and back, at 2.625 pixels an epx,
/// ends a last digit off: (100.33 / 2.625) * 2.625 is 100.33001.
const PX_PLACE: PxPoint = PxPoint { x: 100.33, y: 100.63 };
const PX_PER_EPX: f32 = 2.625;

/// A sample carries its place in the window in device pixels: the
/// numbers the host gave, bit for bit, or the place in epx times the
/// scale the host said when it gave none. One pixel an epx until said.
#[test]
fn a_pointer_sample_carries_its_place_in_pixels() {
    let mut fx = Fx::new(PAD);
    let (_, plain) = pointer_of(&fx.finger(Phase::Down, 70.0, 90.0, 0.0, 1));
    assert_eq!(plain.window_px, PxPoint { x: 70.0, y: 90.0 }, "one pixel an epx until the host says");
    fx.finger(Phase::Up, 70.0, 90.0, 0.1, 1);
    fx.input.set_px_per_epx(PX_PER_EPX);
    let (_, scaled) = pointer_of(&fx.finger(Phase::Down, 70.0, 90.0, 1.0, 1));
    assert_eq!(scaled.window_px, PxPoint { x: 70.0 * PX_PER_EPX, y: 90.0 * PX_PER_EPX }, "no pixel place from the host: epx times the scale");
    fx.finger(Phase::Up, 70.0, 90.0, 1.1, 1);
    // The host's own pixels: handed on, not made again from epx.
    let (x, y) = (PX_PLACE.x / PX_PER_EPX, PX_PLACE.y / PX_PER_EPX);
    assert_ne!(PxPoint { x: x * PX_PER_EPX, y: y * PX_PER_EPX }, PX_PLACE, "the test's place must not survive the way into epx and back");
    let given = Touch { phase: Phase::Down, x, y, t: 2.0, id: 1, window_px: Some(PX_PLACE), ..Touch::PLAIN };
    let (_, down) = pointer_of(&fx.sample(given));
    assert_eq!(down.window_px, PX_PLACE, "bit for bit");
    assert_eq!((down.x_window, down.y_window), (x, y), "epx as before");
    let moved_to = PxPoint { x: 101.13, y: 101.23 };
    let (_, moved) = pointer_of(&fx.sample(Touch { phase: Phase::Move, x: moved_to.x / PX_PER_EPX, y: moved_to.y / PX_PER_EPX, t: 2.1, window_px: Some(moved_to), ..given }));
    assert_eq!(moved.window_px, moved_to);
    let (_, lifted) = pointer_of(&fx.sample(Touch { phase: Phase::Up, t: 2.2, window_px: None, ..given }));
    assert_eq!(lifted.window_px, PxPoint { x: x * PX_PER_EPX, y: y * PX_PER_EPX }, "a sample with none again: epx times the scale");
    // A mouse that presses nothing.
    let (_, over) = hover_of(&fx.hover(70.0, 90.0));
    assert_eq!(over.window_px, PxPoint { x: 70.0 * PX_PER_EPX, y: 90.0 * PX_PER_EPX });
    let f = fx.lay();
    let (_, over_given) = hover_of(&fx.input.hover_sample(&fx.page, &mut fx.rt, f.frame(), Touch { window_px: Some(PX_PLACE), ..Touch::mouse(Phase::Move, x, y, 3.0, Buttons::NONE) }));
    assert_eq!(over_given.window_px, PX_PLACE);
}

/// A second finger on an `on:pointer=` box that is held does nothing.
#[test]
fn a_second_finger_on_a_held_pointer_box_does_nothing() {
    let mut fx = Fx::new(PAD);
    assert_eq!(kinds(&fx.finger(Phase::Down, 70.0, 90.0, 0.0, 1)), ["pointer:Down"]);
    assert!(fx.finger(Phase::Down, 100.0, 100.0, 0.1, 2).is_empty());
    assert!(fx.finger(Phase::Move, 110.0, 100.0, 0.2, 2).is_empty());
    assert!(fx.finger(Phase::Up, 110.0, 100.0, 0.3, 2).is_empty());
    assert_eq!(kinds(&fx.finger(Phase::Move, 80.0, 90.0, 0.4, 1)), ["pointer:Move"]);
    assert_eq!(kinds(&fx.finger(Phase::Up, 80.0, 90.0, 0.5, 1)), ["pointer:Up"]);
}

/// The build's error codes for `src`.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|d| d.code.to_string()).collect()
}

/// A box with `on:pointer_multi=`, a Button inside it, and a Button
/// beside it.
const GROUND: &str = "View v { Layers l { Panel ground width=300, height=300, halign=left, valign=top, margin_left=20, margin_top=30, interactive=true, on:pointer_multi=fingers { Button inside width=80, height=40, halign=right, valign=bottom }; Button b width=100, height=40, halign=right, valign=bottom } }";

/// A box with `on:pointer_multi=` takes every finger that lands on it:
/// each has a press of its own, and its samples carry its id and its
/// place in the box. One finger's lift leaves the other's press alone.
#[test]
fn every_finger_on_a_pointer_multi_box_has_a_press_of_its_own() {
    let mut fx = Fx::new(GROUND);
    let (phase, first) = pointer_of(&fx.finger(Phase::Down, 70.0, 90.0, 0.0, 1));
    assert_eq!((phase, first.finger, first.x, first.y), (Phase::Down, 1, 50.0, 60.0));
    let (phase, second) = pointer_of(&fx.finger(Phase::Down, 120.0, 130.0, 0.1, 2));
    assert_eq!((phase, second.finger, second.x, second.y), (Phase::Down, 2, 100.0, 100.0), "the second finger has a press of its own");
    let (phase, moved) = pointer_of(&fx.finger(Phase::Move, 130.0, 135.0, 0.2, 2));
    assert_eq!((phase, moved.finger, moved.dx, moved.dy), (Phase::Move, 2, 10.0, 5.0), "a move is since that finger's own last sample");
    let (phase, moved) = pointer_of(&fx.finger(Phase::Move, 60.0, 90.0, 0.3, 1));
    assert_eq!((phase, moved.finger, moved.dx, moved.dy), (Phase::Move, 1, -10.0, 0.0));
    let (phase, lifted) = pointer_of(&fx.finger(Phase::Up, 60.0, 90.0, 0.4, 1));
    assert_eq!((phase, lifted.finger), (Phase::Up, 1));
    let (phase, moved) = pointer_of(&fx.finger(Phase::Move, 140.0, 135.0, 0.5, 2));
    assert_eq!((phase, moved.finger), (Phase::Move, 2), "the first finger's lift left the second one's press");
    // A third finger lands while the second is down.
    let (phase, third) = pointer_of(&fx.finger(Phase::Down, 30.0, 40.0, 0.6, 3));
    assert_eq!((phase, third.finger), (Phase::Down, 3));
    assert_eq!(kinds(&fx.finger(Phase::Up, 140.0, 135.0, 0.7, 2)), ["pointer:Up"]);
    assert_eq!(kinds(&fx.finger(Phase::Up, 30.0, 40.0, 0.8, 3)), ["pointer:Up"]);
    assert!(!fx.input.is_pressed());
}

/// One finger on a control inside a box with `on:pointer_multi=` is the
/// control's: the box gets nothing.
#[test]
fn one_finger_on_a_control_inside_a_pointer_multi_box_is_the_control_s() {
    let mut fx = Fx::new(GROUND);
    let inside: NodeId = fx.id("inside");
    let button: Rect = fx.rect("inside");
    assert!(fx.finger(Phase::Down, button.x + 10.0, button.y + 10.0, 0.0, 1).is_empty());
    assert!(fx.rt.has(inside, HELD));
    assert_eq!(kinds(&fx.finger(Phase::Up, button.x + 10.0, button.y + 10.0, 0.1, 1)), ["activate"]);
}

/// A finger is down on the box; a second one touches a control inside
/// it. The box gets the second finger too, marked as started on a node
/// inside, and the control gets nothing.
#[test]
fn a_second_finger_on_a_control_inside_a_pointer_multi_box_goes_to_the_box() {
    let mut fx = Fx::new(GROUND);
    let (ground, inside) = (fx.id("ground"), fx.id("inside"));
    let button: Rect = fx.rect("inside");
    assert_eq!(kinds(&fx.finger(Phase::Down, 70.0, 90.0, 0.0, 1)), ["pointer:Down"]);
    let second = fx.finger(Phase::Down, button.x + 10.0, button.y + 10.0, 0.1, 2);
    assert_eq!(kinds(&second), ["pointer:Down"]);
    assert_eq!(second[0].node, ground);
    let (_, down) = pointer_of(&second);
    assert_eq!((down.finger, down.started_on_descendant), (2, true));
    assert_eq!((down.x, down.y, down.x_window, down.y_window), (button.x + 10.0 - 20.0, button.y + 10.0 - 30.0, button.x + 10.0, button.y + 10.0), "its place in the box, and in the window");
    assert!(!fx.rt.has(inside, HELD), "the button was never pressed");
    let (phase, moved) = pointer_of(&fx.finger(Phase::Move, button.x + 20.0, button.y + 10.0, 0.2, 2));
    assert_eq!((phase, moved.started_on_descendant, moved.dx), (Phase::Move, true, 10.0), "every sample of that finger says where it started");
    let lifted = fx.finger(Phase::Up, button.x + 20.0, button.y + 10.0, 0.3, 2);
    assert_eq!(kinds(&lifted), ["pointer:Up"], "no activate");
    assert!(pointer_of(&lifted).1.started_on_descendant);
    let (_, first) = pointer_of(&fx.finger(Phase::Up, 70.0, 90.0, 0.4, 1));
    assert!(!first.started_on_descendant, "the first finger touched the box itself");
    assert!(!fx.input.is_pressed());
}

/// A control beside a box with `on:pointer_multi=` keeps its finger,
/// whichever finger came first: the rule is for what is inside the box.
#[test]
fn a_control_beside_a_pointer_multi_box_keeps_its_finger() {
    let mut fx = Fx::new(GROUND);
    let b: NodeId = fx.id("b");
    let button: Rect = fx.rect("b");
    assert_eq!(kinds(&fx.finger(Phase::Down, 70.0, 90.0, 0.0, 1)), ["pointer:Down"]);
    assert!(fx.finger(Phase::Down, button.x + 10.0, button.y + 10.0, 0.1, 2).is_empty());
    assert!(fx.rt.has(b, HELD));
    assert_eq!(kinds(&fx.finger(Phase::Up, button.x + 10.0, button.y + 10.0, 0.2, 2)), ["activate"]);
    assert_eq!(kinds(&fx.finger(Phase::Up, 70.0, 90.0, 0.3, 1)), ["pointer:Up"]);
    // The button first, then the box.
    fx.finger(Phase::Down, button.x + 10.0, button.y + 10.0, 1.0, 1);
    let on_box = fx.finger(Phase::Down, 70.0, 90.0, 1.1, 2);
    assert_eq!(kinds(&on_box), ["pointer:Down"], "one finger for the box: {on_box:?}");
    assert!(fx.rt.has(b, HELD), "the button beside the box is still pressed");
    assert_eq!(kinds(&fx.finger(Phase::Up, button.x + 10.0, button.y + 10.0, 1.2, 1)), ["activate"]);
}

/// A box with `on:pointer_multi=` and three controls inside it: a Button
/// with `on:press=` and `on:release=`, a Slider, and a box with
/// `on:pointer=`.
const HANDLES: &str = "View v { Panel ground width=300, height=300, halign=left, valign=top, margin_left=20, margin_top=30, interactive=true, on:pointer_multi=fingers { Button inside width=80, height=40, halign=right, valign=bottom, on:press=pressed, on:release=let_go; Slider s width=200, height=40, halign=left, valign=top, min=0, max=100, value=20; Panel thumb width=40, height=40, halign=left, valign=bottom, interactive=true, on:pointer=thumb_touch } }";

/// The `Down` a `on:pointer_multi=` box gets for a finger that was on a
/// control inside it carries the pixel place of that finger's last
/// sample: the host's numbers when it gave them, else epx times the
/// scale.
#[test]
fn a_finger_handed_to_the_box_keeps_its_place_in_pixels() {
    let mut fx = Fx::new(HANDLES);
    fx.input.set_px_per_epx(PX_PER_EPX);
    let button: Rect = fx.rect("inside");
    let (bx, by) = (button.x + 10.0, button.y + 10.0);
    // A place in pixels that is not `bx`, `by` times the scale.
    let given = PxPoint { x: bx * PX_PER_EPX + 0.25, y: by * PX_PER_EPX - 0.25 };
    fx.sample(Touch { phase: Phase::Down, x: bx, y: by, t: 0.0, id: 1, window_px: Some(given), ..Touch::PLAIN });
    let second = fx.finger(Phase::Down, 70.0, 90.0, 0.1, 2);
    let EventKind::Pointer(Phase::Down, first_down) = second[1].kind else { panic!("{second:?}") };
    assert_eq!((first_down.finger, first_down.window_px), (1, given), "the pixels of the first finger's last sample");
    let EventKind::Pointer(Phase::Down, second_down) = second[2].kind else { panic!("{second:?}") };
    assert_eq!(second_down.window_px, PxPoint { x: 70.0 * PX_PER_EPX, y: 90.0 * PX_PER_EPX });
    fx.finger(Phase::Up, 70.0, 90.0, 0.2, 2);
    fx.finger(Phase::Up, bx, by, 0.3, 1);
    // A first finger whose host gave no pixels.
    fx.finger(Phase::Down, bx, by, 1.0, 1);
    let second = fx.finger(Phase::Down, 70.0, 90.0, 1.1, 2);
    let EventKind::Pointer(Phase::Down, first_down) = second[1].kind else { panic!("{second:?}") };
    assert_eq!(first_down.window_px, PxPoint { x: bx * PX_PER_EPX, y: by * PX_PER_EPX });
}

/// A finger presses a Button inside the box; a second one touches the
/// box. The Button lets go with its `release` and no `activate`; the box
/// gets a `Down` for the first finger at the place it is now, then the
/// second finger's, and every later sample of both.
#[test]
fn a_second_finger_ends_the_press_of_a_button_inside_the_box() {
    let mut fx = Fx::new(HANDLES);
    let (ground, inside, thumb) = (fx.id("ground"), fx.id("inside"), fx.id("thumb"));
    let button: Rect = fx.rect("inside");
    let (bx, by) = (button.x + 10.0, button.y + 10.0);
    assert_eq!(kinds(&fx.finger(Phase::Down, bx, by, 0.0, 1)), ["press"]);
    assert!(fx.rt.has(inside, HELD));
    let second = fx.finger(Phase::Down, 70.0, 90.0, 0.1, 2);
    assert_eq!(kinds(&second), ["release", "pointer:Down", "pointer:Down"], "{second:?}");
    assert_eq!([second[0].node, second[1].node, second[2].node], [inside, ground, ground]);
    assert!(!fx.rt.has(inside, HELD), "the button let go");
    let EventKind::Pointer(_, first_down) = second[1].kind else { panic!() };
    assert_eq!((first_down.finger, first_down.started_on_descendant, first_down.x, first_down.y, first_down.x_window, first_down.y_window, first_down.time), (1, true, bx - 20.0, by - 30.0, bx, by, 0.1), "the first finger, where it is now, at the second finger's time");
    let EventKind::Pointer(_, second_down) = second[2].kind else { panic!() };
    assert_eq!((second_down.finger, second_down.started_on_descendant, second_down.x, second_down.y), (2, false, 50.0, 60.0));
    let moved = fx.finger(Phase::Move, bx - 30.0, by, 0.2, 1);
    assert_eq!(kinds(&moved), ["pointer:Move"]);
    assert_eq!(moved[0].node, ground, "the first finger is the box's now");
    let (_, sample) = pointer_of(&moved);
    assert_eq!((sample.finger, sample.started_on_descendant, sample.dx, sample.dy), (1, true, -30.0, 0.0), "a move since the place it had when the box got it");
    // A third finger, on the `on:pointer=` box inside: the box's too.
    let third = fx.finger(Phase::Down, fx.rect("thumb").x + 5.0, fx.rect("thumb").y + 5.0, 0.3, 3);
    assert_eq!(kinds(&third), ["pointer:Down"]);
    assert!(third[0].node == ground && third[0].node != thumb && pointer_of(&third).1.started_on_descendant);
    let lifted = fx.finger(Phase::Up, bx, by, 0.4, 1);
    assert_eq!(kinds(&lifted), ["pointer:Up"], "no activate, though it lifted on the button: {lifted:?}");
    assert_eq!(kinds(&fx.finger(Phase::Up, 70.0, 90.0, 0.5, 2)), ["pointer:Up"]);
    assert_eq!(kinds(&fx.finger(Phase::Up, 30.0, 300.0, 0.6, 3)), ["pointer:Up"]);
    assert!(!fx.input.is_pressed());
}

/// A box with `on:pointer=` inside gets `Cancel` for its finger when the
/// second one comes down, on the box or on another control inside it.
#[test]
fn a_second_finger_cancels_an_on_pointer_box_inside() {
    for second_on_control in [false, true] {
        let mut fx = Fx::new(HANDLES);
        let (ground, thumb, inside) = (fx.id("ground"), fx.id("thumb"), fx.id("inside"));
        let (pad, button): (Rect, Rect) = (fx.rect("thumb"), fx.rect("inside"));
        let down = fx.finger(Phase::Down, pad.x + 5.0, pad.y + 6.0, 0.0, 1);
        assert!(kinds(&down) == ["pointer:Down"] && down[0].node == thumb, "one finger on it is its own: {down:?}");
        fx.finger(Phase::Move, pad.x + 15.0, pad.y + 6.0, 0.1, 1);
        let (x, y) = if second_on_control { (button.x + 10.0, button.y + 10.0) } else { (70.0, 90.0) };
        let second = fx.finger(Phase::Down, x, y, 0.2, 2);
        assert_eq!(kinds(&second), ["pointer:Cancel", "pointer:Down", "pointer:Down"], "{second:?}");
        assert_eq!([second[0].node, second[1].node, second[2].node], [thumb, ground, ground]);
        let EventKind::Pointer(_, cancel) = second[0].kind else { panic!() };
        assert_eq!((cancel.finger, cancel.x, cancel.y, cancel.dx, cancel.dy), (1, 15.0, 6.0, 0.0, 0.0), "at the place the finger had");
        let EventKind::Pointer(_, new_down) = second[2].kind else { panic!() };
        assert_eq!(new_down.started_on_descendant, second_on_control);
        assert!(!fx.rt.has(inside, HELD));
        let moved = fx.finger(Phase::Move, pad.x + 25.0, pad.y + 6.0, 0.3, 1);
        assert!(kinds(&moved) == ["pointer:Move"] && moved[0].node == ground, "{moved:?}");
    }
}

/// A Slider inside goes back to the value the finger found, and reports
/// no change.
#[test]
fn a_second_finger_puts_a_slider_inside_back_where_the_finger_found_it() {
    let mut fx = Fx::new(HANDLES);
    let s: NodeId = fx.id("s");
    let slider: Rect = fx.rect("s");
    let value = |fx: &Fx| resolve(&fx.page, &fx.rt).num(&fx.page, s, gogo_ui::page::PropKey::Value).unwrap();
    let y: f32 = slider.y + 20.0;
    fx.finger(Phase::Down, slider.x + 40.0, y, 0.0, 1);
    fx.finger(Phase::Move, slider.x + 150.0, y, 0.1, 1);
    assert!(value(&fx) > 60.0, "the drag moved it: {}", value(&fx));
    let second = fx.finger(Phase::Down, 70.0, 200.0, 0.2, 2);
    assert_eq!(kinds(&second), ["pointer:Down", "pointer:Down"], "no change and no edit: {second:?}");
    assert_eq!(value(&fx), 20.0, "back where the finger found it");
    assert!(!fx.rt.has(s, HELD));
    assert_eq!(kinds(&fx.finger(Phase::Up, slider.x + 150.0, y, 0.3, 1)), ["pointer:Up"], "its lift is the box's: no change");
}

/// The mouse's press on a control inside moves to the box like a
/// finger's, and its samples still say they are the mouse's.
#[test]
fn a_finger_beside_the_mouse_gives_the_box_the_mouse_s_press() {
    let mut fx = Fx::new(HANDLES);
    let (ground, thumb) = (fx.id("ground"), fx.id("thumb"));
    let pad: Rect = fx.rect("thumb");
    fx.mouse(Phase::Down, pad.x + 5.0, pad.y + 5.0, 0.0, Buttons::PRIMARY);
    let second = fx.finger(Phase::Down, 70.0, 90.0, 0.1, 2);
    assert_eq!(kinds(&second), ["pointer:Cancel", "pointer:Down", "pointer:Down"]);
    let EventKind::Pointer(_, cancel) = second[0].kind else { panic!() };
    let EventKind::Pointer(_, moved_down) = second[1].kind else { panic!() };
    assert_eq!((second[0].node, cancel.finger, cancel.tool), (thumb, MOUSE_ID, Tool::Mouse));
    assert_eq!((second[1].node, moved_down.finger, moved_down.tool, moved_down.started_on_descendant), (ground, MOUSE_ID, Tool::Mouse, true));
}

/// A box with `on:pointer_multi=` inside another one, and a Button in
/// the inner box.
const NESTED: &str = "View v { Panel outer width=300, height=300, halign=left, valign=top, interactive=true, on:pointer_multi=outer_touch { Panel inner width=100, height=100, halign=left, valign=top, interactive=true, on:pointer_multi=inner_touch { Button deep width=40, height=40, halign=left, valign=top } } }";

/// With one such box inside another, the innermost box that has both
/// fingers gets them.
#[test]
fn the_innermost_pointer_multi_box_with_both_fingers_gets_them() {
    // Both in the inner box: the inner box, and the outer one gets nothing.
    let mut fx = Fx::new(NESTED);
    let (outer, inner, deep) = (fx.id("outer"), fx.id("inner"), fx.id("deep"));
    fx.finger(Phase::Down, 80.0, 80.0, 0.0, 1);
    let second = fx.finger(Phase::Down, 10.0, 10.0, 0.1, 2);
    assert!(kinds(&second) == ["pointer:Down"] && second[0].node == inner && pointer_of(&second).1.started_on_descendant, "{second:?}");
    assert!(!fx.rt.has(deep, HELD));
    // One on the outer box, one on the Button in the inner box: the outer box.
    let mut fx = Fx::new(NESTED);
    fx.finger(Phase::Down, 200.0, 200.0, 0.0, 1);
    let second = fx.finger(Phase::Down, 10.0, 10.0, 0.1, 2);
    assert!(kinds(&second) == ["pointer:Down"] && second[0].node == outer && pointer_of(&second).1.started_on_descendant, "{second:?}");
    // One on the inner box, then one on the outer box: the outer box gets
    // both, and the inner box hears its finger was cancelled.
    let mut fx = Fx::new(NESTED);
    fx.finger(Phase::Down, 80.0, 80.0, 0.0, 1);
    let second = fx.finger(Phase::Down, 200.0, 200.0, 0.1, 2);
    assert_eq!(kinds(&second), ["pointer:Cancel", "pointer:Down", "pointer:Down"]);
    assert_eq!([second[0].node, second[1].node, second[2].node], [inner, outer, outer]);
}

/// A disabled box gets no finger by the rule: the control inside keeps
/// the press it has.
#[test]
fn a_disabled_pointer_multi_box_gets_no_finger_from_inside() {
    let mut fx = Fx::new(NESTED);
    let (outer, inner) = (fx.id("outer"), fx.id("inner"));
    fx.finger(Phase::Down, 80.0, 80.0, 0.0, 1);
    fx.rt.set_state(outer, DISABLED, true);
    let second = fx.finger(Phase::Down, 200.0, 200.0, 0.1, 2);
    assert!(second.is_empty(), "{second:?}");
    fx.rt.set_state(outer, DISABLED, false);
    let moved = fx.finger(Phase::Move, 85.0, 80.0, 0.2, 1);
    assert!(kinds(&moved) == ["pointer:Move"] && moved[0].node == inner, "the inner box still has its finger: {moved:?}");
}

const SLIDER_PHONE: &str = "widget SliderPhone $value=3, $min=0, $max=10, $step=0 {\n    behavior slider by $value in $min..$max, step=$step, key_unit=5%\n    state_builtin hovered, focused, disabled, held\n    signal drag_started, drag_ended\n    Layers width=fill, height=60, on:press=emit(drag_started), on:release=emit(drag_ended) {\n        slot track height=11, valign=bottom, margin_left=18, margin_right=18, margin_bottom=16 {\n            Rectangle width=fill, height=fill, color=#FFFFFF33\n            slot progress automatic=length by $value in $min..$max { Rectangle width=fill, height=fill, color=#1BA1E2FF }\n        }\n    }\n}\n";

/// The page's handlers the drag's edges among `events` name: the `press`
/// and `release` of the instance's root, which raise the widget's
/// signals, wired by the placement.
fn signals(page: &Page, events: &EventList) -> Vec<String> {
    events.iter().filter_map(|e| match (&e.kind, &e.action) { (EventKind::Press | EventKind::Release, Some(gogo_ui::page::Action::Named(id))) => Some(page.str(*id).to_string()), _ => None }).collect()
}

/// A control with a `behavior` inside the box: its drag ends with its
/// `drag_ended`, once, and its value goes back.
#[test]
fn a_second_finger_ends_a_behavior_s_drag_inside_the_box_once() {
    let mut fx = Fx::new(&format!("{SLIDER_PHONE}View v {{ Panel ground width=400, height=600, halign=left, valign=top, interactive=true, on:pointer_multi=fingers {{ SliderPhone s value=2, valign=top, on:drag_started=drag_started, on:drag_ended=drag_ended }} }}"));
    let s: NodeId = fx.id("s");
    let value = |fx: &Fx| resolve(&fx.page, &fx.rt).num(&fx.page, s, gogo_ui::page::PropKey::Value).unwrap();
    let down = fx.finger(Phase::Down, 200.0, 30.0, 0.0, 1);
    assert_eq!(signals(&fx.page, &down), ["drag_started"]);
    assert_eq!(value(&fx), 5.0);
    let second = fx.finger(Phase::Down, 200.0, 400.0, 0.1, 2);
    assert_eq!(signals(&fx.page, &second), ["drag_ended"], "{second:?}");
    assert_eq!(kinds(&second), ["release", "pointer:Down", "pointer:Down"], "the drag ends with the root's release");
    fx.tick(0.016);
    assert_eq!(value(&fx), 2.0, "back where the finger found it");
}

/// A finger pans a Scroll inside the box, having started on a control
/// with a `behavior` in it (the Scroll took the drag, and the control's
/// drag ended then). A second finger: the pan stops, the box gets both
/// fingers, and the control's drag does not end a second time.
#[test]
fn a_second_finger_stops_a_pan_inside_the_box() {
    let rows = "Button width=400, height=100; Button width=400, height=100; Button width=400, height=100";
    let mut fx = Fx::new(&format!("{SLIDER_PHONE}View v {{ Panel ground width=400, height=600, halign=left, valign=top, interactive=true, on:pointer_multi=fingers {{ Scroll list width=400, height=200, halign=left, valign=top {{ Column c {{ SliderPhone s value=2, on:drag_started=drag_started, on:drag_ended=drag_ended; {rows} }} }} }} }}"));
    let (ground, list) = (fx.id("ground"), fx.id("list"));
    fx.finger(Phase::Down, 200.0, 30.0, 0.0, 1);
    let taken = fx.finger(Phase::Move, 200.0, 0.0, 0.05, 1);
    assert_eq!(signals(&fx.page, &taken), ["drag_ended"], "the Scroll took the drag: {taken:?}");
    fx.finger(Phase::Move, 200.0, -20.0, 0.1, 1);
    let panned: f32 = fx.rt.scroll[list][1];
    assert!(panned > 0.0, "the finger pans the Scroll");
    let second = fx.finger(Phase::Down, 200.0, 400.0, 0.2, 2);
    assert_eq!(kinds(&second), ["pointer:Down", "pointer:Down"], "no second end of the control's drag: {second:?}");
    let moved = fx.finger(Phase::Move, 200.0, -60.0, 0.3, 1);
    assert!(kinds(&moved) == ["pointer:Move"] && moved[0].node == ground);
    assert_eq!(fx.rt.scroll[list][1], panned, "the pan stopped");
    fx.finger(Phase::Up, 200.0, -60.0, 0.4, 1);
    assert!(!fx.tick(0.016) && fx.rt.scroll[list][1] == panned, "and its lift starts no glide");
}

/// The mouse on a box with `on:pointer_multi=` is one pointer, as on
/// any box.
#[test]
fn the_mouse_on_a_pointer_multi_box_is_one_pointer() {
    let mut fx = Fx::new(GROUND);
    let (phase, down) = pointer_of(&fx.mouse(Phase::Down, 70.0, 90.0, 0.0, Buttons::PRIMARY));
    assert_eq!((phase, down.finger, down.tool), (Phase::Down, MOUSE_ID, Tool::Mouse));
    let (phase, both) = pointer_of(&fx.mouse(Phase::Down, 72.0, 90.0, 0.1, Buttons::PRIMARY.with(Buttons::MIDDLE)));
    assert_eq!((phase, both.finger), (Phase::Move, MOUSE_ID), "a second button is a move of the same press");
    assert_eq!(kinds(&fx.mouse(Phase::Up, 72.0, 90.0, 0.2, Buttons::NONE)), ["pointer:Up"]);
}

/// `on:pointer_multi=` is a pointer wire like `on:pointer=`: it needs
/// `interactive=true` (G0073) and goes on a passive box (G0072). A node
/// writes one of the two wires (G0086).
#[test]
fn pointer_multi_is_checked_like_pointer_and_one_node_writes_one_of_them() {
    assert!(codes("View v { Layers l interactive=true, on:pointer_multi=x }").is_empty());
    assert_eq!(codes("View v { Layers l on:pointer_multi=x }"), ["G0073"]);
    assert!(codes("View v { Button b on:pointer_multi=x }").contains(&"G0072".to_string()));
    assert_eq!(codes("View v { Layers l interactive=true, on:pointer=x, on:pointer_multi=y }"), ["G0086"]);
    assert!(codes("View v { Layers l interactive=true, on:pointer=x; Layers m interactive=true, on:pointer_multi=y }").is_empty(), "two nodes, one wire each");
    let both = compile("View v { Layers l interactive=true, on:pointer=x, on:pointer_multi=y }", &|_| None);
    assert!(both.diags[0].message.contains("write one of them"), "{}", both.diags[0].message);
}

/// The mouse is one pointer with a set of buttons: its press starts with
/// the first button and ends with the last; a button in between is a move
/// with another set. A button other than the primary one presses only an
/// `on:pointer=` box.
#[test]
fn a_mouse_is_one_pointer_with_buttons() {
    let mut fx = Fx::new(PAD);
    let b = fx.id("b");
    let button: Rect = fx.rect("b");
    // Middle button on a Button: nothing.
    assert!(fx.mouse(Phase::Down, button.x + 10.0, button.y + 10.0, 0.0, Buttons::MIDDLE).is_empty());
    assert!(!fx.rt.has(b, HELD) && !fx.input.is_pressed(), "a Button reacts to the primary button alone");
    assert!(fx.mouse(Phase::Up, button.x + 10.0, button.y + 10.0, 0.1, Buttons::NONE).is_empty());
    // Middle button on the pad: its press starts.
    let (phase, down) = pointer_of(&fx.mouse(Phase::Down, 70.0, 90.0, 1.0, Buttons::MIDDLE));
    assert_eq!((phase, down.finger, down.tool), (Phase::Down, MOUSE_ID, Tool::Mouse));
    assert!(down.buttons.has(Buttons::MIDDLE) && !down.buttons.has(Buttons::PRIMARY));
    // The left button goes down too: a move with both, not a second press.
    let (phase, both) = pointer_of(&fx.mouse(Phase::Down, 72.0, 90.0, 1.1, Buttons::MIDDLE.with(Buttons::PRIMARY)));
    assert_eq!(phase, Phase::Move, "a second button is a move of the same press");
    assert!(both.buttons.has(Buttons::MIDDLE.with(Buttons::PRIMARY)));
    let (_, one) = pointer_of(&fx.mouse(Phase::Move, 74.0, 90.0, 1.2, Buttons::PRIMARY));
    assert!(!one.buttons.has(Buttons::MIDDLE) && one.buttons.has(Buttons::PRIMARY), "the middle button lifted");
    assert_eq!(kinds(&fx.mouse(Phase::Up, 74.0, 90.0, 1.3, Buttons::NONE)), ["pointer:Up"]);
    assert!(!fx.input.is_pressed());
}

/// An `on:pointer=` box hears the mouse's primary button alone, as a
/// control does, unless it says `mouse_buttons=any`. A press of another
/// button is dropped whole: its moves and its lift reach no code either.
#[test]
fn a_pointer_box_hears_other_buttons_only_when_it_says_so() {
    let plain: String = PAD.replace(", mouse_buttons=any", "");
    for buttons in [Buttons::MIDDLE, Buttons::SECONDARY] {
        let mut fx = Fx::new(&plain);
        assert!(fx.mouse(Phase::Down, 70.0, 90.0, 0.0, buttons).is_empty(), "{buttons:?} presses nothing");
        assert!(fx.mouse(Phase::Move, 75.0, 90.0, 0.1, buttons).is_empty(), "its move reaches no code");
        assert!(fx.mouse(Phase::Up, 75.0, 90.0, 0.2, Buttons::NONE).is_empty(), "nor its lift");
        assert!(!fx.input.is_pressed());
        // The primary button still reaches the box.
        let (phase, _) = pointer_of(&fx.mouse(Phase::Down, 70.0, 90.0, 1.0, Buttons::PRIMARY));
        assert_eq!(phase, Phase::Down);
    }
    let mut fx = Fx::new(PAD);
    let (phase, down) = pointer_of(&fx.mouse(Phase::Down, 70.0, 90.0, 0.0, Buttons::SECONDARY));
    assert!(phase == Phase::Down && down.buttons.has(Buttons::SECONDARY), "`mouse_buttons=any` hears the right button");
}

/// `mouse_buttons=` takes `primary` or `any`, and only beside a pointer
/// wire: anywhere else nothing would hear the buttons it lets in (G0088).
#[test]
fn mouse_buttons_goes_beside_a_pointer_wire() {
    assert!(codes("View v { Layers l interactive=true, on:pointer=x, mouse_buttons=any }").is_empty());
    assert!(codes("View v { Layers l interactive=true, on:pointer_multi=x, mouse_buttons=primary }").is_empty());
    assert_eq!(codes("View v { Layers l interactive=true, mouse_buttons=any }"), ["G0088"]);
    assert_eq!(codes("View v { Button b mouse_buttons=any }"), ["G0088"]);
    assert!(codes("View v { Layers l interactive=true, on:pointer=x, mouse_buttons=all }").contains(&"G0057".to_string()), "a closed set of words");
}

/// `on:hover=` hears the mouse over its box with no button down, with the
/// move since the last sample, and `Leave` when the mouse is over another
/// box or gone. A press freezes it. A box without the word hears nothing.
#[test]
fn hover_reaches_the_box_that_asks_for_it() {
    let mut fx = Fx::new(PAD);
    let pad = fx.id("pad");
    let button: Rect = fx.rect("b");
    let (phase, first) = hover_of(&fx.hover(70.0, 90.0));
    assert_eq!((phase, first.x, first.y, first.dx, first.dy), (HoverPhase::Over, 50.0, 60.0, 0.0, 0.0));
    assert!(first.buttons.is_none() && fx.rt.has(pad, HOVERED));
    let (_, second) = hover_of(&fx.hover(73.0, 95.0));
    assert_eq!((second.dx, second.dy), (3.0, 5.0));
    // A press freezes hover: the moves are the press's.
    fx.mouse(Phase::Down, 73.0, 95.0, 0.2, Buttons::PRIMARY);
    assert!(fx.hover(80.0, 95.0).is_empty(), "no hover while a pointer presses");
    fx.mouse(Phase::Up, 73.0, 95.0, 0.4, Buttons::NONE);
    // Over the Button: the pad hears that the mouse left, the Button hears nothing.
    let over_button = fx.hover(button.x + 10.0, button.y + 10.0);
    assert_eq!(kinds(&over_button), ["hover:Left"]);
    assert_eq!(over_button[0].node, pad);
    assert!(fx.hover(button.x + 12.0, button.y + 10.0).is_empty(), "a box without the word hears nothing");
    // Back over the pad, then off the window.
    assert_eq!(kinds(&fx.hover(70.0, 90.0)), ["hover:Over"]);
    let gone = fx.unhover();
    assert_eq!(kinds(&gone), ["hover:Left"]);
    assert!(!fx.rt.has(pad, HOVERED));
    assert!(fx.unhover().is_empty(), "it left once");
}

/// `on:wheel=` hears the wheel over its box, with the place, the notches
/// and the keys held. A Slider under the mouse still steps by the wheel.
#[test]
fn the_wheel_reaches_the_box_that_asks_for_it() {
    let mut fx = Fx::new("View v { Column col halign=left, valign=top { Panel pad width=200, height=100, interactive=true, on:wheel=turned { Label text=\"zoom here\" }; Slider s width=200, height=40, min=0, max=10, value=5, step=1; Panel plain width=200, height=100 } }");
    let (pad, s) = (fx.id("pad"), fx.id("s"));
    let f = fx.lay();
    let turned = fx.input.wheel(&fx.page, &mut fx.rt, f.frame(), 30.0, 40.0, -2.0, Mods::CTRL);
    assert_eq!(turned.len(), 1);
    assert_eq!(turned[0].node, pad);
    assert_eq!(turned[0].kind, EventKind::Wheel { x: 30.0, y: 40.0, notches: -2.0, mods: Mods::CTRL });
    let slider: Rect = fx.rect("s");
    let stepped = fx.input.wheel(&fx.page, &mut fx.rt, f.frame(), slider.x + 20.0, slider.y + 20.0, 1.0, Mods::NONE);
    assert_eq!(stepped.len(), 1);
    assert!(stepped[0].node == s && stepped[0].kind == EventKind::Change(Value::VNum(6.0)), "a Slider takes the wheel as before: {stepped:?}");
    let plain: Rect = fx.rect("plain");
    assert!(fx.input.wheel(&fx.page, &mut fx.rt, f.frame(), plain.x + 20.0, plain.y + 20.0, 1.0, Mods::NONE).is_empty(), "a box without the word takes no wheel");
}

/// Two words on one node may name the same handler: the event's kind
/// says which one it was.
#[test]
fn two_words_of_a_box_may_name_one_handler() {
    let mut fx = Fx::new("View v { Panel pad width=200, height=200, halign=left, valign=top, interactive=true, on:pointer=both, on:hover=both }");
    let hovered = fx.hover(50.0, 50.0);
    let pressed = fx.mouse(Phase::Down, 50.0, 50.0, 0.1, Buttons::PRIMARY);
    assert_eq!((kinds(&hovered), kinds(&pressed)), (vec!["hover:Over".to_string()], vec!["pointer:Down".to_string()]));
    assert_eq!(hovered[0].action, pressed[0].action, "one handler for both");
    assert!(hovered[0].action.is_some());
}

/// A finger that lifts while the mouse hovers over another box moves no
/// hover: a finger is not the pointer that hovers.
#[test]
fn a_finger_that_lifts_moves_no_hover() {
    let mut fx = Fx::new(TWO_BUTTONS);
    let (b, c) = (fx.id("b"), fx.id("c"));
    fx.hover(10.0, 10.0);
    assert!(fx.rt.has(b, HOVERED));
    fx.finger(Phase::Down, 390.0, 10.0, 0.1, 1);
    fx.finger(Phase::Up, 390.0, 10.0, 0.2, 1);
    assert!(fx.rt.has(b, HOVERED) && !fx.rt.has(c, HOVERED), "the mouse still hovers where it is");
    // The mouse's own lift does check where it is.
    fx.mouse(Phase::Down, 10.0, 10.0, 0.3, Buttons::PRIMARY);
    fx.mouse(Phase::Up, 390.0, 10.0, 0.4, Buttons::NONE);
    assert!(!fx.rt.has(b, HOVERED) && fx.rt.has(c, HOVERED), "lifted over the other button: hover follows the mouse");
}
