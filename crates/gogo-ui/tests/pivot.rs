//! `pivot=` — the 0..1 box point `scale` and `rotate` transform about
//! (2026-09-02, the Godot 4.7 offset-transforms comparison round). Unset
//! = the center, exactly the old behavior; `0x0` holds the top-left
//! still. One fixed point serves the node's own rect, its subtree's
//! shift, the rotation center AND the hit walk's moved rects — look and
//! touch agree by construction.

use gogo_ui::prop;

use gogo_ui::compile;
use gogo_ui::KeptFrame;
use gogo_ui::draw::{Draw, draw, hit};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{ArrangementId, NodeId, Page};
use gogo_ui::{Epx, PointEpx};

fn fails(src: &str) -> bool {
    gogo_ui::has_errors(&compile(src, &|_| None).diags)
}

/// The plate quad drawn for the node filled `color` (the fixture's way to
/// find one box in the draw list).
fn quad_of(draws: &[Draw], color: Color_Straight_Srgb_4xU8_RGBA) -> RectEpx {
    draws
        .iter()
        .find_map(|d| match d {
            Draw::Quad { rect, color: c, .. } if *c == color => Some(*rect),
            _ => None,
        })
        .expect("the box's quad")
}

/// `pivot=0x0` under `scale=2`: the top-left corner holds still — the
/// box grows right and down, and a child in the corner scales in place.
/// Without a `pivot=`, the same scale spreads about the center (the old
/// behavior, unchanged).
#[test]
fn scale_holds_the_pivot_point_still() {
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top, background=#FF0000FF, pivot=0x0 { Rectangle c 10x10, halign=left, valign=top, color=#00FF00FF } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let p = page.find("p").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::SCALE, 2.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let draws = draw(&page, f.frame());
    assert_eq!(quad_of(&draws, Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])), RectEpx::new(0.0, 0.0, 200.0, 100.0), "the top-left corner held");
    assert_eq!(quad_of(&draws, Color_Straight_Srgb_4xU8_RGBA([0, 255, 0, 255])), RectEpx::new(0.0, 0.0, 20.0, 20.0), "the corner child scales in place");

    // The same page WITHOUT pivot: the center holds (the old law).
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top, background=#FF0000FF }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let p = page.find("p").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::SCALE, 2.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let draws = draw(&page, f.frame());
    assert_eq!(quad_of(&draws, Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])), RectEpx::new(-50.0, -25.0, 200.0, 100.0), "no pivot = about the center");
}

/// `rotate` turns about the pivot: `1x1` puts the rotation center on the
/// bottom-right corner (a door swinging on its hinge).
#[test]
fn rotate_turns_about_the_pivot() {
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top, background=#FF0000FF, pivot=1x1 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let p = page.find("p").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::ROTATE, 30.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let draws = draw(&page, f.frame());
    let (cx, cy) = draws
        .iter()
        .find_map(|d| match d {
            Draw::RotatePush { cx, cy, .. } => Some((*cx, *cy)),
            _ => None,
        })
        .expect("a rotate bracket");
    assert_eq!((cx, cy), (Epx(100.0), Epx(50.0)), "the hinge is the bottom-right corner");
}

