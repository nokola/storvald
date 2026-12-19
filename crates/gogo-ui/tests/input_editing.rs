//! The keys of an Input, those of a Document that is typed in
//! (`document_edit.rs`) as far as a field has use for them: undo, words, and
//! letters of many parts (docs/todo-richtext.md, RT8.5).

use gogo_ui::layout::FixedAdvance;
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Draw, EventKind, EventList, Input, KeptFrame, Key, Mods, NodeId, Page, Phase, PointEpx, RectEpx, Touch, compile, has_errors};

const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, ..Mods::NONE };

/// A family of four, a flag, and an `e` with its accent apart: each one letter
/// to who reads it.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{1F3FD}\u{200D}\u{1F467}\u{200D}\u{1F466}";
const FLAG: &str = "\u{1F1E7}\u{1F1EC}";
const ACCENT: &str = "e\u{301}";

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    field: NodeId,
    now: f64,
}

impl Fx {
    /// A field with `words`, pressed, and `text` pasted into it.
    fn new(words: &str, text: &str) -> Fx {
        let compiled = compile(&format!("View v {{ Column c halign=left, valign=top {{ Input field width=300, font_size=16, {words}, on:edit=Typed, on:change=Sent; Input other width=100 }} }}"), &|_| None);
        assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let rt: Runtime = Runtime::new(&compiled.page);
        let field: NodeId = compiled.page.find("field").expect("the field");
        let mut fx: Fx = Fx { page: compiled.page, rt, input: Input::new(), field, now: 0.0 };
        fx.press(field, 200.0);
        fx.input.paste(&mut fx.page, &mut fx.rt, text);
        fx
    }

    fn kept(&self) -> KeptFrame {
        KeptFrame::fresh(&self.page, resolve(&self.page, &self.rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance)
    }

    /// A press a second after the one before, so never a double one.
    fn press(&mut self, node: NodeId, x: f32) {
        self.now += 1.0;
        let kept: KeptFrame = self.kept();
        let rect: RectEpx = kept.rects()[node.index()];
        for (phase, t) in [(Phase::Down, self.now), (Phase::Up, self.now + 0.05)] {
            let at: PointEpx = PointEpx::new(rect.x.0 + x, rect.center().y.0);
            self.input.touch(&self.page, &mut self.rt, kept.frame(), &FixedAdvance, Touch { phase, at, t, id: 1, ..Touch::PLAIN });
        }
    }

    fn key(&mut self, key: Key, mods: Mods) -> EventList {
        let kept: KeptFrame = self.kept();
        self.input.key(&mut self.page, &mut self.rt, kept.frame(), &FixedAdvance, key, mods)
    }

    fn type_words(&mut self, words: &str) {
        for letter in words.chars() {
            self.key(Key::Char(letter), Mods::NONE);
        }
    }

    /// The text, its caret shown as `|`.
    fn shown(&self) -> String {
        let text: &str = self.rt.text_of(&self.page, self.field).unwrap_or_default();
        let caret: usize = self.rt.caret.filter(|(node, _)| *node == self.field).expect("the field has the caret").1 as usize;
        let before: String = text.chars().take(caret).collect();
        let after: String = text.chars().skip(caret).collect();
        format!("{before}|{after}")
    }
}

/// Ctrl+Z takes back what was typed a word at a time, with the caret where it
/// was, and Ctrl+Y or Ctrl+Shift+Z brings it again. Each is an `edit`; one with
/// nothing to take back is none.
///
/// Red when a field forgets its steps, takes back a letter or everything at
/// once, or tells of an edit that was none.
#[test]
fn undo_and_redo_go_a_word_at_a_time() {
    let mut fx: Fx = Fx::new("multiline=false", "");
    fx.type_words("one two");
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Backspace, Mods::NONE);
    assert_eq!(fx.shown(), "one t|o");
    let events: EventList = fx.key(Key::Char('z'), Mods::CTRL);
    assert!(events.iter().any(|event| matches!(event.kind, EventKind::Edit(_))), "{events:?}");
    assert_eq!(fx.shown(), "one tw|o");
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(fx.shown(), "one|");
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(fx.shown(), "|");
    assert!(fx.key(Key::Char('z'), Mods::CTRL).is_empty(), "nothing left to take back");
    fx.key(Key::Char('y'), Mods::CTRL);
    fx.key(Key::Char('z'), CTRL_SHIFT);
    assert_eq!(fx.shown(), "one two|");
}

