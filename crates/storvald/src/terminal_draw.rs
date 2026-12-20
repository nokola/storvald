//! Draws a terminal's letters into a `Surface`: each line's backgrounds,
//! then its letters, then the cursor and the scroll thumb.
//!
//! Letters side by side that look the same are one text. A letter of another
//! font, as wide as it likes, is drawn alone at its own place, so it moves
//! none after it; lines and boxes are drawn by `terminal_signs`.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Point;
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use turbodot::gogo::{ClipText, Color_Straight_Srgb_4xU8_RGBA, Draw, NO_KEY, RectEpx, Side, SizeEpx, StrId, SurfaceCommands, TextAlign};
use turbodot::TextPx;
use turbodot::prelude::{Epx, Px, PxPerEpx};

use crate::programs::ConsoleSize;
use crate::terminal_lines::Lines;
use crate::terminal_signs;

/// The font of the letters, and what its name ends in for the others: bold
/// counts 1, italic 2.
const FONT: &str = "res://assets/Roboto Mono Regular.ttf";
const STYLES: [&str; 4] = ["", "#bold", "#italic", "#bold-italic"];

const FONT_SIZE: Epx = Epx(13.0);

/// How high a line is, before it is rounded to whole pixels.
const LINE: Epx = Epx(17.0);

/// The place of one letter on a screen with `px_per_epx` pixels per epx: as
/// wide as the font's letters are drawn there (each 1229 of its 2048 units),
/// so a text of many letters and the letters one by one lie the same.
///
/// Gotcha: the size is the one the text engine draws at (`TextPx::from_epx`),
/// which is cut down to a quarter pixel. Counted as 13 epx, the text of a
/// line can end a letter early at its far end, and a press finds the letter
/// beside it.
pub fn letter_size(px_per_epx: PxPerEpx) -> SizeEpx {
    let font_size: Px = TextPx::from_epx(FONT_SIZE, px_per_epx).font_size;
    SizeEpx { w: font_size * (1229.0 / 2048.0) / px_per_epx, h: (LINE * px_per_epx).round().max(Px(1.0)) / px_per_epx }
}

/// Around the letters. At the right the scroll thumb is in it.
pub const PAD: Epx = Epx(8.0);
const PAD_RIGHT: Epx = Epx(14.0);

/// Where the lines under a letter and through it are, from its place's top.
const UNDER: Epx = Epx(14.0);
const THROUGH: Epx = Epx(9.0);

const NONE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT;
const THUMB: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xE8, 0xE8, 0xEC, 0x38]);

const fn rgb(hex: u32) -> Rgb {
    Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

// The colors of Storvald's pages (`ui/look.gogo`): `$back`, `$ink`, `$pick`.
const BACK: Rgb = rgb(0x17_18_1C);
const INK: Rgb = rgb(0xE8_E8_EC);
const SELECTED: Rgb = rgb(0x2F_4C_7A);

/// The sixteen colors a program names: eight, then their bright ones.
const NAMED: [Rgb; 16] = [
    rgb(0x3A_3D_48),
    rgb(0xE5_6B_6F),
    rgb(0x7F_C9_7F),
    rgb(0xE5_C0_7B),
    rgb(0x6C_9E_F8),
    rgb(0xC6_8A_EE),
    rgb(0x5C_C5_CF),
    rgb(0xC8_CA_D3),
    rgb(0x7A_7D_8A),
    rgb(0xFF_8A_8E),
    rgb(0x9D_E3_9D),
    rgb(0xFF_D8_8F),
    rgb(0x8F_B6_FF),
    rgb(0xDD_A8_FF),
    rgb(0x7F_E0_EA),
    rgb(0xFF_FF_FF),
];

/// How many letters as large as `letter` a Surface of the size `size` shows.
pub fn console_size(size: SizeEpx, letter: SizeEpx) -> ConsoleSize {
    let count = |room: Epx, each: Epx, least: f32| (room / each).floor().clamp(least, 1000.0) as u16;
    ConsoleSize { columns: count(size.w - PAD - PAD_RIGHT, letter.w, 2.0), lines: count(size.h - PAD * 2.0, letter.h, 1.0) }
}

/// The color with the number `at`: the sixteen named ones, a cube of 6 x 6 x
/// 6, 24 grays, and those a terminal has beside them.
pub fn numbered(at: usize) -> Rgb {
    const DIM_FROM: usize = NamedColor::DimBlack as usize;
    const DIM_TO: usize = NamedColor::DimWhite as usize;
    match at {
        0..16 => NAMED[at],
        16..232 => {
            let step = |of: usize| if of == 0 { 0 } else { 55 + 40 * of as u8 };
            let at: usize = at - 16;
            Rgb { r: step(at / 36), g: step(at / 6 % 6), b: step(at % 6) }
        }
        232..256 => {
            let gray: u8 = 8 + 10 * (at - 232) as u8;
            Rgb { r: gray, g: gray, b: gray }
        }
        DIM_FROM..=DIM_TO => dimmed(NAMED[at - DIM_FROM]),
        _ if at == NamedColor::Background as usize => BACK,
        _ if at == NamedColor::DimForeground as usize => dimmed(INK),
        _ => INK,
    }
}

/// `color` as the program means it: one it set itself, else Storvald's.
fn shown(color: Color, set: &Colors) -> Rgb {
    let at: usize = match color {
        Color::Spec(color) => return color,
        Color::Indexed(at) => usize::from(at),
        Color::Named(name) => name as usize,
    };
    set[at].unwrap_or_else(|| numbered(at))
}

/// `color`, a third of the way to the background.
fn dimmed(color: Rgb) -> Rgb {
    let mix = |ink: u8, back: u8| ((u16::from(ink) * 2 + u16::from(back)) / 3) as u8;
    Rgb { r: mix(color.r, BACK.r), g: mix(color.g, BACK.g), b: mix(color.b, BACK.b) }
}

const fn opaque(color: Rgb) -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA([color.r, color.g, color.b, 255])
}

