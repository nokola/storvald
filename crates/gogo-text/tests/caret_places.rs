//! Where a caret stands in a text of many lines
//! (`TextEngine::caret_places`), on a real font: at the letters as they
//! are drawn.
//!
//! Needed as a file of its own, outside `src`, because it reads the Roboto
//! files in `assets/Fonts` at the top of the repository, and a crates.io
//! package does not carry them (`Cargo.toml`'s `exclude`).

use std::cell::RefCell;

use gogo_text::{EpxMeasure, GlyphQuad, RichInLabel, RunRect, TextEngine, TextPx};
use gogo_ui::field::CaretPlaces;
use gogo_ui::layout::TextMeasure;
use gogo_ui::{Epx, FormatId, LetterRoom, Px, PxPerEpx, RichStr, TextFormat, TextRun};

const ROBOTO: &str = "assets/Fonts/Roboto Regular.ttf";
const ROBOTO_MONO: &str = "assets/Fonts/Roboto Mono Regular.ttf";
const PX_PER_EPX: PxPerEpx = PxPerEpx(1.5);
const FONT_SIZE: Epx = Epx(16.0);

fn engine() -> TextEngine {
    engine_of(ROBOTO)
}

fn engine_of(font: &str) -> TextEngine {
    let path: String = format!("{}/../../{font}", env!("CARGO_MANIFEST_DIR"));
    let bytes: Vec<u8> = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    TextEngine::new([(font, bytes)])
}

/// The places in `text` folded at `width`, and the text's height as a
/// label's measure has it.
fn places(engine: &RefCell<TextEngine>, text: &str, width: Epx) -> (CaretPlaces, Epx) {
    let measure: EpxMeasure<'_> = EpxMeasure { engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO.to_string()), images: &[] };
    let mut out: CaretPlaces = CaretPlaces::default();
    measure.caret_places(text, FONT_SIZE, width, None, &[], &mut out);
    (out, measure.measure(text, FONT_SIZE, Some(width), None).h)
}

/// One place before each letter and one after the last, a line for each
/// line the label has, and the text as tall as the label.
#[test]
fn a_place_for_each_letter_on_the_lines_a_label_has() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let long: String = "Make the boss fire a ring of shots, and let the player dodge them. ".repeat(12);
    for text in ["", "one", "one\n", "\n", "\n\n", "one\n\nthree\n", "a tab\tand another\tone", "many words that fold at this width, more than once", "averyveryverylongwordthatfitsnowhereinthefield", "spaces at the end        ", &long] {
        let (found, tall): (CaretPlaces, Epx) = places(&engine, text, Epx(120.0));
        assert_eq!(found.places.len(), text.chars().count() + 1, "{text:?}");
        assert_eq!(found.places.last().map(|place| place.line as usize + 1), Some(found.line_widths.len()), "{text:?}: the last place is on the last line");
        assert!(found.places.windows(2).all(|pair| pair[0].line < pair[1].line || pair[0].line == pair[1].line && pair[0].x <= pair[1].x), "{text:?}: in reading order: {:?}", found.places);
        let lines: f32 = found.line_widths.len() as f32;
        let sum: Epx = found.pitch * (lines - 1.0) + found.line_height;
        assert!((sum - tall).abs() < Epx(0.01), "{text:?}: {lines} lines are {sum:?} tall, and a label of it {tall:?}");
        assert!(found.line_widths.iter().all(|wide| *wide <= Epx(120.5)), "{text:?}: no line is wider than the field: {:?}", found.line_widths);
    }
}

/// Each letter drawn starts where its place is, on its line: the quads of
/// `shape_into`, which a renderer draws a field's words from.
#[test]
fn the_places_are_where_the_letters_are_drawn() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    // `l` and `H` have their ink a little right of where they start, and
    // no letter here reaches left of its start.
    let text: &str = "lHl Hll HHl lHH\nHl lH\n\nH";
    let (found, _): (CaretPlaces, Epx) = places(&engine, text, Epx(60.0));
    let mut quads: Vec<GlyphQuad> = Vec::new();
    let size: TextPx = TextPx::from_epx(FONT_SIZE, PX_PER_EPX);
    engine.borrow_mut().shape_into(text, size, Some(Epx(60.0) * PX_PER_EPX), Some(ROBOTO), Px(0.0), Px(0.0), Epx(60.0) * PX_PER_EPX, 0, &mut quads);
    let drawn: Vec<(usize, char)> = text.chars().enumerate().filter(|(_, letter)| !letter.is_whitespace()).collect();
    assert_eq!(quads.len(), drawn.len());
    assert!(found.line_widths.len() > 4, "the first paragraph folds: {:?}", found.line_widths);
    for (quad, (index, letter)) in quads.iter().zip(drawn) {
        let place = found.places[index];
        let (x, top): (Px, Px) = (place.x * PX_PER_EPX, found.pitch * place.line as f32 * PX_PER_EPX);
        let bearing: f32 = quad.x.0 - x.0;
        assert!((0.0..4.0).contains(&bearing), "letter {index} `{letter}` is drawn at {:?}, its place is {x:?}", quad.x);
        assert!(quad.y >= top && quad.y.0 < top.0 + found.line_height.0 * PX_PER_EPX.0, "letter {index} `{letter}` is drawn at {:?}, its line starts at {top:?}", quad.y);
    }
}

