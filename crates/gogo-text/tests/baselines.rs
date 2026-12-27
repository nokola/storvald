//! `valign=baseline` in a real font: texts of different sizes in one Row
//! stand on one row of pixels, at every scaling of the screen.
//!
//! Needed as a file of its own, outside `src`, because it reads the Roboto
//! files in `assets/Fonts` at the top of the repository, and a crates.io
//! package does not carry them (`Cargo.toml`'s `exclude`).

use std::cell::RefCell;

use gogo_text::{EpxMeasure, GlyphQuad, RichInLabel, RunRect, TextEngine, TextPx};
use gogo_ui::draw::{Draw, TextAlign};
use gogo_ui::layout::TextMeasure;
use gogo_ui::runtime::Runtime;
use gogo_ui::{Epx, KeptFrame, NO_STR, Px, PxPerEpx, RectEpx, RichText, compile};

const REGULAR: &str = "Roboto Regular";

fn engine() -> TextEngine {
    let file = |name: &str| std::fs::read(format!("{}/../../assets/Fonts/{name}.ttf", env!("CARGO_MANIFEST_DIR"))).expect("font");
    TextEngine::new([(REGULAR, file(REGULAR)), ("Roboto Bold", file("Roboto Bold"))])
}

/// The row of pixels under the lowest ink of `glyphs`: where flat letters
/// (H, M) stand.
fn ink_bottom(glyphs: &[GlyphQuad]) -> Px {
    glyphs.iter().map(|glyph| glyph.y + glyph.h).fold(Px(f32::MIN), Px::max)
}

/// Every text of a Row stands on one row of pixels, whatever its size, its
/// weight, its box and where the Row is: the letters as a renderer draws
/// them are looked at, at eight scalings.
///
/// Red when a text is placed by its baseline in epx, or the line is not on a
/// whole pixel: at 125 and 150 % one of two texts is rounded up and the other
/// down.
#[test]
fn texts_of_a_row_stand_on_one_row_of_pixels() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let mut texts_seen: usize = 0;
    for scaling in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.625, 3.0] {
        let px_per_epx: PxPerEpx = PxPerEpx(scaling);
        // Half a pixel down too, where the last digit of a sum says whether a
        // text is rounded up or down.
        for top in [0.0, 0.3, 3.7, 11.1].into_iter().chain((0..24).map(|pixels| (pixels as f32 + 0.5) / scaling)) {
            let src: String = format!(
                "View v {{\n Column page padding_top={top}, halign=left, valign=top {{\n  Row row {{\n   Label title text=\"HMH\", font_size=13, valign=baseline\n   Label small text=\"HMH\", font_size=12, valign=baseline\n   Label tiny text=\"HMH\", font_size=11, valign=baseline\n   Label bold text=\"HMH\", font_size=16, font_weight=bold, valign=baseline\n   Label large text=\"HMH\", font_size=27, valign=baseline\n   Button ok text=\"HMH\", font_size=12, padding=6, valign=baseline\n   Input field text=\"HMH\", font_size=13, width=90, height=31, valign=baseline\n   Label folded text=\"HMH HMH\", font_size=12, width=40, wrap=true, valign=baseline\n   Label rich text=\"HMH\", font_size=12, valign=baseline\n  }}\n }}\n}}\n"
            );
            let built = compile(&src, &|_| None);
            assert!(!gogo_ui::has_errors(&built.diags), "{:#?}", built.diags);
            let (mut page, mut runtime) = (built.page, Runtime::new(&compile(&src, &|_| None).page));
            let rich = page.find("rich").expect("a label");
            let mut words: RichText = RichText::new();
            words.push("HMH");
            runtime.set_rich(&mut page, rich, words.as_rich_str());
            let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx, font: Some(REGULAR.to_string()), images: &[] };
            let (mut kept, mut draws): (KeptFrame, Vec<Draw>) = (KeptFrame::default(), Vec::new());
            kept.frame_retained(&mut runtime, &mut page, RectEpx::new(0.0, 0.0, 900.0, 300.0), &measure, &mut draws, None);
            let mut stands: Vec<(Epx, Px)> = Vec::new();
            for draw in &draws {
                let Draw::Text { rect, text, font_size, valign, wrap, font, .. } = draw else { continue };
                // As `gogo_wgpu::UiRenderer` places a text.
                let (text, font): (&str, &str) = (page.str(*text), if *font == NO_STR { REGULAR } else { page.str(*font) });
                let size: TextPx = TextPx::from_epx(*font_size, px_per_epx);
                let max_width: Option<Px> = wrap.then(|| rect.w * px_per_epx);
                let mut engine = engine.borrow_mut();
                let tall: Px = engine.measure(text, size, max_width, Some(font)).h;
                let (y, h): (Px, Px) = (rect.y * px_per_epx, rect.h * px_per_epx);
                let y: Px = match valign {
                    TextAlign::Start => y,
                    TextAlign::Center => y + (h - tall) / 2.0,
                    TextAlign::End => y + h - tall,
                };
                let mut glyphs: Vec<GlyphQuad> = Vec::new();
                engine.shape_into(text, size, max_width, Some(font), Px(0.0), y, rect.w * px_per_epx, 0, &mut glyphs);
                // The first line alone: its letters are the ones over the
                // second line's.
                let first: Px = glyphs.first().expect("letters").y + glyphs[0].h;
                glyphs.retain(|glyph| (glyph.y + glyph.h - first).abs() < Px(3.0));
                stands.push((*font_size, ink_bottom(&glyphs)));
            }
            assert_eq!(stands.len(), 8, "{stands:?}");
            assert!(stands.iter().all(|(_, bottom)| *bottom == stands[0].1), "at {scaling}, {top} down: {stands:?}");
            texts_seen += stands.len();
            // The rich one is drawn by runs: where the measure says.
            let (title, rich) = (kept.rects()[page.find("title").expect("a label").index()], kept.rects()[rich.index()]);
            let (of_title, of_rich): (Epx, Epx) = (measure.first_baseline("HMH", Epx(13.0), None, None), measure.first_baseline_rich(words.as_rich_str(), Epx(12.0), None, None));
            assert!(((title.y + of_title) - (rich.y + of_rich)).abs() < Epx(0.001), "at {scaling}: {title:?} {rich:?}");
        }
    }
    assert_eq!(texts_seen, 8 * 28 * 8);
}

