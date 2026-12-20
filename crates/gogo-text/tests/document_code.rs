//! A Document that shows code, in a real code font: the square of its color
//! beside each color (`Runtime::show_colors`), a name that is a link for a
//! while (`Runtime::link_place`), and which letter is under the mouse
//! (`Runtime::letter_at`). docs/todo-gogo-tools.md, GT16 and GT17.
//!
//! Needed outside `src` for the fonts, as `caret_places.rs` is.

use std::cell::RefCell;
use std::sync::Arc;

use gogo_text::{EpxMeasure, TextEngine};
use gogo_ui::draw::Draw;
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::runtime::Runtime;
use gogo_ui::syntax::Syntax;
use gogo_ui::{Buttons, ColorsInLine, Epx, Event, EventKind, EventList, Input, KeptFrame, Key, LinkId, Mods, MouseCursor, NodeId, Page, Phase, PointEpx, PxPerEpx, RectEpx, SourceByte, Touch, compile, has_errors};

const ROBOTO_MONO: &str = "assets/Fonts/Roboto Mono Regular.ttf";
const PX_PER_EPX: PxPerEpx = PxPerEpx(1.5);
const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 600.0, 300.0);
const PAGE: &str = "View v {\n    Document doc font_size=20, editable=true, width=fill, height=fill, on:run_activate=pressed, on:select=moved\n}\n";
const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);
const BLUE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF);

/// Finds each `@name` of a line: `@red` is one color and `@own` the one given.
#[derive(Debug)]
struct Marked {
    own: Color_Straight_Srgb_4xU8_RGBA,
}

impl ColorsInLine for Marked {
    fn colors_in(&self, line: &str, each: &mut dyn FnMut(usize, Color_Straight_Srgb_4xU8_RGBA)) {
        for (at, _) in line.match_indices('@') {
            if line[at..].starts_with("@red") {
                each(at, RED);
            } else if line[at..].starts_with("@own") {
                each(at, self.own);
            }
        }
    }
}

struct Fx {
    page: Page,
    runtime: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    engine: RefCell<TextEngine>,
    now: f64,
    view: RectEpx,
}

impl Fx {
    fn new(text: &str) -> Fx {
        let path: String = format!("{}/../../{ROBOTO_MONO}", env!("CARGO_MANIFEST_DIR"));
        let bytes: Vec<u8> = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let built = compile(PAGE, &|_| None);
        assert!(!has_errors(&built.diags), "{:#?}", built.diags);
        let runtime: Runtime = Runtime::new(&built.page);
        let engine: RefCell<TextEngine> = RefCell::new(TextEngine::new([(ROBOTO_MONO, bytes)]));
        let mut fx: Fx = Fx { page: built.page, runtime, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), engine, now: 0.0, view: VIEW };
        let doc: NodeId = fx.doc();
        let reader = fx.runtime.text_reader(&fx.page, doc);
        fx.runtime.set_read_text(&mut fx.page, doc, reader.read_code(text.to_string(), Syntax::None));
        fx.frame();
        fx
    }

    fn doc(&self) -> NodeId {
        self.page.find("doc").expect("the Document")
    }

    fn measure(&self) -> EpxMeasure<'_> {
        EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] }
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.runtime, self.kept.frame(), 0.016);
        self.runtime.tick(&mut self.page, 0.016);
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
        self.kept.frame_retained(&mut self.runtime, &mut self.page, self.view, &measure, &mut self.draws, None);
    }

    fn show_colors(&mut self, own: Color_Straight_Srgb_4xU8_RGBA) {
        self.runtime.show_colors(self.doc(), Some(Arc::new(Marked { own })));
        self.frame();
    }

    /// How many texts the text engine lays out in the next frame.
    fn texts_laid_out_in_a_frame(&mut self) -> usize {
        self.engine.borrow_mut().take_work();
        self.frame();
        self.engine.borrow().work().texts_laid_out as usize
    }

    /// The squares drawn, in the order of the text: as wide as they are tall.
    fn squares(&self) -> Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)> {
        let squares = self.draws.iter().filter_map(|draw| match draw {
            Draw::Quad { rect, color, corner, .. } if rect.w == rect.h && *corner > Epx::ZERO => Some((*rect, *color)),
            _ => None,
        });
        squares.collect()
    }

    /// The lines drawn under letters.
    fn underlines(&self) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| if let Draw::Line { rect, .. } = draw { Some(*rect) } else { None }).collect()
    }

    /// The letter at `x`, `y` of the Document.
    fn letter_at(&self, x: f32, y: f32) -> Option<usize> {
        self.runtime.letter_at(&self.page, self.kept.rects(), self.doc(), PointEpx::new(x, y), &self.measure()).map(|at| at.0)
    }

    /// Where letter `at` of the text shows: the points of its line it is under.
    fn letter_span(&self, y: f32, at: usize) -> (f32, f32) {
        let under: Vec<f32> = (0..1200).map(|half| half as f32 / 2.0).filter(|x| self.letter_at(*x, y) == Some(at)).collect();
        (*under.first().unwrap_or_else(|| panic!("letter {at} at {y}")), *under.last().expect("as the first"))
    }

    fn cursor_at(&mut self, x: f32, y: f32) -> MouseCursor {
        let _ = self.input.hover(&self.page, &mut self.runtime, self.kept.frame(), PointEpx::new(x, y));
        self.input.mouse_cursor()
    }

    fn mouse(&mut self, phase: Phase, x: f32, y: f32) -> Vec<EventKind> {
        self.now += 1.0;
        let touch: Touch = Touch { mods: Mods { ctrl: true, ..Mods::NONE }, ..Touch::mouse(phase, PointEpx::new(x, y), self.now, Buttons::PRIMARY) };
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
        let mut events: EventList = self.input.touch(&self.page, &mut self.runtime, self.kept.frame(), &measure, touch);
        self.frame();
        events.extend(self.runtime.take_selects(&self.page));
        events.iter().map(|event: &Event| event.kind).collect()
    }
}

