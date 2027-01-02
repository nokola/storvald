//! A Document that is typed in (`editable=true`): keys, the mouse, a
//! finger, the clipboard, letters being composed, and code beside them
//! (docs/todo-richtext.md, RT8.2).

use std::cell::Cell;

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::page::{Color_Straight_Srgb_4xU8_RGBA, Kind};
use gogo_ui::rich::RichStr;
use gogo_ui::runtime::Runtime;
use gogo_ui::{Buttons, Draw, EditError, Epx, EventKind, EventList, Input, KeptFrame, Key, Mods, NodeId, Page, Phase, PointEpx, SizeEpx, SourceByte, Touch, compile, has_errors, prop};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A Document 100 epx tall in 20 epx text: 11 epx a letter and 25 a line
/// (`FixedAdvance`), so four lines of 36 letters show. A field under it.
const PAGE: &str = r#"
View v {
    Column col valign=top {
        Document doc height=100, font_size=20, font_color=#102030, editable=true, on:edit=edited, on:change=written, on:select=moved
        Input field width=100
    }
}
"#;

mod drags;
mod long_texts;
mod wrap;

const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, ..Mods::NONE };
const ALT_SHIFT: Mods = Mods { alt: true, shift: true, ..Mods::NONE };
const CTRL_ALT: Mods = Mods { ctrl: true, alt: true, ..Mods::NONE };
const ALT: Mods = Mods { alt: true, ..Mods::NONE };

/// `FixedAdvance` that counts the texts it lays out.
struct Counting {
    asks: Cell<u32>,
}

impl TextMeasure for Counting {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        self.asks.set(self.asks.get() + 1);
        FixedAdvance.measure_rich(rich, font_size, max_width, font)
    }
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        self.asks.set(self.asks.get() + 1);
        FixedAdvance.rich_range_rects(shown, ranges, rects);
    }
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(gogo_ui::rich::FormatId, RectEpx)>) {
        FixedAdvance.rich_places(shown, places);
    }
    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut gogo_ui::field::CaretPlaces) {
        self.asks.set(self.asks.get() + 1);
        FixedAdvance.caret_places(text, font_size, width, font, places);
    }
}

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    text: Counting,
    now: f64,
    /// How many times the page heard `on:edit=`, `on:change=` and
    /// `on:select=`.
    edits: usize,
    changes: usize,
    selects: usize,
}

impl Fx {
    fn new(text: &str) -> Fx {
        let mut fx: Fx = Fx::of(PAGE);
        let doc: NodeId = fx.doc();
        fx.rt.set_text(&mut fx.page, doc, text);
        fx.frame();
        fx
    }

    /// With the caret at `at`, as a click on the Document and Ctrl+Home
    /// leave it.
    fn at(text: &str, at: usize) -> Fx {
        let mut fx: Fx = Fx::new(text);
        fx.click(0, 0, Mods::NONE);
        let doc: NodeId = fx.doc();
        fx.rt.select_places(doc, SourceByte(at)..SourceByte(at));
        fx.frame();
        (fx.edits, fx.selects) = (0, 0);
        fx
    }

    /// `at`, in a Document whose lines fold (`wrap=true`).
    fn folded_at(text: &str, at: usize) -> Fx {
        let mut fx: Fx = Fx::at(text, at);
        let doc: NodeId = fx.doc();
        fx.rt.set_prop(doc, prop::WRAP, true);
        fx.frame();
        (fx.edits, fx.selects) = (0, 0);
        fx
    }

    fn of(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), text: Counting { asks: Cell::new(0) }, now: 0.0, edits: 0, changes: 0, selects: 0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.016);
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &self.text, &mut self.draws, None);
        let selects: EventList = self.rt.take_document_events(&self.page);
        self.selects += selects.len();
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn doc(&self) -> NodeId {
        self.id("doc")
    }

    fn source(&self) -> &str {
        self.rt.source_of(self.doc()).expect("a text")
    }

    fn hear(&mut self, events: &EventList) {
        for event in events {
            if matches!(event.kind, EventKind::Edit(_)) && event.node == self.doc() {
                assert_eq!(self.page.handler_name(event), Some("edited"));
                self.edits += 1;
            }
            if matches!(event.kind, EventKind::Change(_)) && event.node == self.doc() {
                assert_eq!(self.page.handler_name(event), Some("written"));
                self.changes += 1;
            }
        }
    }

    /// A key, and no frame after it.
    fn press(&mut self, key: Key, mods: Mods) {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &self.text, key, mods);
        self.hear(&events);
    }

    fn key(&mut self, key: Key, mods: Mods) {
        self.press(key, mods);
        self.frame();
    }

    fn type_text(&mut self, text: &str) {
        for letter in text.chars() {
            self.key(Key::Char(letter), Mods::NONE);
        }
    }

    fn mouse(&mut self, phase: Phase, at: PointEpx, after: f64, mods: Mods) {
        self.now += after;
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &self.text, Touch { mods, ..Touch::mouse(phase, at, self.now, Buttons::PRIMARY) });
        self.hear(&events);
        self.frame();
    }

    /// Where a click before letter `letter` of shown row `row` goes.
    fn point(row: usize, letter: usize) -> PointEpx {
        PointEpx::new(11.0 * letter as f32 + 2.0, 25.0 * row as f32 + 12.0)
    }

    /// A click a second after the one before.
    fn click(&mut self, row: usize, letter: usize, mods: Mods) {
        self.clicks(row, letter, mods, 1);
    }

    fn clicks(&mut self, row: usize, letter: usize, mods: Mods, count: usize) {
        for index in 0..count {
            self.mouse(Phase::Down, Fx::point(row, letter), if index == 0 { 1.0 } else { 0.1 }, mods);
            self.mouse(Phase::Up, Fx::point(row, letter), 0.01, mods);
        }
    }

    fn drag(&mut self, from: (usize, usize), to: (usize, usize), mods: Mods) {
        self.mouse(Phase::Down, Fx::point(from.0, from.1), 1.0, mods);
        self.mouse(Phase::Move, Fx::point(to.0, to.1), 0.1, mods);
        self.mouse(Phase::Up, Fx::point(to.0, to.1), 0.1, mods);
    }

    /// The carets drawn: bars 1.5 wide in the text's color.
    fn carets(&self) -> Vec<RectEpx> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, color, .. } if rect.w == Epx(1.5) && *color == Color_Straight_Srgb_4xU8_RGBA::opaque(0x102030) => Some(*rect),
                _ => None,
            })
            .collect()
    }

    /// Row and letter of each caret drawn.
    fn caret_cells(&self) -> Vec<(i32, i32)> {
        self.carets().iter().map(|caret| ((caret.y.0 / 25.0).round() as i32, (caret.x.0 / 11.0).round() as i32)).collect()
    }

    /// Row and letter of each bracket with a frame, in the order drawn.
    fn framed(&self) -> Vec<(i32, i32)> {
        let framed = self.draws.iter().filter_map(|draw| match draw {
            Draw::Quad { rect, border, .. } if *border == Epx(1.0) && rect.w == Epx(11.0) => Some(*rect),
            _ => None,
        });
        framed.map(|rect| ((rect.y.0 / 25.0).round() as i32, (rect.x.0 / 11.0).round() as i32)).collect()
    }

    /// The marks under what is selected: the text's color at a quarter.
    fn marks(&self) -> Vec<RectEpx> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, color, .. } if color.0[3] == 64 => Some(*rect),
                _ => None,
            })
            .collect()
    }

    /// The words of the lines drawn, from the top one.
    fn lines(&self) -> Vec<String> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::RichText { rich, .. } => Some(self.page.rich(*rich).text().to_string()),
                _ => None,
            })
            .collect()
    }

    fn copy(&self) -> Option<String> {
        self.input.selected_text(&self.page, &self.rt)
    }

    fn cut(&mut self) -> Option<String> {
        let text: Option<String> = self.copy();
        let events: EventList = self.input.delete_selection(&mut self.page, &mut self.rt);
        self.hear(&events);
        self.frame();
        text
    }

    fn paste(&mut self, text: &str) {
        let events: EventList = self.input.paste(&mut self.page, &mut self.rt, text);
        self.hear(&events);
        self.frame();
    }
}

/// A click puts a caret in a Document that is typed in, and letters go there:
/// the text, what shows and the caret follow, `on:edit=` comes once a letter,
/// and code reads the new text at once, before any frame.
///
/// Red when a click gives no caret, a letter goes elsewhere or shows a frame
/// late, the event is missing or doubled, or `source_of` is the old text.
#[test]
fn letters_go_where_the_click_was() {
    let mut fx: Fx = Fx::new("one\ntwo three\n");
    assert!(fx.carets().is_empty(), "no caret before the first click");
    fx.click(1, 3, Mods::NONE);
    assert_eq!(fx.caret_cells(), [(1, 3)]);
    assert_eq!(fx.selects, 1, "the click moved the caret");
    fx.press(Key::Char('!'), Mods::NONE);
    assert_eq!(fx.source(), "one\ntwo! three\n", "before any frame");
    fx.frame();
    assert_eq!(fx.lines(), ["one", "two! three", ""]);
    assert_eq!(fx.caret_cells(), [(1, 4)]);
    assert_eq!(fx.edits, 1);
    fx.key(Key::Left, Mods::NONE);
    assert_eq!((fx.edits, fx.caret_cells()), (1, vec![(1, 3)]), "a move is no edit");
    let caret: RectEpx = fx.page.caret_box(fx.doc(), fx.kept.rects()).expect("in view");
    assert_eq!((caret.x, caret.y), (Epx(33.0), Epx(25.0)), "where a list of choices goes");
}

