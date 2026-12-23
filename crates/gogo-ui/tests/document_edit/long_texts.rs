//! Texts longer than an `Epx` counts exactly, 16 million: where their rows,
//! carets and links are, and the numbers of their lines (docs/todo-richtext.md,
//! RT36).

use super::*;

/// The number a shown row says and how far down it is drawn.
fn rows(fx: &Fx) -> Vec<(usize, f32)> {
    fx.draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::RichText { rect, rich, .. } => Some((fx.page.rich(*rich).text().split(' ').next().and_then(|number| number.parse().ok()).expect("a row says its number"), rect.y.0)),
            _ => None,
        })
        .collect()
}

/// Every row shown is the one after the row above it, 25 lower.
fn assert_rows_are_in_place(fx: &Fx, about: &str) {
    let rows: Vec<(usize, f32)> = rows(fx);
    assert!(rows.len() >= 3, "{about}: {rows:?}");
    for pair in rows.windows(2) {
        assert_eq!((pair[1].0 - pair[0].0, pair[1].1 - pair[0].1), (1, 25.0), "{about}: {rows:?}");
    }
}

/// `count` lines that say their number, `000000 x`, and no line after them.
fn numbered(count: usize) -> String {
    let mut text: String = (0..count).map(|line| format!("{line:06} x\n")).collect();
    text.pop();
    text
}

/// Seven hundred thousand rows are 25 apart to the last one, 17 million down:
/// typed at, clicked and walked over as at the text's start.
///
/// Red when rows near the end of a long file are drawn over each other, or a
/// click there goes to the row beside the mouse.
#[test]
fn the_rows_at_the_end_of_a_long_text_are_in_place() {
    const LINES: usize = 700_000;
    let text: String = numbered(LINES);
    for wraps in [false, true] {
        let mut fx: Fx = if wraps { Fx::folded_at(&text, 0) } else { Fx::at(&text, 0) };
        let doc: NodeId = fx.doc();
        fx.key(Key::End, Mods::CTRL);
        assert_eq!(rows(&fx).last().map(|row| row.0), Some(LINES - 1), "the last row");
        assert_rows_are_in_place(&fx, "at the end");
        for _ in 0..6 {
            fx.key(Key::Up, Mods::NONE);
            assert_rows_are_in_place(&fx, "going up");
            let caret: RectEpx = fx.carets()[0];
            assert!(rows(&fx).iter().any(|row| (row.1 - caret.y.0).abs() < 2.0), "the caret is in a row: {caret:?}");
        }
        for (row, y) in rows(&fx) {
            for y in [y + 1.0, y + 24.0].into_iter().filter(|y| (0.0..100.0).contains(y)) {
                fx.mouse(Phase::Down, PointEpx::new(24.0, y), 1.0, Mods::NONE);
                fx.mouse(Phase::Up, PointEpx::new(24.0, y), 0.1, Mods::NONE);
                assert_eq!(fx.rt.selection_start(doc), Some(SourceByte(row * 9 + 2)), "a click at {y}, in row {row}");
            }
        }
        fx.key(Key::End, Mods::NONE);
        fx.key(Key::Char('y'), Mods::NONE);
        assert_rows_are_in_place(&fx, "a letter typed");
        assert_eq!(fx.lines().iter().filter(|line| line.ends_with(" xy")).count(), 1);
    }
}

/// Scrolled over the place where a Document starts to count anew, 1,048,576
/// down, each row, the caret and what is selected are where the scroll puts
/// them.
///
/// Red when the text jumps there, or marks and carets stay behind their words.
#[test]
fn nothing_jumps_where_the_count_of_a_long_text_starts_anew() {
    const LINE_AT: usize = 1_048_576 / 25;
    let text: String = numbered(LINE_AT + 40);
    for wraps in [false, true] {
        let mut fx: Fx = if wraps { Fx::folded_at(&text, 0) } else { Fx::at(&text, 0) };
        let doc: NodeId = fx.doc();
        fx.rt.select_places(doc, SourceByte((LINE_AT - 2) * 9 + 1)..SourceByte((LINE_AT + 3) * 9 + 3));
        fx.frame();
        let start: f32 = ((LINE_AT - 6) * 25) as f32;
        for step in (0..40).chain((0..40).rev()) {
            let scroll: f32 = start + step as f32 * 7.0;
            fx.rt.set_scroll(doc, PointEpx::new(0.0, scroll));
            fx.frame();
            assert_eq!(fx.rt.scroll_of(doc).y, Epx(scroll));
            let rows: Vec<(usize, f32)> = rows(&fx);
            assert!(rows.len() >= 4 && rows.iter().all(|(row, y)| *y == (row * 25) as f32 - scroll), "scrolled to {scroll}: {rows:?}");
            let mut marked: Vec<f32> = rows.iter().filter(|(row, _)| (LINE_AT - 2..=LINE_AT + 3).contains(row)).map(|row| row.1).collect();
            assert_eq!(fx.marks().iter().map(|mark| mark.y.0).collect::<Vec<f32>>(), marked, "the marks are under their words, scrolled to {scroll}");
            marked.retain(|y| *y == ((LINE_AT + 3) * 25) as f32 - scroll);
            assert_eq!(fx.carets().iter().map(|caret| caret.y.0).collect::<Vec<f32>>(), marked, "the caret is in its row, scrolled to {scroll}");
        }
    }
}

