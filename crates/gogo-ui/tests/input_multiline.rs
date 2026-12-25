//! An Input of many lines (`multiline=true`, `crate::field`): how tall it
//! is, which Enter commits, how the caret goes from line to line, and what
//! a press, a paste and the wheel do.

use std::cell::Cell;

use gogo_ui::field::CaretPlaces;
use gogo_ui::layout::{FixedAdvance, TextMeasure};
use gogo_ui::runtime::{FOCUSED, Runtime};
use gogo_ui::{Buttons, Draw, Epx, EventKind, EventList, Input, KeptFrame, Key, Mods, NodeId, Page, Phase, PointEpx, RectEpx, SizeEpx, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// A letter is 8.8 epx wide in 16 epx text, a line 20 epx tall
/// (`FixedAdvance`), and a field of one line 36.
const LETTER: f32 = 8.8;
const LINE: f32 = 20.0;
const ONE_LINE_FIELD: f32 = 36.0;
/// Above the first line of a field (`field::field_pad`).
const PAD: f32 = 8.0;

/// A field whose lines fold after 10 letters, with a button under it.
const FOLDS_AT_10: &str = "width=104.5, font_size=16, multiline=true";

fn page(words: &str) -> String {
    format!("View v {{ Column col halign=left, valign=top {{ Input prompt {words}, on:edit=Typed, on:change=Sent; Button under text=\"ok\", width=80, height=30 }} }}")
}

/// `FixedAdvance`, counting how often the letters' places are asked for.
struct Counting {
    asks: Cell<u32>,
}

impl TextMeasure for Counting {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut CaretPlaces) {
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
}

impl Fx {
    /// A page with the field `prompt` (`words` are its words), clicked, and
    /// `text` typed into it.
    fn new(words: &str, text: &str) -> Fx {
        let mut fx: Fx = Fx::of(&page(words));
        fx.click("prompt");
        fx.input.paste(&mut fx.page, &mut fx.rt, text);
        fx.frame();
        fx
    }

    fn of(source: &str) -> Fx {
        let compiled = compile(source, &|_| None);
        assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let rt: Runtime = Runtime::new(&compiled.page);
        let mut fx: Fx = Fx { page: compiled.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), text: Counting { asks: Cell::new(0) }, now: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &self.text, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    /// One key and a frame after it.
    fn key(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    fn mouse(&mut self, phase: Phase, x: f32, y: f32) {
        self.now += 0.01;
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &self.text, Touch::mouse(phase, PointEpx { x: Epx(x), y: Epx(y) }, self.now, Buttons::PRIMARY));
        self.frame();
    }

    /// A click a second after the one before, so never a double one.
    fn click_at(&mut self, x: f32, y: f32) {
        self.now += 1.0;
        self.mouse(Phase::Down, x, y);
        self.mouse(Phase::Up, x, y);
    }

    fn click(&mut self, name: &str) {
        let rect: RectEpx = self.rect(name);
        self.click_at(rect.x.0 + rect.w.0 / 2.0, rect.y.0 + rect.h.0 / 2.0);
    }

    fn text(&self) -> String {
        self.rt.text_of(&self.page, self.id("prompt")).unwrap_or("").to_string()
    }

    /// The letter the caret stands before.
    fn caret(&self) -> u32 {
        self.rt.caret.expect("the field has the caret").1
    }

    fn selected(&self) -> String {
        self.input.selected_text(&self.page, &self.rt).unwrap_or_default()
    }

    /// The quads drawn after the field's plate: the highlight's, one a
    /// line, then the caret.
    fn quads(&self) -> Vec<RectEpx> {
        let from: usize = self.draws.iter().position(|draw| matches!(draw, Draw::ClipPush(_))).expect("the field's words are cut to it");
        let to: usize = self.draws.iter().position(|draw| matches!(draw, Draw::ClipPop)).expect("the cut ends");
        self.draws[from..to]
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect()
    }

    /// Where the caret is drawn.
    fn caret_rect(&self) -> RectEpx {
        *self.quads().last().expect("the caret is drawn")
    }

    /// Where the field's words are drawn.
    fn words_rect(&self) -> RectEpx {
        self.draws.iter().find_map(|draw| if let Draw::Text { rect, wrap: true, .. } = draw { Some(*rect) } else { None }).expect("the field's words are drawn")
    }
}

/// The middle of a line of the field, from the page's top, in a field at
/// the page's top.
fn line_y(line: u32) -> f32 {
    PAD + LINE * line as f32 + LINE / 2.0
}

fn is_near(a: Epx, b: f32) -> bool {
    (a.0 - b).abs() < 0.01
}

const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
const CTRL: Mods = Mods { ctrl: true, ..Mods::NONE };

/// As tall as its words: one line is a field of one line, each line adds
/// its height, `max_height=` stops it, and an empty field is as tall as its
/// placeholder. A height of its own stays.
#[test]
fn it_is_as_tall_as_its_words_up_to_its_cap() {
    let tall = |words: &str, text: &str| -> f32 { Fx::new(words, text).rect("prompt").h.0 };
    let hugs: String = format!("{FOLDS_AT_10}, max_height=100");
    assert_eq!(tall(&hugs, ""), ONE_LINE_FIELD);
    assert_eq!(tall("width=104.5, font_size=16", ""), ONE_LINE_FIELD, "a field of one line, beside it");
    assert_eq!(tall(&hugs, "one"), ONE_LINE_FIELD);
    assert_eq!(tall(&hugs, "one\ntwo"), ONE_LINE_FIELD + LINE, "a line break");
    assert_eq!(tall(&hugs, "one\n"), ONE_LINE_FIELD + LINE, "a line with nothing on it yet");
    assert_eq!(tall(&hugs, "a longer line"), ONE_LINE_FIELD + LINE, "folded at its width");
    assert_eq!(tall(&hugs, "1\n2\n3\n4\n5\n6\n7"), 100.0, "its cap");
    assert_eq!(tall(&format!("{hugs}, placeholder_text=\"What shall we make?\""), ""), ONE_LINE_FIELD + LINE, "the placeholder folds too");
    assert_eq!(tall(&format!("{FOLDS_AT_10}, height=90"), "one"), 90.0, "a height of its own");
}

/// Enter starts a line, and Ctrl+Enter commits; with `commit_on_enter=true`
/// Enter commits, and Shift+Enter starts a line.
#[test]
fn commit_on_enter_says_which_enter_commits() {
    let commits = |events: &EventList| events.iter().any(|event| matches!(event.kind, EventKind::Change(_)));
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "hi");
    let typed: EventList = fx.key(Key::Enter, Mods::NONE);
    assert!(!commits(&typed) && typed.iter().any(|event| matches!(event.kind, EventKind::Edit(_))), "{typed:?}");
    assert_eq!((fx.text().as_str(), fx.caret()), ("hi\n", 3));
    fx.key(Key::Enter, SHIFT);
    assert_eq!(fx.text(), "hi\n\n", "Shift+Enter starts one too");
    assert!(commits(&fx.key(Key::Enter, CTRL)), "Ctrl+Enter commits");
    assert_eq!(fx.text(), "hi\n\n", "and writes nothing");

    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, commit_on_enter=true"), "hi");
    assert!(!commits(&fx.key(Key::Enter, SHIFT)));
    assert_eq!(fx.text(), "hi\n", "Shift+Enter starts a line");
    fx.key(Key::Char('x'), Mods::NONE);
    assert!(commits(&fx.key(Key::Enter, Mods::NONE)), "Enter commits");
    assert_eq!(fx.text(), "hi\nx");
    fx.key(Key::Char('y'), Mods::NONE);
    assert!(commits(&fx.key(Key::Enter, CTRL)), "and so does Ctrl+Enter");
}

/// `on:key=` hears each Enter that commits, and none that starts a line:
/// a prompt sends the same words twice.
#[test]
fn key_comes_with_an_enter_that_commits() {
    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, commit_on_enter=true, on:key=Pressed"), "go");
    let keys = |events: EventList| events.iter().filter(|event| matches!(event.kind, EventKind::Key { key: Key::Enter, .. })).count();
    assert_eq!(keys(fx.key(Key::Enter, Mods::NONE)), 1);
    assert_eq!(keys(fx.key(Key::Enter, Mods::NONE)), 1, "with nothing changed since");
    assert_eq!(keys(fx.key(Key::Enter, SHIFT)), 0, "a line, not a commit");
}

/// Up and Down go to the letter above and below, through lines shorter
/// than where they started; Home and End to the ends of the folded line
/// the caret is on, with Ctrl to the text's.
#[test]
fn the_caret_goes_from_line_to_line() {
    // Lines: "12345678", "ab", "folded " and "here too" of one paragraph.
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "12345678\nab\nfolded here too");
    fx.click_at(8.0 + LETTER * 6.0, line_y(0));
    assert_eq!(fx.caret(), 6);
    let mut go = |key: Key, mods: Mods| -> u32 {
        fx.key(key, mods);
        fx.caret()
    };
    assert_eq!(go(Key::Down, Mods::NONE), 11, "the end of a short line");
    assert_eq!(go(Key::Down, Mods::NONE), 12 + 6, "back to the column it came from");
    assert_eq!(go(Key::Down, Mods::NONE), 19 + 6, "a folded line is a line");
    assert_eq!(go(Key::Up, Mods::NONE), 12 + 6);
    assert_eq!(go(Key::Left, Mods::NONE), 12 + 5);
    assert_eq!(go(Key::Up, Mods::NONE), 11);
    assert_eq!(go(Key::Up, Mods::NONE), 5, "another key: the column is the caret's again");
    assert_eq!(go(Key::PageDown, Mods::NONE), 19 + 5, "Page Down: as many lines on as the field shows, the last line at most");
    assert_eq!(go(Key::Home, Mods::NONE), 19, "the start of the folded line");
    assert_eq!(go(Key::Home, CTRL), 0);
    assert_eq!(go(Key::End, Mods::NONE), 8);
    assert_eq!(go(Key::End, CTRL), 27);
}