/// A square of its color stands between a color and the letter before it, on
/// that letter's row, and the text keeps its letters: the one under the mouse,
/// a copy.
///
/// Red when a square is over a letter, has another color, or counts as a letter.
#[test]
fn a_square_stands_before_each_color() {
    let text: &str = "let a = @red;\nlet plain = 1;\nlet both = [@own, @red];\n";
    let mut fx: Fx = Fx::new(text);
    let letter: f32 = fx.letter_span(12.0, 9).0 - fx.letter_span(12.0, 8).0;
    assert!(fx.squares().is_empty());
    fx.show_colors(BLUE);
    let squares = fx.squares();
    assert_eq!(squares.iter().map(|(_, color)| *color).collect::<Vec<_>>(), [RED, BLUE, RED]);
    let row: f32 = fx.kept.rects()[fx.doc().index()].y.0;
    assert_eq!(row, 0.0);
    for ((square, _), (line, at)) in squares.iter().zip([0, 2, 2].into_iter().zip(text.match_indices('@').map(|(at, _)| at))) {
        let y: f32 = square.y.0 + square.h.0 / 2.0;
        assert!((y / 26.0) as usize == line, "{square:?} is on row {line}");
        let (before, after): (f32, f32) = (fx.letter_span(y, at - 1).0 + letter, fx.letter_span(y, at).0);
        assert!(square.x.0 >= before - 0.5 && square.right().0 <= after + 0.5, "{square:?} stands between {before} and {after}");
        assert!((after - before - 20.0).abs() < 1.1, "the room of a square: {before} to {after}");
    }
    assert_eq!(fx.runtime.source_of(fx.doc()), Some(text));
    fx.runtime.show_colors(fx.doc(), None);
    fx.frame();
    assert!(fx.squares().is_empty());
    assert!((fx.letter_span(12.0, 9).0 - fx.letter_span(12.0, 8).0 - letter).abs() < 0.6);
}

