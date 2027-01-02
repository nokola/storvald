//! A Document that shows code, in a real code font: the bar of its color under
//! each color (`Runtime::show_colors`), a name that is a link for a
//! while (`Runtime::link_place`), and which letter is under the mouse
//! (`Runtime::letter_at`). docs/todo-gogo-tools.md, GT17 and GT70.
//!
//! Needed outside `src` for the fonts, as `caret_places.rs` is.

use std::cell::RefCell;
use std::sync::Arc;

use gogo_text::{EpxMeasure, TextEngine};
use gogo_ui::draw::Draw;
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::runtime::Runtime;
use gogo_ui::syntax::Syntax;
use gogo_ui::{Buttons, ColorInLine, ColorsInLine, Epx, Event, EventKind, EventList, Input, KeptFrame, Key, LinkId, Mods, MouseCursor, NodeId, Page, Phase, PointEpx, PxPerEpx, RectEpx, SourceByte, Touch, compile, has_errors};

const ROBOTO_MONO: &str = "assets/Fonts/Roboto Mono Regular.ttf";
/// Letters of many widths.
const ROBOTO: &str = "assets/Fonts/Roboto Regular.ttf";
const PX_PER_EPX: PxPerEpx = PxPerEpx(1.5);
const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 600.0, 300.0);
const PAGE: &str = "View v {\n    Document doc font_size=20, editable=true, wrap=true, width=fill, height=fill, on:run_activate=pressed, on:select=moved\n}\n";
const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);
const BLUE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF);

/// Finds each `@name` of a line: `@red` is one color, written out, and `@own`
/// a name for the one given.
#[derive(Debug)]
struct Marked {
    own: Color_Straight_Srgb_4xU8_RGBA,
}

impl ColorsInLine for Marked {
    fn colors_in(&self, line: &str, each: &mut dyn FnMut(ColorInLine)) {
        for (at, _) in line.match_indices('@') {
            let bytes: std::ops::Range<usize> = at..at + 4;
            if line[at..].starts_with("@red") {
                each(ColorInLine { tinted: bytes.clone(), bytes, color: RED });
            } else if line[at..].starts_with("@own") {
                each(ColorInLine { bytes, color: self.own, tinted: at..at });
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
    font: &'static str,
}

impl Fx {
    fn new(text: &str) -> Fx {
        Fx::in_font(text, ROBOTO_MONO)
    }

    fn in_font(text: &str, font: &'static str) -> Fx {
        let path: String = format!("{}/../../{font}", env!("CARGO_MANIFEST_DIR"));
        let bytes: Vec<u8> = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let built = compile(PAGE, &|_| None);
        assert!(!has_errors(&built.diags), "{:#?}", built.diags);
        let runtime: Runtime = Runtime::new(&built.page);
        let engine: RefCell<TextEngine> = RefCell::new(TextEngine::new([(font, bytes)]));
        let mut fx: Fx = Fx { page: built.page, runtime, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), engine, now: 0.0, view: VIEW, font };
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
        EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(self.font.to_string()), images: &[] }
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.runtime, self.kept.frame(), 0.016);
        self.runtime.tick(&mut self.page, 0.016);
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(self.font.to_string()), images: &[] };
        self.kept.frame_retained(&mut self.runtime, &mut self.page, self.view, &measure, &mut self.draws, None);
    }

    fn show_colors(&mut self, own: Color_Straight_Srgb_4xU8_RGBA) {
        self.runtime.show_colors(self.doc(), Some(Arc::new(Marked { own })));
        self.frame();
    }

    /// The bars drawn under colors, in the order of the text.
    fn bars(&self) -> Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)> {
        self.draws.iter().filter_map(|draw| if let Draw::Line { rect, color, .. } = draw { (rect.h == Epx(2.0)).then_some((*rect, *color)) } else { None }).collect()
    }

    /// Where each shown line is drawn.
    fn rows(&self) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| if let Draw::RichText { rect, .. } = draw { Some(*rect) } else { None }).collect()
    }

    /// The carets drawn, from the top one.
    fn carets(&self) -> Vec<RectEpx> {
        let mut carets: Vec<RectEpx> = self.draws.iter().filter_map(|draw| if let Draw::Quad { rect, .. } = draw { (rect.w == Epx(1.5)).then_some(*rect) } else { None }).collect();
        carets.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
        carets
    }

    /// The line drawn under a link.
    fn underlines(&self) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| if let Draw::Line { rect, .. } = draw { (rect.h == Epx(1.0)).then_some(*rect) } else { None }).collect()
    }

    /// The letters of shown line `line` that have a color of their own, each
    /// run with its color.
    fn tinted(&self, line: usize) -> Vec<(String, Color_Straight_Srgb_4xU8_RGBA)> {
        let rich = self.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(self.page.rich(*rich)) } else { None }).nth(line).expect("the line shows");
        rich.spans().filter_map(|(bytes, format)| Some((rich.text()[bytes].to_string(), rich.format(format).color?))).collect()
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

    /// A key, and a frame after it.
    fn key(&mut self, key: Key, mods: Mods) {
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(self.font.to_string()), images: &[] };
        let _ = self.input.key(&mut self.page, &mut self.runtime, self.kept.frame(), &measure, key, mods);
        self.frame();
    }

    fn cursor_at(&mut self, x: f32, y: f32) -> MouseCursor {
        let _ = self.input.hover(&self.page, &mut self.runtime, self.kept.frame(), PointEpx::new(x, y));
        self.input.mouse_cursor()
    }

    /// The mouse with Ctrl held.
    fn mouse(&mut self, phase: Phase, x: f32, y: f32) -> Vec<EventKind> {
        self.mouse_with(Mods { ctrl: true, ..Mods::NONE }, phase, x, y)
    }

    fn mouse_with(&mut self, mods: Mods, phase: Phase, x: f32, y: f32) -> Vec<EventKind> {
        self.now += 1.0;
        let touch: Touch = Touch { mods, ..Touch::mouse(phase, PointEpx::new(x, y), self.now, Buttons::PRIMARY) };
        let measure: EpxMeasure<'_> = EpxMeasure { engine: &self.engine, px_per_epx: PX_PER_EPX, font: Some(self.font.to_string()), images: &[] };
        let mut events: EventList = self.input.touch(&self.page, &mut self.runtime, self.kept.frame(), &measure, touch);
        self.frame();
        events.extend(self.runtime.take_document_events(&self.page));
        events.iter().map(|event: &Event| event.kind).collect()
    }
}