/// On the first line Up has nowhere to go, and on the last one Down: the
/// caret goes to the text's end there, and the keyboard never leaves for
/// the next box. With `on:key=` the field hears the key.
#[test]
fn past_the_first_and_the_last_line() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "one\ntwo");
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.caret(), 7, "Down on the last line: the text's end");
    fx.key(Key::Down, Mods::NONE);
    fx.key(Key::Up, Mods::NONE);
    fx.key(Key::Up, Mods::NONE);
    assert_eq!(fx.caret(), 0, "Up on the first line: its start");
    assert!(fx.rt.has(fx.id("prompt"), FOCUSED), "the field keeps the keyboard");

    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, on:key=Pressed"), "one\ntwo");
    let heard = |events: EventList| -> Option<Key> { events.iter().find_map(|event| if let EventKind::Key { key, .. } = event.kind { Some(key) } else { None }) };
    assert_eq!(heard(fx.key(Key::Up, Mods::NONE)), None, "a line above: the field's own");
    assert_eq!(heard(fx.key(Key::Up, Mods::NONE)), Some(Key::Up));
    assert_eq!(fx.caret(), 3, "the caret stays");
    assert_eq!(heard(fx.key(Key::Up, SHIFT)), None, "Shift+Up selects");
    assert_eq!(fx.selected(), "one");
}