/// The caret at a bracket shows which one belongs to it.
///
/// Red when one of the two has no frame, a frame stays after the caret left or
/// the text lost the keyboard, what is selected has one, or one out of view is
/// drawn somewhere.
#[test]
fn the_caret_at_a_bracket_frames_the_pair() {
    let mut fx: Fx = Fx::at("f(a, [b\ncdc])\n(\n\n\n\n)", 0);
    assert_eq!(fx.framed(), []);
    fx.key(Key::Right, Mods::NONE);
    assert_eq!(fx.framed(), [(0, 1), (1, 4)]);
    fx.key(Key::Right, Mods::NONE);
    assert_eq!(fx.framed(), [(0, 1), (1, 4)], "after it too");
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Right, Mods { shift: true, ..Mods::NONE });
    assert_eq!(fx.framed(), [], "the bracket is selected");
    fx.click(1, 4, Mods::NONE);
    assert_eq!(fx.framed(), [(0, 1), (1, 4)], "the one after the caret first");
    fx.click(0, 2, ALT);
    assert_eq!(fx.framed(), [(0, 1), (1, 4)], "two carets at one pair");
    fx.click(2, 0, Mods::NONE);
    assert_eq!(fx.framed(), [(2, 0)], "its pair is under the view");
    fx.mouse(Phase::Down, PointEpx::new(20.0, 110.0), 1.0, Mods::NONE);
    assert_eq!((fx.framed(), fx.caret_cells()), (vec![], vec![]), "the field has the keyboard");
    fx.mouse(Phase::Up, PointEpx::new(20.0, 110.0), 0.1, Mods::NONE);
    fx.click(0, 1, Mods::NONE);
    assert_eq!(fx.framed().len(), 2);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::EDITABLE, false);
    fx.frame();
    assert_eq!(fx.framed(), [], "nobody types in it now");
    fx.rt.set_prop(doc, prop::EDITABLE, true);
    fx.frame();
    assert_eq!(fx.framed().len(), 2);
    fx.rt.set_text(&mut fx.page, doc, "plain words");
    fx.frame();
    assert_eq!(fx.framed(), [], "another text");
}

/// A key lays out the line it changed and nothing else, however long the
/// text: one line, and the caret's places.
///
/// Red when a key reads the whole text or lays out the lines around it
/// again.
#[test]
fn a_key_lays_out_its_own_line() {
    let text: String = (0..5000).map(|line| format!("line {line}\n")).collect();
    let mut fx: Fx = Fx::at(&text, 13);
    fx.text.asks.set(0);
    fx.key(Key::Char('x'), Mods::NONE);
    assert_eq!(fx.lines()[1], "line 1x");
    let asks: u32 = fx.text.asks.get();
    assert!(asks <= 3, "{asks} texts laid out for one letter");
    fx.text.asks.set(0);
    fx.key(Key::Enter, Mods::NONE);
    assert_eq!(fx.lines()[..3], ["line 0", "line 1x", ""]);
    assert!(fx.text.asks.get() <= 4, "{} texts laid out for a line more", fx.text.asks.get());
}

/// A line of a megabyte is typed in as a short one is: each key lays out the
/// piece of it that shows the caret, the caret goes from row to row over every
/// cut, and what is copied has no line end at one.
///
/// Red when a file that is one line is laid out whole at a key, a row is
/// skipped or the caret shows elsewhere than its letter.
#[test]
fn a_very_long_line_is_typed_in_by_pieces() {
    let text: String = (0..150_000).map(|word| format!("{:05} ", word * 7919 % 100_003)).collect();
    let mut fx: Fx = Fx::folded_at(&text, 13);
    fx.text.asks.set(0);
    fx.key(Key::Char('x'), Mods::NONE);
    assert!(fx.text.asks.get() <= 6, "{} texts laid out for one letter", fx.text.asks.get());
    assert_eq!(fx.caret_cells(), [(0, 14)]);
    fx.key(Key::Backspace, Mods::NONE);
    let doc: NodeId = fx.doc();
    let caret = |fx: &Fx| fx.rt.selection_start(doc).expect("a caret").0;
    // 36 letters a row, so six words.
    for row in 1..400 {
        let before: usize = caret(&fx);
        fx.key(Key::Down, Mods::NONE);
        let now: usize = caret(&fx);
        assert!(now > before && now - before <= 36 && (now - 13).is_multiple_of(6), "row {row}: {before} to {now}");
        let [cell] = fx.caret_cells()[..] else { panic!("no caret shows at row {row}") };
        assert_eq!(cell.1, 13, "row {row}");
    }
    assert!(caret(&fx) > 13_000, "three cuts lie behind");
    fx.key(Key::End, CTRL_SHIFT);
    assert_eq!(fx.copy().expect("selected").lines().count(), 1);
    fx.key(Key::Home, CTRL_SHIFT);
    for _ in 0..3 {
        fx.key(Key::Up, Mods::NONE);
    }
    fx.key(Key::End, Mods::CTRL);
    fx.key(Key::Enter, Mods::NONE);
    fx.key(Key::Char('y'), Mods::NONE);
    assert!(fx.source().ends_with(" \ny"));
    let y: &RectEpx = &fx.carets()[0];
    assert_eq!(y.x, Epx(11.0));
}

/// A very long line has one number, pasted or there from the start, and is one
/// line to who reads it: three clicks select all of it, and what is copied has
/// no line end where the view cuts it.
#[test]
fn a_very_long_line_is_one_line_to_who_reads_it() {
    let long: String = "some words, ".repeat(1500);
    let mut fx: Fx = Fx::at("a\n\nb", 2);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    fx.frame();
    fx.paste(&long);
    fx.key(Key::End, Mods::CTRL);
    let last = |fx: &Fx| fx.lines().into_iter().rev().take(2).collect::<Vec<String>>();
    assert_eq!(last(&fx), ["b", "3"]);
    let text: String = format!("a\n{long}\nb");
    let mut fx: Fx = Fx::at(&text, text.len());
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    fx.frame();
    fx.key(Key::End, Mods::CTRL);
    assert_eq!(last(&fx), ["b", "3"]);

    let mut fx: Fx = Fx::new(&text);
    fx.rt.set_prop(doc, prop::EDITABLE, false);
    fx.frame();
    fx.clicks(2, 3, Mods::NONE, 3);
    assert_eq!(fx.copy().map(|copied| copied.trim_end_matches('\n').len()), Some(long.len()));
    fx.key(Key::Char('a'), Mods::CTRL);
    assert_eq!(fx.copy().as_deref(), Some(text.as_str()));
}

/// `caret_line_color=` is behind each line a caret is on, all its rows, from
/// its words to the box's right edge, and its number is in the text's own
/// color. A line with something selected is not marked, nor a text that is only
/// read. The mark stays while the keyboard is elsewhere.
///
/// Red when the mark stays at a line the caret left, covers one row of a line
/// of two, or shows through a selection.
#[test]
fn the_line_a_caret_is_on_is_marked() {
    let mut fx: Fx = Fx::at("a\nb\nc\nd", 2);
    let doc: NodeId = fx.doc();
    let marked = |fx: &Fx| -> Vec<(i32, i32)> {
        let rects = fx.draws.iter().filter_map(|draw| match draw {
            Draw::Quad { rect, color, .. } if color.0 == [255, 255, 255, 20] => Some(*rect),
            _ => None,
        });
        rects.inspect(|rect| assert_eq!(rect.right(), VIEW.right())).map(|rect| ((rect.y.0 / 25.0).round() as i32, (rect.h.0 / 25.0).round() as i32)).collect()
    };
    assert_eq!(marked(&fx), [], "no color, no mark");
    fx.rt.set_prop(doc, prop::CARET_LINE_COLOR, Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 20]));
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    fx.frame();
    assert_eq!(marked(&fx), [(1, 1)]);
    let strong = |fx: &Fx| -> Vec<String> { fx.draws.iter().filter_map(|draw| match draw { Draw::RichText { rich, color, .. } if color.0[3] == 255 => Some(fx.page.rich(*rich).text().to_string()), _ => None }).filter(|text| text.parse::<u32>().is_ok()).collect() };
    assert_eq!(strong(&fx), ["2"]);
    fx.key(Key::Down, Mods::NONE);
    fx.key(Key::Down, CTRL_ALT);
    assert_eq!((marked(&fx), strong(&fx)), (vec![(2, 1), (3, 1)], vec!["3".to_string(), "4".to_string()]), "two carets");
    assert!(fx.input.drop_selection(&fx.page, &mut fx.rt), "one caret again");
    fx.key(Key::Right, Mods::SHIFT);
    assert_eq!((marked(&fx).len(), strong(&fx).len()), (1, 1), "a letter is selected");
    fx.key(Key::Char('a'), Mods::CTRL);
    assert_eq!(marked(&fx), [(3, 1)], "of all that is selected, the line the caret is on");
    fx.key(Key::Left, Mods::NONE);
    let field: NodeId = fx.id("field");
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(field));
    fx.frame();
    assert_eq!(marked(&fx).len(), 1, "the keyboard is elsewhere");
    fx.rt.set_prop(doc, prop::EDITABLE, false);
    fx.frame();
    assert_eq!(marked(&fx), [], "a text to read");

    let mut fx: Fx = Fx::folded_at(&"one two ".repeat(8), 50);
    fx.rt.set_prop(doc, prop::CARET_LINE_COLOR, Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 20]));
    fx.frame();
    assert_eq!(marked(&fx), [(0, 2)], "a line of two rows");
}