/// A text that code writes is a new one: Ctrl+Z does not bring the old one
/// back over it, and each field has its own steps.
///
/// Red when undo in one field changes it to another's text, or what code wrote
/// is undone.
#[test]
fn undo_stays_in_its_field_and_its_text() {
    let mut fx: Fx = Fx::new("multiline=false", "");
    fx.type_words("mine");
    fx.rt.set_text(&mut fx.page, fx.field, "the program's");
    assert!(fx.key(Key::Char('z'), Mods::CTRL).is_empty());
    assert_eq!(fx.rt.text_of(&fx.page, fx.field), Some("the program's"));
    let other: NodeId = fx.page.find("other").expect("the other field");
    fx.press(other, 4.0);
    fx.type_words("b");
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((fx.rt.text_of(&fx.page, other), fx.rt.text_of(&fx.page, fx.field)), (Some(""), Some("the program's")));
}

/// With Ctrl the arrows go by words, with Shift too they select, and Backspace
/// and Delete take a word.
///
/// Red when Ctrl changes nothing, or a word's end is taken for its start.
#[test]
fn ctrl_goes_by_words() {
    let mut fx: Fx = Fx::new("multiline=false", "ui/home page.gogo");
    let mut went: Vec<String> = Vec::new();
    for _ in 0..3 {
        fx.key(Key::Left, Mods::CTRL);
        went.push(fx.shown());
    }
    assert_eq!(went, ["ui/home page.|gogo", "ui/home |page.gogo", "ui/|home page.gogo"]);
    fx.key(Key::Right, Mods::CTRL);
    assert_eq!(fx.shown(), "ui/home| page.gogo");
    fx.key(Key::Right, CTRL_SHIFT);
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some(" page"));
    fx.key(Key::End, Mods::NONE);
    fx.key(Key::Backspace, Mods::CTRL);
    assert_eq!(fx.shown(), "ui/home page.|");
    fx.key(Key::Home, Mods::NONE);
    fx.key(Key::Delete, Mods::CTRL);
    assert_eq!(fx.shown(), "|/home page.");
}

/// A caret never stands inside an emoji or between a letter and its accent:
/// not by the arrows, not by a press, not at a selection's end. Backspace takes
/// an emoji whole.
///
/// Red when a field counts parts of a letter as letters.
#[test]
fn a_letter_of_many_parts_is_one() {
    let text: String = format!("a{FAMILY}{FLAG}{ACCENT}b");
    let mut fx: Fx = Fx::new("multiline=false", &text);
    let mut went: Vec<String> = Vec::new();
    for _ in 0..4 {
        fx.key(Key::Left, Mods::NONE);
        went.push(fx.shown().split('|').next().unwrap_or_default().to_string());
    }
    assert_eq!(went, [format!("a{FAMILY}{FLAG}{ACCENT}"), format!("a{FAMILY}{FLAG}"), format!("a{FAMILY}"), "a".to_string()]);
    fx.key(Key::Right, SHIFT);
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some(FAMILY));
    // Presses all along the words.
    for x in 0..110 {
        fx.press(fx.field, 8.0 + x as f32);
        let before: String = fx.shown().split('|').next().unwrap_or_default().to_string();
        let whole: [String; 6] = [String::new(), "a".to_string(), format!("a{FAMILY}"), format!("a{FAMILY}{FLAG}"), format!("a{FAMILY}{FLAG}{ACCENT}"), text.clone()];
        assert!(whole.contains(&before), "a press at {x}: {before:?}");
    }
    fx.key(Key::End, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Left, Mods::NONE);
    fx.key(Key::Backspace, Mods::NONE);
    assert_eq!(fx.shown(), format!("a{FAMILY}|{ACCENT}b"), "the flag went whole");
}