/// A bar of its color lies under the letters of each color, at the bottom of
/// its line, and no letter moves for it. A color written out shows in its
/// letters too, where it reads on what is behind the text.
///
/// Red when a bar is under other letters, has another color or moves the text,
/// or when a name takes the color it stands for.
#[test]
fn a_bar_lies_under_each_color() {
    let text: &str = "let a = @red;\nlet plain = 1;\nlet both = [@own, @red];\n";
    let mut fx: Fx = Fx::new(text);
    let places: Vec<(usize, f32, usize)> = text.match_indices('@').map(|(at, _)| at).zip([13.0, 65.0, 65.0]).map(|(at, y)| (at, y, if y < 26.0 { 0 } else { 2 })).collect();
    let before: Vec<(f32, f32)> = places.iter().map(|(at, y, _)| (fx.letter_span(*y, *at).0, fx.letter_span(*y, at + 3).1)).collect();
    assert!(fx.bars().is_empty());
    fx.show_colors(BLUE);
    let bars = fx.bars();
    assert_eq!(bars.iter().map(|(_, color)| *color).collect::<Vec<_>>(), [RED, BLUE, RED]);
    for (((bar, _), (from, to)), (at, y, line)) in bars.iter().zip(&before).zip(&places) {
        assert!((bar.x.0 - from).abs() < 0.6 && (bar.right().0 - to).abs() < 1.1, "{bar:?} under {from} to {to}");
        assert!((bar.bottom() - fx.rows()[*line].bottom()).abs() < Epx(0.1), "{bar:?} at the bottom of line {line}, {:?}", fx.rows()[*line]);
        assert_eq!(fx.letter_span(*y, *at).0, *from, "no letter moved");
    }
    assert_eq!(fx.tinted(0), [("@red".to_string(), RED)]);
    assert_eq!(fx.tinted(2), [("@red".to_string(), RED)], "a name keeps its look");
    assert_eq!(fx.runtime.source_of(fx.doc()), Some(text));
    fx.runtime.show_colors(fx.doc(), None);
    fx.frame();
    assert!(fx.bars().is_empty() && fx.tinted(0).is_empty());
}

/// The letters of a color that is close to the background keep their look, and
/// take the color when the background turns: the bar is there both times.
///
/// Red when the letters go by the text's color alone, or stay as they were when
/// the box around the Document gets another background.
#[test]
fn a_color_like_the_background_keeps_its_letters() {
    let mut fx: Fx = Fx::new("let a = @red;\n");
    let root: NodeId = fx.page.find("v").expect("the View");
    fx.show_colors(BLUE);
    for (behind, is_tinted) in [(0xE01010, false), (0x101010, true), (0xFF2020, false), (0xFFFFFF, true)] {
        fx.runtime.set_prop(root, gogo_ui::prop::BACKGROUND, Color_Straight_Srgb_4xU8_RGBA::opaque(behind));
        fx.frame();
        assert_eq!((fx.tinted(0).len(), fx.bars().len()), (usize::from(is_tinted), 1), "on {behind:06X}");
    }
}