/// The finger lands on the pivoted picture: a button scaled 2x about its
/// top-left takes a tap in the grown half the un-pivoted box never
/// covered — `hit` reads the same fixed point the draw walk holds.
#[test]
fn hit_follows_the_pivot() {
    let c = compile("View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top, pivot=0x0 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let b = page.find("b").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(b, prop::SCALE, 2.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    assert_eq!(hit(&page, f.frame(), PointEpx::new(150.0, 75.0), false), Some(b), "the grown half takes the tap");
}

/// The finger lands on the ROTATED picture too: a button turned 90
/// degrees about its center takes a tap in the space its turned box
/// covers and the laid-out box never did — and refuses one inside the
/// laid-out footprint the turned box has left. The renderer applies the
/// innermost rotate bracket per quad; `hit` un-rotates the finger about
/// the same point, so look and touch agree.
#[test]
fn hit_follows_rotation() {
    let c = compile("View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let b = page.find("b").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(b, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    // Turned 90 deg about the center (50, 25): the picture stands tall,
    // x in 25..75, y in -25..75.
    assert_eq!(hit(&page, f.frame(), PointEpx::new(60.0, 65.0), false), Some(b), "inside the turned box, below the laid-out one");
    assert_eq!(hit(&page, f.frame(), PointEpx::new(95.0, 45.0), false), None, "the laid-out corner the turned box left");

    // A pivoted rotation: the hinge is the top-left, the box swings so
    // its former top edge runs DOWN the y axis.
    let c = compile("View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top, pivot=0x0 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let b = page.find("b").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(b, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    assert_eq!(hit(&page, f.frame(), PointEpx::new(-25.0, 50.0), false), Some(b), "swung across the hinge");
    assert_eq!(hit(&page, f.frame(), PointEpx::new(60.0, 25.0), false), None, "the old footprint is empty");
}

/// Screen point where a quarter turn of `turned` (90 degrees about its
/// center) draws the point 9/10 along and half way down `node`'s
/// laid-out rectangle. Panics when that screen point is inside `node`'s
/// laid-out rectangle too: a hit test that forgot the turn would pass.
fn drawn_point_after_quarter_turn(f: &KeptFrame, node: NodeId, turned: NodeId) -> (Epx, Epx) {
    let (own, about): (RectEpx, RectEpx) = (f.frame().rects()[node], f.frame().rects()[turned]);
    let (cx, cy): (Epx, Epx) = (about.x + about.w / 2.0, about.y + about.h / 2.0);
    let (lx, ly): (Epx, Epx) = (own.x + own.w * 0.9, own.y + own.h / 2.0);
    let point: (Epx, Epx) = (cx - (ly - cy), cy + (lx - cx));
    assert!(!own.contains(PointEpx { x: point.0, y: point.1 }), "{point:?} is inside the laid-out {own:?}");
    point
}

/// Button inside a turned Panel takes a tap where the turned picture
/// shows it, and none in the laid-out corner the picture left.
///
/// Needed because renderer turns a node's whole subtree with it: without
/// it, user taps the button they see and nothing happens.
#[test]
fn a_node_inside_a_turned_node_takes_the_tap_where_it_is_drawn() {
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top { Button b text=\"x\", width=100, height=50 } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (p, b): (NodeId, NodeId) = (page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let (x, y): (Epx, Epx) = drawn_point_after_quarter_turn(&f, b, p);
    assert_eq!(hit(&page, f.frame(), PointEpx { x, y }, false), Some(b), "inside the turned picture of the button");
    assert_eq!(hit(&page, f.frame(), PointEpx::new(95.0, 45.0), false), None, "the laid-out corner the turned picture left");
}

/// Button seated under a turned Panel takes a tap where the turned
/// picture shows it. Button is written BEFORE the Panel, so its number
/// is lower than its seat's.
///
/// Needed because a seated node turns with the node it sits in, not with
/// the one that wrote it, and a hit test that goes by node numbers reads
/// the seat's point before working it out: without it, user taps the
/// seated button they see and nothing happens.
#[test]
fn a_node_seated_under_a_turned_node_takes_the_tap_where_it_is_drawn() {
    let c = compile("arrangement moved\nwhen moved { b.seat = socket }\nView v { Button b text=\"x\", width=100, height=50, halign=right, valign=bottom\n Panel p width=100, height=50, halign=left, valign=top { seat socket } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (p, b, socket): (NodeId, NodeId, NodeId) = (page.find("p").unwrap(), page.find("b").unwrap(), page.find("socket").unwrap());
    assert!(b.index() < socket.index(), "the button's number is lower than its seat's");
    let mut rt = Runtime::new(&page);
    rt.go_instant_id(ArrangementId::new(0));
    rt.set_prop(p, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    assert!(f.frame().rects()[p].contains(PointEpx { x: f.frame().rects()[b].x + Epx(1.0), y: f.frame().rects()[b].y + Epx(1.0) }), "the button sits in the Panel: {:?} in {:?}", f.frame().rects()[b], f.frame().rects()[p]);
    let (x, y): (Epx, Epx) = drawn_point_after_quarter_turn(&f, b, p);
    assert_eq!(hit(&page, f.frame(), PointEpx { x, y }, false), Some(b), "inside the turned picture of the seated button");
}

/// The fences: a full 0..1 pair or nothing — a bare number, a half pair
/// or an out-of-box point is refused (G2005), and `pivot` is a look
/// word, not an anim lane.
#[test]
fn pivot_fences() {
    assert!(fails("View v { Panel p pivot=2x0.5 }"), "out of the box");
    assert!(fails("View v { Panel p pivot=0.5 }"), "a bare number");
    assert!(fails("View v { Panel p pivot=0.5x }"), "half a pair");
    assert!(!fails("View v { Panel p pivot=0x1 }"), "corners are legal");
    assert!(fails("anim a { p.pivot to=1, duration=1 }\nView v { Panel p }"), "not an anim lane");
}

/// Feeds finger 1 through `input` on a fresh layout of `page`, one sample
/// per `(phase, x, y)`, and returns the kinds of the events, in order.
fn press_kinds(page: &Page, rt: &mut Runtime, input: &mut gogo_ui::input::Input, samples: &[(gogo_ui::input::Phase, Epx, Epx)]) -> Vec<&'static str> {
    use gogo_ui::input::{EventKind, Touch};
    let mut kinds: Vec<&'static str> = Vec::new();
    for (k, (phase, x, y)) in samples.iter().enumerate() {
        let f = KeptFrame::fresh(page, resolve(page, rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        for e in &input.touch(page, rt, f.frame(), &FixedAdvance, Touch { phase: *phase, at: PointEpx { x: *x, y: *y }, t: k as f64 * 0.05, id: 1, ..Touch::PLAIN }) {
            kinds.push(match e.kind {
                EventKind::Activate => "activate",
                EventKind::Press => "press",
                EventKind::Release => "release",
                _ => "other",
            });
        }
    }
    kinds
}

/// A button inside a box moved by `translate` takes the press where it is
/// drawn, and a lift there fires it; a lift on the place it is laid out
/// at, which it is no longer drawn on, is a slide-off: no tap. A finger
/// that slides off it as drawn lets go, and back on holds it again.
///
/// Needed because the hit test goes by the drawn picture (GPAR50): the
/// lift and the slide-off must agree with it, or a button on a moved box
/// takes the press and never fires (the handles of the paint app's
/// stickers, placed with `translate`).
#[test]
fn a_button_inside_a_moved_box_fires_on_a_lift_where_it_is_drawn() {
    use gogo_ui::input::{Input, Phase};
    use gogo_ui::runtime::HELD;
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top { Button b width=fill, height=fill, on:press=pressed, on:release=let_go } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (p, b): (NodeId, NodeId) = (page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::TRANSLATE_X, Epx(200.0));
    rt.set_prop(p, prop::TRANSLATE_Y, Epx(300.0));
    let mut input = Input::new();
    // Drawn at 200..300 x 300..350; laid out at 0..100 x 0..50.
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(250.0), Epx(325.0)), (Phase::Up, Epx(252.0), Epx(326.0))]), ["press", "activate", "release"], "a tap on the drawn button fires it");
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(250.0), Epx(325.0)), (Phase::Up, Epx(50.0), Epx(25.0))]), ["press", "release"], "a lift where it is laid out, not drawn, fires nothing");
    press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(250.0), Epx(325.0)), (Phase::Move, Epx(50.0), Epx(25.0))]);
    assert!(!rt.has(b, HELD), "slid off it as drawn: let go");
    press_kinds(&page, &mut rt, &mut input, &[(Phase::Move, Epx(260.0), Epx(330.0))]);
    assert!(rt.has(b, HELD), "back on it as drawn: held again");
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Up, Epx(260.0), Epx(330.0))]), ["activate", "release"]);
}

