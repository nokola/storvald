//! Lines that go on past a Document's edge (no `wrap=true`): what shows, what
//! moves them sideways, and what stays in place (docs/todo-richtext.md, RT32).

use super::*;
use gogo_ui::layout::scroll_axes_of;

/// A letter's width in the page's 20 epx text (`FixedAdvance`).
const LETTER: f32 = 11.0;

/// `count` letters with no space: `0123456789012…`.
fn digits(count: usize) -> String {
    (0..count).map(|at| char::from(b'0' + (at % 10) as u8)).collect()
}

impl Fx {
    fn sideways(&self) -> Epx {
        self.rt.scroll_of(self.doc()).x
    }

    /// How far left and up the text can move.
    fn range(&self) -> PointEpx {
        self.kept.scroll_range(&self.page, self.doc())
    }

    /// Where the words `text` are drawn.
    fn drawn(&self, text: &str) -> RectEpx {
        self.draws
            .iter()
            .find_map(|draw| match draw {
                Draw::RichText { rect, rich, .. } if self.page.rich(*rich).text() == text => Some(*rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("`{text}` is not drawn, but {:?}", self.lines()))
    }
}

/// How far a line `letters` long goes past a view `width` wide: its caret at
/// its end shows.
fn past(letters: usize, width: f32) -> Epx {
    Epx(letters as f32 * LETTER + 1.5 - width)
}

/// A long line is one row, and the caret takes the view along: End shows the
/// line's end, a letter typed there too, Home its start.
///
/// Red when a line folds with no `wrap=true`, a caret goes out of view, or the
/// view goes further than it must.
#[test]
fn a_long_line_goes_on_past_the_edge() {
    let long: String = digits(60);
    let mut fx: Fx = Fx::at(&format!("ab\n{long}\ncd"), 3);
    assert_eq!((fx.caret_cells(), fx.sideways()), (vec![(1, 0)], Epx::ZERO));
    assert_eq!(fx.drawn("cd").y, Epx(50.0), "the long line is one row");
    assert_eq!(fx.range().x, past(60, 400.0));
    // The caret goes right: nothing moves until it is near the edge.
    for _ in 0..30 {
        fx.key(Key::Right, Mods::NONE);
    }
    assert_eq!((fx.sideways(), fx.caret_cells()), (Epx::ZERO, vec![(1, 30)]));
    for _ in 0..8 {
        fx.key(Key::Right, Mods::NONE);
    }
    let [caret] = fx.carets()[..] else { panic!("one caret") };
    assert_eq!(caret.right(), Epx(360.0), "two ems of the line show beyond it");
    fx.key(Key::End, Mods::NONE);
    assert_eq!((fx.sideways(), fx.carets()[0].right()), (past(60, 400.0), Epx(400.0)));
    fx.key(Key::Char('x'), Mods::NONE);
    assert_eq!((fx.sideways(), fx.carets()[0].right()), (past(61, 400.0), Epx(400.0)), "a letter more");
    // Spaces a line ends with are typed in view too.
    fx.key(Key::Char(' '), Mods::NONE);
    fx.key(Key::Char(' '), Mods::NONE);
    fx.frame();
    assert_eq!(fx.carets()[0].right(), Epx(400.0));
    fx.key(Key::Down, Mods::NONE);
    assert_eq!((fx.sideways(), fx.caret_cells()), (Epx::ZERO, vec![(2, 2)]), "a short line");
    fx.key(Key::Up, Mods::NONE);
    fx.key(Key::Home, Mods::NONE);
    assert_eq!((fx.sideways(), fx.caret_cells()), (Epx::ZERO, vec![(1, 0)]));
}

/// The lines' numbers stay where they are while the lines move left, which are
/// cut where the numbers end; so does the color behind the caret's line.
///
/// Red when letters are drawn over the numbers, or the numbers go away.
#[test]
fn the_numbers_stay_in_place() {
    let long: String = digits(60);
    let mut fx: Fx = Fx::at(&format!("{long}\nab"), 0);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    fx.rt.set_prop(doc, prop::CARET_LINE_COLOR, Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 20]));
    fx.frame();
    let (number, words): (RectEpx, RectEpx) = (fx.drawn("1"), fx.drawn(&long));
    let clips = |fx: &Fx| -> Vec<RectEpx> { fx.draws.iter().filter_map(|draw| if let Draw::ClipPush(rect) = draw { Some(*rect) } else { None }).collect() };
    assert_eq!(clips(&fx).len(), 1, "the Document's own");
    let behind = |fx: &Fx| fx.draws.iter().find_map(|draw| match draw { Draw::Quad { rect, color, .. } if color.0[3] == 20 => Some(*rect), _ => None }).expect("the caret's line is marked");
    let was: RectEpx = behind(&fx);
    fx.key(Key::End, Mods::NONE);
    let moved: Epx = fx.sideways();
    assert_eq!(moved, past(60, 400.0 - words.x.0));
    assert_eq!((fx.drawn("1"), fx.drawn(&long).x, behind(&fx)), (number, words.x - moved, was));
    let clips: Vec<RectEpx> = clips(&fx);
    assert_eq!((clips.len(), clips[1].x, clips[1].right()), (2, words.x, Epx(400.0)));
    // The numbers are drawn before that cut, every word after it.
    let cut: usize = fx.draws.iter().rposition(|draw| matches!(draw, Draw::ClipPush(_))).expect("a cut");
    let numbers: usize = fx.draws[..cut].iter().filter(|draw| matches!(draw, Draw::RichText { .. })).count();
    assert_eq!((numbers, fx.draws[cut..].iter().filter(|draw| matches!(draw, Draw::RichText { .. })).count()), (2, 2));
    // A press on a number is at the first letter in view, not at one under it.
    fx.mouse(Phase::Down, PointEpx::new(1.0, 12.0), 1.0, Mods::NONE);
    fx.mouse(Phase::Up, PointEpx::new(1.0, 12.0), 0.1, Mods::NONE);
    let letter: f32 = fx.rt.selection_start(doc).expect("a caret").0 as f32;
    assert!((letter * LETTER - moved.0).abs() <= LETTER, "letter {letter} at {moved:?}");
}