/// A right click in a text with a Menu puts the caret there and opens the
/// Menu; on selected words it leaves them selected. The menu key opens it under
/// the caret. Only such a Menu shows the keys of a copy.
///
/// Red when an item that pastes writes where the caret was before.
#[test]
fn a_right_click_puts_the_caret_there() {
    let source = |holder: &str| format!("View v {{\n Column width=fill, height=fill {{\n  Input field width=100, height=20\n  {holder} {{\n   Menu {{ MenuItem text=\"Paste\", keys=\"Ctrl+V\", on:activate=PasteText }}\n  }}\n }}\n}}\n");
    let mut fx: Fx = Fx::of(&source("Document doc width=fill, height=fill, font_size=20, font_color=#102030, editable=true"));
    let doc: NodeId = fx.doc();
    fx.rt.set_text(&mut fx.page, doc, "one\ntwo three\nfour");
    fx.frame();
    let top: Epx = fx.kept.rects()[doc.index()].y;
    let right_click = |fx: &mut Fx, row: usize, letter: usize| {
        fx.now += 1.0;
        let at: PointEpx = Fx::point(row, letter) + PointEpx { x: Epx::ZERO, y: top };
        for (phase, held) in [(Phase::Down, Buttons::SECONDARY), (Phase::Up, Buttons::NONE)] {
            let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &fx.text, Touch::mouse(phase, at, fx.now, held));
            fx.hear(&events);
        }
        fx.frame();
    };
    let selected = |fx: &Fx| (fx.rt.selection_start(doc), fx.rt.selected_places(doc));
    right_click(&mut fx, 1, 4);
    assert!(fx.rt.is_menu_open());
    let whole: RectEpx = fx.kept.rects()[doc.index()];
    assert!(!fx.draws.iter().any(|draw| matches!(draw, Draw::Quad { rect, .. } if *rect == whole)), "no line around the text: its caret shows the place");
    assert_eq!((fx.input.focused(), selected(&fx)), (Some(doc), (Some(SourceByte(8)), None)));
    fx.key(Key::Escape, Mods::NONE);
    fx.rt.select_places(doc, SourceByte(4)..SourceByte(13));
    fx.frame();
    right_click(&mut fx, 1, 4);
    assert_eq!(selected(&fx).1, Some(SourceByte(4)..SourceByte(13)));
    right_click(&mut fx, 0, 1);
    assert_eq!(selected(&fx), (Some(SourceByte(1)), None), "beside them");
    fx.key(Key::Escape, Mods::NONE);
    fx.key(Key::Menu, Mods::NONE);
    let menu: NodeId = fx.page.node_ids().find(|node| fx.page.nodes[node.index()].kind == Kind::Menu).expect("the Menu");
    assert_eq!(fx.kept.rects()[menu.index()].y, top + Epx(25.0), "under the caret's line");

    let said: Vec<String> = compile(&source("Panel box width=fill"), &|_| None).diags.iter().map(|diag| diag.code.to_string()).collect();
    assert_eq!(said, ["G7032"], "a Panel has no words to paste into");
}

/// Lines that go or come move the numbers of the lines under them, and the
/// lines themselves.
///
/// Red when a number stays with its old line or a line is drawn where it
/// was.
#[test]
fn the_numbers_follow_the_lines() {
    let mut fx: Fx = Fx::at("a\nb\nc\nd", 1);
    let doc: NodeId = fx.doc();
    fx.rt.set_prop(doc, prop::LINE_NUMBERS, true);
    fx.frame();
    assert_eq!(fx.lines(), ["1", "a", "2", "b", "3", "c", "4", "d"]);
    fx.key(Key::Enter, Mods::NONE);
    assert_eq!(fx.lines(), ["1", "a", "2", "", "3", "b", "4", "c"]);
    fx.key(Key::Backspace, Mods::NONE);
    fx.key(Key::Delete, Mods::NONE);
    assert_eq!((fx.source(), fx.lines()), ("ab\nc\nd", ["1", "ab", "2", "c", "3", "d"].map(String::from).to_vec()));
}

/// The mouse on a Document that is typed in: a drag selects letters, a
/// double click a word, a triple click a line with its end, Shift goes on
/// from the caret, Alt adds a caret or takes one, Shift and Alt make a box.
///
/// Red when a press selects another place than a code editor does.
#[test]
fn the_mouse_selects_as_in_a_code_editor() {
    let mut fx: Fx = Fx::new("alpha beta\ngamma delta\nepsilon");
    let selected = |fx: &Fx| fx.rt.selected_source(fx.doc()).map(str::to_string);
    fx.drag((0, 2), (1, 5), Mods::NONE);
    assert_eq!(selected(&fx).as_deref(), Some("pha beta\ngamma"));
    assert_eq!(fx.marks().len(), 2, "a mark a line");
    assert_eq!(fx.caret_cells(), [(1, 5)], "the caret at the drag's end");
    fx.clicks(0, 7, Mods::NONE, 2);
    assert_eq!(selected(&fx).as_deref(), Some("beta"));
    fx.clicks(0, 7, Mods::NONE, 3);
    assert_eq!(selected(&fx).as_deref(), Some("alpha beta\n"));
    fx.click(1, 6, Mods::NONE);
    fx.click(2, 3, Mods::SHIFT);
    assert_eq!(selected(&fx).as_deref(), Some("delta\neps"));
    fx.click(0, 1, Mods::NONE);
    fx.click(2, 1, ALT);
    assert_eq!(fx.caret_cells(), [(0, 1), (2, 1)]);
    fx.type_text("-");
    assert_eq!(fx.source(), "a-lpha beta\ngamma delta\ne-psilon");
    fx.click(2, 2, ALT);
    assert_eq!(fx.caret_cells(), [(0, 2)], "a click on a caret takes it away");
    // A box from the caret on.
    fx.drag((1, 4), (2, 4), ALT_SHIFT);
    assert_eq!(fx.caret_cells(), [(0, 4), (1, 4), (2, 4)]);
    fx.key(Key::Delete, Mods::NONE);
    assert_eq!(fx.source(), "a-ha beta\ngaa delta\ne-ilon", "two letters of each row");
}

/// Alt and a drag add a selection in the row of the press. In another row they
/// make a box from the press, with no caret beside it, and back in the first
/// row the selection and the other carets are there again. With Ctrl too it is
/// running text over many rows.
///
/// Red when a column takes a click first, a letter typed in a box goes to a
/// caret elsewhere, or a word more loses the first one.
#[test]
fn alt_and_a_drag_add_a_word_or_make_a_box() {
    let mut fx: Fx = Fx::new("alpha beta\ngamma delta\nepsilon\nab");
    let selected = |fx: &Fx| fx.rt.selected_source(fx.doc()).map(str::to_string);
    // Two words of one row, both changed at once.
    fx.drag((0, 0), (0, 2), Mods::NONE);
    fx.drag((0, 6), (0, 8), ALT);
    assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 2), (0, 8)], 2));
    fx.type_text("-");
    assert_eq!(fx.source(), "-pha -ta\ngamma delta\nepsilon\nab");
    // A column, from the press and not from the caret there was.
    fx.click(3, 1, Mods::NONE);
    fx.mouse(Phase::Down, Fx::point(0, 2), 1.0, ALT);
    fx.mouse(Phase::Move, Fx::point(0, 4), 0.1, ALT);
    assert_eq!(fx.caret_cells(), [(0, 4), (3, 1)], "one row: beside the caret there was");
    fx.mouse(Phase::Move, Fx::point(2, 4), 0.1, ALT);
    assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 4), (1, 4), (2, 4)], 3), "another row: a box, alone");
    fx.mouse(Phase::Move, Fx::point(0, 3), 0.1, ALT);
    assert_eq!(fx.caret_cells(), [(0, 3), (3, 1)], "back: the caret there was too");
    fx.mouse(Phase::Move, Fx::point(2, 4), 0.1, ALT);
    fx.mouse(Phase::Up, Fx::point(2, 4), 0.1, ALT);
    fx.key(Key::Delete, Mods::NONE);
    assert_eq!(fx.source(), "-p -ta\ngaa delta\neplon\nab");
    // A column up, straight: a caret a row, and in a row too short its end.
    fx.drag((3, 3), (1, 3), ALT);
    assert_eq!(fx.caret_cells(), [(1, 3), (2, 3), (3, 2)]);
    // With Ctrl running text, as a drag with no key selects.
    fx.click(3, 0, Mods::NONE);
    fx.drag((0, 1), (1, 2), CTRL_ALT);
    assert_eq!(fx.caret_cells(), [(1, 2), (3, 0)]);
    fx.key(Key::Escape, Mods::NONE);
    // A press on a caret takes it away, though the hand shakes.
    fx.click(0, 1, Mods::NONE);
    fx.click(1, 1, ALT);
    fx.mouse(Phase::Down, Fx::point(1, 1), 1.0, ALT);
    fx.mouse(Phase::Move, Fx::point(1, 1) + PointEpx::new(1.0, 1.0), 0.1, ALT);
    fx.mouse(Phase::Up, Fx::point(1, 1) + PointEpx::new(1.0, 1.0), 0.1, ALT);
    assert_eq!(fx.caret_cells(), [(0, 1)]);
    // Words are added by words, over rows too.
    fx.clicks(0, 5, ALT, 2);
    assert_eq!(selected(&fx), None, "the first caret selects nothing");
    assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 1), (0, 6)], 1));
}

