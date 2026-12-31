//! An Image sized on both axes with no alignment written is CENTRED in a
//! container parent and in a Button, and sits at the start edge under a
//! free one
//! (docs/todo-bugs.md B28 / B28-DES, 2026-09-13). The addon's rule (D28,
//! `gogo_resolver.gd` img_center) sets Godot size flags, which only a
//! Container honours; the Rust port had it for a Row or Column parent
//! only, so the clone page's 50x50 thumbnail inside `Panel padding=5` sat
//! at the top of its row. `layout::is_container` names the split;
//! `godot_lang.rs` `resolver_basics_image_semantics` keeps the Column
//! case.
use gogo_ui::layout::{FixedAdvance, RectEpx, is_container, layout};
use gogo_ui::page::Kind;
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Compiled, Page, compile};
use gogo_ui::Epx;

fn ok(src: &str) -> Compiled {
    let c = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    c
}

fn lay(src: &str) -> (Page, Vec<RectEpx>) {
    let c = ok(src);
    let rt = Runtime::new(&c.page);
    let res = resolve(&c.page, &rt);
    let rects = layout(&c.page, &res, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    (c.page, rects)
}

fn rect(p: &Page, r: &[RectEpx], name: &str) -> RectEpx {
    r[(p.find(name).unwrap_or_else(|| panic!("no node {name}"))).index()]
}

fn center(r: RectEpx) -> (Epx, Epx) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// The split mirrors the addon's alias table: the kinds that become a
/// Godot Container place their children; the rest are free parents.
#[test]
fn container_kinds_mirror_the_addons_alias_table() {
    for k in [Kind::Row, Kind::Column, Kind::Choice, Kind::Panel, Kind::ListItem, Kind::Grid, Kind::Scroll, Kind::Flow, Kind::Tiles, Kind::List] {
        assert!(is_container(k), "{k:?} is a container");
    }
    for k in [Kind::Layers, Kind::View, Kind::Button, Kind::Check, Kind::Toggle, Kind::Radio, Kind::Custom, Kind::Slot, Kind::Seat, Kind::Empty] {
        assert!(!is_container(k), "{k:?} is a free parent");
    }
}

/// The B28 shape: the thumbnail in `Panel padding=5` beside a text
/// column — its centre is the Panel's centre, which is the row's.
#[test]
fn a_both_axes_image_in_a_panel_in_a_row_is_centred() {
    let (p, r) = lay("View v {\n Row r width=fill, height=80, spacing=0, valign=top {\n  Panel pnl padding=5 {\n   Image img 50x50\n  }\n  Column col width=fill {\n   Label text=\"Clone from current photo\"\n  }\n }\n}\n");
    let img = rect(&p, &r, "img");
    let pnl = rect(&p, &r, "pnl");
    let row = rect(&p, &r, "r");
    assert_eq!(img, RectEpx::new(5.0, 15.0, 50.0, 50.0), "{r:?}");
    assert_eq!(center(img), center(pnl), "the Image's centre is the Panel's: {img:?} in {pnl:?}");
    assert_eq!(center(img).1, center(row).1, "and so the row's: {img:?} in {row:?}");
}

/// A Grid cell is a container child (the cell's parent is the Grid; a
/// `row { }` is no box): centred in its cell.
#[test]
fn a_both_axes_image_in_a_grid_cell_is_centred() {
    let (p, r) = lay("View v {\n Grid g cols=[fill], width=200, height=100, halign=left, valign=top {\n  row height=fill { Image img 50x50 }\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(75.0, 25.0, 50.0, 50.0), "{r:?}");
}

/// A Scroll's content is a container child: centred in the viewport.
#[test]
fn a_both_axes_image_in_a_scroll_is_centred() {
    let (p, r) = lay("View v {\n Scroll s width=200, height=200, halign=left, valign=top {\n  Image img 50x50\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(75.0, 75.0, 50.0, 50.0), "{r:?}");
}

/// A Flow is a container (FlowContainer): centred on the line's cross
/// axis — the 80-tall neighbour makes the line 80 and the Image sits at
/// y=15, not at the line's top.
#[test]
fn a_both_axes_image_in_a_flow_is_centred_on_its_line() {
    let (p, r) = lay("View v {\n Flow f width=200, halign=left, valign=top, spacing=0 {\n  Rectangle tall width=20, height=80\n  Image img 50x50\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(20.0, 15.0, 50.0, 50.0), "{r:?}");
}

/// What a Button holds is in its middle, as its `text=` is (the addon left
/// it at the start edge): a box with a size, a Label, a Row of both, also one
/// too large for the Button. A written alignment and a margin win, on their
/// own axis alone.
///
/// Red when an icon in a button sits in the button's corner until its line
/// says `halign=center, valign=center`.
#[test]
fn what_a_button_holds_is_in_its_middle() {
    let held = |line: &str| -> RectEpx {
        let (p, r) = lay(&format!("View v {{\n Button b width=200, height=100, halign=left, valign=top {{\n  {line}\n }}\n}}\n"));
        rect(&p, &r, "it")
    };
    assert_eq!(held("Image it 50x50"), RectEpx::new(75.0, 25.0, 50.0, 50.0));
    assert_eq!(held("Rectangle it width=50, height=hug"), RectEpx::new(75.0, 50.0, 50.0, 0.0));
    assert_eq!(held("Image it 220x50"), RectEpx::new(-10.0, 25.0, 220.0, 50.0), "as far out on each side");
    let words: RectEpx = held("Label it text=\"Save\", font_size=20");
    assert!(words.w < Epx(60.0) && center(words) == (Epx(100.0), Epx(50.0)), "{words:?}");
    let row: RectEpx = held("Row it spacing=6 { Image 16x16; Label text=\"Save\", font_size=20, valign=center }");
    assert!(row.w == words.w + Epx(22.0) && center(row) == (Epx(100.0), Epx(50.0)), "{row:?}");
    assert_eq!(held("Image it 50x50, halign=left"), RectEpx::new(0.0, 25.0, 50.0, 50.0));
    assert_eq!(held("Image it 50x50, margin_left=8"), RectEpx::new(8.0, 25.0, 50.0, 50.0));
}

/// A box in a Button that has no size of its own, or that has something in it
/// that fills, takes the whole Button.
///
/// Red when a picture with no size shows 0 wide in a button, or when the arrow
/// at the end of a settings row moves next to its words.
#[test]
fn a_box_that_fills_takes_the_whole_button() {
    let whole: RectEpx = RectEpx::new(0.0, 0.0, 200.0, 100.0);
    for line in [
        "Rectangle it color=#FF0000FF",
        "Image it source=\"res://a.png\"",
        "Layers it { Label text=\"a\" }",
        "Row it width=fill, height=fill { Label text=\"a\" }",
        "Row it { Label text=\"a\", height=fill; gap fill; Label text=\"b\" }",
        "Column it { Image source=\"res://a.png\", height=fill; Label text=\"a\" }",
        "Label it text=\"a\", horizontal_alignment=left, vertical_alignment=bottom",
    ] {
        let (p, r) = lay(&format!("View v {{\n Button b width=200, height=100, halign=left, valign=top {{\n  {line}\n }}\n}}\n"));
        assert_eq!(rect(&p, &r, "it"), whole, "{line}");
    }
    let (p, r) = lay("View v {\n Button b width=200, height=100, halign=left, valign=top {\n  Label it text=\"two words\", wrap=true\n }\n}\n");
    let words: RectEpx = rect(&p, &r, "it");
    assert_eq!((words.x, words.w, center(words).1), (Epx(0.0), Epx(200.0), Epx(50.0)), "a text that folds needs the width: {words:?}");
}

/// A Layers is a free parent: the Image stays at the start edge.
#[test]
fn a_both_axes_image_in_a_layers_sits_at_the_start_edge() {
    let (p, r) = lay("View v {\n Layers l width=200, height=200, halign=left, valign=top {\n  Image img 50x50\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(0.0, 0.0, 50.0, 50.0), "{r:?}");
}

/// The case that always worked: a Column parent centres across its
/// width (the stack road, `godot_lang.rs` resolver_basics_image_semantics).
#[test]
fn a_both_axes_image_in_a_column_is_still_centred() {
    let (p, r) = lay("View v {\n Column c width=200, height=200, halign=left, valign=top {\n  Image img 50x50\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(75.0, 0.0, 50.0, 50.0), "{r:?}");
}

/// An alignment the author wrote beats the default, in a Panel as in a
/// Column: `halign=left` keeps the Image at the left edge (its height
/// still centres).
#[test]
fn a_written_alignment_beats_the_centring_default_in_a_panel() {
    let (p, r) = lay("View v {\n Panel pnl width=200, height=200, halign=left, valign=top {\n  Image img 50x50, halign=left\n }\n}\n");
    assert_eq!(rect(&p, &r, "img"), RectEpx::new(0.0, 75.0, 50.0, 50.0), "{r:?}");
}