/// Two keys in one frame: the second one sees the first one's letters, as
/// the text's own line breaks place them.
#[test]
fn a_key_before_the_next_frame_sees_the_letters_typed() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "");
    for key in [Key::Char('a'), Key::Char('b'), Key::Enter, Key::Char('c'), Key::Up, Key::Char('x')] {
        fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, key, Mods::NONE);
    }
    fx.frame();
    assert_eq!(fx.text(), "axb\nc");

    // The frame before knew as many letters as the caret is past.
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "ab\ncd");
    fx.key(Key::Home, Mods::NONE);
    for key in [Key::Enter, Key::Up, Key::Char('x')] {
        fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, key, Mods::NONE);
    }
    assert_eq!(fx.text(), "ab\nx\ncd");
}

/// A click puts the caret where it lands, on any line; right of a line's
/// end, at its end. A drag selects from line to line, one highlight a line.
#[test]
fn a_press_finds_its_line_and_a_drag_selects_across_lines() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "first\nsecond\n\nlast");
    fx.click_at(8.0 + LETTER * 2.0, line_y(1));
    assert_eq!(fx.caret(), 8);
    fx.click_at(100.0, line_y(0));
    assert_eq!(fx.caret(), 5, "past the line's end");
    fx.click_at(50.0, line_y(2));
    assert_eq!(fx.caret(), 13, "an empty line");

    fx.now += 1.0;
    fx.mouse(Phase::Down, 8.0 + LETTER * 3.0, line_y(0));
    fx.mouse(Phase::Move, 8.0 + LETTER * 2.0, line_y(3));
    fx.mouse(Phase::Up, 8.0 + LETTER * 2.0, line_y(3));
    assert_eq!(fx.selected(), "st\nsecond\n\nla");
    let marks: Vec<RectEpx> = fx.quads();
    assert_eq!(marks.len(), 5, "a highlight for each line, and the caret: {marks:?}");
    assert!(is_near(marks[0].x, 8.0 + LETTER * 3.0) && is_near(marks[0].w, LETTER * 2.0) && is_near(marks[0].y, PAD), "{marks:?}");
    assert!(is_near(marks[1].x, 8.0) && is_near(marks[1].w, LETTER * 6.0) && is_near(marks[1].y, PAD + LINE), "{marks:?}");
    assert!(marks[2].w > Epx::ZERO, "an empty line shows that its break is selected: {marks:?}");
    assert!(is_near(marks[3].w, LETTER * 2.0), "{marks:?}");
    assert!(is_near(marks[4].x, 8.0 + LETTER * 2.0) && is_near(marks[4].y, PAD + LINE * 3.0) && is_near(marks[4].h, LINE), "the caret: {marks:?}");

    fx.key(Key::Char('-'), Mods::NONE);
    assert_eq!(fx.text(), "fir-st", "a letter takes the selection's place");
}

