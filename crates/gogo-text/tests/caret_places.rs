//! Where a caret stands in a text of many lines
//! (`TextEngine::caret_places`), on a real font: at the letters as they
//! are drawn.
//!
//! Needed as a file of its own, outside `src`, because it reads the Roboto
//! files in `assets/Fonts` at the top of the repository, and a crates.io
//! package does not carry them (`Cargo.toml`'s `exclude`).

use std::cell::RefCell;

use gogo_text::{EpxMeasure, GlyphQuad, TextEngine, TextPx};
use gogo_ui::field::CaretPlaces;
use gogo_ui::layout::TextMeasure;
use gogo_ui::{Epx, Px, PxPerEpx};

const ROBOTO: &str = "assets/Fonts/Roboto Regular.ttf";
const PX_PER_EPX: PxPerEpx = PxPerEpx(1.5);
const FONT_SIZE: Epx = Epx(16.0);

fn engine() -> TextEngine {
    let path: String = format!("{}/../../{ROBOTO}", env!("CARGO_MANIFEST_DIR"));
    let bytes: Vec<u8> = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    TextEngine::new([(ROBOTO, bytes)])
}

/// The places in `text` folded at `width`, and the text's height as a
/// label's measure has it.
fn places(engine: &RefCell<TextEngine>, text: &str, width: Epx) -> (CaretPlaces, Epx) {
    let measure: EpxMeasure<'_> = EpxMeasure { engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO.to_string()), images: &[] };
    let mut out: CaretPlaces = CaretPlaces::default();
    measure.caret_places(text, FONT_SIZE, width, None, &mut out);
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