/// A button inside a turned box fires on a lift where the turned picture
/// shows it, outside its laid-out rectangle; a slide to the laid-out
/// corner the turned picture left lets go.
#[test]
fn a_button_inside_a_turned_box_fires_on_a_lift_where_it_is_drawn() {
    use gogo_ui::input::{Input, Phase};
    use gogo_ui::runtime::HELD;
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top { Button b text=\"x\", width=100, height=50 } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (p, b): (NodeId, NodeId) = (page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let (x, y): (Epx, Epx) = drawn_point_after_quarter_turn(&f, b, p);
    let mut input = Input::new();
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, x, y), (Phase::Up, x, y)]), ["activate"], "a tap on the turned picture fires it");
    press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, x, y), (Phase::Move, Epx(95.0), Epx(45.0))]);
    assert!(!rt.has(b, HELD), "the laid-out corner the turned picture left: let go");
    assert!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Up, Epx(95.0), Epx(45.0))]).is_empty(), "and its lift fires nothing");
}

/// A button scaled 2x about its top-left fires on a lift in the grown
/// half the laid-out box never covered.
#[test]
fn a_scaled_button_fires_on_a_lift_in_its_grown_part() {
    use gogo_ui::input::{Input, Phase};
    let c = compile("View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top, pivot=0x0 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let b: NodeId = page.find("b").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(b, prop::SCALE, 2.0);
    let mut input = Input::new();
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(150.0), Epx(75.0)), (Phase::Up, Epx(150.0), Epx(75.0))]), ["activate"]);
}