/// A double click takes the word, and never a line break with it.
#[test]
fn a_double_click_stays_on_its_line() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "one two\n  \nthree");
    let mut pick = |x: f32, line: u32| -> String {
        fx.click_at(x, line_y(line));
        fx.mouse(Phase::Down, x, line_y(line));
        fx.mouse(Phase::Up, x, line_y(line));
        fx.selected()
    };
    assert_eq!(pick(8.0 + LETTER * 5.4, 0), "two");
    assert_eq!(pick(100.0, 0), "two", "past the line's end: its last word");
    assert_eq!(pick(9.0, 1), "  ", "a gap ends at the line break");
    assert_eq!(pick(9.0, 2), "three");
}

/// A paste keeps its lines and tabs in a field of many lines, each break
/// one `\n`; a field of one line drops them.
#[test]
fn a_paste_keeps_its_lines() {
    assert_eq!(Fx::new(FOLDS_AT_10, "a\r\nb\rc\n\td\u{7}").text(), "a\nb\nc\n\td");
    assert_eq!(Fx::new("width=200", "a\r\nb\rc\n\td\u{7}").text(), "abcd");
}

/// With more words than fit, the words move so the caret shows; the wheel
/// moves them and leaves the caret; a field that shows all its words
/// leaves the wheel to the box around it.
#[test]
fn the_words_scroll_to_the_caret_and_under_the_wheel() {
    // 56 epx for its words in 72: two lines and 16 epx of a third.
    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, max_height=72"), "1\n2\n3\n4\n5\n6");
    assert_eq!(fx.rect("prompt").h, Epx(72.0));
    let prompt: NodeId = fx.id("prompt");
    let bottom: f32 = 72.0 - PAD;
    assert!(is_near(fx.caret_rect().bottom(), bottom), "the caret's line is the last one shown: {:?}", fx.caret_rect());
    fx.key(Key::Home, CTRL);
    assert!(is_near(fx.words_rect().y, PAD), "from the top again: {:?}", fx.words_rect());
    assert!(fx.rt.scroll_input(&mut fx.page, prompt, Epx(30.0)), "the wheel is the field's");
    fx.frame();
    assert!(is_near(fx.words_rect().y, PAD - 30.0), "{:?}", fx.words_rect());
    assert_eq!(fx.caret(), 0, "the caret stays with its letter");
    fx.rt.scroll_input(&mut fx.page, prompt, Epx(1000.0));
    fx.frame();
    assert!(is_near(fx.words_rect().bottom(), bottom), "as far as the words go: {:?}", fx.words_rect());
    fx.click_at(9.0, bottom - 5.0);
    assert_eq!(fx.caret(), 10, "a click finds the letter drawn there");

    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, max_height=72"), "1\n2");
    let prompt: NodeId = fx.id("prompt");
    assert!(!fx.rt.scroll_input(&mut fx.page, prompt, Epx(30.0)), "nothing to move");

    // With no caret in it, words that got fewer show from their start.
    let mut fx: Fx = Fx::of(&page(&format!("{FOLDS_AT_10}, max_height=72")));
    let prompt: NodeId = fx.id("prompt");
    fx.rt.set_text(&mut fx.page, prompt, "1\n2\n3\n4\n5\n6");
    fx.frame();
    fx.rt.scroll_input(&mut fx.page, prompt, Epx(1000.0));
    fx.frame();
    fx.rt.set_text(&mut fx.page, prompt, "1\n2");
    fx.frame();
    assert!(is_near(fx.words_rect().y, PAD), "{:?}", fx.words_rect());
}

