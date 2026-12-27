//! `bold=` and `italic=` on a box that shows text: the box's font key
//! gets the style as an ending, which a text engine reads, and a box a
//! `when` can turn bold keeps the room of its text in bold
//! (docs/todo-richtext.md, RT14 and RT19).

use gogo_ui::draw::Draw;
use gogo_ui::layout::{RectEpx, TextMeasure};
use gogo_ui::runtime::{Runtime, SELECTED};
use gogo_ui::{Epx, FontKey, Page, SizeEpx, compile, has_errors, prop};

/// A text engine whose every letter is half its font size wide, and a
/// tenth wider in a font key that ends in bold: a font file with a bold
/// of its own, whose letters are wider.
struct WiderBold;

impl TextMeasure for WiderBold {
    fn measure(&self, text: &str, font_size: Epx, _max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let is_bold: bool = font.is_some_and(|font| font.ends_with("#bold") || font.ends_with("#bold-italic"));
        let advance: Epx = font_size * if is_bold { 0.55 } else { 0.5 };
        SizeEpx { w: advance * text.chars().count() as f32, h: font_size }
    }
}

/// The page built, and one frame of it drawn.
struct Shown {
    page: Page,
    runtime: Runtime,
    rects: Vec<RectEpx>,
    draws: Vec<Draw>,
}

impl Shown {
    fn of(source: &str) -> Shown {
        let compiled = compile(source, &|_| None);
        assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let page: Page = compiled.page;
        let runtime: Runtime = Runtime::new(&page);
        let mut shown: Shown = Shown { page, runtime, rects: Vec::new(), draws: Vec::new() };
        shown.frame();
        shown
    }

    fn frame(&mut self) {
        self.runtime.frame_retained(&mut self.page, RectEpx::new(0.0, 0.0, 400.0, 300.0), &WiderBold, &mut self.rects, &mut self.draws, None);
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.rects[self.page.find(name).expect("a node of that name").index()]
    }

