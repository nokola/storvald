//! What a tool that points at the boxes of a page asks: every box drawn at a
//! place (`boxes_at`), those that take the mouse (`input_boxes`), and where one
//! is drawn (`drawn_box`).

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Compiled, Draw, DrawnBox, Epx, KeptFrame, NodeId, Page, PointEpx, boxes_at, compile, drawn_box, has_errors, input_boxes, shows_itself};

/// A label over a plate in a Layers, with a hidden plate between them,
/// and a Scroll 50 high whose second row lies past its bottom.
const PAGE: &str = "View page {
    Layers stack width=200, height=100, halign=left, valign=top {
        Rectangle back color=#203040, width=fill, height=fill
        Rectangle ghost color=#FF0000, width=fill, height=fill, visibility=space_only
        Label word text=\"Word\", halign=center, valign=center
    }
    Scroll list width=100, height=50, halign=left, valign=top, margin_top=200 {
        Column rows {
            Rectangle first color=#00FF00, width=100, height=50
            Rectangle second color=#0000FF, width=100, height=50
        }
    }
}
";

/// The names of the boxes `boxes_at` lists at `at`, in its order.
fn names_at(page: &Page, kept: &KeptFrame, at: PointEpx) -> Vec<String> {
    let mut out: Vec<NodeId> = Vec::new();
    boxes_at(page, kept.frame(), at, &mut out);
    out.iter().map(|node| page.str(page.nodes[node.index()].name).to_string()).collect()
}

/// Every box drawn at a place is listed, the one on top first: the label,
/// the plate under it, the Layers that holds both, the page. A box hidden
/// there is not listed, nor one a Scroll cuts off there.
///
/// Red when a box under the top one is left out, the order is not the
/// drawn one from the top, or a box not drawn at the place is listed.
#[test]
fn every_box_drawn_at_a_place_is_listed_from_the_top() {
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    let word: RectEpx = kept.frame().rects()[page.find("word").expect("the label").index()];
    let center: PointEpx = PointEpx { x: word.x + word.w / 2.0, y: word.y + word.h / 2.0 };
    assert_eq!(names_at(&page, &kept, center), ["word", "back", "stack", "page"]);
    assert_eq!(names_at(&page, &kept, PointEpx::new(5.0, 95.0)), ["back", "stack", "page"], "beside the label");
    assert_eq!(names_at(&page, &kept, PointEpx::new(50.0, 225.0)), ["first", "rows", "list", "page"], "in the Scroll");
    assert_eq!(names_at(&page, &kept, PointEpx::new(50.0, 275.0)), ["page"], "past the Scroll's bottom: its row is cut off there");
}