/// `a_selection_shows_on_a_light_field`, for many lines.
#[test]
fn a_selection_has_the_color_of_its_words() {
    let mut fx: Fx = Fx::new(&format!("{FOLDS_AT_10}, font_color=#203040"), "first\nsecond");
    fx.input.select_all(&fx.page, &mut fx.rt);
    fx.frame();
    let marked: usize = fx.draws.iter().filter(|draw| matches!(draw, Draw::Quad { color, .. } if color.0 == [0x20, 0x30, 0x40, 64])).count();
    assert_eq!(marked, 2, "one for each line: {:?}", fx.draws);
}

/// A finger's selection has its two handles under the lines they are on,
/// and a drag of one moves that end.
#[test]
fn a_fingers_handles_hang_under_their_lines() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "first\nsecond");
    // As a finger's long press leaves it, and then its bar's All.
    fx.rt.edit_bar = fx.page.find("prompt");
    fx.input.select_all(&fx.page, &mut fx.rt);
    fx.frame();
    let handles: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::Circle { rect, .. } = draw { Some(*rect) } else { None }).collect();
    assert_eq!(handles.len(), 2);
    assert!(is_near(handles[0].x + handles[0].w / 2.0, 8.0) && handles[0].y > Epx(PAD + LINE) && handles[0].y < Epx(PAD + LINE * 1.5), "{handles:?}");
    assert!(is_near(handles[1].x + handles[1].w / 2.0, 8.0 + LETTER * 6.0) && handles[1].y > Epx(PAD + LINE * 2.0), "{handles:?}");
    let finger = |phase: Phase, x: f32, y: f32, t: f64| Touch { phase, at: PointEpx { x: Epx(x), y: Epx(y) }, t, id: 1, ..Touch::PLAIN };
    let grab: RectEpx = handles[1];
    fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &fx.text, finger(Phase::Down, grab.x.0 + grab.w.0 / 2.0, grab.y.0 + grab.h.0 / 2.0, 50.0));
    fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &fx.text, finger(Phase::Move, 8.0 + LETTER * 4.0, line_y(0), 50.1));
    assert_eq!(fx.selected(), "firs");
}