/// A color changed elsewhere, as in a theme, shows in the next frame, and only
/// the lines that say it are laid out again. A letter typed keeps the squares.
///
/// Red when every line is laid out for one color, or when a square is left
/// behind by an edit.
#[test]
fn another_color_lays_out_the_lines_that_say_it() {
    let text: String = (0..10).map(|line| if line == 4 { "let it = @own;\n".to_string() } else { format!("let v{line} = {line}; // é\n") }).collect();
    let mut fx: Fx = Fx::new(&text);
    fx.show_colors(RED);
    assert_eq!(fx.squares().len(), 1);
    assert_eq!(fx.texts_laid_out_in_a_frame(), 0);
    fx.runtime.show_colors(fx.doc(), Some(Arc::new(Marked { own: RED })));
    assert_eq!(fx.texts_laid_out_in_a_frame(), 0, "the same colors");
    fx.runtime.show_colors(fx.doc(), Some(Arc::new(Marked { own: BLUE })));
    assert!(fx.texts_laid_out_in_a_frame() <= 2, "one line");
    assert_eq!(fx.squares().iter().map(|(_, color)| *color).collect::<Vec<_>>(), [BLUE]);
    // Typed before the color: its square moves along.
    let doc: NodeId = fx.doc();
    let before: f32 = fx.squares()[0].0.x.0;
    let at: usize = text.find("it =").expect("there");
    let _ = fx.mouse(Phase::Down, 20.0, 12.0);
    let _ = fx.mouse(Phase::Up, 20.0, 12.0);
    fx.runtime.select_places(doc, SourceByte(at)..SourceByte(at));
    fx.frame();
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &fx.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
    let _ = fx.input.key(&mut fx.page, &mut fx.runtime, fx.kept.frame(), &measure, Key::Char('x'), Mods::NONE);
    fx.frame();
    assert!((fx.squares()[0].0.x.0 - before - 12.0).abs() < 0.6, "{before} to {:?}", fx.squares());
}

/// Letters made a link have a line under them and a hand over them; a press on
/// them says the link and moves no caret. An edit takes the link away.
///
/// Red when the line is elsewhere, a press moves the caret too, or the link
/// stays at its place while the letters move on.
#[test]
fn a_link_for_a_while() {
    let text: &str = "let a = first;\nlet b = second;\n";
    let mut fx: Fx = Fx::new(text);
    let doc: NodeId = fx.doc();
    assert!(fx.underlines().is_empty());
    let start: usize = text.find("second").expect("there");
    let link: LinkId = LinkId(7);
    let y: f32 = 39.0;
    let (from, to): (f32, f32) = (fx.letter_span(y, start).0, fx.letter_span(y, start + 5).1);
    assert_eq!(fx.letter_at(from + 1.0, y), Some(start));
    fx.runtime.link_place(doc, Some((SourceByte(start)..SourceByte(start + 6), link)));
    fx.frame();
    let [line] = fx.underlines()[..] else { panic!("one line: {:?}", fx.underlines()) };
    assert!((line.x.0 - from).abs() < 0.6 && (line.right().0 - to).abs() < 1.1 && line.y.0 > y, "{line:?} under {from} to {to}");
    assert_eq!(fx.cursor_at(from + 3.0, y), MouseCursor::Hand);
    assert_eq!(fx.mouse(Phase::Down, from + 3.0, y), []);
    assert_eq!(fx.mouse(Phase::Up, from + 3.0, y), [EventKind::RunActivate(link)]);
    assert_eq!(fx.cursor_at(30.0, y), MouseCursor::Text);
    // Beside the link a press is the text's.
    let _ = fx.mouse(Phase::Down, 30.0, 12.0);
    let _ = fx.mouse(Phase::Up, 30.0, 12.0);
    assert_eq!(fx.underlines().len(), 1);
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &fx.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
    let _ = fx.input.key(&mut fx.page, &mut fx.runtime, fx.kept.frame(), &measure, Key::Char('x'), Mods::NONE);
    fx.frame();
    assert!(fx.underlines().is_empty());
    // And taken back by code.
    fx.runtime.link_place(doc, Some((SourceByte(0)..SourceByte(3), link)));
    fx.frame();
    assert_eq!(fx.underlines().len(), 1);
    // Other letters: the ones before are a text again.
    fx.runtime.link_place(doc, Some((SourceByte(4)..SourceByte(5), link)));
    fx.frame();
    assert_eq!(fx.underlines().len(), 1);
    assert_eq!((fx.cursor_at(5.0, 12.0), fx.cursor_at(54.0, 12.0)), (MouseCursor::Text, MouseCursor::Hand));
    fx.runtime.link_place(doc, None);
    fx.frame();
    assert!(fx.underlines().is_empty());
    assert_eq!(fx.cursor_at(54.0, 12.0), MouseCursor::Text);
}