/// A button in a turned box inside a moved box: the move and the turn
/// both count.
#[test]
fn a_button_in_a_turned_box_inside_a_moved_box_fires_where_it_is_drawn() {
    use gogo_ui::input::{Input, Phase};
    let c = compile("View v { Panel outer width=300, height=300, halign=left, valign=top { Panel p width=100, height=50, halign=left, valign=top { Button b text=\"x\", width=100, height=50 } } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (outer, p, b): (NodeId, NodeId, NodeId) = (page.find("outer").unwrap(), page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(outer, prop::TRANSLATE_X, Epx(150.0));
    rt.set_prop(outer, prop::TRANSLATE_Y, Epx(200.0));
    rt.set_prop(p, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let (x, y): (Epx, Epx) = drawn_point_after_quarter_turn(&f, b, p);
    let (x, y): (Epx, Epx) = (x + Epx(150.0), y + Epx(200.0));
    assert_eq!(hit(&page, f.frame(), PointEpx { x, y }, false), Some(b), "the fixture: the hit test finds the drawn button there");
    let mut input = Input::new();
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, x, y), (Phase::Up, x, y)]), ["activate"]);
}

/// A button turned about its top-left corner (`pivot=0x0`) fires on a
/// lift where the turned picture shows it, across the corner, and not in
/// the laid-out place the turn left.
#[test]
fn a_button_turned_about_its_corner_fires_on_a_lift_where_it_is_drawn() {
    use gogo_ui::input::{Input, Phase};
    let c = compile("View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top, pivot=0x0 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let b: NodeId = page.find("b").unwrap();
    let mut rt = Runtime::new(&page);
    rt.set_prop(b, prop::ROTATE, 90.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    assert_eq!(hit(&page, f.frame(), PointEpx::new(-25.0, 50.0), false), Some(b), "the fixture: turned across the corner");
    let mut input = Input::new();
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(-25.0), Epx(50.0)), (Phase::Up, Epx(-25.0), Epx(50.0))]), ["activate"]);
    assert!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(-25.0), Epx(50.0)), (Phase::Up, Epx(60.0), Epx(25.0))]).is_empty(), "the old footprint is a slide-off");
}

