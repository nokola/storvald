//! A box in a sentence's line: a sentence's `{name}` lays the Label's
//! child `name` into its words, as one letter that never breaks
//! (docs/todo-richtext.md, RT4). Code lays one into a text it writes
//! with `RichText::push_box`.
//!
//! `FixedAdvance` lays the letters out: 8.25 epx a letter at the default
//! size, 18.75 epx a line, from the text box's top left; a box is a word
//! as wide as it, at the bottom of a line as tall as its tallest box.

use std::cell::Cell;
use std::sync::Arc;

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::locale::Locale;
use gogo_ui::runtime::Runtime;
use gogo_ui::input::{Key, Mods};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, EventKind, EventList, Input, KeptFrame, KeyId, NodeId, Page, Phase, PointEpx, RichStr, RichText, SizeEpx, Touch, compile, prop};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// One letter of `FixedAdvance` at the default size.
const LETTER: f32 = 8.25;
/// One line of `FixedAdvance` at the default size.
const LINE: f32 = 18.75;

/// A sentence 200 epx wide with a 12 epx square in its first line:
/// "Press ■ to keep your" / "work.".
const PAGE: &str = r#"
View v {
    Column col halign=left, valign=top {
        Label note wrap=true, width=200, text=rich"Press {save} to keep your work." {
            Rectangle save 12x12, color=#FF0000
        }
    }
}
"#;

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    /// Where `name` sits from the Label `note`'s top left.
    fn in_note(&self, name: &str) -> RectEpx {
        let (note, of): (RectEpx, RectEpx) = (self.rect("note"), self.rect(name));
        RectEpx { x: of.x - note.x, y: of.y - note.y, w: of.w, h: of.h }
    }
}

fn errors(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code.clone()).collect()
}

/// A box sits in its line after the words before it, its bottom on the
/// line's bottom, at its own size; the words after it go on around it.
///
/// Red when a box's child is placed where its Label's room is, or the
/// line takes the box as a letter's width.
#[test]
fn a_box_sits_in_its_line_after_the_words_before_it() {
    let fx: Fx = Fx::new(PAGE);
    // "Press " is 6 letters.
    assert_eq!(fx.in_note("save"), RectEpx::new(6.0 * LETTER, LINE - 12.0, 12.0, 12.0));
    assert_eq!(fx.rect("note").h, Epx(2.0 * LINE), "\"work.\" on a second line");
    let note: NodeId = fx.id("note");
    let rich = fx.rt.rich_of(&fx.page, note).expect("a sentence");
    assert_eq!(rich.text(), "Press \u{FFFC} to keep your work.");
    assert_eq!(rich.boxes()[0].size, SizeEpx::new(12.0, 12.0), "the page's text has the room the layout gave the box");
}

/// A box taller than a line makes its line taller; one with
/// `valign=center` sits in the middle of its line.
///
/// Red when a line keeps its height under a tall box, or `valign=center`
/// is not read.
#[test]
fn a_tall_box_makes_its_line_taller_and_center_sits_in_the_middle() {
    let tall: Fx = Fx::new(&PAGE.replace("12x12", "30x30"));
    assert_eq!(tall.rect("note").h, Epx(30.0 + LINE));
    assert_eq!(tall.in_note("save").y, Epx(0.0));
    let centered: Fx = Fx::new(&PAGE.replace("12x12,", "12x12, valign=center,"));
    assert_eq!(centered.in_note("save").y, Epx((LINE - 12.0) / 2.0));
}

/// A box with margins takes them into the line: the words after it move
/// on by them.
///
/// Red when a box's margins are left out of its room.
#[test]
fn a_box_takes_its_margins_into_the_line() {
    let fx: Fx = Fx::new(&PAGE.replace("12x12,", "12x12, margin_left=4,"));
    assert_eq!(fx.in_note("save").x, Epx(6.0 * LETTER + 4.0));
    let rich = fx.rt.rich_of(&fx.page, fx.id("note")).expect("a sentence");
    assert_eq!(rich.boxes()[0].size, SizeEpx::new(16.0, 12.0));
}