const fn quad(rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA) -> Draw {
    Draw::Quad { rect, color, corner: Epx::ZERO, border: Epx::ZERO, border_color: NONE }
}

/// Whether Roboto Mono has `letter`, so it can be in a text with others.
fn is_in_the_font(letter: char) -> bool {
    matches!(letter, ' '..='~' | '\u{A0}'..='\u{17F}' | '\u{391}'..='\u{3A1}' | '\u{3A3}'..='\u{3C9}' | '\u{400}'..='\u{482}' | '\u{48A}'..='\u{513}' | '\u{1EA0}'..='\u{1EF9}' | '\u{2013}'..='\u{2015}' | '\u{2017}'..='\u{201E}' | '\u{2020}'..='\u{2022}' | '\u{2026}')
}

/// The place of `columns` letters as large as `letter` from `column` on, in
/// the line `line` of those in view.
fn place(letter: SizeEpx, column: usize, line: usize, columns: usize) -> RectEpx {
    RectEpx { x: PAD + letter.w * column as f32, y: PAD + letter.h * line as f32, w: letter.w * columns as f32, h: letter.h }
}

/// The scroll thumb of `lines` in a Surface of the size `size`. `None` while
/// all of them are in view.
pub fn thumb<E: EventListener>(lines: &Lines<E>, size: SizeEpx) -> Option<RectEpx> {
    const WIDTH: Epx = Epx(6.0);
    const LEAST: Epx = Epx(28.0);
    let furthest: f32 = lines.furthest_back() as f32;
    if furthest == 0.0 {
        return None;
    }
    let in_view: f32 = lines.term().screen_lines() as f32;
    let h: Epx = (size.h * (in_view / (in_view + furthest))).max(LEAST).min(size.h);
    let y: Epx = (size.h - h) * (1.0 - lines.back() as f32 / furthest);
    Some(RectEpx { x: size.w - WIDTH - Epx(4.0), y, w: WIDTH, h })
}

/// What gives a letter its colors.
struct Paint<'a> {
    set: &'a Colors,
    selection: Option<SelectionRange>,
    /// The letter a filled cursor is on.
    cursor: Option<Point>,
}

impl Paint<'_> {
    /// The ink of the letter `cell` at `point`, and its background when it
    /// has one of its own.
    fn of(&self, cell: &Cell, point: Point) -> (Rgb, Option<Rgb>) {
        if self.cursor == Some(point) {
            return (BACK, Some(INK));
        }
        let mut ink: Rgb = shown(cell.fg, self.set);
        if cell.flags.contains(Flags::DIM) {
            ink = dimmed(ink);
        }
        let mut back: Option<Rgb> = (cell.bg != Color::Named(NamedColor::Background)).then(|| shown(cell.bg, self.set));
        if cell.flags.contains(Flags::INVERSE) {
            (ink, back) = (back.unwrap_or(BACK), Some(ink));
        }
        if cell.flags.contains(Flags::HIDDEN) {
            ink = back.unwrap_or(BACK);
        }
        if self.selection.is_some_and(|selection| selection.contains(point)) {
            back = Some(SELECTED);
        }
        (ink, back)
    }
}

/// How a letter looks, its background apart.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    ink: Rgb,
    /// Its font among `STYLES`.
    style: usize,
    is_underlined: bool,
    is_struck: bool,
}