    /// The font key the text `text` is drawn in.
    fn font_of(&self, text: &str) -> String {
        self.draws
            .iter()
            .find_map(|draw| match draw {
                Draw::Text { text: shown, font, .. } if self.page.str(*shown) == text => Some(self.page.str(*font).to_string()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text `{text}` is drawn"))
    }
}

/// `bold=true` on a Label draws its text in its font key with a bold
/// ending, and the Label is as wide as the text engine says that key's
/// text is. `italic=true` adds its ending; a Label with neither keeps
/// its key.
///
/// Red when the words reach no font key: the Label draws and measures in
/// the regular key.
#[test]
fn a_bold_label_is_drawn_and_measured_in_its_bold_key() {
    let shown: Shown = Shown::of(
        r#"
theme {
    font = "res://a.ttf"
}
View v {
    Row c valign=top, halign=left {
        Label plain text="Plain", font_size=20
        Label heavy text="Heavy", font_size=20, bold=true
        Label leaning text="Leans", font_size=20, italic=true
        Label both text="Bothy", font_size=20, bold=true, italic=true
        Label bare text="Bare1", font_size=20, font="", bold=true
    }
}
"#,
    );
    assert_eq!(shown.font_of("Plain"), "res://a.ttf");
    assert_eq!(shown.font_of("Heavy"), "res://a.ttf#bold");
    assert_eq!(shown.font_of("Leans"), "res://a.ttf#italic");
    assert_eq!(shown.font_of("Bothy"), "res://a.ttf#bold-italic");
    assert_eq!(shown.font_of("Bare1"), "#bold", "no font key: the text engine's first font, bold");
    assert_eq!((shown.rect("plain").w, shown.rect("heavy").w, shown.rect("leaning").w, shown.rect("both").w), (Epx(50.0), Epx(55.0), Epx(50.0), Epx(55.0)), "five letters of 10, or of 11 in bold");
}

const TABS: &str = r#"
theme {
    font = "res://a.ttf"
}
style Tab {
    when selected bold=true
}
View v {
    Row tabs valign=top, halign=left {
        Button files .Tab text="Files", font_size=20, padding=0, toggle=true
        Button notes .Tab text="Notes", font_size=20, padding=0, toggle=true
        Label after text="After", font_size=20
    }
}
"#;

/// A box whose `when` turns its words bold is as wide as its words in
/// bold, picked or not: picking a tab moves no tab. Its words are drawn
/// in the bold key only while it is picked.
///
/// Red when the box is measured in the font it shows in alone: the
/// picked tab grows by the bold letters' width, and the tab after it
/// jumps right.
#[test]
fn a_tab_a_when_turns_bold_keeps_its_room() {
    let mut shown: Shown = Shown::of(TABS);
    let at_rest: (RectEpx, RectEpx, RectEpx) = (shown.rect("files"), shown.rect("notes"), shown.rect("after"));
    assert_eq!(at_rest.0.w, Epx(55.0), "the room of five bold letters, while its words are regular");
    assert_eq!(shown.font_of("Files"), "res://a.ttf");
    assert_eq!(at_rest.2.w, Epx(50.0), "a Label no `when` turns bold keeps no room");
    let files = shown.page.find("files").unwrap();
    shown.runtime.set_state(files, SELECTED, true);
    shown.frame();
    assert_eq!(shown.font_of("Files"), "res://a.ttf#bold", "picked: its words are bold");
    assert_eq!(shown.font_of("Notes"), "res://a.ttf");
    assert_eq!((shown.rect("files"), shown.rect("notes"), shown.rect("after")), at_rest, "no box moved or grew");
}

/// `bold=` that code writes on a box whose file writes none turns its
/// words bold, and the box grows to them: no `when` asked for room.
/// Taking the write back shrinks it again.
///
/// Red when a box is read for the two words only where its file writes
/// them: code's `bold=` changes nothing on screen.
#[test]
fn code_turns_a_box_bold_and_it_grows() {
    let mut shown: Shown = Shown::of(
        r#"
View v {
    Row r valign=top, halign=left {
        Label name text="Named", font_size=20, font="res://a.ttf"
        Label next text="Next1", font_size=20
    }
}
"#,
    );
    let name = shown.page.find("name").unwrap();
    assert_eq!((shown.rect("name").w, shown.rect("next").x), (Epx(50.0), Epx(50.0)));
    shown.runtime.set_prop(name, prop::BOLD, true);
    shown.frame();
    assert_eq!(shown.font_of("Named"), "res://a.ttf#bold");
    assert_eq!((shown.rect("name").w, shown.rect("next").x), (Epx(55.0), Epx(55.0)), "the box grew, and the next one moved");
    shown.runtime.clear_prop(name, prop::BOLD);
    shown.frame();
    assert_eq!(shown.font_of("Named"), "res://a.ttf");
    assert_eq!(shown.rect("name").w, Epx(50.0));
    // A font key code writes gets its styled keys too.
    let key: FontKey = FontKey::of_face_in_engine("Picked");
    shown.runtime.set_font(&mut shown.page, name, &key);
    shown.runtime.set_prop(name, prop::ITALIC, true);
    shown.frame();
    assert_eq!(shown.font_of("Named"), "Picked#italic");
}

/// `bold=` on a box that shows no text is refused, with the boxes that
/// take it named.
#[test]
fn a_box_with_no_text_takes_no_bold() {
    let compiled = compile("View v {\n    Panel p bold=true\n}\n", &|_| None);
    let said: String = format!("{:?}", compiled.diags);
    assert!(has_errors(&compiled.diags) && said.contains("a word of a box that shows text"), "{said}");
}

/// A wrapped Label whose `when` turns its words bold is drawn in a key
/// that ends its lines as its bold look does
/// (`gogo_ui::font_style::lines_key`) while its words are regular, and
/// in the bold key once picked: a text engine then ends both looks'
/// lines at the same letters (docs/todo-richtext.md, RT26). Its box is
/// the same in both. A Label of one line has no line to end, and keeps
/// its plain key.
///
/// Red when a wrapped Label is drawn in its plain key: its regular
/// words end their own lines, and a word changes line when the Label
/// turns bold.
#[test]
fn a_wrapped_label_a_when_turns_bold_takes_its_bold_looks_lines() {
    let mut shown: Shown = Shown::of(
        r#"
theme {
    font = "res://a.ttf"
}
style Note {
    when selected bold=true
}
View v {
    Column c width=95, valign=top, halign=left {
        Label folded .Note text="aaaa bbbb cccc", font_size=20, wrap=true, width=fill
        Label line .Note text="aaaa bbbb", font_size=20
    }
}
"#,
    );
    assert_eq!(shown.font_of("aaaa bbbb cccc"), "res://a.ttf#lines-bold", "regular letters, the bold look's lines");
    assert_eq!(shown.font_of("aaaa bbbb"), "res://a.ttf", "one line: nothing to take");
    let at_rest: (RectEpx, RectEpx) = (shown.rect("folded"), shown.rect("line"));
    for name in ["folded", "line"] {
        let node = shown.page.find(name).unwrap();
        shown.runtime.set_state(node, SELECTED, true);
    }
    shown.frame();
    assert_eq!(shown.font_of("aaaa bbbb cccc"), "res://a.ttf#bold", "the look its lines are taken from: its own lines");
    assert_eq!(shown.font_of("aaaa bbbb"), "res://a.ttf#bold");
    assert_eq!((shown.rect("folded"), shown.rect("line")), at_rest, "no box moved or grew");
}

/// `letter_spacing=` on a Label gives each of its letters that much room
/// more: the Label is wider by it for each letter, and the text is sent
/// to the renderer with the room, right before the text itself. A Label
/// without the word sends its text alone.
///
/// Red when the word reaches only layout or only the renderer: the
/// letters are drawn in a box of another width.
#[test]
fn letter_spacing_widens_a_label_and_reaches_the_renderer() {
    let shown: Shown = Shown::of(
        r#"
View v {
    Row c valign=top, halign=left {
        Label plain text="abcd", font_size=20
        Label wide text="abcd", font_size=20, letter_spacing=3
        Label tight text="abcd", font_size=20, letter_spacing=-1
    }
}
"#,
    );
    assert_eq!(shown.rect("plain").w, Epx(40.0), "four letters of 10 epx");
    assert_eq!(shown.rect("wide").w, Epx(52.0), "and 3 epx after each");
    assert_eq!(shown.rect("tight").w, Epx(36.0), "1 epx nearer each");
    let before_text = |name: &str| -> Option<Epx> {
        let rect: RectEpx = shown.rect(name);
        let at: usize = shown.draws.iter().position(|draw| matches!(draw, Draw::Text { rect: drawn, .. } if drawn.x == rect.x)).expect("the label's text is drawn");
        assert_eq!(gogo_ui::draw::text_letter_spacing(&shown.draws, at), match at.checked_sub(1).map(|before| &shown.draws[before]) {
            Some(Draw::TextLook { letter_spacing }) => *letter_spacing,
            _ => Epx::ZERO,
        });
        match at.checked_sub(1).map(|before| &shown.draws[before]) {
            Some(Draw::TextLook { letter_spacing }) => Some(*letter_spacing),
            _ => None,
        }
    };
    assert_eq!(before_text("plain"), None, "a text with the font's own spacing carries no more");
    assert_eq!(before_text("wide"), Some(Epx(3.0)));
    assert_eq!(before_text("tight"), Some(Epx(-1.0)));
}