/// Two words of one line stand on one row of pixels wherever their row has
/// moved to, also where each comes at half a pixel but for the last digit of
/// a sum: plain words and a rich one.
///
/// Red when a text's top is rounded as it comes: one of the two goes up and
/// the other down. Seen at 125 % in Storvald's side pane.
#[test]
fn the_texts_of_a_moved_row_stand_on_one_row_of_pixels() {
    let mut engine: TextEngine = engine();
    let mut words: RichText = RichText::new();
    words.push("HMH");
    let mut looked_at: usize = 0;
    for scaling in [1.0, 1.25, 1.5, 1.75, 2.625] {
        let px_per_epx: PxPerEpx = PxPerEpx(scaling);
        let (large, small): (TextPx, TextPx) = (TextPx::from_epx(Epx(13.0), px_per_epx), TextPx::from_epx(Epx(12.0), px_per_epx));
        let font: Option<&str> = Some(REGULAR);
        let apart: Px = engine.first_baseline("HMH", large, None, font) - engine.first_baseline("HMH", small, None, font);
        for eighth in -8..=8 {
            for last_digits in [Px(-1e-4), Px::ZERO, Px(1e-4)] {
                let top: Px = Px(368.0 + eighth as f32 / 8.0);
                let of_large: Px = ink_bottom(&engine.shape("HMH", large, None, font, Px::ZERO, top, Px::ZERO, 0));
                let of_small: Px = ink_bottom(&engine.shape("HMH", small, None, font, Px::ZERO, top + apart + last_digits, Px::ZERO, 0));
                let rich: RichInLabel<'_> = RichInLabel { rich: words.as_rich_str(), size: small, font, px_per_epx, scale: 1.0 };
                let (mut glyphs, mut rects): (Vec<GlyphQuad>, Vec<RunRect>) = (Vec::new(), Vec::new());
                engine.shape_rich_into(rich, None, Px::ZERO, top + apart + last_digits, Px::ZERO, 0, &mut glyphs, &mut rects);
                assert_eq!((of_small, ink_bottom(&glyphs)), (of_large, of_large), "at {scaling}, a row at {top:?}, {last_digits:?} beside");
                looked_at += 1;
            }
        }
    }
    assert_eq!(looked_at, 5 * 17 * 3);
}

/// The baseline the engine answers is where its letters are: for a text of
/// one line, of many, of several thousand letters, and with none.
#[test]
fn a_baseline_is_where_the_letters_stand() {
    let mut engine: TextEngine = engine();
    let long: String = "HMH MHM ".repeat(900);
    for font_size in [9.0, 12.0, 13.0, 15.0, 19.0, 24.0, 39.0] {
        let size: TextPx = TextPx { font_size: Px(font_size), line_gap: Px(2.0), letter_spacing: Px::ZERO };
        for (text, max_width) in [("HMH", None), ("HMH\nHMH", None), ("HMH HMH HMH", Some(Px(font_size * 3.0))), (long.as_str(), Some(Px(600.0)))] {
            let baseline: Px = engine.first_baseline(text, size, max_width, Some(REGULAR));
            let mut glyphs: Vec<GlyphQuad> = Vec::new();
            engine.shape_into(text, size, max_width, Some(REGULAR), Px(0.0), Px(0.0), Px(600.0), 0, &mut glyphs);
            assert_eq!(baseline, ink_bottom(&glyphs[..3]), "{font_size}: {:.20}", text);
            assert_eq!(baseline, engine.first_baseline(text, size, max_width, Some(REGULAR)), "kept");
        }
        assert_eq!(engine.first_baseline("", size, None, Some(REGULAR)), engine.first_baseline("HMH", size, None, Some(REGULAR)), "an empty field's");
    }
}
