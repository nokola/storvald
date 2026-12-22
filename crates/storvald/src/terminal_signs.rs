//! Lines, boxes, blocks and dots of a terminal, drawn and not written.
//!
//! Needed because Roboto Mono has none of them, and another font's are as
//! wide as that font's letters: the lines of a box would not meet.

use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw, RectEpx, Side, SurfaceCommands};
use turbodot::prelude::Epx;

use crate::terminal_draw::line_width;

/// The first of the signs made of lines (Unicode's "Box Drawing").
const LINES_FROM: u32 = 0x2500;

/// What each of the 128 signs made of lines has from its middle to its left,
/// its right, its top and its bottom: 0 nothing, 1 a line, 2 a thick one, 3
/// two lines. A dashed line counts as a whole one. The three slanted signs
/// have none here (`slants`).
const ARMS: [&[u8; 4]; 128] = [
    b"1100", b"2200", b"0011", b"0022", b"1100", b"2200", b"0011", b"0022", b"1100", b"2200", b"0011", b"0022", b"0101", b"0201", b"0102", b"0202", //
    b"1001", b"2001", b"1002", b"2002", b"0110", b"0210", b"0120", b"0220", b"1010", b"2010", b"1020", b"2020", b"0111", b"0211", b"0121", b"0112", //
    b"0122", b"0221", b"0212", b"0222", b"1011", b"2011", b"1021", b"1012", b"1022", b"2021", b"2012", b"2022", b"1101", b"2101", b"1201", b"2201", //
    b"1102", b"2102", b"1202", b"2202", b"1110", b"2110", b"1210", b"2210", b"1120", b"2120", b"1220", b"2220", b"1111", b"2111", b"1211", b"2211", //
    b"1121", b"1112", b"1122", b"2121", b"1221", b"2112", b"1212", b"2221", b"2212", b"2122", b"1222", b"2222", b"1100", b"2200", b"0011", b"0022", //
    b"3300", b"0033", b"0301", b"0103", b"0303", b"3001", b"1003", b"3003", b"0310", b"0130", b"0330", b"3010", b"1030", b"3030", b"0311", b"0133", //
    b"0333", b"3011", b"1033", b"3033", b"3301", b"1103", b"3303", b"3310", b"1130", b"3330", b"3311", b"1133", b"3333", b"0101", b"1001", b"1010", //
    b"0110", b"0000", b"0000", b"0000", b"1000", b"0010", b"0100", b"0001", b"2000", b"0020", b"0200", b"0002", b"1200", b"0012", b"2100", b"0021", //
];

/// How far from the middle each line of a double one is, in thin lines.
const DOUBLE_APART: f32 = 1.5;

/// Whether `draw` draws `sign`.
pub fn is_drawn(sign: char) -> bool {
    matches!(sign, '\u{2500}'..='\u{259F}' | '\u{2800}'..='\u{28FF}' | '\u{23BF}')
}

/// Whether `sign` is a level line from edge to edge, so a run of them is one
/// line.
pub fn is_level_line(sign: char) -> bool {
    matches!(sign, '\u{2500}' | '\u{2501}' | '\u{2550}')
}

/// Draws `sign`, one `is_drawn` says yes to, over `cell`, the place of one
/// letter or, for a level line, of a run of them.
pub fn draw(sign: char, cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    match sign {
        // The corner under which Claude Code writes what a tool said.
        '\u{23BF}' => lines(b"0110", cell, color, out),
        '\u{256D}'..='\u{2570}' => round_corner(sign, cell, color, out),
        '\u{2571}'..='\u{2573}' => slants(sign, cell, color, out),
        '\u{2500}'..='\u{257F}' => lines(ARMS[(sign as u32 - LINES_FROM) as usize], cell, color, out),
        '\u{2580}'..='\u{259F}' => blocks(sign, cell, color, out),
        _ => dots(sign, cell, color, out),
    }
}

