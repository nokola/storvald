//! `outline_thickness=` with `outline_color=`: a line just inside a box's
//! edge, drawn over what is in the box, that takes no room.

use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::prop;
use gogo_ui::runtime::{HOVERED, Runtime};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
const RING: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0xFF]);

/// A compiled page with its runtime, drawn in a 400x800 view.
struct Fx {
    page: Page,
    rt: Runtime,
    rects: Vec<RectEpx>,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let page = c.page;
        let rt = Runtime::new(&page);
        let mut fx = Fx { page, rt, rects: Vec::new(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node named {name}"))
    }

    /// One frame of the page, as a host draws it.
    fn frame(&mut self) {
        self.rt.frame_retained(&mut self.page, VIEW, &FixedAdvance, &mut self.rects, &mut self.draws, None);
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.rects[self.node(name).index()]
    }

    /// Where in the frame's list each line of the ring's color is, with
    /// its box and its thickness.
    fn rings(&self) -> Vec<(usize, RectEpx, Epx)> {
        self.draws.iter().enumerate().filter_map(|(at, d)| match d { Draw::Quad { rect, border, border_color, .. } | Draw::QuadCorners { rect, border, border_color, .. } if *border_color == RING => Some((at, *rect, *border)), _ => None }).collect()
    }
}

/// A tile with a red box that fills it, written with and without a line.
fn tile(line: &str) -> String {
    format!("View v {{ Panel tile 100x60, halign=left, valign=top, background=#202020{line} {{ Rectangle fill color=#FF0000 }} }}")
}

/// The line is the box's own size, as thick as written, and is drawn
/// after what is in the box. What is in the box keeps the place it has
/// with no line.
///
/// Red when the line is drawn under the box's content, or takes room as
/// a border does.
#[test]
fn an_outline_is_drawn_over_the_content_and_takes_no_room() {
    let plain = Fx::new(&tile(""));
    let lined = Fx::new(&tile(", outline_thickness=3, outline_color=#FFFFFF"));
    assert_eq!(lined.rect("fill"), plain.rect("fill"), "the line takes no room");
    assert_eq!(lined.rect("fill"), lined.rect("tile"), "the content reaches the box's edge");
    let rings = lined.rings();
    assert_eq!(rings.len(), 1, "{:#?}", lined.draws);
    let (at, rect, thickness) = rings[0];
    assert_eq!((rect, thickness), (lined.rect("tile"), Epx(3.0)));
    let red = lined.draws.iter().position(|d| matches!(d, Draw::Quad { color: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0, 0, 0xFF]), .. })).expect("the red box is drawn");
    assert!(at > red, "the line is drawn after the content: line {at}, content {red}");
    assert!(plain.rings().is_empty());
}

/// A thickness with no color draws nothing, and a color with no
/// thickness draws nothing.
#[test]
fn one_outline_word_alone_draws_nothing() {
    assert!(Fx::new(&tile(", outline_thickness=3")).rings().is_empty());
    assert!(Fx::new(&tile(", outline_color=#FFFFFF")).rings().is_empty());
}

/// A box with rounded corners has a line with the same corners.
#[test]
fn an_outline_has_the_corners_of_its_box() {
    let fx = Fx::new(&tile(", corner_radius=8, outline_thickness=2, outline_color=#FFFFFF"));
    let corner = fx.draws.iter().find_map(|d| match d { Draw::Quad { corner, border_color, .. } if *border_color == RING => Some(*corner), _ => None });
    assert_eq!(corner, Some(Epx(8.0)), "{:#?}", fx.draws);
}

/// `when hovered outline_color=`: the line shows only while the mouse is
/// on the box, and the content stays where it is.
///
/// Red when a `when` cannot give the line its color.
#[test]
fn an_outline_shows_only_under_the_mouse() {
    let mut fx = Fx::new("View v { Button tile 100x60, halign=left, valign=top, background=#202020, outline_thickness=3 {
        when hovered outline_color=#FFFFFF
        Rectangle fill color=#FF0000
    } }");
    assert!(fx.rings().is_empty(), "no line at rest");
    let at_rest: RectEpx = fx.rect("fill");
    let tile: NodeId = fx.node("tile");
    fx.rt.set_state(tile, HOVERED, true);
    fx.frame();
    assert_eq!(fx.rings().len(), 1, "{:#?}", fx.draws);
    assert_eq!(fx.rect("fill"), at_rest, "the content did not move");
    fx.rt.set_state(tile, HOVERED, false);
    fx.frame();
    assert!(fx.rings().is_empty(), "no line once the mouse is off");
}

/// The line is found wherever its thickness is written: in a style, in a
/// `when` alone, and by code on a page whose file writes none.
///
/// Red when the draw asks only pages whose nodes write the thickness: a
/// page that writes no outline reads nothing for it, so each other way
/// of writing one must turn the reading on.
#[test]
fn an_outline_written_in_a_style_a_when_or_by_code_is_drawn() {
    let styled = Fx::new("style Ringed outline_thickness=2, outline_color=#FFFFFF
View v { Panel tile .Ringed 100x60, halign=left, valign=top, background=#202020 }");
    assert_eq!(styled.rings().len(), 1, "from a style: {:#?}", styled.draws);
    let mut hovered = Fx::new("View v { Button tile 100x60, halign=left, valign=top, background=#202020, outline_color=#FFFFFF {
        when hovered outline_thickness=2
    } }");
    assert!(hovered.rings().is_empty());
    let button: NodeId = hovered.node("tile");
    hovered.rt.set_state(button, HOVERED, true);
    hovered.frame();
    assert_eq!(hovered.rings().len(), 1, "from a `when`: {:#?}", hovered.draws);
    let mut coded = Fx::new(&tile(""));
    let panel: NodeId = coded.node("tile");
    coded.rt.set_prop(panel, prop::OUTLINE_THICKNESS, Epx(2.0));
    coded.rt.set_prop(panel, prop::OUTLINE_COLOR, RING);
    coded.frame();
    assert_eq!(coded.rings().len(), 1, "from code: {:#?}", coded.draws);
}

/// A shape holds nothing, so it takes no outline: the error says so.
#[test]
fn a_shape_takes_no_outline() {
    let c = compile("View v { Rectangle r 20x20, color=#FF0000, outline_thickness=2, outline_color=#FFFFFF }", &|_| None);
    let said: Vec<&str> = c.diags.iter().filter(|d| d.code == "G2002").map(|d| d.message.as_str()).collect();
    assert_eq!(said.len(), 2, "{:#?}", c.diags);
    assert!(said[0].contains("a line inside a box's edge") && said[0].contains("Panel"), "{said:?}");
}