/// A color changed elsewhere, as in a theme, shows in the next frame. A letter
/// typed before a color moves its bar along, and leaves those of other lines.
///
/// Red when a bar keeps the old color, or is left behind by an edit.
#[test]
fn bars_follow_the_colors_and_the_typing() {
    let mut fx: Fx = Fx::new("theme {\n    a = @own\n}\nb = @red\n");
    fx.show_colors(RED);
    fx.show_colors(BLUE);
    let before = fx.bars();
    assert_eq!(before.iter().map(|(_, color)| *color).collect::<Vec<_>>(), [BLUE, RED]);
    let _ = fx.mouse(Phase::Down, 20.0, 12.0);
    let _ = fx.mouse(Phase::Up, 20.0, 12.0);
    for (key, mods) in [(Key::Home, Mods::CTRL), (Key::Char(' '), Mods::NONE), (Key::Char('z'), Mods::CTRL), (Key::Enter, Mods::NONE), (Key::Backspace, Mods::NONE)] {
        fx.key(key, mods);
        assert_eq!(fx.bars().len(), 2, "after {key:?}");
    }
    assert_eq!(fx.bars(), before);
    fx.key(Key::End, Mods::CTRL);
    fx.key(Key::Up, Mods::NONE);
    fx.key(Key::Char('x'), Mods::NONE);
    let moved: f32 = fx.bars()[1].0.x.0 - before[1].0.x.0;
    assert!((moved - 12.0).abs() < 0.6 && fx.bars()[0] == before[0], "{moved}");
    assert_eq!(fx.tinted(3), [("@red".to_string(), RED)]);
}

/// A pane made narrower folds its lines, and each bar goes with its color.
///
/// Red when a bar stays where its color was in the wider pane.
#[test]
fn bars_follow_their_lines_as_they_fold() {
    let mut fx: Fx = Fx::new("let plain = [1, 2, @own];\nlet one = @red;\n");
    fx.show_colors(BLUE);
    let wide = fx.bars();
    for width in [400.0, 250.0, 240.0, 200.0, 600.0] {
        fx.view = RectEpx { w: Epx(width), ..VIEW };
        fx.frame();
        let bars = fx.bars();
        assert_eq!(bars.len(), 2, "{width} wide");
        assert!(bars.iter().all(|(bar, _)| bar.right().0 <= width + 0.5 && (bar.w.0 - 48.0).abs() < 1.1), "{bars:?} in {width}");
    }
    assert_eq!(fx.bars(), wide);
    // 240 holds 19 letters: `@own` starts the second row.
    fx.view = RectEpx { w: Epx(240.0), ..VIEW };
    fx.frame();
    assert!(fx.bars()[0].0.x == Epx::ZERO && fx.bars()[0].0.y > Epx(26.0), "{:?}", fx.bars());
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
    fx.key(Key::Char('x'), Mods::NONE);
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

/// Alt and a drag straight down, over letters of many widths and a tab, put a
/// caret in each row, at the letter's edge nearest to the mouse.
///
/// Red when a caret jumps to its row's end, or a row has none: no letters of two
/// rows are under each other here.
#[test]
fn a_box_straight_down_over_letters_of_many_widths() {
    let mut fx: Fx = Fx::in_font("William will fill it with ill lilies\n\tWWW mmm iii WWW mmm iii\nmilliwatts, WWW; iiiiiiiiiii mmmm", ROBOTO);
    let ys: Vec<f32> = fx.rows().iter().map(|row| row.y.0 + row.h.0 / 2.0).collect();
    assert_eq!(ys.len(), 3);
    let alt: Mods = Mods { alt: true, ..Mods::NONE };
    for press in 0..60 {
        for moved in [-2.0, 0.0, 1.0] {
            let press: f32 = 3.0 + press as f32 * 3.0;
            let _ = fx.mouse_with(Mods::NONE, Phase::Down, 1.0, ys[0]);
            let _ = fx.mouse_with(Mods::NONE, Phase::Up, 1.0, ys[0]);
            let _ = fx.mouse_with(alt, Phase::Down, press, ys[0]);
            let _ = fx.mouse_with(alt, Phase::Move, press + moved, ys[2]);
            let carets: Vec<RectEpx> = fx.carets();
            assert_eq!(carets.len(), 3, "from {press} to {}: {carets:?}", press + moved);
            // Half a tab, 4 spaces of 5 wide, is the widest step.
            assert!(carets.iter().all(|caret| (caret.x.0 - press - moved).abs() <= 11.0), "from {press} to {}: {carets:?}", press + moved);
            let _ = fx.mouse_with(alt, Phase::Up, press + moved, ys[2]);
        }
    }
}
