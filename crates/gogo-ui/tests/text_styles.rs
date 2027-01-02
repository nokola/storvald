//! `font_weight=` and `italic=` on a box that shows text: the box's
//! font key gets the style as an ending, which a text engine reads, and
//! a box a `when` can turn bold keeps the room of its text in bold
//! (docs/todo-richtext.md, RT14 and RT19). A box whose `font=` is a
//! family is drawn in the family's file for its weight and its slant
//! (docs/todo-page-transition.md, PT51).

use gogo_ui::draw::Draw;
use gogo_ui::layout::{RectEpx, TextMeasure};
use gogo_ui::runtime::{Runtime, SELECTED};
use gogo_ui::{Epx, FontKey, Page, RichText, SizeEpx, TextFormat, compile, has_errors, prop};

/// A text engine whose every letter is half its font size wide, and a
/// tenth wider in a font key that ends in bold, or in a family's bold
/// file: a font file with a bold of its own, whose letters are wider.
struct WiderBold;

impl TextMeasure for WiderBold {
    fn measure(&self, text: &str, font_size: Epx, _max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let is_bold: bool = font.is_some_and(|font| font.ends_with("#bold") || font.ends_with("#bold-italic") || font.ends_with("/bold.ttf"));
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

    /// The words of the rich text the Label `name` shows, each with the
    /// font file it is in when that is not the Label's own, and the bold and
    /// italic left for the text engine to draw (`RichStr::font_look`).
    fn rich_words(&self, name: &str) -> Vec<(String, Option<String>, bool, bool)> {
        let label = self.page.find(name).expect("a node of that name");
        let rich = self.runtime.rich_of(&self.page, label).expect("the Label shows a rich text");
        rich.spans()
            .map(|(bytes, format)| {
                let (font, is_bold, is_italic) = rich.font_look(rich.format(format));
                (rich.text()[bytes].to_string(), font.map(|font| font.as_str().to_string()), is_bold, is_italic)
            })
            .collect()
    }

    /// The word `word` as a Document draws it: as `rich_words` has the words
    /// of a Label.
    fn document_word(&self, word: &str) -> (Option<String>, bool, bool) {
        let texts = self.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(self.page.rich(*rich)) } else { None });
        texts
            .flat_map(|rich| rich.spans().map(move |(bytes, format)| (&rich.text()[bytes], rich.font_look(rich.format(format)))))
            .find(|(text, _)| *text == word)
            .map(|(_, (font, is_bold, is_italic))| (font.map(|font| font.as_str().to_string()), is_bold, is_italic))
            .unwrap_or_else(|| panic!("no word `{word}` is drawn"))
    }
}

/// `font_weight=bold` on a Label draws its text in its font key with a bold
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
        Label heavy text="Heavy", font_size=20, font_weight=bold
        Label leaning text="Leans", font_size=20, italic=true
        Label both text="Bothy", font_size=20, font_weight=bold, italic=true
        Label bare text="Bare1", font_size=20, font="", font_weight=bold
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
    when selected font_weight=bold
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