/// A box that draws something shows itself: words, a control, a color, a
/// plate, a border. One that only places others does not, nor one whose colors
/// or whose box around it are see-through.
///
/// Red when a layer over a page counts as something to point at, or a plate
/// does not.
#[test]
fn a_box_that_only_places_others_shows_nothing_itself() {
    const PAGE: &str = "View page {
    Layers layer {
        Label word text=\"Word\"
        Button go text=\"Go\"
        Rectangle color color=#203040
        Rectangle clear color=#20304000
        Panel plate background=#203040 { }
        Panel ring border_thickness=1, border_color=#203040 { }
        Panel empty padding=4 { Label inEmpty text=\"Word\" }
        Panel dimmed opacity=0 { Label inDimmed text=\"Word\" }
    }
}
";
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    let shown: Vec<&str> = page.node_ids().filter(|node| shows_itself(&page, kept.frame(), *node)).map(|node| page.str(page.nodes[node.index()].name)).collect();
    assert_eq!(shown, ["word", "go", "color", "plate", "ring", "inEmpty"]);
}

/// The boxes a press or the wheel lands on are listed, lowest first: a
/// control, a list, a Panel that says `interactive=true` (a Label with a link
/// too: `code_links.rs`). A plate, a word, a Button with `interactive=false`, one that is hidden or
/// in a box that is gone are not. A row that scrolled out of its list is.
///
/// Red when a tool would show a dead box as one that takes a press, or leave
/// out one that does.
#[test]
fn the_boxes_that_take_the_mouse_are_listed() {
    const PAGE: &str = "View page {
    Column all {
        Panel plate background=#203040, width=100, height=20
        Panel catcher interactive=true, width=100, height=20
        Label word text=\"Word\"
        Button go text=\"Go\"
        Button dead text=\"Dead\", interactive=false
        Button away text=\"Away\", visibility=space_only
        Panel closed visibility=gone { Button inClosed text=\"No\" }
        Scroll list width=100, height=50 {
            Column rows {
                Button first width=100, height=50
                Button second width=100, height=50
            }
        }
    }
}
";
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    let mut out: Vec<NodeId> = vec![NodeId::new(0)];
    input_boxes(&page, kept.frame(), &mut out);
    let names: Vec<&str> = out.iter().map(|node| page.str(page.nodes[node.index()].name)).collect();
    assert_eq!(names, ["catcher", "go", "list", "first", "second"]);
}

/// A box is drawn where its layout has it, and what a list cuts off of it is
/// told: a row half out of its list, one all the way out, one that is gone and
/// one that is hidden, which keeps its place.
///
/// Red when a mark over a row would lie over what is beside the list, or a box
/// that nobody sees has one.
#[test]
fn a_box_is_drawn_inside_its_list() {
    const PAGE: &str = "View page {
    Scroll list width=100, height=70, halign=left, valign=top, margin_top=30 {
        Column rows {
            Rectangle first color=#00FF00, width=100, height=50
            Rectangle second color=#0000FF, width=100, height=50
            Rectangle third color=#0000FF, width=100, height=50
        }
    }
    Rectangle gone color=#0000FF, width=20, height=20, visibility=gone
    Rectangle hidden color=#0000FF, width=20, height=20, halign=left, valign=bottom, visibility=space_only
}
";
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
    let drawn = |name: &str| drawn_box(&page, kept.frame(), page.find(name).expect("there"));
    let list: RectEpx = RectEpx::new(0.0, 30.0, 100.0, 70.0);
    assert_eq!(drawn("list"), Some(DrawnBox { rect: list, clip: None }));
    assert_eq!(drawn("second"), Some(DrawnBox { rect: RectEpx::new(0.0, 80.0, 100.0, 50.0), clip: Some(list) }));
    assert_eq!((drawn("third"), drawn("gone")), (None, None), "cut off whole, and gone");
    assert_eq!(drawn("hidden").map(|shown| shown.rect.y), Some(Epx(380.0)));
}

/// A box in a Panel that closes is drawn nowhere from that frame on.
///
/// Red when a frame that keeps the layout before it keeps the place of a box
/// that is gone: a tool would mark an empty place.
#[test]
fn a_box_in_a_panel_that_closed_is_drawn_nowhere() {
    const PAGE: &str = "View page {
    Panel card width=100, height=50, halign=left, valign=top {
        Button inCard text=\"In\", width=40, height=20
    }
    Label word text=\"Word\", halign=left, valign=bottom
}
";
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    let mut runtime: Runtime = Runtime::new(&page);
    let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
    let (card, in_card): (NodeId, NodeId) = (page.find("card").expect("there"), page.find("inCard").expect("there"));
    let mut drawn = |runtime: &mut Runtime, page: &mut Page| {
        runtime.tick(page, 0.0);
        kept.frame_retained(runtime, page, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance, &mut draws, None);
        let mut listed: Vec<NodeId> = Vec::new();
        input_boxes(page, kept.frame(), &mut listed);
        (drawn_box(page, kept.frame(), card).is_some(), drawn_box(page, kept.frame(), in_card).is_some(), listed.len())
    };
    assert_eq!(drawn(&mut runtime, &mut page), (true, true, 1));
    runtime.set_visible(&mut page, card, false);
    assert_eq!(drawn(&mut runtime, &mut page), (false, false, 0));
}
