//! `border_dash=[4, 1]` — the dashed border word (2026-09-05, user): a
//! non-empty list of positive lengths in border_thickness units (WPF
//! StrokeDashArray), drawn as crisp axis-aligned quads walking the
//! perimeter with the pattern continuing across corners (D257: never
//! antialiased line ends). A dashed plate keeps its fill and drops the
//! solid border; an odd list repeats to even out; bad spellings are G2009.
//! A Circle (2026-09-06, user) dashes its ring along the centerline,
//! clockwise from the top — ONE masked arc draw per dash/gap pair, never a
//! draw per dash; an Arc's `dash=` is the same mask along its sweep.
use gogo_ui::draw::{Draw, Side, border_dash_px_box, draw};
use gogo_ui::KeptFrame;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::Epx;

fn draws(src: &str) -> Vec<Draw> {
    let c = gogo_ui::compile(src, &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let rt = Runtime::new(&page);
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 100.0, 100.0), &FixedAdvance);
    draw(&page, f.frame())
}

/// An Arc's dash mask as `Draw::Arc` carries it: (offset, dash, period)
/// in degrees.
type DashMask = (f32, f32, f32);

fn black() -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255])
}

#[test]
fn a_dashed_rectangle_walks_its_perimeter_in_four_to_one_dashes() {
    let d = draws("View v { Rectangle r 24x24, halign=left, valign=top, color=#FFFFFFFF, border_thickness=1, border_color=#000000FF, border_dash=[4, 1] }");
    let quads: Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA, Epx)> = d.iter().filter_map(|x| if let Draw::Quad { rect, color, border, .. } = x { Some((*rect, *color, *border)) } else { None }).collect();
    // The fill quad: no solid border. (A transparent fill adds no quad at
    // all, tests/draws_nothing.rs - so this plate is white.)
    let fill = quads.iter().find(|(r, _, _)| r.w == Epx(24.0) && r.h == Epx(24.0)).expect("the plate");
    assert_eq!(fill.2, Epx(0.0), "a dashed plate has no solid border");
    let dashes: Vec<RectEpx> = d.iter().filter_map(|x| if let Draw::BorderDash { rect, color, .. } = x { (*color == black()).then_some(*rect) } else { None }).collect();
    // Perimeter 96 epx, pattern 5 → 19 full periods + one 1-epx tail dash:
    // 20 dashes, a dash crossing a corner drawn as two quads.
    assert!(dashes.len() >= 20, "{dashes:?}");
    // Top edge: dashes at x=0,5,10,15,20 (the last exactly 4 → ends at 24);
    // the 1x1 tail on the corner is the left edge's.
    let top: Vec<&RectEpx> = dashes.iter().filter(|r| r.y == Epx(0.0) && r.h == Epx(1.0) && r.w > Epx(1.0)).collect();
    assert_eq!(top.len(), 5, "{top:?}");
    assert!((top[1].x - Epx(5.0)).abs() < Epx(0.001) && (top[1].w - Epx(4.0)).abs() < Epx(0.001));
    // The pattern continues around the corner: 24 = 4·5 + 4 → the top's
    // fifth dash is 4 long ending exactly at the corner, then a 1 gap
    // starts the right edge; its first dash is at y=1, 1 wide (inside).
    let right: Vec<&RectEpx> = dashes.iter().filter(|r| r.w == Epx(1.0) && (r.x - Epx(23.0)).abs() < Epx(0.001)).collect();
    assert!(!right.is_empty() && (right[0].y - Epx(1.0)).abs() < Epx(0.001), "{right:?}");
    // Every dash sits inside the box.
    assert!(dashes.iter().all(|r| r.x >= Epx(-0.001) && r.y >= Epx(-0.001) && r.x + r.w <= Epx(24.001) && r.y + r.h <= Epx(24.001)));
}