/// The bar at the bottom is as long as the widest line says, in view or not,
/// and follows what is typed and deleted. No line out of view is laid out but
/// the widest.
///
/// Red when the bar grows as the text scrolls, or stays long after its line is
/// gone.
#[test]
fn the_widest_line_says_how_far_it_goes() {
    let mut text: String = (0..300).map(|line| format!("line {line}\n")).collect();
    text.push_str(&digits(80));
    text.push_str("\nend");
    let mut fx: Fx = Fx::at(&text, 0);
    assert_eq!(fx.range().x, past(80, 400.0), "300 lines below the view");
    fx.text.asks.set(0);
    fx.key(Key::Char('x'), Mods::NONE);
    assert!(fx.text.asks.get() <= 6, "{} texts laid out for one letter", fx.text.asks.get());
    // Another line gets wider, then narrower again.
    let doc: NodeId = fx.doc();
    fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..SourceByte(0), digits(100).as_str())]).expect("a place of the text");
    fx.frame();
    assert_eq!(fx.range().x, past(107, 400.0));
    fx.rt.undo(doc);
    fx.frame();
    assert_eq!(fx.range().x, past(80, 400.0));
    let from: usize = fx.source().find("0123").expect("the widest line");
    fx.rt.edit_text(&fx.page, doc, [(SourceByte(from)..SourceByte(from + 81), "")]).expect("places of the text");
    fx.frame();
    assert_eq!(fx.range().x, Epx::ZERO, "the widest line is gone");
    // A letter as wide as two is no wider than it is drawn.
    fx.rt.set_text(&mut fx.page, doc, &format!("a\n{}\n{}", "漢".repeat(50), digits(60)));
    fx.frame();
    assert_eq!(fx.range().x, past(60, 400.0), "50 letters are guessed as wide as 100");
}