/// Letters or signs side by side in one line, to be drawn at once.
struct Run<K> {
    line: usize,
    from: usize,
    /// Where the next one would be.
    end: usize,
    kind: K,
}

impl<K: PartialEq> Run<K> {
    /// Whether the letter in `column` of `line` goes on with it.
    fn takes(&self, line: usize, column: usize, kind: &K) -> bool {
        self.line == line && self.end == column && self.kind == *kind
    }
}

/// Puts the letters into `out`, as few texts as can be.
struct Letters<'o, 'p> {
    out: &'o mut SurfaceCommands<'p>,
    /// How large each letter is.
    letter: SizeEpx,
    fonts: [StrId; 4],
    run: Option<Run<Look>>,
    /// The letters of `run`.
    text: String,
    /// How many blanks it ends in so far that show nothing of their own.
    blanks: usize,
    /// Level lines, as one: a rule across a window is one line.
    level: Option<Run<(char, Rgb)>>,
}

impl Letters<'_, '_> {
    /// Adds the letter `cell`, in `column` of `line`.
    fn add(&mut self, cell: &Cell, line: usize, column: usize, ink: Rgb) {
        let look: Look = Look {
            ink,
            style: usize::from(cell.flags.contains(Flags::BOLD)) + 2 * usize::from(cell.flags.contains(Flags::ITALIC)),
            is_underlined: cell.flags.intersects(Flags::ALL_UNDERLINES) || cell.hyperlink().is_some(),
            is_struck: cell.flags.contains(Flags::STRIKEOUT),
        };
        let letter: char = if cell.c == '\t' { ' ' } else { cell.c };
        if terminal_signs::is_drawn(letter) {
            self.end_run();
            self.add_sign(letter, line, column, ink);
            return;
        }
        self.end_level();
        let is_wide: bool = cell.flags.contains(Flags::WIDE_CHAR);
        // One of a link shows nothing either: a program may take the link on to
        // the end of the line.
        let is_blank: bool = letter == ' ' && cell.zerowidth().is_none_or(<[char]>::is_empty) && !cell.flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
        // A blank goes on with any letters: its ink does not show.
        let goes_on: bool = self.run.as_ref().is_some_and(|run| if is_blank { run.line == line && run.end == column } else { run.takes(line, column, &look) });
        let is_alone: bool = is_wide || !is_in_the_font(letter);
        if !goes_on || is_alone {
            self.end_run();
            if is_blank {
                return;
            }
        }
        let run: &mut Run<Look> = self.run.get_or_insert(Run { line, from: column, end: column, kind: look });
        run.end += if is_wide { 2 } else { 1 };
        self.blanks = if is_blank { self.blanks + 1 } else { 0 };
        self.text.push(letter);
        self.text.extend(cell.zerowidth().into_iter().flatten());
        if is_alone {
            self.end_run();
        }
    }

    fn add_sign(&mut self, sign: char, line: usize, column: usize, ink: Rgb) {
        if !terminal_signs::is_level_line(sign) {
            self.end_level();
            terminal_signs::draw(sign, place(self.letter, column, line, 1), opaque(ink), self.out);
            return;
        }
        if !self.level.as_ref().is_some_and(|level| level.takes(line, column, &(sign, ink))) {
            self.end_level();
        }
        self.level.get_or_insert(Run { line, from: column, end: column, kind: (sign, ink) }).end += 1;
    }

    /// Draws the letters added last.
    fn end_run(&mut self) {
        let Some(Run { line, from, end, kind: look }) = self.run.take() else { return };
        let blanks: usize = std::mem::take(&mut self.blanks);
        let color: Color_Straight_Srgb_4xU8_RGBA = opaque(look.ink);
        let rect: RectEpx = place(self.letter, from, line, end - from - blanks);
        let text: StrId = self.out.text(&self.text[..self.text.len() - blanks]);
        self.text.clear();
        // A little wider: the text's own width is the same sum, rounded.
        self.out.draw(Draw::Text { rect: RectEpx { w: rect.w + self.letter.w, ..rect }, text, key: NO_KEY, font_size: FONT_SIZE, color, halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font: self.fonts[look.style], clip: ClipText::NoClip });
        for (is_there, down) in [(look.is_underlined, UNDER), (look.is_struck, THROUGH)] {
            if is_there {
                self.out.draw(Draw::Line { rect: RectEpx { y: rect.y + down, h: Epx(1.0), ..rect }, color, side: Side::Top });
            }
        }
    }

    /// Draws the level lines added last.
    fn end_level(&mut self) {
        if let Some(Run { line, from, end, kind: (sign, ink) }) = self.level.take() {
            terminal_signs::draw(sign, place(self.letter, from, line, end - from), opaque(ink), self.out);
        }
    }
}