/// A box made bigger by code lays its line out again at the next frame:
/// the words after it move on, and the box takes its new size. A box
/// that is `gone` takes no room.
///
/// Red when a box's new size leaves its Label's lines as they were.
#[test]
fn a_box_that_changes_size_lays_its_line_out_again() {
    let mut fx: Fx = Fx::new(&PAGE.replace("width=200", "width=400"));
    let save: NodeId = fx.id("save");
    let one_line: Epx = fx.rect("note").h;
    fx.rt.set_prop(save, prop::WIDTH, Epx(40.0));
    fx.rt.set_prop(save, prop::HEIGHT, Epx(40.0));
    fx.frame();
    assert_eq!(fx.in_note("save"), RectEpx::new(6.0 * LETTER, 0.0, 40.0, 40.0));
    assert_eq!(fx.rect("note").h, Epx(40.0));
    assert!(fx.rect("note").h > one_line);
    let rich = fx.rt.rich_of(&fx.page, fx.id("note")).expect("a sentence");
    assert_eq!(rich.boxes()[0].size, SizeEpx::new(40.0, 40.0));
    fx.rt.set_prop(save, prop::VISIBILITY, gogo_ui::Visibility::Gone);
    fx.frame();
    let rich = fx.rt.rich_of(&fx.page, fx.id("note")).expect("a sentence");
    assert_eq!(rich.boxes()[0].size, SizeEpx::ZERO);
    assert_eq!(fx.rect("note").h, Epx(LINE));
}

/// In a Label of a written size, a box that changes size is placed again
/// in its line, the Label staying as it is.
///
/// Red when a box placed again alone lands where its Label's room is.
#[test]
fn a_box_in_a_label_of_a_written_size_is_placed_again_in_its_line() {
    let mut fx: Fx = Fx::new(&PAGE.replace("width=200", "width=400, height=100"));
    let save: NodeId = fx.id("save");
    fx.rt.set_prop(save, prop::WIDTH, Epx(20.0));
    fx.frame();
    assert_eq!(fx.in_note("save"), RectEpx::new(6.0 * LETTER, LINE - 12.0, 20.0, 12.0));
    assert_eq!(fx.rect("note").h, Epx(100.0));
}

/// `FixedAdvance`, counting the times a layout asks where boxes sit.
#[derive(Default)]
struct CountingBoxes {
    asked: Cell<u32>,
}

impl TextMeasure for CountingBoxes {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }

    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap(text, font_size, font)
    }

    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure_rich(rich, font_size, max_width, font)
    }

    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap_rich(rich, font_size, font)
    }

    fn rich_boxes(&self, shown: ShownRich<'_>, boxes: &mut Vec<(NodeId, RectEpx)>) {
        self.asked.set(self.asked.get() + 1);
        FixedAdvance.rich_boxes(shown, boxes);
    }
}

/// A layout asks the text engine once for all of a Label's boxes, not
/// once a box.
///
/// Red when each box lays its Label's lines out again.
#[test]
fn a_layout_asks_once_where_a_labels_boxes_sit() {
    let c = compile(&PAGE.replace("Press {save} to keep", "Press {save} or {undo} to keep").replace("Rectangle save 12x12, color=#FF0000", "Rectangle save 12x12, color=#FF0000\n            Rectangle undo 12x12, color=#0000FF"), &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    rt.tick(&mut page, 0.0);
    let counting: CountingBoxes = CountingBoxes::default();
    kept.frame_retained(&mut rt, &mut page, VIEW, &counting, &mut draws, None);
    assert_eq!(counting.asked.get(), 1);
    let rects: &[RectEpx] = kept.rects();
    let (save, undo): (RectEpx, RectEpx) = (rects[page.find("save").expect("save").index()], rects[page.find("undo").expect("undo").index()]);
    assert!(undo.x > save.x, "{save:?} then {undo:?}");
}

/// A Button in a line is pressed where its line put it.
///
/// Red when a box is drawn in one place and hit in another.
#[test]
fn a_button_in_a_line_is_pressed_where_it_sits() {
    let mut fx: Fx = Fx::new(r#"
View v {
    Column col halign=left, valign=top {
        Label note text=rich"Press {go} now." {
            Button go 30x16, on:activate=goPressed
        }
    }
}
"#);
    let go: RectEpx = fx.rect("go");
    assert_eq!(fx.in_note("go").x, Epx(6.0 * LETTER));
    let at: PointEpx = PointEpx { x: go.x + go.w / 2.0, y: go.y + go.h / 2.0 };
    let mut events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase: Phase::Down, at, t: 1.0, id: 1, ..Touch::PLAIN });
    fx.frame();
    events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase: Phase::Up, at, t: 1.05, id: 1, ..Touch::PLAIN }));
    let go_id: NodeId = fx.id("go");
    assert!(events.iter().any(|event| event.kind == EventKind::Activate && event.node == go_id), "{events:?}");
}

/// A translation moves a box with its words.
///
/// Red when a translated sentence keeps the English sentence's places.
#[test]
fn a_translation_moves_a_box_with_its_words() {
    static KEYS: [(&str, &str); 1] = [("pressSave", "Press {save} to keep your work.")];
    let mut fx: Fx = Fx::new(&PAGE.replace("work.\" {", "work.\"/pressSave {"));
    assert_eq!(fx.in_note("save").x, Epx(6.0 * LETTER));
    fx.rt.set_locale(Some(Arc::new(Locale::build(&KEYS, &[(KeyId::from_index(0), "{save} drücken, um zu sichern.")]))));
    fx.frame();
    assert_eq!(fx.in_note("save").x, Epx(0.0));
}