/// A field nothing changed in asks for no letter's place again, and a page
/// with fields of one line asks for none.
#[test]
fn a_still_field_costs_no_lay_out() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "some\nwords");
    fx.text.asks.set(0);
    for _ in 0..3 {
        fx.frame();
    }
    fx.key(Key::Up, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.text.asks.get(), 0, "the caret moves by the places kept");
    fx.key(Key::Char('x'), Mods::NONE);
    assert_eq!(fx.text.asks.get(), 1, "one letter, one lay-out");

    let mut fx: Fx = Fx::new("width=200", "one line");
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.text.asks.get(), 0);
}

/// Code writes the words, and turns a field of one line into one of many.
#[test]
fn code_writes_the_words_and_the_count_of_lines() {
    let mut fx: Fx = Fx::new("width=104.5, font_size=16", "one two three");
    assert_eq!(fx.rect("prompt").h, Epx(ONE_LINE_FIELD));
    let prompt: NodeId = fx.id("prompt");
    fx.rt.set_prop(prompt, gogo_ui::prop::MULTILINE, true);
    fx.frame();
    assert_eq!(fx.rect("prompt").h, Epx(ONE_LINE_FIELD + LINE));
    fx.rt.set_text(&mut fx.page, prompt, "1\n2\n3");
    fx.frame();
    assert_eq!(fx.rect("prompt").h, Epx(ONE_LINE_FIELD + LINE * 2.0));
    fx.rt.set_prop(prompt, gogo_ui::prop::MULTILINE, false);
    fx.frame();
    assert_eq!(fx.rect("prompt").h, Epx(ONE_LINE_FIELD));
    assert!(fx.key(Key::Enter, Mods::NONE).iter().any(|event| matches!(event.kind, EventKind::Change(_))), "Enter commits again");
}

/// A word that the field's count of lines makes pointless does not build,
/// and the two words are an Input's alone.
#[test]
fn words_that_do_not_fit_do_not_build() {
    // The G2 errors alone: the list here has more to say (G9).
    let codes = |field: &str| -> Vec<String> { compile(&format!("View v {{ Column {{ {field}; List files {{ ListItem {{ Label text=\"a file\" }} }} }} }}"), &|_| None).diags.iter().map(|diag| diag.code.to_string()).filter(|code| code.starts_with("G2")).collect() };
    assert_eq!(codes("Input a multiline=true, commit_on_enter=true"), Vec::<String>::new());
    assert_eq!(codes("Input a commit_on_enter=true"), ["G2040"]);
    assert_eq!(codes("Input a multiline=false, commit_on_enter=true"), ["G2040"]);
    assert_eq!(codes("Input a multiline=true, unused_keys_to=files"), ["G2040"]);
    assert_eq!(codes("Label a text=\"x\", multiline=true"), ["G2002"]);
}