/// A link of a long Markdown text is pressed where its words show, before and
/// after the place where the Document starts to count anew.
///
/// Red when a press there does nothing, or opens the link of another row.
#[cfg(feature = "markdown")]
#[test]
fn a_link_far_down_a_markdown_text_is_where_it_shows() {
    let source: String = (0..30_000).map(|part| format!("[{part:06} link](https://example.com/{part})\n\n")).collect();
    let mut fx: Fx = Fx::of("View v {\n    Document doc width=400, height=100, font_size=20, on:run_activate=pressed\n}\n");
    let doc: NodeId = fx.doc();
    fx.rt.set_markdown(&mut fx.page, doc, &source);
    fx.frame();
    let mut pressed: Vec<usize> = Vec::new();
    for step in 0..60 {
        fx.rt.set_scroll(doc, PointEpx::new(0.0, 1_047_900.0 + step as f32 * 23.0));
        fx.frame();
        for (row, y) in rows(&fx).into_iter().filter(|(_, y)| (0.0..75.0).contains(y)) {
            let at: PointEpx = PointEpx::new(30.0, y + 12.0);
            for (phase, after) in [(Phase::Down, 1.0), (Phase::Up, 0.1)] {
                fx.now += after;
                let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &fx.text, Touch::mouse(phase, at, fx.now, Buttons::PRIMARY));
                for event in &events {
                    if let EventKind::RunActivate(link) = event.kind {
                        assert_eq!(fx.rt.link_url(&fx.page, doc, link), Some(format!("https://example.com/{row}")).as_deref(), "row {row} at {y}");
                        pressed.push(row);
                    }
                }
            }
        }
    }
    pressed.dedup();
    assert!(pressed.len() > 30, "{pressed:?}");
}

/// Each line's number counts the lines of the text, not the pieces a very long
/// one is cut into, also after an edit made such a line, cut it or took it away.
///
/// Red when the lines after a very long one count its pieces.
#[test]
fn the_numbers_count_lines_and_not_the_pieces_of_a_long_one() {
    let long: String = "0123456789".repeat(2_000);
    let mut fx: Fx = Fx::at(&format!("a\n{long}\nb\n{long}\nc\nd"), 0);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    let assert_numbers = |fx: &mut Fx, about: &str| {
        let lines: Vec<String> = fx.source().split('\n').map(str::to_string).collect();
        let mut start: usize = 0;
        for (number, line) in lines.iter().enumerate() {
            fx.rt.set_place_at_top(doc, SourceByte(start));
            fx.frame();
            start += line.len() + 1;
            if line.len() < 100 {
                let shown: Vec<String> = fx.lines();
                let at: usize = shown.iter().position(|words| words == line).unwrap_or_else(|| panic!("{about}: `{line}` shows"));
                let is_right: bool = [at.wrapping_sub(1), at + 1].iter().any(|at| shown.get(*at) == Some(&(number + 1).to_string()));
                assert!(is_right, "{about}: line {}: {:?}", number + 1, shown.iter().map(|words| &words[..words.len().min(12)]).collect::<Vec<&str>>());
            }
        }
    };
    assert_numbers(&mut fx, "as it came");
    let edits: [(&str, std::ops::Range<usize>, &str); 5] = [
        ("a line put in above", 0..0, "new\n"),
        ("the first long one cut", 9_000..9_000, "\nin it\n"),
        ("its first part gone", 6..9_001, ""),
        ("another long one", 0..0, &format!("{long}\nz\n")),
        ("all but the last lines gone", 0..50_000, "e\n"),
    ];
    for (about, place, words) in edits {
        fx.rt.edit_text(&fx.page, doc, [(SourceByte(place.start)..SourceByte(place.end), words)]).expect("a place of the text");
        fx.frame();
        assert_numbers(&mut fx, about);
    }
}