/// A box in a line that is not there, sized `fill`, at the line's top, a
/// Button or a picture with a `when` written twice, or a child the
/// sentence does not name, does not build; a picture written twice does.
///
/// Red when any of them builds.
#[test]
fn a_box_that_has_no_place_in_its_line_does_not_build() {
    let with = |sentence: &str, child: &str| format!("View v {{ Label note text=rich\"{sentence}\" {{ {child} }} }}");
    let has = |src: String, code: &str| errors(&src).iter().any(|found| found == code);
    assert!(has(with("Press {save} now.", "Rectangle keep 12x12"), "G2029"));
    assert!(has(with("Press {save} now.", "Rectangle save width=fill, height=12"), "G2033"));
    assert!(has(with("Press {save} now.", "Rectangle save 12x12, valign=top"), "G2034"));
    assert!(has(with("Press {save} or {save} now.", "Button save 24x24"), "G2035"));
    assert!(has(with("Press {save} or {save} now.", "Rectangle save 12x12 { when hovered { color=#FF0000 } }"), "G2035"));
    assert_eq!(errors(&with("Press {save} or {save} now.", "Rectangle save 12x12")), Vec::<String>::new());
    assert!(has(with("Press now.", "Rectangle save 12x12"), "G2036"));
    assert_eq!(errors(&with("Press {save} now.", "Rectangle save 12x12, valign=center")), Vec::<String>::new());
}

/// A picture a sentence writes twice sits at both places: the build made
/// a copy for the second (`note#2`'s `save#2`), of the same size, further
/// along the line; a page's names leave the copy out.
///
/// Red when the second place shows nothing, or both sit at one place.
#[test]
fn a_picture_written_twice_sits_at_each_place() {
    let fx: Fx = Fx::new(r#"
View v {
    Column col halign=left, valign=top {
        Label note wrap=true, width=400, text=rich"Press {save} to save, not {save} to wait." {
            Rectangle save 12x12
        }
    }
}
"#);
    // "Press " is 6 letters; then the first box, 12 epx, and " to save,
    // not ", 14 letters.
    assert_eq!(fx.in_note("save"), RectEpx::new(6.0 * LETTER, LINE - 12.0, 12.0, 12.0));
    assert_eq!(fx.in_note("save#2"), RectEpx::new(20.0 * LETTER + 12.0, LINE - 12.0, 12.0, 12.0));
    let rich = fx.rt.rich_of(&fx.page, fx.id("note")).expect("a sentence");
    assert_eq!(rich.boxes().len(), 2);
    assert_ne!(rich.boxes()[0].node, rich.boxes()[1].node, "each place its own node");
    let module: String = gogo_ui::emit::emit_rust(&fx.page, "note_page").expect("emits");
    assert_eq!(module.matches("pub save").count(), 1, "code reaches `save`; the copy has no name of its own");
}

/// A Label whose text code writes, holding two pictures: none shows until
/// a text places it.
const CODE_PAGE: &str = r#"
View v {
    Column col halign=left, valign=top {
        Label status width=400, text="Saving" {
            Rectangle check 12x12, color=#00FF00
            Rectangle cross 12x12, color=#FF0000
        }
    }
}
"#;

const GREEN: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00);
const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);

impl Fx {
    /// Where `name` sits from the Label `label`'s top left.
    fn in_label(&self, label: &str, name: &str) -> RectEpx {
        let (of_label, of): (RectEpx, RectEpx) = (self.rect(label), self.rect(name));
        RectEpx { x: of.x - of_label.x, y: of.y - of_label.y, w: of.w, h: of.h }
    }

    /// Whether the last frame draws a plate of `color`.
    fn draws(&self, color: Color_Straight_Srgb_4xU8_RGBA) -> bool {
        self.draws.iter().any(|draw| matches!(draw, Draw::Quad { color: drawn, .. } if *drawn == color))
    }

    /// `text` with `node` after it, written on the Label `label`.
    fn write_with_box(&mut self, label: &str, text: &str, node: &str) {
        let (label, node): (NodeId, NodeId) = (self.id(label), self.id(node));
        let mut rich: RichText = RichText::new();
        rich.push(text);
        rich.push_box(node);
        self.rt.set_rich(&mut self.page, label, rich.as_rich_str());
        self.frame();
    }
}