/// Up and Down go by the rows a long line folds into, keep to where they
/// started across, and Home and End go to the row's ends; the caret at a
/// fold shows at the end of the upper row after End.
///
/// Red when a folded line is one row to a key, a short row loses the place
/// across, or the caret jumps to the row under.
#[test]
fn up_and_down_go_by_rows() {
    let long: &str = "one two three four five six seven eight nine ten";
    let mut fx: Fx = Fx::folded_at(&format!("{long}\nab\nlast line"), 10);
    assert_eq!(fx.caret_cells(), [(0, 10)]);
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.caret_cells(), [(1, 10)], "the line's second row");
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.caret_cells(), [(2, 2)], "a short line: its end");
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.caret_cells(), [(3, 9)]);
    for _ in 0..3 {
        fx.key(Key::Up, Mods::NONE);
    }
    assert_eq!(fx.caret_cells(), [(0, 10)], "across as it started");
    fx.key(Key::End, Mods::NONE);
    let (row, letter): (i32, i32) = fx.caret_cells()[0];
    assert!(row == 0 && letter > 30, "the end of the upper row: {row}, {letter}");
    fx.key(Key::Home, Mods::SHIFT);
    assert_eq!(fx.rt.selected_source(fx.doc()), Some("one two three four five six seven "), "{:?}", fx.marks());
    assert_eq!(fx.caret_cells(), [(0, 0)]);
}

/// A caret that a key moves out of view brings the view with it: as little
/// as shows its row and the next (a view of four rows has no room for more),
/// or its row in the middle when it is far. Page Down moves both. A press
/// moves nothing.
///
/// Red when the caret is typed at out of view, or the view jumps further
/// than it must.
#[test]
fn the_view_follows_the_caret() {
    let text: String = (0..200).map(|line| format!("line {line}\n")).collect();
    let mut fx: Fx = Fx::at(&text, 0);
    let scroll = |fx: &Fx| fx.rt.scroll_of(fx.doc()).y;
    for _ in 0..2 {
        fx.key(Key::Down, Mods::NONE);
    }
    assert_eq!((scroll(&fx), fx.caret_cells()), (Epx::ZERO, vec![(2, 0)]), "the last row but one");
    fx.key(Key::Down, Mods::NONE);
    assert_eq!((scroll(&fx), fx.caret_cells()), (Epx(25.0), vec![(2, 0)]), "one row further");
    fx.key(Key::End, Mods::CTRL);
    assert_eq!(scroll(&fx), Epx(201.0 * 25.0 - 100.0), "the text's end");
    fx.key(Key::Home, Mods::CTRL);
    assert_eq!(scroll(&fx), Epx::ZERO);
    fx.key(Key::PageDown, Mods::NONE);
    assert_eq!((scroll(&fx), fx.caret_cells()), (Epx(75.0), vec![(0, 0)]), "a page less a row, the caret where it was");
    fx.key(Key::PageUp, Mods::NONE);
    assert_eq!((scroll(&fx), fx.caret_cells()), (Epx::ZERO, vec![(0, 0)]));
    // The wheel moved the view away: the next letter brings it back, its
    // row in the middle.
    let doc: NodeId = fx.doc();
    fx.rt.set_scroll(doc, PointEpx::new(0.0, 2500.0));
    fx.frame();
    assert!(fx.carets().is_empty(), "out of view");
    assert_eq!(fx.page.caret_box(doc, fx.kept.rects()), None);
    fx.rt.select_places(doc, SourceByte(text.find("line 50").unwrap())..SourceByte(text.find("line 50").unwrap()));
    fx.frame();
    fx.rt.set_scroll(doc, PointEpx::ZERO);
    fx.frame();
    fx.key(Key::Char('x'), Mods::NONE);
    assert_eq!(scroll(&fx), Epx(50.0 * 25.0 - 37.5), "line 50 in the middle of 100");
}

/// `PAGE` with a view of twelve rows; `more`: words for the Document's line.
fn tall(more: &str, text: &str) -> Fx {
    let mut fx: Fx = Fx::of(&PAGE.replace("height=100,", &format!("height=300, {more}")));
    let doc: NodeId = fx.doc();
    fx.rt.set_text(&mut fx.page, doc, text);
    fx.frame();
    fx
}

/// An arrow moves the view while the caret still has four rows before the
/// view's edge, on the side it goes to. What stays in its row moves nothing,
/// and neither does a step away from an edge the caret was clicked at.
///
/// Red when the caret goes to the edge before the view moves, when a letter
/// typed in the last row moves the text, or when Down in the first row moves
/// it the wrong way.
#[test]
fn an_arrow_keeps_four_rows_before_the_views_edge() {
    let text: String = (0..60).map(|line| format!("line {line}\n")).collect();
    let mut fx: Fx = tall("", &text);
    // The rows scrolled away, and the caret's row in the view.
    let place = |fx: &Fx| (fx.rt.scroll_of(fx.doc()).y / Epx(25.0), fx.caret_cells()[0].0);
    let go = |fx: &mut Fx, key: Key, times: usize| {
        for _ in 0..times {
            fx.key(key, Mods::NONE);
        }
    };
    fx.click(0, 0, Mods::NONE);
    go(&mut fx, Key::Down, 7);
    assert_eq!(place(&fx), (0.0, 7), "four rows under it");
    go(&mut fx, Key::Down, 1);
    assert_eq!(place(&fx), (1.0, 7), "and still four");
    go(&mut fx, Key::Down, 20);
    assert_eq!(place(&fx), (21.0, 7));
    go(&mut fx, Key::Up, 3);
    assert_eq!(place(&fx), (21.0, 4), "four over it");
    go(&mut fx, Key::Up, 2);
    assert_eq!(place(&fx), (19.0, 4));
    // Clicked at an edge.
    fx.click(11, 2, Mods::NONE);
    assert_eq!(place(&fx), (19.0, 11), "a press moves nothing");
    fx.type_text("ab");
    go(&mut fx, Key::Left, 1);
    assert_eq!(place(&fx), (19.0, 11), "nor do a letter and a step in its row");
    go(&mut fx, Key::Up, 1);
    assert_eq!(place(&fx), (19.0, 10), "nor a step away from the edge");
    go(&mut fx, Key::Down, 1);
    assert_eq!(place(&fx), (23.0, 7), "towards it: four rows again");
    fx.click(0, 0, Mods::NONE);
    go(&mut fx, Key::Down, 1);
    assert_eq!(place(&fx), (23.0, 1), "away from the first row");
    go(&mut fx, Key::Up, 1);
    assert_eq!(place(&fx), (19.0, 4));
    // A new line is a step down.
    fx.click(11, 2, Mods::NONE);
    go(&mut fx, Key::Enter, 1);
    assert_eq!(place(&fx), (24.0, 7), "Enter");
    // The text's own ends.
    fx.key(Key::End, Mods::CTRL);
    assert_eq!(place(&fx), (50.0, 11), "the last row at the bottom: there is nothing under it");
    fx.key(Key::Home, Mods::CTRL);
    assert_eq!(place(&fx), (0.0, 0));
}

/// With `scroll_past_end=true` the last row has four empty ones under it once
/// the caret is there, and Page Down goes no further. A view the reader
/// scrolled past the end stays there.
///
/// Red when a key leaves the caret at the view's last row at the text's end,
/// Page Down leaves a view with nothing in it, or a letter typed in the last
/// line pulls the view back.
#[test]
fn the_caret_at_the_texts_end_has_room_under_it() {
    let text: String = (0..60).map(|line| format!("line {line}\n")).collect::<String>().trim_end().to_string();
    let mut fx: Fx = tall("scroll_past_end=true,", &text);
    let place = |fx: &Fx| (fx.rt.scroll_of(fx.doc()).y / Epx(25.0), fx.caret_cells()[0].0);
    fx.click(0, 0, Mods::NONE);
    fx.key(Key::End, Mods::CTRL);
    assert_eq!(place(&fx), (52.0, 7));
    fx.key(Key::Home, Mods::CTRL);
    assert_eq!(place(&fx), (0.0, 0));
    for _ in 0..9 {
        fx.key(Key::PageDown, Mods::NONE);
    }
    assert_eq!(place(&fx), (52.0, 7));
    let doc: NodeId = fx.doc();
    fx.rt.set_scroll(doc, PointEpx::new(0.0, 1.0e6));
    fx.frame();
    fx.frame();
    assert_eq!(place(&fx), (59.0, 0), "the last row at the top");
    fx.type_text("!");
    fx.key(Key::PageDown, Mods::NONE);
    assert_eq!(place(&fx), (59.0, 0), "where the reader scrolled to");
    fx.key(Key::Up, Mods::NONE);
    assert_eq!(place(&fx), (54.0, 4));
}