#[test]
fn thickness_scales_the_pattern_and_an_odd_list_repeats() {
    let d = draws("View v { Panel p 40x20, halign=left, valign=top, background=#FFFFFFFF, border_thickness=2, border_color=#000000FF, border_dash=[3] }");
    let dashes: Vec<RectEpx> = d.iter().filter_map(|x| if let Draw::BorderDash { rect, color, .. } = x { (*color == black()).then_some(*rect) } else { None }).collect();
    let top: Vec<&RectEpx> = dashes.iter().filter(|r| r.y == Epx(0.0)).collect();
    // [3] at thickness 2 = 6-epx dashes and 6-epx gaps, 2 thick.
    assert!((top[0].w - Epx(6.0)).abs() < Epx(0.001) && (top[0].h - Epx(2.0)).abs() < Epx(0.001), "{:?}", top[0]);
    assert!((top[1].x - Epx(12.0)).abs() < Epx(0.001), "gap = dash: {:?}", top[1]);
    // No dash at all without a border.
    let none = draws("View v { Panel p 40x20, background=#FFFFFFFF, border_dash=[4, 1] }");
    assert!(none.iter().all(|x| !matches!(x, Draw::BorderDash { .. })));
}

/// At 1.5 pixels an epx, every dash of a box's 1-epx dashed border is 2
/// pixels thick on all four sides, its outer edge on the box's own edge
/// in pixels, though the box sits at an odd place (11, 17) and is 32 by
/// 14 (`border_dash_px_box`).
///
/// Red when a dash's two edges snap to pixels on their own, as a plate's
/// do: the box's left and top sides come out 1 pixel thick, its right and
/// bottom 2 (a crop strip's dashed thumbnails in a window at 150 %).
#[test]
fn every_dash_of_a_box_is_one_thickness_in_pixels() {
    let d = draws("View v { Rectangle r 32x14, margin_left=11, margin_top=17, halign=left, valign=top, border_thickness=1, border_color=#000000FF, border_dash=[4, 1] }");
    let dashes: Vec<(RectEpx, Side)> = d.iter().filter_map(|x| if let Draw::BorderDash { rect, outer, .. } = x { Some((*rect, *outer)) } else { None }).collect();
    // The box's edges in pixels: 11 · 1.5 = 16.5 → 17, 17 · 1.5 = 25.5 →
    // 26, 43 · 1.5 = 64.5 → 65, 31 · 1.5 = 46.5 → 47.
    for (side, edge) in [(Side::Top, 26.0), (Side::Right, 65.0), (Side::Bottom, 47.0), (Side::Left, 17.0)] {
        let on_side: Vec<[f32; 4]> = dashes.iter().filter(|(_, outer)| *outer == side).map(|(rect, outer)| border_dash_px_box(rect, *outer, 1.5)).collect();
        assert!(on_side.len() >= 2, "{side:?}: {dashes:?}");
        for [x, y, w, h] in on_side {
            let (outer, thickness): (f32, f32) = match side {
                Side::Top => (y, h),
                Side::Bottom => (y + h, h),
                Side::Left => (x, w),
                Side::Right => (x + w, w),
            };
            assert_eq!((outer, thickness), (edge, 2.0), "{side:?}: [{x}, {y}, {w}, {h}]");
        }
    }
}

#[test]
fn bad_spellings_are_refused() {
    let c = gogo_ui::compile("View v { Rectangle r 24x24, border_thickness=1, border_dash=[] }", &|_: &str| None::<String>);
    assert!(c.diags.iter().any(|d| d.code == "G2009"), "{:#?}", c.diags);
    let c = gogo_ui::compile("View v { Rectangle r 24x24, border_thickness=1, border_dash=[4, -1] }", &|_: &str| None::<String>);
    assert!(c.diags.iter().any(|d| d.code == "G2009"), "{:#?}", c.diags);
    let c = gogo_ui::compile("View v { Rectangle r 24x24, border_thickness=1, border_dash=4 }", &|_: &str| None::<String>);
    assert!(c.diags.iter().any(|d| d.code == "G2009"), "{:#?}", c.diags);
    let c = gogo_ui::compile("View v { Label l text=\"x\", border_thickness=1, border_dash=[4, 1] }", &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&c.diags), "any box has a plate — a dashed one too: {:#?}", c.diags);
}

