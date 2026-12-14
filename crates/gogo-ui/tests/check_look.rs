//! The native look of a `Check` (one with no body of its own): its box's
//! edge in its text color, so it shows on a light plate as on a dark one;
//! checked, an accent box with a white check mark; a box no bigger than
//! the Check (docs/todo-richtext.md, RT25). A native `Radio`'s ring
//! follows the same rule.

use gogo_ui::draw::{CHECK_MARK_LINE_SHARE, Draw, draw};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Epx, KeptFrame, Page, compile, has_errors};

const PAGE: &str = r#"
theme {
    accent = #2060FF
}
View v {
    Column c valign=top, halign=left {
        Check off text="Off", font_color=#202020
        Check on text="On", selected=true
        Check small 12x12, selected=true
        choice size value=picked {
            Radio unpicked text="Unpicked", font_color=#202020
            Radio picked text="Picked", font_color=#202020
        }
    }
}
"#;

/// The circles drawn inside `rect`: fill, edge color, and how wide the
/// circle shows. A circle with a clear edge shows its fill alone, as
/// wide as the room inside the edge (a picked Radio's dot).
fn circles_in(draws: &[Draw], rect: RectEpx) -> Vec<(Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA, Epx)> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Circle { rect: at, color, border, border_color } if at.x >= rect.x && at.y >= rect.y && at.right() <= rect.right() && at.bottom() <= rect.bottom() => Some((*color, *border_color, if border_color.0[3] == 0 { at.w - *border * 2.0 } else { at.w })),
            _ => None,
        })
        .collect()
}

/// An unpicked Radio's ring is edged in its text color and empty; a
/// picked one's ring is accent, around its accent dot.
///
/// Red when the ring is white whatever the text color: on a light plate
/// an unpicked Radio does not show.
#[test]
fn a_native_radio_draws_its_ring_in_its_text_color() {
    const ACCENT: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x20, 0x60, 0xFF, 0xFF]);
    const CLEAR: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT;
    let (page, draws, rects) = drawn();
    let rect_of = |name: &str| rects[page.find(name).expect("the Radio").index()];
    assert_eq!(circles_in(&draws, rect_of("unpicked")), vec![(CLEAR, Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020), Epx(20.0))], "a ring in the text's color, no dot");
    assert_eq!(circles_in(&draws, rect_of("picked")), vec![(CLEAR, ACCENT, Epx(20.0)), (ACCENT, CLEAR, Epx(10.0))], "an accent ring and its dot");
}

/// The page's draw list and the rect of each node.
fn drawn() -> (Page, Vec<Draw>, Vec<RectEpx>) {
    let compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), RectEpx::new(0.0, 0.0, 300.0, 300.0), &FixedAdvance);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let rects: Vec<RectEpx> = kept.frame().rects().to_vec();
    (page, draws, rects)
}

/// The plates drawn inside `rect`: fill, edge width, edge color, rect.
fn boxes_in(draws: &[Draw], rect: RectEpx) -> Vec<(Color_Straight_Srgb_4xU8_RGBA, Epx, Color_Straight_Srgb_4xU8_RGBA, RectEpx)> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Quad { rect: at, color, border, border_color, .. } if at.x >= rect.x && at.y >= rect.y && at.right() <= rect.right() && at.bottom() <= rect.bottom() => Some((*color, *border, *border_color, *at)),
            _ => None,
        })
        .collect()
}

/// The check marks drawn inside `rect`: color, thickness, rect.
fn marks_in(draws: &[Draw], rect: RectEpx) -> Vec<(Color_Straight_Srgb_4xU8_RGBA, Epx, RectEpx)> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::CheckMark { rect: at, color, thickness } if at.x >= rect.x && at.y >= rect.y && at.right() <= rect.right() && at.bottom() <= rect.bottom() => Some((*color, *thickness, *at)),
            _ => None,
        })
        .collect()
}

/// An unchecked Check's box is edged in its text color and empty; a
/// checked one is all accent with a white check mark; a Check smaller
/// than the 20 epx box draws its box at its own size.
///
/// Red when the box's edge is white whatever the text color (it vanishes
/// on a light plate), a checked Check draws a dot, not a check mark, or a
/// small Check's box spills out of it.
#[test]
fn a_native_check_draws_its_box_in_its_text_color_and_a_check_mark() {
    const ACCENT: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x20, 0x60, 0xFF, 0xFF]);
    const WHITE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0xFF]);
    let (page, draws, rects) = drawn();
    let rect_of = |name: &str| rects[page.find(name).expect("the Check").index()];
    let off: RectEpx = rect_of("off");
    let off_boxes = boxes_in(&draws, off);
    assert_eq!(off_boxes.len(), 1, "one box: {off_boxes:?}");
    assert_eq!((off_boxes[0].0, off_boxes[0].2, off_boxes[0].3.w), (Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020), Epx(20.0)));
    assert!(marks_in(&draws, off).is_empty(), "no check mark in an unchecked Check");
    let on: RectEpx = rect_of("on");
    let on_boxes = boxes_in(&draws, on);
    assert_eq!(on_boxes.len(), 1, "one box, no dot: {on_boxes:?}");
    assert_eq!((on_boxes[0].0, on_boxes[0].2), (ACCENT, ACCENT));
    assert_eq!(marks_in(&draws, on), vec![(WHITE, Epx(20.0 * CHECK_MARK_LINE_SHARE), on_boxes[0].3)]);
    let small: RectEpx = rect_of("small");
    let small_boxes = boxes_in(&draws, small);
    assert_eq!(small_boxes.iter().map(|plate| plate.3).collect::<Vec<_>>(), vec![small], "the box is the Check's own size");
    assert_eq!(marks_in(&draws, small), vec![(WHITE, Epx(12.0 * CHECK_MARK_LINE_SHARE), small)]);
}