/// The same tab in a family, where its bold is another FILE: it is as wide
/// as its words in the family's bold file, picked or not. A tab that is
/// bold at rest and turns regular keeps the bold file's room too, and so
/// does one whose weight is its kind's in the theme.
///
/// Red when the other look is measured in the file shown now: the picked
/// tab grows, and the tab after it jumps right.
#[test]
fn a_tab_of_a_family_a_when_turns_bold_keeps_its_room() {
    let mut shown: Shown = Shown::of(&format!(
        r#"{FAMILY_WITH_BOLD}
theme {{
    Check font_weight=bold
}}
style Tab {{
    when selected font_weight=semibold
}}
style LighterPicked {{
    when selected font_weight=regular
}}
View v {{
    Row tabs valign=top, halign=left {{
        Button files .Tab text="Files", font_size=20, padding=0, toggle=true
        Button bolds .LighterPicked text="Bolds", font_size=20, padding=0, toggle=true, font_weight=bold
        Check themed .LighterPicked text="Theme", font_size=20, padding=0
        Label after text="After", font_size=20
    }}
}}
"#
    ));
    let names: [&str; 4] = ["files", "bolds", "themed", "after"];
    let at_rest: [RectEpx; 4] = names.map(|name| shown.rect(name));
    assert_eq!([at_rest[0].w, at_rest[1].w, at_rest[3].w], [Epx(55.0), Epx(55.0), Epx(50.0)], "the two tabs have the room of five letters of the bold file");
    assert_eq!(["Files", "Bolds", "Theme"].map(|text| shown.font_of(text)), ["res://regular.ttf", "res://bold.ttf", "res://bold.ttf"]);
    for name in &names[..3] {
        let tab = shown.page.find(name).unwrap();
        shown.runtime.set_state(tab, SELECTED, true);
    }
    shown.frame();
    assert_eq!(["Files", "Bolds", "Theme"].map(|text| shown.font_of(text)), ["res://bold.ttf", "res://regular.ttf", "res://regular.ttf"], "each tab shows its other look");
    assert_eq!(names.map(|name| shown.rect(name)), at_rest, "no box moved or grew");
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
    shown.runtime.set_prop(name, prop::FONT_WEIGHT, gogo_ui::FontWeight::BOLD);
    shown.frame();
    assert_eq!(shown.font_of("Named"), "res://a.ttf#bold");
    assert_eq!((shown.rect("name").w, shown.rect("next").x), (Epx(55.0), Epx(55.0)), "the box grew, and the next one moved");
    shown.runtime.clear_prop(name, prop::FONT_WEIGHT);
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
    let compiled = compile("View v {\n    Panel p font_weight=bold\n}\n", &|_| None);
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
    when selected font_weight=bold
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

/// The same Label in a family: its regular words end their lines as the
/// family's bold FILE does, and once picked it is in that file. A link in a
/// sentence, which a `when` turns bold, names that file as the one whose room
/// its words keep, turned or not.
///
/// Red when another file's line ends have no key: a word changes line as the
/// Label turns bold, and a link under the mouse pushes the words after it.
#[test]
fn a_wrapped_label_and_a_link_of_a_family_keep_to_its_bold_file() {
    let mut shown: Shown = Shown::of(&format!(
        r#"{FAMILY_WITH_BOLD}
style Note {{
    when selected font_weight=bold
}}
View v {{
    Column c width=95, valign=top, halign=left {{
        Label folded .Note text="aaaa bbbb cccc", font_size=20, wrap=true, width=fill
        Label line .Note text="aaaa bbbb", font_size=20
        Label sentence text=rich"See [docs](link) now", font_size=20, wrap=true, width=fill {{
            Run link .Note
        }}
    }}
}}
"#
    ));
    let link_formats = |shown: &Shown| -> (Option<String>, Option<String>) {
        let rich = shown.runtime.rich_of(&shown.page, shown.page.find("sentence").unwrap()).expect("a rich text");
        let format = rich.spans().map(|(bytes, format)| (&rich.text()[bytes], rich.format(format))).find(|(text, _)| *text == "docs").expect("the link").1;
        let name = |font: Option<&FontKey>| font.map(|font| font.as_str().to_string());
        (name(rich.font_look(format).0), name(format.room_font.as_ref()))
    };
    let bold = || Some("res://bold.ttf".to_string());
    assert_eq!(shown.font_of("aaaa bbbb cccc"), "res://regular.ttf#lines-in:res://bold.ttf#lines-unstyled", "regular letters, the bold file's lines");
    assert_eq!(shown.font_of("aaaa bbbb"), "res://regular.ttf", "one line: nothing to take");
    assert_eq!(link_formats(&shown), (None, bold()), "the Label's own font, the bold file's room");
    let at_rest: [RectEpx; 3] = ["folded", "line", "sentence"].map(|name| shown.rect(name));
    for name in ["folded", "line", "link"] {
        let node = shown.page.find(name).unwrap();
        shown.runtime.set_state(node, SELECTED, true);
    }
    shown.frame();
    assert_eq!(shown.font_of("aaaa bbbb cccc"), "res://bold.ttf", "the look its lines are taken from: its own lines");
    assert_eq!(shown.font_of("aaaa bbbb"), "res://bold.ttf");
    assert_eq!(link_formats(&shown), (bold(), bold()));
    assert_eq!(["folded", "line", "sentence"].map(|name| shown.rect(name)), at_rest, "no box moved or grew");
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

/// A family of font files, one row a weight: `$body`.
const FAMILY: &str = r#"
$body = font_family {
    light = "res://light.ttf"
    regular = "res://regular.ttf"
    italic = "res://italic.ttf"
    medium = "res://medium.ttf"
}
theme {
    font = $body
}
"#;

/// A Label whose `font=` is a family draws in the family's file for its
/// `font_weight=`: the row of that weight, else the nearest as CSS
/// picks it. A weight from 600 up with no row that heavy is the nearest
/// row drawn thicker (the bold ending). `italic=true` takes the italic
/// row where the family has one, and is drawn (the italic ending)
/// where the row is upright.
///
/// Red when a family's key reaches the draw list: no text engine holds
/// a face under it, so every text would be drawn in the first font.
#[test]
fn a_family_gives_the_file_for_a_weight_and_for_italic() {
    let shown: Shown = Shown::of(&format!(
        r#"{FAMILY}
View v {{ Column {{
    Label text="plain"
    Label text="light", font_weight=light
    Label text="thin", font_weight=thin
    Label text="medium", font_weight=medium
    Label text="number", font_weight=450
    Label text="bold", font_weight=bold
    Label text="leaning", italic=true
    Label text="light leaning", font_weight=light, italic=true
    Label text="bold leaning", font_weight=black, italic=true
    Label text="one file", font="res://other.ttf", font_weight=bold
    Label text="one file light", font="res://other.ttf", font_weight=light
}} }}
"#
    ));
    assert_eq!(shown.font_of("plain"), "res://regular.ttf", "no weight written is regular");
    assert_eq!(shown.font_of("light"), "res://light.ttf");
    assert_eq!(shown.font_of("thin"), "res://light.ttf", "no thin row: the nearest heavier");
    assert_eq!(shown.font_of("medium"), "res://medium.ttf");
    assert_eq!(shown.font_of("number"), "res://medium.ttf", "450: the nearest up to 500 first");
    assert_eq!(shown.font_of("bold"), "res://medium.ttf#bold", "no row from 600 up: the heaviest, drawn thicker");
    assert_eq!(shown.font_of("leaning"), "res://italic.ttf", "the family's italic row");
    assert_eq!(shown.font_of("light leaning"), "res://italic.ttf", "of the italic rows, the nearest weight");
    assert_eq!(shown.font_of("bold leaning"), "res://italic.ttf#bold");
    assert_eq!(shown.font_of("one file"), "res://other.ttf#bold", "one file from 600 up: the engine's bold");
    assert_eq!(shown.font_of("one file light"), "res://other.ttf", "one file under 600: as it is");
}

/// A family with no italic row draws `italic=true` in its upright row,
/// leaned by the text engine. A `theme` variant may give the family's
/// name another family.
///
/// Red when the italic of a family with no italic row is lost.
#[test]
fn a_family_with_no_italic_row_leans_its_upright_file() {
    let mut shown: Shown = Shown::of(
        r#"
$body = font_family {
    regular = "res://regular.ttf"
    bold = "res://bold.ttf"
}
theme dark {
    $body = font_family {
        regular = "res://dark.ttf"
    }
}
theme {
    font = $body
}
View v { Column {
    Label text="leaning", italic=true
    Label text="bold leaning", font_weight=bold, italic=true
    Label text="semibold", font_weight=semibold
} }
"#,
    );
    assert_eq!(shown.font_of("leaning"), "res://regular.ttf#italic");
    assert_eq!(shown.font_of("bold leaning"), "res://bold.ttf#italic", "the bold row is bold of its own: only the lean is drawn");
    assert_eq!(shown.font_of("semibold"), "res://bold.ttf", "600: the nearest heavier row");
    shown.runtime.set_theme_variant(&shown.page, "dark");
    shown.frame();
    assert_eq!(shown.font_of("semibold"), "res://dark.ttf#bold", "the variant's family has one file");
}

/// Every file a family names is a font file of the page, as a host
/// reads them to load, and none is the family's own key. A host that
/// names its own faces for the files (`map_fonts`) names the rows'
/// too.
///
/// Red when a host is not told of a row's file: its texts would be
/// drawn in the first font.
#[test]
fn a_host_is_told_of_each_file_of_a_family() {
    let compiled = compile(&format!("{FAMILY}View v {{ Label text=\"a\", font_weight=light }}"), &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    assert_eq!(page.font_files(), ["res://light.ttf", "res://regular.ttf", "res://italic.ttf", "res://medium.ttf"]);
    page.map_fonts(|file| Some(file.replace("res://", "face:")));
    assert_eq!(page.font_files(), ["face:light.ttf", "face:regular.ttf", "face:italic.ttf", "face:medium.ttf"]);
    let shown: Shown = {
        let runtime: Runtime = Runtime::new(&page);
        let mut shown: Shown = Shown { page, runtime, rects: Vec::new(), draws: Vec::new() };
        shown.frame();
        shown
    };
    assert_eq!(shown.font_of("a"), "face:light.ttf");
}

/// A host that shows a page it was not built with gives each font file a name
/// of its own (`map_fonts`): a bold text is bold in the named face, in one
/// file and in a family.
///
/// Red when the new name gets no bold key: in a preview of a page with a font
/// of its own, its bold titles show in regular letters.
#[test]
fn a_bold_text_is_bold_in_the_face_a_host_names() {
    let compiled = compile(&format!("{FAMILY}View v {{ Column {{\n    Label text=\"one\", font=\"res://one.ttf\", font_weight=bold\n    Label text=\"family\", font_weight=bold\n}} }}"), &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    page.map_fonts(|file| Some(file.replace("res://", "face:")));
    let runtime: Runtime = Runtime::new(&page);
    let mut shown: Shown = Shown { page, runtime, rects: Vec::new(), draws: Vec::new() };
    shown.frame();
    assert_eq!((shown.font_of("one"), shown.font_of("family")), ("face:one.ttf#bold".to_string(), "face:medium.ttf#bold".to_string()));
}

/// A `font_family` block's rows are checked: a row names a weight, its
/// value is a font file, no weight is written twice, and a block has a
/// row. `font_weight=` takes a weight's name or a whole number from 1
/// to 1000, and `bold=` is no word any more: its message names
/// `font_weight=bold`.
#[test]
fn the_words_of_a_family_and_of_a_weight_are_checked() {
    let codes = |source: &str| -> Vec<String> { compile(source, &|_| None).diags.iter().map(|diag| diag.code.to_string()).collect() };
    let page: &str = "View v { Label text=\"a\", font=$body }";
    assert_eq!(codes(&format!("$body = font_family {{\n heavy = \"res://a.ttf\"\n}}\n{page}")), ["G6012", "G6012"], "no such weight, and so no row");
    assert_eq!(codes(&format!("$body = font_family {{\n regular = 12\n}}\n{page}")), ["G6012", "G6012"], "no file");
    assert_eq!(codes(&format!("$body = font_family {{\n regular = \"res://a.ttf\"\n regular = \"res://b.ttf\"\n}}\n{page}")), ["G6012"], "a weight twice");
    assert_eq!(codes(&format!("$body = font_family {{\n}}\n{page}")), ["G6012"], "no row");
    assert!(codes(&format!("$body = font_family {{\n bold_italic = \"res://a.ttf\"\n}}\n{page}")).is_empty());
    let label = |words: &str| -> Vec<String> { codes(&format!("theme {{ font = \"res://a.ttf\" }}\nView v {{ Label text=\"a\", {words} }}")) };
    assert!(label("font_weight=semibold").is_empty() && label("font_weight=1000").is_empty());
    assert_eq!(label("font_weight=heavy"), ["G0057"]);
    assert_eq!(label("font_weight=0"), ["G0057"]);
    assert_eq!(label("font_weight=350.5"), ["G0057"]);
    let said: String = compile("theme { font = \"res://a.ttf\" }\nView v { Label text=\"a\", bold=true }", &|_| None).diags.iter().map(|diag| diag.message.clone()).collect();
    assert!(said.contains("`font_weight=bold`"), "{said}");
}


/// A family with a bold row and an italic one.
const FAMILY_WITH_BOLD: &str = r#"
$body = font_family {
    light = "res://light.ttf"
    regular = "res://regular.ttf"
    italic = "res://italic.ttf"
    bold = "res://bold.ttf"
    black = "res://black.ttf"
}
theme {
    font = $body
}
"#;

/// A `**bold**` word of a Label whose font is a family is in the
/// family's bold file, an `*italic*` one in its italic file, with no
/// bold or italic left for the text engine to draw. A `Run` that writes
/// a weight and no font takes the family's file for that weight. A
/// Label heavier than bold keeps its own weight for a bold word. A
/// Label whose font is one file keeps the engine's bold.
///
/// Red when a bold word names no file: the engine then draws the
/// Label's regular file thicker, and the family's bold file is never
/// used.
#[test]
fn a_bold_word_of_a_family_label_is_in_the_familys_bold_file() {
    let mut shown: Shown = Shown::of(&format!(
        r#"{FAMILY_WITH_BOLD}
View v {{ Column {{
    Label marks text=rich"A **big** and *bent* one"
    Label heavy text=rich"A **big** one", font_weight=black
    Label thin text=rich"A **big** one", font_weight=light
    Label runs text=rich"A [light](faint) and [heavy](strong) and [bent](lean) one" {{
        Run faint font_weight=light
        Run strong font_weight=black
        Run lean italic=true
    }}
    Label one text=rich"A **big** one", font="res://other.ttf"
    Label code
}} }}
"#
    ));
    let file = |name: &str| Some(format!("res://{name}.ttf"));
    let words = |shown: &Shown, name: &str, word: &str| -> (Option<String>, bool, bool) {
        let (_, font, is_bold, is_italic) = shown.rich_words(name).into_iter().find(|(text, ..)| text == word).unwrap_or_else(|| panic!("no word `{word}` in `{name}`"));
        (font, is_bold, is_italic)
    };
    assert_eq!(words(&shown, "marks", "big"), (file("bold"), false, false));
    assert_eq!(words(&shown, "marks", "bent"), (file("italic"), false, false));
    assert_eq!(words(&shown, "marks", "A "), (None, false, false), "a plain word is in the Label's own file");
    assert_eq!(words(&shown, "heavy", "big"), (file("black"), false, false), "a Label heavier than bold keeps its weight");
    assert_eq!(words(&shown, "thin", "big"), (file("bold"), false, false));
    assert_eq!(words(&shown, "runs", "light"), (file("light"), false, false));
    assert_eq!(words(&shown, "runs", "heavy"), (file("black"), false, false));
    assert_eq!(words(&shown, "runs", "bent"), (file("italic"), false, false));
    assert_eq!(words(&shown, "one", "big"), (None, true, false), "one file: the engine's bold");
    // Markdown code writes on a Label reads the same.
    let code = shown.page.find("code").expect("the Label");
    shown.runtime.set_markdown(&mut shown.page, code, "A **big** one");
    shown.frame();
    assert_eq!(words(&shown, "code", "big"), (file("bold"), false, false));
    // Another weight of the Label reads its Markdown again.
    shown.runtime.set_prop(code, prop::FONT_WEIGHT, gogo_ui::FontWeight::BLACK);
    shown.frame();
    assert_eq!(words(&shown, "code", "big"), (file("black"), false, false));
}

/// A bold word, a heading and the head of a table in a Document whose font
/// is a family are in the family's bold file, an italic word in its italic
/// one. Code with a font of its own keeps that font, and the text engine
/// draws its bold. A theme variant with another family reads the text again.
///
/// Red when a Document's formats know no family: in a chat, `**bold**` is
/// the regular letters drawn thicker, beside titles in the real bold.
#[test]
fn a_bold_word_of_a_family_document_is_in_the_familys_bold_file() {
    let document = |words: &str| -> Shown {
        let mut shown: Shown = Shown::of(&format!(
            r#"{FAMILY_WITH_BOLD}
theme dark {{
    $body = font_family {{
        regular = "res://dark.ttf"
        bold = "res://dark_bold.ttf"
    }}
}}
text_theme Mono {{
    code font="res://mono.ttf"
}}
View v {{ Document notes width=400, {words} }}
"#
        ));
        let notes = shown.page.find("notes").expect("the Document");
        shown.runtime.set_markdown(&mut shown.page, notes, "# Title\n\nA **big** and *bent* and ***both*** and **`code`** one\n\n| Head |\n|---|\n| cell |\n");
        shown.frame();
        shown
    };
    let file = |name: &str| Some(format!("res://{name}.ttf"));
    let mut shown: Shown = document("text_theme=Mono");
    for bold in ["big", "Title", "Head"] {
        assert_eq!(shown.document_word(bold), (file("bold"), false, false), "{bold}");
    }
    assert_eq!(shown.document_word("bent"), (file("italic"), false, false));
    assert_eq!(shown.document_word("both"), (file("italic"), true, false), "the family has no bold italic row: the engine thickens the italic one");
    assert_eq!(shown.document_word("code"), (file("mono"), true, false), "a font of its own");
    for plain in ["A ", "cell"] {
        assert_eq!(shown.document_word(plain), (None, false, false), "`{plain}` is in the Document's own file");
    }
    assert_eq!(document("font=\"res://other.ttf\"").document_word("big"), (None, true, false), "one file: the engine's bold");
    shown.runtime.set_theme_variant(&shown.page, "dark");
    shown.frame();
    assert_eq!(shown.document_word("big"), (file("dark_bold"), false, false), "the variant's family");
}

/// Markdown read on another thread (`Runtime::text_reader`) has its bold
/// words in the family's bold file too, and shows as it was read.
///
/// Red when the thread reads with no files: a large `.md` file opens with its
/// bold words in the regular letters, drawn thicker.
#[test]
fn a_document_read_on_a_thread_has_the_familys_bold_file() {
    let mut shown: Shown = Shown::of(&format!("{FAMILY_WITH_BOLD}View v {{ Document notes width=400 }}"));
    let notes = shown.page.find("notes").expect("the Document");
    let reader: gogo_ui::TextReader = shown.runtime.text_reader(&shown.page, notes);
    let read: gogo_ui::ReadText = std::thread::spawn(move || reader.read_markdown("A **big** one".to_string())).join().expect("the thread reads");
    shown.runtime.set_read_text(&mut shown.page, notes, read);
    shown.frame();
    assert_eq!(shown.document_word("big"), (Some("res://bold.ttf".to_string()), false, false));
}

/// A bold word code writes (`set_rich`) is in the family's bold file, as a
/// file's `**bold**` is. Words added at its end are in the format of the last
/// ones. Another weight of the Label gives it another file with no second
/// write, and writing the same text again changes nothing.
///
/// Red when each writer of a text has to ask for the family itself, and code's
/// does not: a name that code shows bold is the regular letters thickened.
#[test]
fn a_bold_word_code_writes_is_in_the_familys_bold_file() {
    let mut shown: Shown = Shown::of(&format!("{FAMILY_WITH_BOLD}View v {{ Row halign=left, valign=top {{ Label code font_size=20 }} }}"));
    let code = shown.page.find("code").expect("the Label");
    let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
    let mut text: RichText = RichText::new();
    text.push("Saved ");
    text.push_with("notes", &bold);
    let file = |name: &str| Some(format!("res://{name}.ttf"));
    shown.runtime.set_rich(&mut shown.page, code, text.as_rich_str());
    shown.frame();
    assert_eq!(shown.rich_words("code"), [("Saved ".to_string(), None, false, false), ("notes".to_string(), file("bold"), false, false)]);
    shown.runtime.append_rich(&mut shown.page, code, ".md");
    shown.frame();
    assert_eq!(shown.rich_words("code")[1], ("notes.md".to_string(), file("bold"), false, false));
    shown.runtime.set_prop(code, prop::FONT_WEIGHT, gogo_ui::FontWeight::BLACK);
    shown.frame();
    assert_eq!(shown.rich_words("code")[1], ("notes.md".to_string(), file("black"), false, false), "the Label is heavier than bold now");
    text.push_with(".md", &bold);
    shown.runtime.set_rich(&mut shown.page, code, text.as_rich_str());
    assert!(!shown.runtime.dirty, "the same text again");
}