/// Letters typed on one line, and taken back, leave the squares of the others.
///
/// Red when the squares of the lines that were not typed in go away.
#[test]
fn typing_on_a_line_keeps_the_squares_of_the_others() {
    let mut fx: Fx = Fx::new("theme {\n    a = @own\n}\nb = @red\n");
    fx.show_colors(BLUE);
    let before = fx.squares();
    assert_eq!(before.len(), 2);
    let _ = fx.mouse(Phase::Down, 20.0, 12.0);
    let _ = fx.mouse(Phase::Up, 20.0, 12.0);
    for (key, mods) in [(Key::Home, Mods::CTRL), (Key::Char(' '), Mods::NONE), (Key::Char('z'), Mods::CTRL), (Key::Enter, Mods::NONE), (Key::Backspace, Mods::NONE)] {
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &fx.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
        let _ = fx.input.key(&mut fx.page, &mut fx.runtime, fx.kept.frame(), &measure, key, mods);
        fx.frame();
        assert_eq!(fx.squares().len(), 2, "after {key:?}");
        fx.frame();
        assert_eq!(fx.squares().len(), 2, "a frame after {key:?}");
    }
    assert_eq!(fx.squares(), before);
}

/// A pane made narrower folds its lines, and each square goes with its color,
/// or stands at the end of the row before, where there is room, when its color
/// starts a row.
///
/// Red when a square stays where its color was in the wider pane.
#[test]
fn squares_follow_their_lines_as_they_fold() {
    let mut fx: Fx = Fx::new("let plain = [1, 2, @own];\nlet one = @red;\n");
    fx.show_colors(BLUE);
    let wide = fx.squares();
    // At 240 `@own` starts a row, and the row before is full.
    for (width, count) in [(400.0, 2), (250.0, 2), (240.0, 1), (200.0, 2), (600.0, 2)] {
        fx.view = RectEpx { w: Epx(width), ..VIEW };
        fx.frame();
        let squares = fx.squares();
        assert_eq!(squares.len(), count, "{width} wide");
        assert!(squares.iter().all(|(square, _)| square.right().0 <= width && square.x > Epx::ZERO), "{squares:?} in {width}");
    }
    assert_eq!(fx.squares(), wide);
    // 250 holds 20 letters: `@own` starts the second row.
    fx.view = RectEpx { w: Epx(250.0), ..VIEW };
    fx.frame();
    let (square, own): (RectEpx, f32) = (fx.squares()[0].0, fx.letter_span(39.0, 19).0);
    assert!(square.y < Epx(26.0) && own < 1.0, "{square:?}, and the color at {own}");
}

/// The caret of a click stands at its letter beside a square too, and so does
/// the next one after an arrow: carets are placed apart from the letters.
///
/// Red when a caret after a color stands a square's room too far left.
#[test]
fn a_caret_stands_at_its_letter_beside_a_square() {
    let text: &str = "let a = @red;\nlet é = @own;\n";
    let mut fx: Fx = Fx::new(text);
    fx.show_colors(BLUE);
    for (y, word) in [(12.0, "@red"), (39.0, "@own")] {
        let at: usize = text.find(word).expect("there") + 2;
        let (from, _): (f32, f32) = fx.letter_span(y, at);
        let _ = fx.mouse(Phase::Down, from + 1.0, y);
        let _ = fx.mouse(Phase::Up, from + 1.0, y);
        let caret = |fx: &Fx| fx.draws.iter().find_map(|draw| if let Draw::Quad { rect, .. } = draw { (rect.w == Epx(1.5)).then_some(rect.x.0) } else { None }).expect("a caret");
        assert!((caret(&fx) - from).abs() < 1.5, "{word}: the caret at {} and its letter at {from}", caret(&fx));
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &fx.engine, px_per_epx: PX_PER_EPX, font: Some(ROBOTO_MONO.to_string()), images: &[] };
        let _ = fx.input.key(&mut fx.page, &mut fx.runtime, fx.kept.frame(), &measure, Key::Right, Mods::NONE);
        fx.frame();
        assert!((caret(&fx) - fx.letter_span(y, at + 1).0).abs() < 1.5, "{word}: after Right");
    }
}
