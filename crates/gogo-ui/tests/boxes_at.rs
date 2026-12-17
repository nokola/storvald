//! `boxes_at`: every box drawn at a place, the one on top first.

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Compiled, KeptFrame, NodeId, Page, PointEpx, boxes_at, compile, has_errors};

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