#[test]
fn a_dashed_circle_is_arcs_along_its_ring() {
    let d = draws("View v { Circle c 24x24, halign=left, valign=top, color=#FFFFFFFF, border_thickness=1, border_color=#000000FF, border_dash=[4, 1] }");
    // The disc keeps its fill and loses the solid ring.
    let discs: Vec<Epx> = d.iter().filter_map(|x| if let Draw::Circle { border, .. } = x { Some(*border) } else { None }).collect();
    assert_eq!(discs, vec![Epx(0.0)], "{d:?}");
    let arcs: Vec<(RectEpx, f32, f32, Epx, DashMask)> = d.iter().filter_map(|x| if let Draw::Arc { rect, from, sweep, thickness, dash, .. } = x { Some((*rect, *from, *sweep, *thickness, *dash)) } else { None }).collect();
    // ONE masked full ring: centerline radius 11.5, the dash 4 epx and the
    // period 5 epx as angles.
    let per_epx: f32 = 360.0 / (std::f32::consts::TAU * 11.5);
    assert_eq!(arcs.len(), 1, "{arcs:?}");
    let (rect, from, sweep, thickness, (offset, dash, period)) = arcs[0];
    assert!(rect.w == Epx(24.0) && from == 0.0 && sweep == 360.0 && thickness == Epx(1.0));
    assert!((offset - 0.0).abs() < 0.001 && (dash - 4.0 * per_epx).abs() < 0.01 && (period - 5.0 * per_epx).abs() < 0.01, "{arcs:?}");
    // Two dash/gap pairs: two masks over the same period, the second
    // offset past the first pair.
    let two = draws("View v { Circle c 24x24, halign=left, valign=top, border_thickness=1, border_color=#000000FF, border_dash=[4, 1, 2, 1] }");
    let masks: Vec<DashMask> = two.iter().filter_map(|x| if let Draw::Arc { dash, .. } = x { Some(*dash) } else { None }).collect();
    assert_eq!(masks.len(), 2, "{masks:?}");
    assert!((masks[0].2 - 8.0 * per_epx).abs() < 0.01 && (masks[1].0 - 5.0 * per_epx).abs() < 0.01 && (masks[1].1 - 2.0 * per_epx).abs() < 0.01, "{masks:?}");
    // Without a ring there is nothing to dash.
    let none = draws("View v { Circle c 24x24, color=#FFFFFFFF, border_dash=[4, 1] }");
    assert!(none.iter().all(|x| !matches!(x, Draw::Arc { .. })));
}

#[test]
fn an_arc_dashes_its_own_stroke() {
    // `dash=` in thickness units along the arc's sweep.
    let d = draws("View v { Arc a 40x40, halign=left, valign=top, color=#000000FF, thickness=2, from=90, sweep=180, dash=[3, 1] }");
    let arcs: Vec<(f32, f32, Epx, DashMask)> = d.iter().filter_map(|x| if let Draw::Arc { from, sweep, thickness, dash, .. } = x { Some((*from, *sweep, *thickness, *dash)) } else { None }).collect();
    let per_epx: f32 = 360.0 / (std::f32::consts::TAU * 19.0); // centerline radius 20 - 1
    assert_eq!(arcs.len(), 1, "{arcs:?}");
    let (from, sweep, thickness, (offset, dash, period)) = arcs[0];
    assert!(from == 90.0 && sweep == 180.0 && thickness == Epx(2.0) && offset == 0.0);
    assert!((dash - 6.0 * per_epx).abs() < 0.01 && (period - 8.0 * per_epx).abs() < 0.01, "{arcs:?}");
    // A solid Arc carries no mask.
    let solid = draws("View v { Arc a 40x40, color=#000000FF, thickness=2 }");
    assert!(solid.iter().any(|x| matches!(x, Draw::Arc { dash, .. } if *dash == gogo_ui::draw::SOLID)));
    // The word is the Arc's; a plate dashes with `border_dash=`.
    let c = gogo_ui::compile("View v { Rectangle r 24x24, border_thickness=1, dash=[4, 1] }", &|_: &str| None::<String>);
    assert!(c.diags.iter().any(|d| d.code == "G2002"), "{:#?}", c.diags);
    let c = gogo_ui::compile("View v { Arc a 40x40, thickness=2, dash=4 }", &|_: &str| None::<String>);
    assert!(c.diags.iter().any(|d| d.code == "G2009"), "{:#?}", c.diags);
}