/// Letters that make one sign have one place, and a right-to-left text has
/// its first letter at the right.
#[test]
fn signs_of_many_letters_and_a_right_to_left_text() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let (accent, _): (CaretPlaces, Epx) = places(&engine, "e\u{301}x", Epx(200.0));
    assert_eq!(accent.places[0].x, accent.places[1].x, "the accent stands with its letter");
    assert!(accent.places[2].x > accent.places[1].x);
    let (hebrew, _): (CaretPlaces, Epx) = places(&engine, "\u{5e9}\u{5dc}\u{5d5}\u{5dd}", Epx(200.0));
    assert_eq!(hebrew.places.len(), 5);
    assert!(hebrew.places[0].x > hebrew.places[3].x && hebrew.places[4].x == Epx::ZERO, "{:?}", hebrew.places);
}

/// Code in a code font has its places counted, with no letter shaped: they are
/// where the letters are drawn.
///
/// Red when a row ends elsewhere than the drawn one, at a word, at a word wider
/// than the row or at the spaces after it, when a letter's place is another, or
/// when its letters are shaped.
#[test]
fn places_that_are_counted_are_where_the_letters_are_drawn() {
    let engine: RefCell<TextEngine> = RefCell::new(engine_of(ROBOTO_MONO));
    let words: [&str; 24] = ["let", "total", "=", "(at + 7)", "[1, 2, \"x\"]", "{", "};", "->", "https://a.b/c?d=e#f", "a-b", "-5", "1.50", "$12", "50%", "don't", "//", "e.g.", "    ", "  ", "C:\\dir", "a_very_long_name_that_fits_in_no_row_of_the_field", "!", "||", "'q'"];
    let size: TextPx = TextPx::from_epx(FONT_SIZE, PX_PER_EPX);
    // Where a letter's ink starts from the letter's own place.
    let ink = |letter: char| {
        let mut quads: Vec<GlyphQuad> = Vec::new();
        engine.borrow_mut().shape_into(&letter.to_string(), size, None, Some(ROBOTO_MONO), Px(0.0), Px(0.0), Px(1000.0), 0, &mut quads);
        (quads[0].x.0, quads[0].y.0)
    };
    let mut seed: usize = 7;
    let mut next = |count: usize| {
        seed = seed.wrapping_mul(48_271) % 2_147_483_647;
        seed % count
    };
    let mut row_count: usize = 0;
    for _ in 0..300 {
        let mut text: String = String::new();
        for _ in 0..next(40) {
            text.push_str(words[next(words.len())]);
            text.push_str(["", " ", " "][next(3)]);
        }
        let width: Epx = [Epx(3.0), Epx(61.0), Epx(150.0), Epx(420.0), Epx(1.0e6)][next(5)];
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
        let mut found: CaretPlaces = CaretPlaces::default();
        engine.borrow_mut().take_work();
        measure.caret_places(&text, FONT_SIZE, width, None, &[], &mut found);
        assert_eq!((found.places.len(), engine.borrow().work().texts_laid_out), (text.len() + 1, 0), "{text:?}");
        let mut quads: Vec<GlyphQuad> = Vec::new();
        engine.borrow_mut().shape_into(&text, size, Some(width * PX_PER_EPX), Some(ROBOTO_MONO), Px(0.0), Px(0.0), width * PX_PER_EPX, 0, &mut quads);
        let drawn: Vec<(usize, char)> = text.chars().enumerate().filter(|(_, letter)| *letter != ' ').collect();
        assert_eq!(quads.len(), drawn.len(), "{text:?}");
        for (quad, (index, letter)) in quads.iter().zip(drawn) {
            let (place, (ink_x, ink_y)) = (found.places[index], ink(letter));
            let (x, y): (f32, f32) = (place.x.0 * PX_PER_EPX.0 + ink_x, found.pitch.0 * place.line as f32 * PX_PER_EPX.0 + ink_y);
            assert!((quad.x.0 - x).abs() < 1.5 && (quad.y.0 - y).abs() < 1.5, "letter {index} `{letter}` of {text:?} at {width:?} is drawn at {:?}, {:?}, not at {x}, {y}", quad.x, quad.y);
        }
        // A row is as wide as its letters, the spaces it ends with left out but
        // for the last one's.
        let last: usize = found.line_widths.len() - 1;
        row_count += last + 1;
        for (row, wide) in found.line_widths.iter().enumerate() {
            let on_row: Vec<usize> = (0..text.len()).filter(|index| found.places[*index].line as usize == row).collect();
            let inked: Option<&usize> = on_row.iter().rev().find(|index| row == last || text.as_bytes()[**index] != b' ');
            let letter: f32 = found.places.windows(2).find(|pair| pair[1].line == pair[0].line).map_or(0.0, |pair| (pair[1].x - pair[0].x).0);
            let wanted: f32 = inked.map_or(0.0, |index| found.places[*index].x.0 + letter);
            assert!(letter == 0.0 || (wide.0 - wanted).abs() < 0.1, "row {row} of {text:?} at {width:?} is {wide:?} wide, not {wanted}");
        }
    }
    assert!(row_count > 2000, "{row_count} rows");
    // A tab goes to the next of the columns 4 letters apart.
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
    let mut found: CaretPlaces = CaretPlaces::default();
    measure.caret_places("a\tbcdef", FONT_SIZE, Epx(1000.0), None, &[], &mut found);
    let x = |place: usize| found.places[place].x;
    assert!((x(2) - x(1) * 4.0).abs() < Epx(0.1) && (x(6) - x(1) * 8.0).abs() < Epx(0.1), "{:?}", found.places);
}