/// A part of `cell`, from (`x0`, `y0`) to (`x1`, `y1`), each from 0 to 1.
fn part(cell: RectEpx, x0: f32, y0: f32, x1: f32, y1: f32) -> RectEpx {
    RectEpx { x: cell.x + cell.w * x0, y: cell.y + cell.h * y0, w: cell.w * (x1 - x0), h: cell.h * (y1 - y0) }
}

fn fill(rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    out.draw(Draw::Quad { rect, color, corner: Epx::ZERO, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
}

/// The lines from the middle of `cell` that `arms` names, as in `ARMS`.
fn lines(arms: &[u8; 4], cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    let (middle_x, middle_y): (Epx, Epx) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    let thin: Epx = line_width(cell);
    for (at, arm) in arms.iter().enumerate() {
        let is_level: bool = at < 2;
        let (thickness, places): (f32, &[f32]) = match arm {
            b'1' => (1.0, &[0.0]),
            b'2' => (2.0, &[0.0]),
            b'3' => (1.0, &[-DOUBLE_APART, DOUBLE_APART]),
            _ => continue,
        };
        // A little past the middle, so two lines that meet there leave no
        // notch.
        let (thickness, past): (Epx, Epx) = (thin * thickness, thin * (thickness / 2.0));
        for place in places {
            let across: Epx = thin * *place - past;
            let rect: RectEpx = match at {
                0 => RectEpx { x: cell.x, y: middle_y + across, w: cell.w / 2.0 + past, h: thickness },
                1 => RectEpx { x: middle_x - past, y: middle_y + across, w: cell.w / 2.0 + past, h: thickness },
                2 => RectEpx { x: middle_x + across, y: cell.y, w: thickness, h: cell.h / 2.0 + past },
                _ => RectEpx { x: middle_x + across, y: middle_y - past, w: thickness, h: cell.h / 2.0 + past },
            };
            out.draw(Draw::Line { rect, color, side: if is_level { Side::Top } else { Side::Left } });
        }
    }
}

/// `╭`, `╮`, `╯` or `╰`: the corner of a round box that is larger than
/// `cell`, cut at its edges.
fn round_corner(sign: char, cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    let thin: Epx = line_width(cell);
    let half: Epx = thin / 2.0;
    let (middle_x, middle_y): (Epx, Epx) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    let (is_left, is_top): (bool, bool) = (matches!(sign, '\u{256D}' | '\u{2570}'), matches!(sign, '\u{256D}' | '\u{256E}'));
    let (w, h): (Epx, Epx) = (cell.w * 2.0, cell.h * 2.0);
    let rect: RectEpx = RectEpx { x: if is_left { middle_x - half } else { middle_x + half - w }, y: if is_top { middle_y - half } else { middle_y + half - h }, w, h };
    let radius: Epx = cell.w / 2.0;
    let corner = |is_it: bool| if is_it { radius } else { Epx::ZERO };
    out.draw(Draw::ClipPush(cell));
    out.draw(Draw::QuadCorners { rect, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, corners: [corner(is_left && is_top), corner(!is_left && is_top), corner(!is_left && !is_top), corner(is_left && !is_top)], border: thin, border_color: color });
    out.draw(Draw::ClipPop);
}

/// `╱`, `╲` or `╳`: a line through the middle, turned.
fn slants(sign: char, cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    let (cx, cy): (Epx, Epx) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
    let length: f32 = cell.w.0.hypot(cell.h.0);
    let thin: Epx = line_width(cell);
    let lean: f32 = cell.w.0.atan2(cell.h.0).to_degrees();
    for (is_it, angle) in [(sign != '\u{2572}', lean), (sign != '\u{2571}', -lean)] {
        if is_it {
            out.draw(Draw::RotatePush { angle, cx, cy });
            fill(RectEpx { x: cx - thin / 2.0, y: cy - Epx(length / 2.0), w: thin, h: Epx(length) }, color, out);
            out.draw(Draw::RotatePop);
        }
    }
}

/// A block: a part of the letter's place, filled.
fn blocks(sign: char, cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    let at: u32 = sign as u32;
    match at {
        0x2580 => fill(part(cell, 0.0, 0.0, 1.0, 0.5), color, out),
        // From the bottom, an eighth more each, to the whole of it.
        0x2581..=0x2588 => fill(part(cell, 0.0, 1.0 - (at - 0x2580) as f32 / 8.0, 1.0, 1.0), color, out),
        // From the left, an eighth less each.
        0x2589..=0x258F => fill(part(cell, 0.0, 0.0, (0x2590 - at) as f32 / 8.0, 1.0), color, out),
        0x2590 => fill(part(cell, 0.5, 0.0, 1.0, 1.0), color, out),
        // Shades: a quarter, a half, three quarters of the color.
        0x2591..=0x2593 => {
            let [red, green, blue, alpha]: [u8; 4] = color.0;
            fill(cell, Color_Straight_Srgb_4xU8_RGBA([red, green, blue, (u32::from(alpha) * (at - 0x2590) / 4) as u8]), out);
        }
        0x2594 => fill(part(cell, 0.0, 0.0, 1.0, 0.125), color, out),
        0x2595 => fill(part(cell, 0.875, 0.0, 1.0, 1.0), color, out),
        _ => {
            /// The quarters of each: 1 top left, 2 top right, 4 bottom left,
            /// 8 bottom right.
            const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
            let quarters: u8 = QUARTERS[(at - 0x2596) as usize];
            for (quarter, x, y) in [(1, 0.0, 0.0), (2, 0.5, 0.0), (4, 0.0, 0.5), (8, 0.5, 0.5)] {
                if quarters & quarter != 0 {
                    fill(part(cell, x, y, x + 0.5, y + 0.5), color, out);
                }
            }
        }
    }
}

/// A letter of Braille: programs draw a turning wheel with them.
fn dots(sign: char, cell: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
    /// The place of each dot, by its bit: column, line.
    const PLACES: [(f32, f32); 8] = [(0.0, 0.0), (0.0, 1.0), (0.0, 2.0), (1.0, 0.0), (1.0, 1.0), (1.0, 2.0), (0.0, 3.0), (1.0, 3.0)];
    let bits: u32 = sign as u32 - 0x2800;
    let size: Epx = cell.w * 0.25;
    for (at, (column, line)) in PLACES.into_iter().enumerate() {
        if bits & (1 << at) != 0 {
            let (x, y): (Epx, Epx) = (cell.x + cell.w * (0.28 + 0.44 * column) - size / 2.0, cell.y + cell.h * (0.2 + 0.2 * line) - size / 2.0);
            out.draw(Draw::Circle { rect: RectEpx { x, y, w: size, h: size }, color, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is written by hand: each sign has the lines its name says.
    #[test]
    fn each_sign_has_its_lines() {
        let arms = |sign: char| std::str::from_utf8(ARMS[(sign as u32 - LINES_FROM) as usize]).expect("numbers");
        assert_eq!(['─', '│', '┌', '┐', '└', '┘', '├', '┤', '┬', '┴', '┼'].map(arms), ["1100", "0011", "0101", "1001", "0110", "1010", "0111", "1011", "1101", "1110", "1111"]);
        assert_eq!(['━', '┃', '┏', '┛', '┣', '┳', '╋', '┿', '╂'].map(arms), ["2200", "0022", "0202", "2020", "0222", "2202", "2222", "2211", "1122"]);
        assert_eq!(['═', '║', '╔', '╗', '╚', '╝', '╠', '╣', '╦', '╩', '╬', '╪', '╫'].map(arms), ["3300", "0033", "0303", "3003", "0330", "3030", "0333", "3033", "3303", "3330", "3333", "3311", "1133"]);
        assert_eq!(['╴', '╵', '╶', '╷', '╸', '╹', '╺', '╻', '╼', '╿'].map(arms), ["1000", "0010", "0100", "0001", "2000", "0020", "0200", "0002", "1200", "0021"]);
        assert!(['╱', '╲', '╳'].map(arms) == ["0000"; 3] && ARMS.iter().filter(|arms| **arms == b"0000").count() == 3);
    }
}