/// A letter typed over many very long lines lays out one of them to find the
/// widest, not one after another.
///
/// Red when each letter typed in a file of long lines comes late.
#[test]
fn very_long_lines_do_not_slow_a_letter() {
    // Each guessed twice as wide as it is, so each laid out leaves the next one
    // the widest.
    let long: String = format!("{}\n", "漢".repeat(1_500));
    let mut fx: Fx = Fx::at(&format!("{}{}", "ab\n".repeat(60), long.repeat(40)), 0);
    fx.text.asks.set(0);
    fx.key(Key::Char('x'), Mods::NONE);
    assert!(fx.text.asks.get() <= 6, "{} texts laid out for one letter", fx.text.asks.get());
}

/// A drag past the right edge scrolls, and what it goes over is selected; one
/// past the left edge scrolls back.
///
/// Red when a line's end can only be selected with the keys.
#[test]
fn a_drag_past_the_edge_scrolls_sideways() {
    let mut fx: Fx = Fx::new(&format!("{}\nab", digits(60)));
    let doc: NodeId = fx.doc();
    fx.mouse(Phase::Down, Fx::point(0, 10), 1.0, Mods::NONE);
    fx.mouse(Phase::Move, PointEpx::new(440.0, 12.0), 0.1, Mods::NONE);
    for _ in 0..60 {
        fx.frame();
    }
    assert_eq!((fx.sideways(), fx.rt.selected_source(doc)), (past(60, 400.0), Some(&digits(60)[10..])));
    fx.mouse(Phase::Move, PointEpx::new(-40.0, 12.0), 0.1, Mods::NONE);
    for _ in 0..60 {
        fx.frame();
    }
    assert_eq!((fx.sideways(), fx.rt.selected_source(doc)), (Epx::ZERO, Some(&digits(10)[..])));
    fx.mouse(Phase::Up, PointEpx::new(-40.0, 12.0), 0.1, Mods::NONE);
    // A text no wider than the view stays.
    let mut fx: Fx = Fx::new("ab\ncd");
    fx.mouse(Phase::Down, Fx::point(0, 1), 1.0, Mods::NONE);
    fx.mouse(Phase::Move, PointEpx::new(440.0, 12.0), 0.1, Mods::NONE);
    fx.frame();
    assert_eq!((fx.sideways(), fx.rt.selected_source(fx.doc())), (Epx::ZERO, Some("b")));
}

/// A place that code selects comes into view sideways too: a find bar's next
/// word at the end of a long line, and a caret put after its last letter.
///
/// Red when a found word is selected out of view, or a line's end is taken for
/// the start of the line under it.
#[test]
fn a_place_code_selects_comes_into_view() {
    let long: String = format!("{}needle{}", digits(70), digits(70));
    let mut fx: Fx = Fx::new(&format!("ab\n{long}"));
    let doc: NodeId = fx.doc();
    let found = fx.rt.find_words(&fx.page, doc, "needle").expect("a text");
    fx.rt.select_places(doc, found[0].clone());
    fx.frame();
    let [mark] = fx.marks()[..] else { panic!("one mark") };
    assert_eq!((mark.right(), mark.w), (Epx(360.0), Epx(66.0)), "two ems of the line show beyond it");
    // One wider than the view shows its start.
    fx.rt.select_places(doc, SourceByte(3)..SourceByte(3 + long.len()));
    fx.frame();
    assert_eq!(fx.sideways(), Epx::ZERO);
    let mut fx: Fx = Fx::new(&format!("{long}\nab"));
    let doc: NodeId = fx.doc();
    fx.rt.select_places(doc, SourceByte(long.len())..SourceByte(long.len()));
    fx.frame();
    assert_eq!(fx.sideways(), past(long.len(), 400.0));
}