/// Commands run from their keys: one of each family, so a key that lost its
/// command shows. The commands themselves are `gogo-edit`'s to test.
///
/// Red when a key does nothing or another's work.
#[test]
fn the_keys_of_a_code_editor() {
    let done = |text: &str, at: usize, keys: &[(Key, Mods)]| {
        let mut fx: Fx = Fx::at(text, at);
        for (key, mods) in keys {
            fx.key(*key, *mods);
        }
        fx.source().to_string()
    };
    let char = Key::Char;
    assert_eq!(done("a b", 1, &[(Key::Tab, Mods::NONE)]), "a    b", "Tab goes to the next stop");
    assert_eq!(done("a\nb", 0, &[(char(']'), Mods::CTRL)]), "    a\nb");
    assert_eq!(done("    a", 5, &[(Key::TabBack, Mods::SHIFT)]), "a");
    assert_eq!(done("one two", 7, &[(Key::Backspace, Mods::CTRL)]), "one ");
    assert_eq!(done("one two", 0, &[(Key::Delete, Mods::CTRL)]), " two");
    assert_eq!(done("a\nb\nc", 0, &[(Key::Down, ALT)]), "b\na\nc");
    assert_eq!(done("a\nb", 0, &[(Key::Down, ALT_SHIFT)]), "a\na\nb");
    assert_eq!(done("a\nb", 2, &[(char('k'), CTRL_SHIFT)]), "a");
    assert_eq!(done("a\nb", 0, &[(Key::Enter, Mods::CTRL), (char('x'), Mods::NONE)]), "a\nx\nb");
    assert_eq!(done("a\nb", 2, &[(Key::Enter, CTRL_SHIFT), (char('x'), Mods::NONE)]), "a\nx\nb");
    assert_eq!(done("a\nb", 0, &[(Key::Down, CTRL_ALT), (char('x'), Mods::NONE)]), "xa\nxb");
    assert_eq!(done("cat dog cat", 1, &[(char('d'), Mods::CTRL), (char('d'), Mods::CTRL), (char('x'), Mods::NONE)]), "x dog x");
    assert_eq!(done("cat dog cat", 1, &[(char('L'), CTRL_SHIFT), (char('x'), Mods::NONE)]), "x dog x");
    assert_eq!(done("ab\ncd", 0, &[(char('l'), Mods::CTRL), (Key::Delete, Mods::NONE)]), "cd");
    assert_eq!(done("ab", 1, &[(char('a'), Mods::CTRL), (char('x'), Mods::NONE)]), "x");
    assert_eq!(done("ab", 2, &[(char('c'), Mods::NONE), (char('z'), Mods::CTRL)]), "ab");
    assert_eq!(done("ab", 2, &[(char('c'), Mods::NONE), (char('z'), Mods::CTRL), (char('y'), Mods::CTRL)]), "abc");
    assert_eq!(done("ab", 2, &[(char('c'), Mods::NONE), (char('z'), Mods::CTRL), (char('Z'), CTRL_SHIFT)]), "abc");
    // On a Mac, Option and a letter are another letter.
    assert_eq!(done("ab", 0, &[(char('s'), Mods::CTRL), (char('x'), ALT)]), if cfg!(target_os = "macos") { "xab" } else { "ab" }, "a key with no command types nothing");
}

/// Esc takes the carets but the first away, then what it selects, and then
/// has nothing to take: it goes back.
///
/// Red when Esc leaves a selection and goes back, or is used for nothing.
#[test]
fn esc_goes_back_to_one_caret() {
    let mut fx: Fx = Fx::at("cat dog cat", 1);
    fx.key(Key::Char('d'), Mods::CTRL);
    fx.key(Key::Char('d'), Mods::CTRL);
    assert_eq!((fx.caret_cells().len(), fx.marks().len()), (2, 2));
    assert!(fx.input.drop_selection(&fx.page, &mut fx.rt));
    fx.frame();
    assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 3)], 1));
    assert!(fx.input.drop_selection(&fx.page, &mut fx.rt));
    fx.frame();
    assert_eq!((fx.caret_cells(), fx.marks().len()), (vec![(0, 3)], 0));
    assert!(!fx.input.drop_selection(&fx.page, &mut fx.rt), "nothing left to take");
}

/// Copy, cut and paste: with nothing selected the whole line, which comes
/// back over the caret's line, in another Document too; line breaks become
/// the file's own.
///
/// Red when a copied line comes back in the middle of one, or a paste mixes
/// the line ends.
#[test]
fn a_line_copied_comes_back_as_a_line() {
    let mut fx: Fx = Fx::at("one\r\ntwo\r\nthree", 6);
    let copied: String = fx.copy().expect("the caret's line");
    assert_eq!(copied, "two\r\n");
    let mut other: Fx = Fx::at("alpha\nbeta", 8);
    other.paste(&copied);
    assert_eq!(other.source(), "alpha\ntwo\nbeta");
    assert_eq!((fx.cut().as_deref(), fx.source()), (Some("two\r\n"), "one\r\nthree"));
    fx.paste("x\ny");
    assert_eq!(fx.source(), "one\r\nx\r\nythree", "text from elsewhere goes to the caret");
    assert_eq!(fx.edits, 2);
    fx.key(Key::Char('z'), Mods::CTRL);
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(fx.source(), "one\r\ntwo\r\nthree", "each a step of undo");
}

/// Code beside the person: `edit_text` changes places in one step of undo
/// and the caret stays at its letter, `undo` and `redo` go through every
/// change, `is_changed` compares with the last save.
///
/// Red when code's change drops the undo or moves the caret off its letter,
/// or the save point is lost.
#[test]
fn code_edits_beside_the_person() {
    let mut fx: Fx = Fx::at("one\ntwo\nthree\n", 5);
    let doc: NodeId = fx.doc();
    assert!(!fx.rt.is_changed(doc));
    fx.type_text("X");
    assert!(fx.rt.is_changed(doc));
    fx.rt.mark_saved(doc);
    assert!(!fx.rt.is_changed(doc));
    let places = [(SourceByte(9)..SourceByte(14), "3"), (SourceByte(0)..SourceByte(3), "first\nsecond")];
    fx.rt.edit_text(&fx.page, doc, places).expect("two places, in any order");
    assert_eq!(fx.source(), "first\nsecond\ntXwo\n3\n");
    fx.frame();
    assert_eq!(fx.lines(), ["first", "second", "tXwo", "3"]);
    assert_eq!(fx.caret_cells(), [(2, 2)], "after the same letter");
    assert_eq!(fx.edits, 1, "code's change is no news to it");
    assert!(fx.rt.is_changed(doc));
    assert!(fx.rt.undo(doc));
    assert_eq!((fx.source(), fx.rt.is_changed(doc)), ("one\ntXwo\nthree\n", false), "as saved");
    assert!(fx.rt.undo(doc) && !fx.rt.undo(doc), "the person's letter, and no more");
    assert_eq!((fx.source(), fx.rt.is_changed(doc)), ("one\ntwo\nthree\n", true));
    assert!(fx.rt.redo(doc) && fx.rt.redo(doc) && !fx.rt.redo(doc));
    let overlap = [(SourceByte(0)..SourceByte(4), "a"), (SourceByte(2)..SourceByte(5), "b")];
    assert!(matches!(fx.rt.edit_text(&fx.page, doc, overlap), Err(EditError::Overlap(_))));
    assert!(matches!(fx.rt.edit_text(&fx.page, doc, [(SourceByte(90)..SourceByte(91), "a")]), Err(EditError::NoSuchPlace(_))));
    assert_eq!(fx.source(), "first\nsecond\ntXwo\n3\n", "nothing changed by either");
}

/// Lines code puts above the view move nothing that is in it.
///
/// Red when a change far above pushes what the person reads down.
#[test]
fn a_change_above_keeps_the_view_still() {
    let text: String = (0..200).map(|line| format!("line {line}\n")).collect();
    let mut fx: Fx = Fx::at(&text, 0);
    let doc: NodeId = fx.doc();
    fx.rt.set_scroll(doc, PointEpx::new(0.0, 2500.0));
    fx.frame();
    let shown: Vec<String> = fx.lines();
    fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..SourceByte(0), "new\nnew\n"), (SourceByte(7)..SourceByte(14), "")]).expect("places of the text");
    fx.frame();
    assert_eq!(fx.lines(), shown);
    assert_eq!(fx.rt.scroll_of(doc).y, Epx(2500.0 + 25.0), "two lines came and one went");
}

/// A text with no `editable=true`, and one that shows as Markdown, take no
/// letter, and Tab leaves them; `editable` written later makes the first one
/// typed in, and taken back it keeps what was typed.
///
/// Red when a text to read is changed by a key.
#[test]
fn a_text_to_read_takes_no_letter() {
    let mut fx: Fx = Fx::of(&PAGE.replace(", editable=true", ""));
    let doc: NodeId = fx.doc();
    fx.rt.set_text(&mut fx.page, doc, "one\ntwo");
    fx.frame();
    fx.click(0, 1, Mods::NONE);
    fx.type_text("x");
    fx.paste("y");
    assert_eq!((fx.source(), fx.edits, fx.carets().len()), ("one\ntwo", 0, 0));
    assert_eq!(fx.copy(), None, "nothing selected, nothing to copy");
    fx.rt.set_prop(doc, prop::EDITABLE, true);
    fx.frame();
    fx.click(0, 1, Mods::NONE);
    fx.type_text("x");
    assert_eq!(fx.source(), "oxne\ntwo");
    fx.rt.set_prop(doc, prop::EDITABLE, false);
    fx.frame();
    fx.type_text("y");
    assert_eq!((fx.source(), fx.carets().len()), ("oxne\ntwo", 0));
    fx.key(Key::Tab, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(fx.id("field")), "Tab goes on from a text to read");
}