/// A text with rooms after some of its letters (`LetterRoom`) has its places
/// where its letters are drawn, in a code font, where they are counted, and in
/// one that is shaped: the squares beside the colors of a code stand in such
/// rooms.
///
/// Red when a caret's place and the letter after it are a room apart, or when a
/// row ends at another letter than the drawn one.
#[test]
fn places_with_rooms_are_where_the_letters_are_drawn() {
    let size: TextPx = TextPx::from_epx(FONT_SIZE, PX_PER_EPX);
    let words: [&str; 10] = ["background=", "#5B8CFF", "$accent,", "{", "caf\u{e9}", "a_long_name_that_goes_in_no_row_of_it", "\"x\"", "=", "[white@0,", "\t"];
    for font in [ROBOTO_MONO, ROBOTO] {
        let engine: RefCell<TextEngine> = RefCell::new(engine_of(font));
        let mut seed: usize = 11;
        let mut next = |count: usize| {
            seed = seed.wrapping_mul(48_271) % 2_147_483_647;
            seed % count
        };
        let (mut room_count, mut row_count): (usize, usize) = (0, 0);
        for _ in 0..120 {
            let text: String = (0..1 + next(12)).map(|_| format!("{}{}", words[next(words.len())], ["", " "][next(2)])).collect();
            let rooms: Vec<LetterRoom> = text.char_indices().filter(|_| next(7) == 0).map(|(at, _)| LetterRoom { at: at as u32, room: Epx(16.0) }).collect();
            let width: Epx = [Epx(90.0), Epx(200.0), Epx(1.0e6)][next(3)];
            let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PX_PER_EPX, font: Some(font.to_string()), images: &[] };
            let mut found: CaretPlaces = CaretPlaces::default();
            measure.caret_places(&text, FONT_SIZE, width, None, &rooms, &mut found);
            let (runs, formats): ([TextRun; 1], [TextFormat; 1]) = ([TextRun { len: text.len() as u32, format: FormatId::FIRST }], [TextFormat::PLAIN]);
            let rich: RichStr<'_> = RichStr::new(&text, &runs, &formats).expect("one run over the text").with_rooms(&rooms);
            let mut quads: Vec<GlyphQuad> = Vec::new();
            let mut rects: Vec<RunRect> = Vec::new();
            engine.borrow_mut().shape_rich_into(RichInLabel { rich, size, font: Some(font), px_per_epx: PX_PER_EPX, scale: 1.0 }, Some(width * PX_PER_EPX), Px(0.0), Px(0.0), width * PX_PER_EPX, 0, &mut quads, &mut rects);
            let drawn: Vec<(usize, char)> = text.chars().enumerate().filter(|(_, letter)| !letter.is_whitespace()).collect();
            assert_eq!(quads.len(), drawn.len(), "{text:?}");
            for (quad, (index, letter)) in quads.iter().zip(drawn) {
                let place = found.places[index];
                let (x, top): (f32, f32) = ((place.x * PX_PER_EPX).0, (found.pitch * place.line as f32 * PX_PER_EPX).0);
                assert!((-2.0..6.0).contains(&(quad.x.0 - x)), "{font}: letter {index} `{letter}` of {text:?} with {rooms:?} at {width:?} is drawn at {:?}, its place is {x}", quad.x);
                assert!(quad.y.0 >= top - 1.0 && quad.y.0 < top + (found.pitch * PX_PER_EPX).0, "{font}: letter {index} `{letter}` of {text:?} with {rooms:?} at {width:?} is drawn at {:?}, its row starts at {top}", quad.y);
            }
            (room_count, row_count) = (room_count + rooms.len(), row_count + found.line_widths.len());
        }
        assert!(room_count > 300 && row_count > 250, "{room_count} rooms, {row_count} rows");
    }
}