/// With `wrap` turned while the page shows, what is at the top stays there, and
/// lines that fold start at the left. A Markdown text folds whatever the word
/// says, and nothing of it goes sideways.
///
/// Red when a person who turns it loses their place.
#[test]
fn wrap_can_be_turned_while_it_shows() {
    let text: String = (0..60).map(|line| format!("{line} {}\n", "word ".repeat(12))).collect();
    let mut fx: Fx = Fx::at(&text, 0);
    let doc: NodeId = fx.doc();
    fx.rt.set_scroll(doc, PointEpx::new(100.0, 25.0 * 20.0));
    fx.frame();
    let top = |fx: &Fx| fx.lines()[0].split(' ').next().map(str::to_string);
    assert_eq!((top(&fx).as_deref(), fx.sideways()), (Some("20"), Epx(100.0)));
    fx.rt.set_prop(doc, prop::WRAP, true);
    fx.frame();
    assert_eq!((top(&fx).as_deref(), fx.sideways(), fx.range().x), (Some("20"), Epx::ZERO, Epx::ZERO));
    fx.rt.set_prop(doc, prop::WRAP, false);
    fx.frame();
    assert_eq!((top(&fx).as_deref(), fx.sideways()), (Some("20"), Epx::ZERO));
    fx.rt.set_markdown(&mut fx.page, doc, &"word ".repeat(100));
    fx.frame();
    assert_eq!((scroll_axes_of(&fx.page, fx.kept.look(), doc), fx.range().x), ((false, true), Epx::ZERO));
    assert!(fx.range().y > Epx::ZERO, "it folds");
}

/// Another width of the Document lays no line out again: only a text that folds
/// has other rows in it.
#[test]
fn another_width_lays_nothing_out() {
    let text: String = (0..200).map(|line| format!("line {line}\n")).collect();
    let mut fx: Fx = Fx::at(&text, 0);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::WIDTH, prop::Sizing::Exact(Epx(300.0)));
    fx.text.asks.set(0);
    fx.frame();
    assert_eq!((fx.kept.frame().rects()[doc.index()].w, fx.text.asks.get()), (Epx(300.0), 0));
}

/// A finger moves the lines sideways, and up in another drag; Left and Right do
/// in a text that is read.
///
/// Red when a phone shows the start of each line and no more.
#[test]
fn a_finger_and_the_arrows_move_the_lines() {
    let mut fx: Fx = Fx::new(&format!("{}\nab", digits(60)));
    let doc: NodeId = fx.doc();
    let finger = |fx: &mut Fx, phase: Phase, x: f32, after: f64| {
        fx.now += after;
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &fx.text, Touch { phase, at: PointEpx::new(x, 12.0), t: fx.now, id: 1, ..Touch::PLAIN });
        fx.hear(&events);
        fx.frame();
    };
    finger(&mut fx, Phase::Down, 300.0, 1.0);
    for x in [280.0, 240.0, 200.0] {
        finger(&mut fx, Phase::Move, x, 0.05);
    }
    assert!(fx.sideways() > Epx(50.0), "{:?}", fx.sideways());
    finger(&mut fx, Phase::Cancel, 200.0, 0.05);
    fx.rt.set_prop(doc, prop::EDITABLE, false);
    fx.rt.set_scroll(doc, PointEpx::ZERO);
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(doc));
    fx.frame();
    fx.key(Key::Right, Mods::NONE);
    assert_eq!(fx.sideways(), Epx(48.0));
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.sideways(), Epx::ZERO);
}

/// A Document as high as its words has room for the bar under them that
/// `bars=always` holds.
#[test]
fn a_bar_that_is_always_there_has_its_own_room() {
    let page = |bars: &str| PAGE.replace("height=100", &format!("height=hug, max_height=300{bars}"));
    let height = |bars: &str| -> (Epx, Epx) {
        let mut fx: Fx = Fx::of(&page(bars));
        let doc: NodeId = fx.doc();
        fx.rt.set_text(&mut fx.page, doc, &format!("{}\nab", digits(60)));
        fx.frame();
        (fx.kept.frame().rects()[doc.index()].h, fx.range().y)
    };
    assert_eq!((height(""), height(", bars=always")), ((Epx(50.0), Epx::ZERO), (Epx(60.0), Epx::ZERO)));
}