/// A Document that shows Markdown is read, whatever `editable=` says: its
/// marks do not show, so nobody could see what they type. Words added to a
/// text that was typed in as Markdown go on from what was typed.
///
/// Red when a letter goes into a text whose marks are hidden, or the typed
/// letters are gone.
#[cfg(feature = "markdown")]
#[test]
fn markdown_is_read() {
    let mut fx: Fx = Fx::at("# One", 5);
    let doc: NodeId = fx.doc();
    fx.type_text("!");
    fx.rt.append_markdown(&mut fx.page, doc, " Two");
    fx.frame();
    assert_eq!((fx.source(), fx.lines()), ("# One! Two", vec!["One! Two".to_string()]));
    assert!(!fx.rt.is_editable(&fx.page, doc));
    fx.type_text("x");
    assert_eq!((fx.source(), fx.carets().len()), ("# One! Two", 0));
}

/// A blank line inside a selection shows a mark, as its line end is selected
/// too; one after the selection's end shows none.
///
/// Red when a selection over blank lines looks as if it had holes.
#[test]
fn a_selected_blank_line_shows_a_mark() {
    let mut fx: Fx = tall("", "ab\n\ncd\n\n");
    fx.drag((0, 0), (2, 2), Mods::NONE);
    let rows: Vec<i32> = fx.marks().iter().map(|mark| (mark.y.0 / 25.0).round() as i32).collect();
    assert_eq!(rows, [0, 1, 2]);
    fx.key(Key::Right, Mods::SHIFT);
    assert_eq!(fx.marks().len(), 3, "the caret is on the last line, and its end is not selected");
    fx.key(Key::Char('a'), Mods::CTRL);
    assert_eq!(fx.marks().len(), 4, "the fourth line's end is");
}

/// Ctrl+A and Ctrl+Shift+L select what is out of view and leave the view
/// where it is, as VS Code does; a letter typed then shows its caret.
///
/// Red when selecting all of a long file jumps to its end.
#[test]
fn selecting_all_leaves_the_view_where_it_is() {
    let mut fx: Fx = Fx::at(&"one\n".repeat(50), 0);
    for (key, mods) in [(Key::Char('a'), Mods::CTRL), (Key::Char('l'), CTRL_SHIFT)] {
        fx.key(key, mods);
        assert_eq!((fx.rt.scroll_of(fx.doc()).y, fx.marks().first().map(|mark| mark.y)), (Epx(0.0), Some(Epx(0.0))), "{key:?}");
        fx.rt.select_places(fx.doc(), SourceByte(0)..SourceByte(3));
        fx.frame();
    }
}

/// An empty file that gets its first lines shows them.
///
/// Red when it shows the blank line at its end: the one line that was there
/// before is kept still.
#[test]
fn an_empty_file_shows_the_lines_it_gets() {
    for is_typed_in in [false, true] {
        let mut fx: Fx = Fx::new("");
        if is_typed_in {
            fx.click(0, 0, Mods::NONE);
        }
        let doc: NodeId = fx.doc();
        fx.rt.set_text(&mut fx.page, doc, "one\ntwo\n");
        fx.frame();
        assert_eq!(fx.lines(), ["one", "two", ""]);
    }
}

/// Code in its colors keeps them while it is typed in, a string of many
/// lines colors what comes after it, and Ctrl+/ puts the language's comment.
///
/// Red when a typed line loses its colors, the lines after an opened string
/// keep their old ones, or a file's language is not known to the keys.
#[test]
fn code_is_colored_while_it_is_typed() {
    let mut fx: Fx = Fx::new("");
    let doc: NodeId = fx.doc();
    let read: gogo_ui::ReadText = fx.rt.text_reader(&fx.page, doc).read_code("Label one\nLabel two\n".to_string(), gogo_ui::Syntax::Gogo);
    fx.rt.set_read_text(&mut fx.page, doc, read);
    fx.frame();
    let color_of = |fx: &Fx, line: &str| {
        let rich: gogo_ui::RichId = fx.draws.iter().find_map(|draw| if let Draw::RichText { rich, .. } = draw && fx.page.rich(*rich).text() == line { Some(*rich) } else { None }).unwrap_or_else(|| panic!("`{line}` in {:?}", fx.lines()));
        let shown: RichStr<'_> = fx.page.rich(rich);
        shown.format(shown.runs()[0].format).color
    };
    let kind: Option<Color_Straight_Srgb_4xU8_RGBA> = color_of(&fx, "Label one");
    assert!(kind.is_some());
    fx.click(0, 9, Mods::NONE);
    fx.type_text("s");
    assert_eq!((color_of(&fx, "Label ones"), color_of(&fx, "Label two")), (kind, kind));
    fx.key(Key::Char('/'), Mods::CTRL);
    assert_eq!(fx.source(), "// Label ones\nLabel two\n");
    assert_ne!(color_of(&fx, "// Label ones"), kind);
    fx.key(Key::Char('/'), Mods::CTRL);
    fx.key(Key::End, Mods::NONE);
    fx.paste(" \"\"\"");
    let quoted: Option<Color_Straight_Srgb_4xU8_RGBA> = color_of(&fx, "Label two");
    assert_ne!(quoted, kind, "inside the string now");
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(color_of(&fx, "Label two"), kind);
}

/// A large file shows with the colors of its first part, and the others come
/// after: no line moves then, and what was typed and selected meanwhile stays.
///
/// Red when the second read is dropped as the same text, when it takes the
/// selection or the undo along, or when a letter typed before it leaves the
/// rest of the file with no colors.
#[test]
fn the_colors_of_the_rest_come_after_the_first() {
    const TEXT: &str = "Label one\nLabel two\nLabel three\n";
    let mut fx: Fx = Fx::new("");
    let doc: NodeId = fx.doc();
    // `None`: plain. A line with two words has a run for each.
    let colors = |fx: &Fx| -> Vec<bool> {
        let lines = fx.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(fx.page.rich(*rich)) } else { None });
        lines.filter(|line| line.text().starts_with("Label")).map(|line| line.format(line.runs()[0].format).color.is_some()).collect()
    };
    let places = |fx: &Fx| -> Vec<RectEpx> { fx.draws.iter().filter_map(|draw| if let Draw::RichText { rect, .. } = draw { Some(*rect) } else { None }).collect() };
    let read = |fx: &mut Fx, colored: usize| fx.rt.text_reader(&fx.page, doc).read_code_start(TEXT.to_string(), gogo_ui::Syntax::Gogo, colored);
    let start: gogo_ui::ReadText = read(&mut fx, 10);
    fx.rt.set_read_text(&mut fx.page, doc, start.clone());
    fx.frame();
    assert_eq!(colors(&fx), [true, false, false]);
    let before: Vec<RectEpx> = places(&fx);
    fx.rt.select_places(doc, SourceByte(6)..SourceByte(9));
    fx.frame();
    let whole: gogo_ui::ReadText = read(&mut fx, usize::MAX);
    fx.rt.set_read_text(&mut fx.page, doc, whole);
    fx.frame();
    assert_eq!(colors(&fx), [true; 3]);
    assert_eq!((places(&fx), fx.rt.selected_places(doc)), (before, Some(SourceByte(6)..SourceByte(9))));
    fx.rt.set_read_text(&mut fx.page, doc, start.clone());
    fx.frame();
    assert_eq!(colors(&fx), [true; 3], "a start of what shows whole is nothing new");

    let mut fx: Fx = Fx::new("");
    fx.rt.set_read_text(&mut fx.page, doc, start);
    fx.frame();
    fx.click(0, 9, Mods::NONE);
    fx.type_text("s");
    assert_eq!((fx.source(), colors(&fx)), ("Label ones\nLabel two\nLabel three\n", vec![true; 3]));
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((fx.source(), colors(&fx)), (TEXT, vec![true; 3]));
}