/// What a code editor does with brackets, quotes, lines and more carets is not
/// for a field: a typed bracket is one letter, a new line starts at the side,
/// Backspace in spaces takes one, and the keys of those commands do nothing.
///
/// Red when a smiley closes its bracket, a message's lines are indented, or
/// Alt+Down moves one.
#[test]
fn a_field_is_no_code_editor() {
    const ALT: Mods = Mods { alt: true, ..Mods::NONE };
    let mut fx: Fx = Fx::new("width=300, font_size=16, multiline=true", "");
    for line in [":( \"a", "    )", "    1)", "x"] {
        for letter in line.chars() {
            fx.key(Key::Char(letter), Mods::NONE);
        }
        fx.key(Key::Enter, SHIFT);
    }
    fx.key(Key::Char(' '), Mods::NONE);
    fx.key(Key::Char(' '), Mods::NONE);
    fx.key(Key::Backspace, Mods::NONE);
    let typed: &str = ":( \"a\n    )\n    1)\nx\n ";
    assert_eq!(fx.text(), typed);
    fx.key(Key::Up, Mods::NONE);
    for (key, mods) in [(Key::Down, ALT), (Key::Up, ALT), (Key::Char('d'), Mods::CTRL), (Key::Char('/'), Mods::CTRL), (Key::Char(']'), Mods::CTRL), (Key::Char('l'), Mods::CTRL), (Key::Char('k'), Mods { ctrl: true, ..SHIFT })] {
        fx.key(key, mods);
        assert_eq!(fx.text(), typed, "{key:?} {mods:?}");
    }
}

/// Down and Up come to a whole letter: never inside an emoji of many parts
/// that stands under the caret.
///
/// Red when the caret is drawn inside the emoji, or a letter typed there takes
/// it apart.
#[test]
fn a_caret_from_the_line_above_stands_beside_an_emoji() {
    let family: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    for at in 0..=5 {
        let mut fx: Fx = Fx::new("width=300, font_size=16, multiline=true", &format!("abcde\n{family}"));
        fx.key(Key::Home, CTRL);
        for _ in 0..at {
            fx.key(Key::Right, Mods::NONE);
        }
        fx.key(Key::Down, Mods::NONE);
        assert!([6, 6 + family.chars().count() as u32].contains(&fx.caret()), "from letter {at}: {}", fx.caret());
        fx.key(Key::Char('x'), Mods::NONE);
        assert!([format!("abcde\nx{family}"), format!("abcde\n{family}x")].contains(&fx.text()), "from letter {at}: {:?}", fx.text());
    }
}

/// Letters an input method has not decided on have a line under them, on each
/// line of the field they fold to; once they are decided it is gone.
///
/// Red when the line is missing, is elsewhere or stays.
#[test]
fn composed_letters_have_a_line_under_them() {
    let mut fx: Fx = Fx::new(FOLDS_AT_10, "ab\ncd ef gh ");
    let lines = |fx: &Fx| -> Vec<RectEpx> { fx.draws.iter().filter_map(|draw| if let Draw::Quad { rect, .. } = draw { Some(*rect) } else { None }).filter(|rect| rect.h == Epx(1.0)).collect() };
    fx.input.compose(&mut fx.page, &mut fx.rt, "k").expect("typed in");
    fx.frame();
    let field: RectEpx = fx.kept.rects()[fx.page.find("prompt").expect("the field")];
    let of_k: RectEpx = RectEpx::new(field.x.0 + 8.0 + 9.0 * LETTER, field.y.0 + PAD + 2.0 * LINE - 1.0, LETTER, 1.0);
    let is_near = |a: RectEpx, b: RectEpx| [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|apart| apart.0.abs() < 0.01);
    assert!(matches!(lines(&fx)[..], [line] if is_near(line, of_k)), "{:?}", lines(&fx));
    let caret: RectEpx = fx.input.caret_box(&fx.page, &fx.rt, fx.kept.frame(), &fx.text).expect("in view");
    assert!((caret.x - of_k.right()).0.abs() < 0.01 && caret.y == Epx(field.y.0 + PAD + LINE), "{caret:?}");
    fx.input.end_compose(&mut fx.page, &mut fx.rt, "ok").expect("typed in");
    fx.frame();
    assert_eq!((fx.rt.text_of(&fx.page, fx.page.find("prompt").unwrap()), lines(&fx)), (Some("ab\ncd ef gh ok"), vec![]));
}
