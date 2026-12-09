//! A length property's value is a length (`Value::VLen`), wherever it
//! comes from: a file's number, a theme's entry, a code write, an item,
//! a slide between two.
//!
//! Needed because a plain number says no unit: written from code for a
//! width, pixels would be read as epx with no error.

use gogo_ui::prop;

use gogo_ui::KeptFrame;
use gogo_ui::anim::lerp_value;
use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Len, NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{Runtime, resolve, resolve_animated};
use gogo_ui::Epx;

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn page(src: &str) -> Page {
    let c = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
    c.page
}

fn node(page: &Page, name: &str) -> NodeId {
    page.find(name).unwrap_or_else(|| panic!("no node named {name}"))
}

/// A file's number compiles to a length for a key that takes one, and
/// to a plain number for any other.
#[test]
fn a_files_number_is_a_length_for_a_length_key_and_plain_for_another() {
    let p: Page = page("View v {\n Rectangle r height=120, min_size=30x, corner_radius=4, translate.x=7, opacity=0.5, rotate=15, pivot=0.25x0.75, color=#FF0000\n Grid g cols=[80, hug, fill] {\n  row {\n   Label a text=\"a\"\n   Label b text=\"b\"\n   Label c text=\"c\"\n  }\n }\n Tiles t cols=2 { Label d text=\"d\" }\n}");
    let r: NodeId = node(&p, "r");
    assert_eq!(p.nodes[r.index()].placement.height, Len::Exact(Epx(120.0)), "a placement word is read into the placement");
    assert_eq!(p.prop(r, PropKey::CornerRadius), Some(Value::VLen(Epx(4.0))));
    assert_eq!(p.prop(r, PropKey::TranslateX), Some(Value::VLen(Epx(7.0))));
    assert_eq!(p.nodes[r.index()].placement.min_width, Epx(30.0), "`30x` for a size is one length, the other side left alone");
    assert_eq!(p.prop(r, PropKey::Opacity), Some(Value::VNum(0.5)));
    assert_eq!(p.prop(r, PropKey::Rotate), Some(Value::VNum(15.0)), "degrees are no length");
    assert_eq!(p.prop(r, PropKey::Pivot), Some(Value::VPair(0.25, 0.75)), "a pivot's pair is two fractions");
    let tracks: Vec<Value> = p.list(p.prop(node(&p, "g"), PropKey::Cols).expect("cols")).to_vec();
    assert_eq!(tracks[0], Value::VLen(Epx(80.0)), "a number in a Grid's track list is a width: {tracks:?}");
    assert_eq!(p.prop(node(&p, "t"), PropKey::Cols), Some(Value::VNum(2.0)), "`cols=2` alone is a count");
}

/// A theme's entry names no property: it is a length where a length
/// property reads it, and a plain number where a plain one does.
#[test]
fn a_themes_number_is_a_length_at_a_length_property_and_plain_at_another() {
    let p: Page = page("$gap = 8\n$half = 0.5\nView v {\n Column c spacing=$gap, opacity=$half, width=$gap { Label a text=\"a\" }\n}");
    let rt: Runtime = Runtime::new(&p);
    let look = resolve(&p, &rt);
    let c: NodeId = node(&p, "c");
    assert_eq!(look.prop(&p, c, PropKey::Spacing), Some(Value::VLen(Epx(8.0))));
    assert_eq!(look.get(&p, c, prop::SPACING), Some(Epx(8.0)));
    assert_eq!(look.prop(&p, c, PropKey::Spacing).and_then(Value::as_num), None, "a length is not read as a plain number");
    assert_eq!(look.get(&p, c, prop::OPACITY), Some(0.5));
    assert_eq!(look.prop(&p, c, PropKey::Opacity).and_then(Value::as_len), None, "a plain number is not read as a length");
    let kept: KeptFrame = KeptFrame::fresh(&p, look, VIEW, &FixedAdvance);
    assert_eq!(kept.rects()[c.index()].w, Epx(8.0), "`width=$gap` lays out 8 epx wide");
}

/// A code write of a length moves the node; the read hands the length
/// back.
#[test]
fn a_code_write_of_a_length_sizes_the_node() {
    let p: Page = page("View v {\n Rectangle r width=120, height=10, corner_radius=2, halign=left, valign=top, color=#FF0000\n}");
    let mut rt: Runtime = Runtime::new(&p);
    let r: NodeId = node(&p, "r");
    rt.set_prop(r, prop::WIDTH, Epx(250.0));
    rt.set_prop(r, prop::CORNER_RADIUS, Epx(6.0));
    rt.set_prop(r, prop::OPACITY, 0.25);
    let look = resolve_animated(&p, &mut rt);
    assert_eq!(look.get(&p, r, prop::CORNER_RADIUS), Some(Epx(6.0)));
    assert_eq!(look.get(&p, r, prop::OPACITY), Some(0.25));
    let kept: KeptFrame = KeptFrame::fresh(&p, look, VIEW, &FixedAdvance);
    assert_eq!(kept.rects()[r.index()].w, Epx(250.0));
}

/// A plain number written to a length property stops the program: it
/// says no unit.
#[test]
#[should_panic(expected = "`Width` takes a length, and got a plain number")]
fn a_plain_number_written_to_a_length_property_stops_the_program() {
    let p: Page = page("View v {\n Rectangle r width=120, height=10, color=#FF0000\n}");
    let mut rt: Runtime = Runtime::new(&p);
    rt.set_prop_raw(node(&p, "r"), PropKey::Width, 250.0);
}

/// A length written to a property that takes none stops the program.
#[test]
#[should_panic(expected = "`Opacity` takes no length, and got one")]
fn a_length_written_to_a_plain_property_stops_the_program() {
    let p: Page = page("View v {\n Rectangle r width=120, height=10, color=#FF0000\n}");
    let mut rt: Runtime = Runtime::new(&p);
    rt.set_prop_raw(node(&p, "r"), PropKey::Opacity, Epx(1.0));
}

/// A slide between two lengths passes through lengths; a length and a
/// plain number do not mix: the slide snaps at its end.
#[test]
fn a_slide_between_two_lengths_stays_a_length() {
    assert_eq!(lerp_value(Value::VLen(Epx(10.0)), Value::VLen(Epx(30.0)), 0.25), Value::VLen(Epx(15.0)));
    assert_eq!(lerp_value(Value::VSize(Some(Epx(10.0)), None), Value::VSize(Some(Epx(30.0)), Some(Epx(8.0))), 0.5), Value::VSize(Some(Epx(20.0)), Some(Epx(8.0))));
    assert_eq!(lerp_value(Value::VPair(0.0, 1.0), Value::VPair(1.0, 0.0), 0.5), Value::VPair(0.5, 0.5));
    assert_eq!(lerp_value(Value::VNum(10.0), Value::VLen(Epx(30.0)), 0.5), Value::VNum(10.0));
    assert_eq!(lerp_value(Value::VNum(10.0), Value::VLen(Epx(30.0)), 1.0), Value::VLen(Epx(30.0)));
}