/// A file that is one very long line: the pieces it is cut into are the same
/// with the colors of its start alone.
#[test]
fn a_long_line_has_the_colors_of_its_start() {
    let text: String = "{\"a\": 12}, ".repeat(3_000);
    let mut fx: Fx = Fx::new("");
    let doc: NodeId = fx.doc();
    let syntax: gogo_ui::Syntax = gogo_ui::Syntax::of_file("data.json");
    let mut seen: Vec<(Vec<String>, bool)> = Vec::new();
    for colored in [200, usize::MAX] {
        let read: gogo_ui::ReadText = fx.rt.text_reader(&fx.page, doc).read_code_start(text.clone(), syntax, colored);
        fx.rt.set_read_text(&mut fx.page, doc, read);
        fx.frame();
        let first: RichStr<'_> = fx.draws.iter().find_map(|draw| if let Draw::RichText { rich, .. } = draw && fx.page.rich(*rich).text().starts_with('{') { Some(fx.page.rich(*rich)) } else { None }).expect("the line's start");
        let is_colored = |from: usize| first.spans().any(|(range, format)| range.start >= from && first.format(format).color.is_some());
        assert!(is_colored(0) && first.text().len() > 1_000);
        seen.push((fx.lines(), is_colored(1_000)));
    }
    assert_eq!(seen[0].0, seen[1].0, "cut in the same places");
    assert_eq!((seen[0].1, seen[1].1), (false, true));
}

/// A text read on a thread that is changed before it showed once, as a file
/// with typing that was kept, shows with the change, and Ctrl+Z takes it back.
///
/// Red when the text shows as the thread read it.
#[test]
fn an_edit_before_the_first_frame_shows() {
    let mut fx: Fx = Fx::new("");
    let doc: NodeId = fx.doc();
    let read: gogo_ui::ReadText = fx.rt.text_reader(&fx.page, doc).read_code("one\ntwo\n".to_string(), gogo_ui::Syntax::None);
    fx.rt.set_read_text(&mut fx.page, doc, read);
    fx.rt.edit_text(&fx.page, doc, [(SourceByte(0)..SourceByte(4), "one\nand a half\n")]).expect("a place of the text");
    fx.frame();
    assert_eq!(fx.lines(), ["one", "and a half", "two", ""]);
    fx.click(1, 10, Mods::NONE);
    fx.type_text("!");
    assert_eq!((fx.source(), fx.lines()[1].as_str()), ("one\nand a half!\ntwo\n", "and a half!"));
    fx.key(Key::Char('z'), Mods::CTRL);
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((fx.source(), fx.lines()), ("one\ntwo\n", ["one", "two", ""].map(String::from).to_vec()));
}

/// Tab stays in a Document that is typed in, and its carets go when the
/// keyboard leaves it; they come back with it, where they were.
///
/// Red when Tab leaves the text, or a caret shows in a Document that hears
/// no key.
#[test]
fn the_carets_show_while_it_has_the_keyboard() {
    let mut fx: Fx = Fx::at("one", 3);
    fx.key(Key::Tab, Mods::NONE);
    assert_eq!((fx.input.focused(), fx.source()), (Some(fx.doc()), "one "));
    let (doc, field): (NodeId, NodeId) = (fx.doc(), fx.id("field"));
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(field));
    fx.frame();
    assert!(fx.carets().iter().all(|caret| caret.y > Epx(100.0)), "the field's alone: {:?}", fx.carets());
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(doc));
    fx.frame();
    assert_eq!(fx.caret_cells(), [(0, 4)]);
}

/// `on:change=` says that the keyboard left a text that is another than when
/// it came, once: by a press elsewhere and by code. Typed and taken back, or
/// only looked at, it says nothing.
///
/// Red when a program that saves a file then never hears it, or saves one
/// nobody changed.
#[test]
fn the_page_hears_when_the_typing_is_over() {
    let mut fx: Fx = Fx::at("one", 3);
    let (doc, field): (NodeId, NodeId) = (fx.doc(), fx.id("field"));
    let field_at: PointEpx = PointEpx::new(20.0, 115.0);
    let leave = |fx: &mut Fx| {
        fx.mouse(Phase::Down, field_at, 1.0, Mods::NONE);
        fx.mouse(Phase::Up, field_at, 0.1, Mods::NONE);
        assert_eq!(fx.input.focused(), Some(field));
        std::mem::take(&mut fx.changes)
    };
    assert_eq!(leave(&mut fx), 0, "only looked at");
    fx.click(0, 3, Mods::NONE);
    fx.type_text("s");
    fx.click(0, 1, Mods::NONE);
    assert_eq!(fx.changes, 0, "a press in the text itself is none");
    assert_eq!(leave(&mut fx), 1);
    fx.click(0, 3, Mods::NONE);
    assert_eq!(leave(&mut fx), 0, "nothing was typed since");
    fx.click(0, 3, Mods::NONE);
    fx.type_text("x");
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(leave(&mut fx), 0, "typed and taken back");
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(doc));
    fx.type_text("y");
    let events: EventList = fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), None);
    fx.hear(&events);
    assert_eq!(fx.changes, 1, "code took the keyboard");
}

/// The place at the view's top comes back in another lay-out of the same
/// text, in a line folded into rows too, and the caret stays where it was.
///
/// Red when a text comes back on other lines, or the caret goes with the view.
#[test]
fn the_place_at_the_top_comes_back() {
    let text: String = (0..60).map(|line| if line % 3 == 0 { "\n".to_string() } else { format!("line {line} of many words that fold into a second row\n") }).collect();
    let mut fx: Fx = Fx::at(&text, 4);
    let doc: NodeId = fx.doc();
    assert_eq!(fx.rt.place_at_top(&fx.page, doc), Some(SourceByte(0)));
    for line in [1usize, 2, 30, 31, 33] {
        let place: SourceByte = SourceByte(text.match_indices('\n').nth(line - 1).map_or(0, |(at, _)| at + 1));
        fx.rt.set_place_at_top(doc, place);
        assert_eq!(fx.rt.place_at_top(&fx.page, doc), Some(place), "asked for");
        fx.frame();
        assert_eq!(fx.rt.place_at_top(&fx.page, doc), Some(place), "line {line}");
        assert_eq!(fx.lines()[0], text[place.0..].lines().next().unwrap_or_default(), "line {line}");
    }
    assert_eq!(fx.rt.selection_start(doc), Some(SourceByte(4)), "the caret stays");
    fx.rt.set_place_at_top(doc, SourceByte(0));
    fx.frame();
    assert_eq!(fx.rt.scroll_of(doc), PointEpx::ZERO);
    fx.rt.set_place_at_top(doc, SourceByte(usize::MAX));
    fx.frame();
    assert_eq!(fx.lines().last().map(String::as_str), Some(""), "the view stops at the text's end");
    fx.rt.set_place_at_top(doc, SourceByte(0));
    fx.rt.select_places(doc, SourceByte(text.len())..SourceByte(text.len()));
    fx.frame();
    assert_eq!(fx.lines().last().map(String::as_str), Some(""), "the last thing asked is what shows");
}

/// A Markdown text scrolled to a part shows that part at the top of its
/// source, and the way back.
///
/// Red when "Edit" over a formatted text shows other lines than were in view.
#[cfg(feature = "markdown")]
#[test]
fn a_formatted_text_and_its_source_show_the_same_part() {
    let source: String = (0..40).map(|part| format!("## Part {part}\n\nWords of **part** {part}.\n\n- one\n- two\n\n")).collect();
    let mut fx: Fx = Fx::new("");
    let doc: NodeId = fx.doc();
    for part in [3usize, 20, 33] {
        let words: String = format!("## Part {part}\n");
        let place: SourceByte = SourceByte(source.find(&words).expect("a part"));
        fx.rt.set_markdown(&mut fx.page, doc, &source);
        fx.rt.set_place_at_top(doc, place);
        fx.frame();
        assert_eq!(fx.lines()[0], format!("Part {part}"), "as it reads");
        assert_eq!(fx.rt.place_at_top(&fx.page, doc), Some(place), "with its signs");
        fx.rt.set_text(&mut fx.page, doc, &source);
        fx.rt.set_place_at_top(doc, place);
        fx.frame();
        assert_eq!(fx.lines()[0], words.trim_end(), "as it is written");
        assert_eq!(fx.rt.place_at_top(&fx.page, doc), Some(place), "the whole line in view");
    }
}

/// A Document with no text of its own is an empty page to type in.
///
/// Red when a new file takes no letter.
#[test]
fn an_empty_document_takes_letters() {
    let mut fx: Fx = Fx::of(PAGE);
    fx.click(0, 0, Mods::NONE);
    assert_eq!(fx.caret_cells(), [(0, 0)]);
    fx.type_text("hi");
    assert_eq!((fx.source(), fx.lines()), ("hi", vec!["hi".to_string()]));
}

/// A new text from code starts over: one caret at its start, no undo.
///
/// Red when Ctrl+Z brings the letters of another file back.
#[test]
fn a_new_text_starts_over() {
    let mut fx: Fx = Fx::at("one", 3);
    fx.type_text("x");
    let doc: NodeId = fx.doc();
    fx.rt.set_text(&mut fx.page, doc, "two");
    fx.frame();
    assert_eq!((fx.source(), fx.rt.is_changed(doc)), ("two", false));
    fx.key(Key::Char('z'), Mods::CTRL);
    fx.type_text("y");
    assert_eq!(fx.source(), "ytwo");
}

/// Letters being composed show at the caret with a line under them, and are
/// the text's only when they are decided; given up, what they covered comes
/// back. Where no text is typed in the host keeps them.
///
/// Red when composed letters are typed twice, stay after they were given up,
/// or show no line.
#[test]
fn composed_letters_show_at_the_caret() {
    let mut fx: Fx = Fx::at("a b", 1);
    let compose = |fx: &mut Fx, text: &str| {
        let events: Option<EventList> = fx.input.compose(&mut fx.page, &mut fx.rt, text);
        fx.frame();
        events.is_some()
    };
    let line = |fx: &Fx| fx.draws.iter().filter(|draw| matches!(draw, Draw::Quad { rect, .. } if rect.h == Epx(1.0))).count();
    assert!(compose(&mut fx, "か"));
    assert!(compose(&mut fx, "かん"));
    assert_eq!((fx.lines(), line(&fx)), (vec!["aかん b".to_string()], 1));
    fx.input.end_compose(&mut fx.page, &mut fx.rt, "").expect("typed in");
    fx.frame();
    assert_eq!((fx.source(), line(&fx)), ("a b", 0), "given up");
    compose(&mut fx, "´");
    fx.input.end_compose(&mut fx.page, &mut fx.rt, "é").expect("typed in");
    fx.frame();
    assert_eq!((fx.source(), line(&fx)), ("aé b", 0));
    fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), None);
    assert!(!compose(&mut fx, "か"), "nothing has the keyboard");
}