/// A button turned like a door on its left edge (`rotate.y` with
/// `pivot=0x0.5`, here by an anim held at 60 degrees) and grown 1.5x
/// draws narrower: its far part is empty air, and a lift there is a
/// slide-off; a lift on its near half fires it. The growth is about the
/// pivot of the TURNED picture, as the hit test reads it: a lift just
/// past the turned half fires it too.
#[test]
fn a_swung_button_fires_only_on_a_lift_where_it_is_drawn() {
    use gogo_ui::anim::Finish;
    use gogo_ui::input::{EventKind, Input, Phase, Touch};
    use gogo_ui::runtime::resolve_animated;
    let c = compile("anim open {
 b.rotate.y from=60, to=60, duration=10, easing=linear
}
View v { Button b text=\"x\", width=100, height=50, halign=left, valign=top, pivot=0x0.5 }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    let open = page.intern_lookup("open");
    rt.play_id(&page, open, Finish::Nothing);
    rt.tick(&mut page, 0.5);
    let b = page.find("b").unwrap();
    rt.set_prop(b, prop::SCALE, 1.5);
    let f = KeptFrame::fresh(&page, resolve_animated(&page, &mut rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    // Turned to x 0..50, then grown about its left edge: x 0..75.
    assert_eq!(hit(&page, f.frame(), PointEpx::new(55.0, 25.0), false), Some(b), "the fixture: the hit test finds it at 55");
    assert_eq!(hit(&page, f.frame(), PointEpx::new(80.0, 25.0), false), None, "and not at 80");
    let mut input = Input::new();
    let kinds_of = |page: &Page, rt: &mut Runtime, input: &mut Input, samples: &[(Phase, f32, f32)]| -> Vec<bool> {
        let mut activated: Vec<bool> = Vec::new();
        for (k, (phase, x, y)) in samples.iter().enumerate() {
            let f = KeptFrame::fresh(page, resolve_animated(page, rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
            let events = input.touch(page, rt, f.frame(), &FixedAdvance, Touch { phase: *phase, at: PointEpx::new(*x, *y), t: k as f64 * 0.05, id: 1, ..Touch::PLAIN });
            activated.push(events.iter().any(|e| e.kind == EventKind::Activate));
        }
        activated
    };
    assert_eq!(kinds_of(&page, &mut rt, &mut input, &[(Phase::Down, 20.0, 25.0), (Phase::Up, 20.0, 25.0)]), [false, true], "the near half fires it");
    assert_eq!(kinds_of(&page, &mut rt, &mut input, &[(Phase::Down, 20.0, 25.0), (Phase::Up, 80.0, 25.0)]), [false, false], "the far half is air: no tap");
    assert_eq!(kinds_of(&page, &mut rt, &mut input, &[(Phase::Down, 20.0, 25.0), (Phase::Up, 55.0, 25.0)]), [false, true], "past the swung half, inside the growth");
}

/// A button seated under a scaled Panel, with a move of its own: the
/// button has the lower number, so its move comes first and the Panel's
/// scale grows it too (`moved_rects` walks the movers by number, and the
/// hit test reads that). The lift agrees with the hit test.
#[test]
fn a_seated_button_with_a_move_under_a_scaled_box_fires_where_the_hit_test_finds_it() {
    use gogo_ui::input::{Input, Phase};
    let c = compile("arrangement moved
when moved { b.seat = socket }
View v { Button b text=\"x\", width=100, height=50, halign=right, valign=bottom
 Panel p width=100, height=50, halign=left, valign=top, pivot=0x0 { seat socket } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (p, b): (NodeId, NodeId) = (page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.go_instant_id(ArrangementId::new(0));
    rt.set_prop(p, prop::SCALE, 2.0);
    rt.set_prop(b, prop::TRANSLATE_X, Epx(40.0));
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    // By number: the move, then the scale: drawn at x 80..280.
    assert_eq!(hit(&page, f.frame(), PointEpx::new(250.0, 50.0), false), Some(b), "the fixture: the hit test finds it at 250");
    assert_eq!(hit(&page, f.frame(), PointEpx::new(60.0, 50.0), false), None, "and not at 60");
    let mut input = Input::new();
    assert_eq!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(100.0), Epx(50.0)), (Phase::Up, Epx(250.0), Epx(50.0))]), ["activate"]);
    assert!(press_kinds(&page, &mut rt, &mut input, &[(Phase::Down, Epx(100.0), Epx(50.0)), (Phase::Up, Epx(60.0), Epx(50.0))]).is_empty(), "a lift at 60 is a slide-off");
}

/// A clip inside a turned box takes touches where it is drawn: inside
/// the turned rectangle, and nowhere outside it.
///
/// Needed because the renderer turns such a clip with its box: a check
/// against the rectangle before the turn would take a tap on a corner
/// that shows nothing, and refuse one on a part that shows.
#[test]
fn a_clip_inside_a_turned_box_takes_touches_where_it_is_drawn() {
    let c = compile("View v { Panel card width=200, height=200, halign=center, valign=center, clip_contents=true { Rectangle ink width=400, height=400, interactive=true } }", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    let (card, ink): (NodeId, NodeId) = (page.find("card").unwrap(), page.find("ink").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(card, prop::ROTATE, 45.0);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    assert_eq!(f.frame().rects()[card], RectEpx::new(100.0, 100.0, 200.0, 200.0), "the fixture: the card in the middle");
    // The card turned by 45 degrees about (200, 200) is a diamond whose
    // tips are 141 from the center.
    assert_eq!(hit(&page, f.frame(), PointEpx::new(200.0, 330.0), false), Some(ink), "under the diamond's lower tip: outside the card's rectangle before the turn, inside the turned one");
    assert_ne!(hit(&page, f.frame(), PointEpx::new(295.0, 295.0), false), Some(ink), "a corner of the rectangle before the turn: the turned card does not reach it");
    // Not turned, the same two points the other way round.
    let rt = Runtime::new(&page);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    assert_ne!(hit(&page, f.frame(), PointEpx::new(200.0, 330.0), false), Some(ink));
    assert_eq!(hit(&page, f.frame(), PointEpx::new(295.0, 295.0), false), Some(ink));
}