/// Draws the letters of `lines` in view, each as large as `letter`.
/// `is_focused`: it has the keyboard, and its cursor is filled.
pub fn draw<E: EventListener>(lines: &Lines<E>, letter: SizeEpx, is_focused: bool, out: &mut SurfaceCommands<'_>) {
    let term = lines.term();
    let content = term.renderable_content();
    let shape: CursorShape = match content.cursor.shape {
        CursorShape::Hidden => CursorShape::Hidden,
        shape if is_focused => shape,
        _ => CursorShape::HollowBlock,
    };
    let paint: Paint<'_> = Paint { set: content.colors, selection: content.selection, cursor: (shape == CursorShape::Block).then_some(content.cursor.point) };
    let line_in_view = |point: Point| usize::try_from(point.line.0 + content.display_offset as i32).ok().filter(|line| *line < term.screen_lines());

    // Every background first: a letter may reach out of its place.
    let mut fill: Option<Run<Rgb>> = None;
    let mut draw_fill = |fill: Option<Run<Rgb>>| {
        if let Some(Run { line, from, end, kind: color }) = fill {
            out.draw(quad(place(letter, from, line, end - from), opaque(color)));
        }
    };
    for cell in term.grid().display_iter() {
        let (Some(back), Some(line), column) = (paint.of(&cell, cell.point).1, line_in_view(cell.point), cell.point.column.0) else { continue };
        if !fill.as_ref().is_some_and(|fill| fill.takes(line, column, &back)) {
            draw_fill(fill.take());
        }
        fill.get_or_insert(Run { line, from: column, end: column, kind: back }).end += 1;
    }
    draw_fill(fill);

    let fonts: [StrId; 4] = STYLES.map(|style| out.text(&format!("{FONT}{style}")));
    let mut letters: Letters<'_, '_> = Letters { out, letter, fonts, run: None, text: String::new(), blanks: 0, level: None };
    for cell in term.grid().display_iter().filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)) {
        if let Some(line) = line_in_view(cell.point) {
            letters.add(&cell, line, cell.point.column.0, paint.of(&cell, cell.point).0);
        }
    }
    letters.end_run();
    letters.end_level();

    if let Some(line) = line_in_view(content.cursor.point) {
        let at: RectEpx = place(letter, content.cursor.point.column.0, line, 1);
        let ink: Color_Straight_Srgb_4xU8_RGBA = opaque(INK);
        match shape {
            CursorShape::HollowBlock => out.draw(Draw::Quad { rect: at, color: NONE, corner: Epx::ZERO, border: Epx(1.0), border_color: ink }),
            CursorShape::Beam => out.draw(quad(RectEpx { w: Epx(2.0), ..at }, ink)),
            CursorShape::Underline => out.draw(quad(RectEpx { y: at.y + at.h - Epx(2.0), h: Epx(2.0), ..at }, ink)),
            // Filled: in the letter's own colors, above.
            CursorShape::Block | CursorShape::Hidden => {}
        }
    }
    if let Some(rect) = thumb(lines, SizeEpx { w: out.width(), h: out.height() }) {
        out.draw(Draw::Quad { rect, color: THUMB, corner: rect.w / 2.0, border: Epx::ZERO, border_color: NONE });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_known_by_its_number() {
        assert_eq!([numbered(1), numbered(16), numbered(21), numbered(196), numbered(231), numbered(232), numbered(255)], [NAMED[1], rgb(0), rgb(0x00_00_FF), rgb(0xFF_00_00), rgb(0xFF_FF_FF), rgb(0x08_08_08), rgb(0xEE_EE_EE)]);
        assert_eq!([numbered(NamedColor::Foreground as usize), numbered(NamedColor::Background as usize), numbered(NamedColor::Cursor as usize)], [INK, BACK, INK]);
        assert_eq!(numbered(NamedColor::DimRed as usize), dimmed(NAMED[1]));
    }

    #[test]
    fn a_surface_shows_as_many_letters_as_fit() {
        let letter: SizeEpx = letter_size(PxPerEpx(1.0));
        let size = |w: f32, h: f32| console_size(SizeEpx::new(w, h), letter);
        assert_eq!(size(22.0 + 80.0 * letter.w.0 + 0.1, 16.0 + 24.0 * 17.0), ConsoleSize { columns: 80, lines: 24 });
        assert_eq!(size(22.0 + 80.0 * letter.w.0 - 1.0, 16.0 + 24.0 * 17.0 - 1.0), ConsoleSize { columns: 79, lines: 23 });
        assert_eq!(size(0.0, 0.0), ConsoleSize { columns: 2, lines: 1 }, "a pane dragged shut");
    }
}