/// A text code writes places the pictures it names in its line, and
/// none other: a child no box places is not drawn. A box moves with its
/// words when the Label keeps its size.
///
/// Red when a child no box places is drawn, a box keeps its place when
/// its words move, or the page's text keeps no room for a box.
#[test]
fn a_text_code_writes_places_the_pictures_it_names() {
    let mut fx: Fx = Fx::new(CODE_PAGE);
    assert!(!fx.draws(GREEN) && !fx.draws(RED), "a plain text places no picture");
    fx.write_with_box("status", "Saved ", "check");
    // "Saved " is 6 letters.
    assert_eq!(fx.in_label("status", "check"), RectEpx::new(6.0 * LETTER, LINE - 12.0, 12.0, 12.0));
    assert!(fx.draws(GREEN) && !fx.draws(RED), "the text places `check` alone");
    let rich: RichStr<'_> = fx.rt.rich_of(&fx.page, fx.id("status")).expect("code's text");
    assert_eq!(rich.boxes()[0].size, SizeEpx::new(12.0, 12.0), "the page's text has the room the layout gave the box");
    // More words before it, the Label as wide and as tall as before.
    fx.write_with_box("status", "Saved again ", "check");
    assert_eq!(fx.in_label("status", "check"), RectEpx::new(12.0 * LETTER, LINE - 12.0, 12.0, 12.0));
    fx.write_with_box("status", "Not saved ", "cross");
    assert_eq!(fx.in_label("status", "cross"), RectEpx::new(10.0 * LETTER, LINE - 12.0, 12.0, 12.0));
    assert!(fx.draws(RED) && !fx.draws(GREEN), "the new text places `cross` alone");
    let status: NodeId = fx.id("status");
    fx.rt.set_text(&mut fx.page, status, "Saving");
    fx.frame();
    assert!(!fx.draws(GREEN) && !fx.draws(RED), "a plain text again places none");
}

/// A Button no box places is not pressed where it would sit and is not
/// reached by Tab; placed by code's text, it is.
///
/// Red when a child no box places takes a press or a Tab.
#[test]
fn a_child_no_box_places_is_not_pressed_or_reached_by_tab() {
    let mut fx: Fx = Fx::new(r#"
View v {
    Column col halign=left, valign=top {
        Label status width=400, text="Saving" {
            Button retry 30x16, on:activate=retryPressed
        }
        Button other 30x16
    }
}
"#);
    let (retry, other): (NodeId, NodeId) = (fx.id("retry"), fx.id("other"));
    let status: RectEpx = fx.rect("status");
    let at: PointEpx = PointEpx { x: status.x + Epx(5.0), y: status.y + Epx(5.0) };
    let mut events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase: Phase::Down, at, t: 1.0, id: 1, ..Touch::PLAIN });
    fx.frame();
    events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase: Phase::Up, at, t: 1.05, id: 1, ..Touch::PLAIN }));
    assert!(!events.iter().any(|event| event.node == retry), "{events:?}");
    fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Key::Tab, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(other), "Tab passes the Button no box places");
    fx.write_with_box("status", "Saving failed ", "retry");
    fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Key::Tab, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(retry), "placed, the Button is reached");
}

/// A Label's child sits in its line whoever writes the text: sized
/// `fill`, or at a line's top or bottom, it does not build in a Label of
/// a plain text either.
///
/// Red when such a child builds.
#[test]
fn a_labels_child_needs_a_place_in_a_line_whoever_writes_the_text() {
    let with = |child: &str| format!("View v {{ Label status text=\"Saving\" {{ {child} }} }}");
    assert!(errors(&with("Rectangle check width=fill, height=12")).iter().any(|code| code == "G2033"));
    assert!(errors(&with("Rectangle check 12x12, valign=bottom")).iter().any(|code| code == "G2034"));
    assert_eq!(errors(&with("Rectangle check 12x12, valign=center")), Vec::<String>::new());
}

/// A box that holds a node outside the Label stops the program at the
/// write, where the mistake is.
///
/// Red when the write takes it.
#[test]
#[should_panic(expected = "a box in a rich text holds a child of its Label")]
fn a_box_of_a_node_outside_the_label_stops_the_program() {
    let mut fx: Fx = Fx::new(&CODE_PAGE.replace("valign=top {", "valign=top {\n        Rectangle elsewhere 12x12"));
    fx.write_with_box("status", "Saved ", "elsewhere");
}

/// A child in two boxes of one text stops the program at the write: a
/// child has one place.
///
/// Red when the write takes it.
#[test]
#[should_panic(expected = "in two boxes")]
fn a_child_in_two_boxes_stops_the_program() {
    let mut fx: Fx = Fx::new(CODE_PAGE);
    let (status, check): (NodeId, NodeId) = (fx.id("status"), fx.id("check"));
    let mut rich: RichText = RichText::new();
    rich.push_box(check);
    rich.push(" and ");
    rich.push_box(check);
    fx.rt.set_rich(&mut fx.page, status, rich.as_rich_str());
}