/// The places a search lit move with their words while the text is typed in.
///
/// Red when a highlight stays where its word was.
#[test]
fn highlights_stay_on_their_words() {
    let mut fx: Fx = Fx::at("one cat\ncat", 0);
    let doc: NodeId = fx.doc();
    fx.rt.highlight_places(doc, &[SourceByte(4)..SourceByte(7), SourceByte(8)..SourceByte(11)]);
    fx.frame();
    let lit = |fx: &Fx| {
        let lit: Vec<(i32, i32)> = fx.draws.iter().filter_map(|draw| if let Draw::Quad { rect, color, .. } = draw && color.0[3] == 32 { Some(((rect.y.0 / 25.0).round() as i32, (rect.x.0 / 11.0).round() as i32)) } else { None }).collect();
        lit
    };
    assert_eq!(lit(&fx), [(0, 4), (1, 0)]);
    fx.type_text("xy");
    fx.key(Key::Enter, Mods::NONE);
    assert_eq!(lit(&fx), [(1, 4), (2, 0)]);
    // Lit by code after a key and before its frame, as a search that follows
    // the typing does; a key after that moves them.
    fx.press(Key::Char('z'), Mods::NONE);
    assert_eq!(fx.source(), "xy\nzone cat\ncat");
    fx.rt.highlight_places(doc, &[SourceByte(3)..SourceByte(5), SourceByte(12)..SourceByte(15)]);
    fx.press(Key::Char('z'), Mods::NONE);
    fx.frame();
    assert_eq!(lit(&fx), [(1, 0), (2, 0)], "the words there are now, not moved twice");
}

/// A finger: a tap puts the caret, a long press selects a word with two
/// handles, and a handle's drag moves its end.
///
/// Red when a finger cannot put the caret or the handles move the other
/// end.
#[test]
fn a_finger_puts_the_caret_and_drags_handles() {
    let mut fx: Fx = Fx::new("alpha beta gamma\nsecond");
    let touch = |fx: &mut Fx, phase: Phase, at: PointEpx, after: f64| {
        fx.now += after;
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t: fx.now, id: 1, ..Touch::PLAIN });
        fx.frame();
    };
    touch(&mut fx, Phase::Down, Fx::point(1, 2), 1.0);
    touch(&mut fx, Phase::Up, Fx::point(1, 2), 0.05);
    assert_eq!(fx.caret_cells(), [(1, 2)]);
    touch(&mut fx, Phase::Down, Fx::point(0, 7), 1.0);
    for _ in 0..60 {
        fx.frame();
    }
    touch(&mut fx, Phase::Up, Fx::point(0, 7), 1.0);
    assert_eq!(fx.rt.selected_source(fx.doc()), Some("beta"));
    assert_eq!(fx.rt.edit_bar, Some(fx.doc()));
    let handles: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::Circle { rect, .. } = draw { Some(*rect) } else { None }).collect();
    assert_eq!(handles.len(), 2, "a handle at each end");
    let end: PointEpx = PointEpx { x: handles[1].x + handles[1].w / 2.0, y: handles[1].y + handles[1].h / 2.0 };
    touch(&mut fx, Phase::Down, end, 1.0);
    touch(&mut fx, Phase::Move, Fx::point(1, 3), 0.1);
    touch(&mut fx, Phase::Up, Fx::point(1, 3), 0.1);
    assert_eq!(fx.rt.selected_source(fx.doc()), Some("beta gamma\nsec"));
}

/// A key after a click in one frame goes where the click was, not where the
/// caret was: the program was busy, and both came at once.
///
/// Red when a letter or a paste goes to the old place.
#[test]
fn a_key_comes_after_the_click_before_it() {
    let mut fx: Fx = Fx::at("one\ntwo", 0);
    let click = |fx: &mut Fx, row: usize, letter: usize| {
        fx.now += 1.0;
        for phase in [Phase::Down, Phase::Up] {
            fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(phase, Fx::point(row, letter), fx.now, Buttons::PRIMARY));
        }
    };
    click(&mut fx, 1, 3);
    fx.press(Key::Char('!'), Mods::NONE);
    fx.press(Key::Up, Mods::NONE);
    fx.press(Key::Char('?'), Mods::NONE);
    assert_eq!(fx.source(), "one?\ntwo!");
    click(&mut fx, 0, 0);
    assert!(fx.rt.has_presses_to_settle());
    fx.rt.settle_presses(&mut fx.page, &FixedAdvance);
    fx.paste("> ");
    assert_eq!(fx.source(), "> one?\ntwo!");
}

/// `editable=` is a Document's word, true or false.
///
/// Red when another kind takes it and does nothing with it, or `maybe`
/// builds.
#[test]
fn editable_is_a_documents_word() {
    let codes = |src: &str| compile(src, &|_| None).diags.iter().map(|diag| diag.code.to_string()).collect::<Vec<String>>();
    assert!(codes("View v { Document d height=100, editable=true }").is_empty());
    assert_eq!(codes("View v { Label l text=\"a\", editable=true }"), ["G2002"]);
    assert_eq!(codes("View v { Document d height=100, editable=maybe }"), ["G0078"]);
}

/// Finds `@` in a line, a color that code can change.
#[derive(Debug)]
struct OwnColor(Color_Straight_Srgb_4xU8_RGBA);

impl gogo_ui::ColorsInLine for OwnColor {
    fn colors_in(&self, line: &str, each: &mut dyn FnMut(gogo_ui::ColorInLine)) {
        line.match_indices('@').for_each(|(at, _)| each(gogo_ui::ColorInLine { bytes: at..at + 1, color: self.0, tinted: at..at + 1 }));
    }
}

/// A color that stands for another one now (`Runtime::show_colors`) costs the
/// lines that say it: the others are not measured again.
///
/// Red when a letter typed in a theme lays out every line in view.
#[test]
fn another_color_measures_the_lines_that_say_it() {
    let mut fx: Fx = Fx::new("one\ntwo @\nthree\nfour\n");
    let doc: NodeId = fx.doc();
    let mut asks_with = |color: u32| -> u32 {
        fx.text.asks.set(0);
        fx.rt.show_colors(doc, Some(std::sync::Arc::new(OwnColor(Color_Straight_Srgb_4xU8_RGBA::opaque(color)))));
        fx.frame();
        fx.text.asks.get()
    };
    let _ = asks_with(0x111111);
    assert_eq!(asks_with(0x111111), 0, "the same color");
    let asks: u32 = asks_with(0x222222);
    assert!((1..=3).contains(&asks), "{asks} texts laid out for one line");
}

/// What shows at the top of the view stays there while the Document gets
/// narrower and wider: the same line, as far into its rows, at its first width
/// again too. A Document at its end stays at its end.
///
/// Red when the lines above, which fold into more rows, move the text down as
/// a pane is made narrower.
#[test]
fn the_line_at_the_top_stays_there_in_another_width() {
    let text: String = (0..200).map(|line| format!("{line:03} {}\n", "word ".repeat(line % 23))).collect();
    let mut fx: Fx = Fx::new(&text);
    let doc: NodeId = fx.doc();
    for start in [text.find("100 ").expect("there"), text.find("112 ").expect("there") + 40] {
        fx.rt.set_prop(doc, prop::WIDTH, gogo_ui::prop::Sizing::Exact(Epx(400.0)));
        fx.frame();
        fx.rt.set_place_at_top(doc, SourceByte(start));
        fx.frame();
        let top: usize = fx.rt.place_at_top(&fx.page, doc).expect("a text").0;
        for width in [380.0, 250.0, 120.0, 90.0, 300.0, 700.0, 200.0, 400.0] {
            fx.rt.set_prop(doc, prop::WIDTH, gogo_ui::prop::Sizing::Exact(Epx(width)));
            fx.frame();
            let now: usize = fx.rt.place_at_top(&fx.page, doc).expect("a text").0;
            assert!(now.abs_diff(top) <= 2, "{width} wide: letter {now} at the top, was {top}");
        }
    }
    fx.rt.set_place_at_top(doc, SourceByte(text.len()));
    for width in [250.0, 120.0, 400.0] {
        fx.rt.set_prop(doc, prop::WIDTH, gogo_ui::prop::Sizing::Exact(Epx(width)));
        fx.frame();
        fx.frame();
        let top: usize = fx.rt.place_at_top(&fx.page, doc).expect("a text").0;
        assert!(top > text.find("190 ").expect("there"), "{width} wide: still at its end");
    }
}

/// A save of the page's file leaves a text being typed in as it was: what was
/// typed, the carets and the undo.
///
/// Red when a saved `.gogo` file loses what was not on the disk yet.
#[test]
fn a_saved_page_file_leaves_what_was_typed() {
    let mut fx: Fx = Fx::at("one\ntwo\nthree", 3);
    fx.type_text("!?");
    let carets: Vec<RectEpx> = fx.carets();
    let saved = compile(&PAGE.replace("Input field width=100", "Input field width=120"), &|_| None);
    assert!(!has_errors(&saved.diags), "{:#?}", saved.diags);
    gogo_ui::reload::swap(&mut fx.page, &mut fx.rt, saved.page).expect("the same nodes");
    fx.frame();
    assert_eq!((fx.source(), fx.carets()), ("one!?\ntwo\nthree", carets));
    assert!(fx.rt.is_changed(fx.doc()), "typed since the last save");
    fx.type_text("+");
    assert_eq!(fx.source(), "one!?+\ntwo\nthree");
    for _ in 0..3 {
        fx.key(Key::Char('z'), Mods { ctrl: true, ..Mods::NONE });
    }
    assert_eq!(fx.source(), "one\ntwo\nthree");
}