/// A double click selects a word with all its letters, an accent apart too,
/// and marks or spaces side by side, as in a Document.
///
/// Red when a word ends at its accent, or takes the mark after it.
#[test]
fn a_double_click_takes_whole_words() {
    let mut fx: Fx = Fx::new("multiline=false", &format!("caf{ACCENT}s, ok"));
    let mut words_at = |x: f32| -> Option<String> {
        fx.press(fx.field, x);
        fx.now -= 0.9;
        fx.press(fx.field, x);
        fx.input.selected_text(&fx.page, &fx.rt)
    };
    assert_eq!([12.0, 45.0].map(&mut words_at), [Some(format!("caf{ACCENT}s")), Some(format!("caf{ACCENT}s"))]);
    assert_eq!(words_at(8.0 + 8.8 * 9.5).as_deref(), Some("ok"));
}

/// A paste fills a field up to its `max_length=`, what is selected counted out.
///
/// Red when the letters that are there are not counted.
#[test]
fn a_paste_fills_the_room_that_is_left() {
    let mut fx: Fx = Fx::new("multiline=false, max_length=5", "abc");
    fx.input.paste(&mut fx.page, &mut fx.rt, "defg");
    assert_eq!(fx.shown(), "abcde|");
    fx.key(Key::Left, SHIFT);
    fx.key(Key::Left, SHIFT);
    fx.input.paste(&mut fx.page, &mut fx.rt, "1234");
    assert_eq!(fx.shown(), "abc12|");
}

/// The letters with the line of an input method under them: `(first, after the
/// last)`, from the draws.
fn underlined(fx: &Fx) -> Option<(u32, u32)> {
    let kept: KeptFrame = fx.kept();
    let draws: Vec<Draw> = gogo_ui::draw(&fx.page, kept.frame());
    draws.iter().find_map(|draw| match draw {
        Draw::Selection { lo, hi, is_line: true, .. } => Some((*lo, *hi)),
        _ => None,
    })
}

/// Letters an input method has not decided on show in a field at once, with a
/// line under them, over what was selected; the decided ones take their place,
/// and giving up brings back what was selected. Undo takes all of it back as
/// one, and a full field takes no more.
///
/// Red when a field waits for the decided letters, keeps the undecided ones
/// beside them, goes over its `max_length=`, or keeps the line.
#[test]
fn composed_letters_show_in_a_field() {
    let mut fx: Fx = Fx::new("max_length=6", "ab cd");
    fx.key(Key::Left, CTRL_SHIFT);
    let compose = |fx: &mut Fx, text: &str| fx.input.compose(&mut fx.page, &mut fx.rt, text).expect("a field is typed in");
    let events: EventList = compose(&mut fx, "k");
    assert!(matches!(events.iter().next().expect("an edit").kind, EventKind::Edit(_)));
    assert_eq!((fx.shown(), underlined(&fx)), ("ab k|".to_string(), Some((3, 4))));
    compose(&mut fx, "\u{304B}\u{306A}");
    assert_eq!((fx.shown(), underlined(&fx)), ("ab \u{304B}\u{306A}|".to_string(), Some((3, 5))));
    let caret: RectEpx = fx.input.caret_box(&fx.page, &fx.rt, fx.kept().frame(), &FixedAdvance).expect("in view");
    let field: RectEpx = fx.kept().rects()[fx.field.index()];
    assert!((caret.x.0 - (field.x.0 + 8.0 + 5.0 * 8.8)).abs() < 0.01 && caret.y > field.y && caret.bottom() < field.bottom(), "{caret:?} in {field:?}");
    // Given up, then begun again and decided.
    fx.input.end_compose(&mut fx.page, &mut fx.rt, "");
    assert_eq!((fx.shown(), underlined(&fx)), ("ab |cd".to_string(), None));
    compose(&mut fx, "\u{304B}");
    fx.input.end_compose(&mut fx.page, &mut fx.rt, "\u{868A}");
    assert_eq!((fx.shown(), underlined(&fx)), ("ab \u{868A}|".to_string(), None));
    fx.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(fx.shown(), "ab |cd");
    fx.key(Key::Right, Mods::NONE);
    compose(&mut fx, "xyz");
    assert_eq!(fx.shown(), "ab cdx|", "six letters at most");
    // A press leaves them as letters.
    fx.press(fx.field, 9.0);
    assert_eq!((fx.shown(), underlined(&fx)), ("|ab cdx".to_string(), None));
}
