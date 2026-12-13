//! Markdown on a Label: code's (`Runtime::set_markdown`) and a file's
//! (`text=rich"""…"""` with a heading or a list), each part in the looks
//! of the Label's text theme, over gogo's; a file's names read in a
//! file's text only (docs/todo-richtext.md, RT9).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::rich::{LinkId, RichStr, Tap, TextFormat};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, KeptFrame, NodeId, Page, PropKey, Value, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A Label in 20 epx text whose heading 1 is 40 epx and whose link is
/// `$accent`, red in the light theme, blue in the dark one.
const PAGE: &str = r#"
$accent = #FF0000
theme dark {
    $accent = #0000FF
}
text_theme Notes {
    h1 font_size=40
    link font_color=$accent, underline=false
}
View v {
    Label notes font_size=20, font_color=#202020, text_theme=Notes
}
"#;

const NOTES: &str = "# Notes\n\nSee [why](https://example.com/why).\n\n## More";

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new() -> Fx {
        let c = compile(PAGE, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn notes(&self) -> NodeId {
        self.page.find("notes").expect("notes")
    }

    /// The words the Label shows, with their formats.
    fn words(&self) -> Vec<(String, TextFormat)> {
        let rich: RichStr<'_> = self.rt.rich_of(&self.page, self.notes()).expect("a rich text");
        rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect()
    }

    fn format_of(&self, words: &str) -> TextFormat {
        self.words().into_iter().find(|(shown, _)| shown == words).unwrap_or_else(|| panic!("no words {words:?} in {:?}", self.words())).1
    }
}

fn red() -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)
}

/// Markdown written on a Label shows at the next frame: a heading in its
/// text theme's size and gogo's bold, a link in its text theme's color and
/// no underline, pressed as a link with its address, a heading its text
/// theme writes nothing for in gogo's size for the Label's.
///
/// Red when the frame reads no Markdown, a text theme's part gives no
/// words its looks, or gogo's defaults do not follow the Label's size.
#[test]
fn markdown_on_a_label_shows_each_part_in_its_text_themes_looks() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&mut fx.page, notes, NOTES);
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("Notes\n\nSee why.\n\nMore"));
    // Laid out in that same frame: the next frame finds nothing to move.
    let height: Epx = fx.kept.rects()[notes.index()].h;
    fx.frame();
    assert!(height > Epx(0.0) && fx.kept.rects()[notes.index()].h == height, "laid out in the frame that read it: {height:?}");
    let heading: TextFormat = fx.format_of("Notes");
    assert_eq!((heading.font_size, heading.is_bold), (Some(Epx(40.0)), true), "the text theme's size, gogo's bold");
    let link: TextFormat = fx.format_of("why");
    assert_eq!((link.color, link.is_underlined, link.tap), (Some(red()), false, Some(Tap::Link(LinkId(0)))));
    assert_eq!(fx.rt.link_url(&fx.page, notes, LinkId(0)), Some("https://example.com/why"));
    let more: TextFormat = fx.format_of("More");
    assert_eq!(more.font_size, Some(Epx(30.0)), "a heading 2 the text theme writes nothing for: 1.5 times the Label's 20 epx");
}

/// A theme change reads the Markdown again: the link takes the dark
/// theme's `$accent`.
///
/// Red when the parts' formats keep the theme they were read in.
#[test]
fn a_theme_change_reads_the_markdown_again() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&mut fx.page, notes, NOTES);
    fx.frame();
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(fx.format_of("why").color, Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF)));
}

/// Text code writes after the Markdown shows, and a theme change does
/// not bring the Markdown back.
///
/// Red when a later `set_text` is written over by the kept Markdown.
#[test]
fn a_text_written_after_the_markdown_stays() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&mut fx.page, notes, NOTES);
    fx.frame();
    fx.rt.set_text(&mut fx.page, notes, "Saved.");
    fx.frame();
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("Saved."));
}

/// The codes `src` builds with.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.code.starts_with('G')).map(|diag| diag.code.to_string()).collect()
}

/// A `Run` formats only the words its Label's text marks: one named for a
/// part (`Run h1`) that the text does not mark is refused, with the text
/// theme that gives every heading its look (G2028); one the text marks
/// builds, whatever its name; `markdown=` is no word.
///
/// Red when a part-named `Run` no text marks builds and formats nothing,
/// its refusal does not point to a text theme, a marked `Run` named like
/// a part is refused, or `markdown=` still builds.
#[test]
fn a_run_named_for_a_part_formats_only_the_words_its_text_marks() {
    for src in [
        "View v { Label l { Run code font_size=12 } }",
        "View v { Label l text=rich\"see [x](docs)\" { Run docs underline=true; Run h1 font_size=30 } }",
    ] {
        let c = compile(src, &|_| None);
        let refusal = c.diags.iter().find(|diag| diag.code == "G2028").unwrap_or_else(|| panic!("{src}: {:?}", codes(src)));
        assert!(refusal.message.contains("text_theme"), "{src}: {}", refusal.message);
    }
    assert_eq!(codes("View v { Label l text=rich\"see [x](h2)\" { Run h2 underline=true } }"), Vec::<String>::new());
    assert!(codes("View v { Label l { Run title font_size=30 } }").contains(&"G2028".to_string()), "a `Run` of another name formats words a sentence names");
    assert!(codes("View v { Label l markdown=true }").contains(&"G2001".to_string()), "`markdown=` is no word");
}

/// The words of `label`'s rich text, with their formats.
fn words_of(page: &Page, rt: &Runtime, label: NodeId) -> Vec<(String, TextFormat)> {
    let rich: RichStr<'_> = rt.rich_of(page, label).expect("a rich text");
    rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect()
}

/// The format of the first words of `label` that start with `start`.
fn format_starting(page: &Page, rt: &Runtime, label: NodeId, start: &str) -> TextFormat {
    let words: Vec<(String, TextFormat)> = words_of(page, rt, label);
    words.iter().find(|(shown, _)| shown.starts_with(start)).unwrap_or_else(|| panic!("no words {start:?} in {words:?}")).1.clone()
}

/// A file's text with a heading and a list is read as Markdown with the
/// file's names: a box in the heading, a value in bold, a link to an
/// address with its id, words in a `Run`'s format pressed as the `Run`,
/// the heading in its text theme's size.
///
/// Red when the lexer folds the text's lines, the build reads it as a
/// sentence, the frame builds it with no names, or a link to an address
/// has no id or no address.
#[test]
fn a_file_text_with_blocks_shows_as_markdown_with_the_files_names() {
    let src: &str = r#"
$file = "notes.md"
text_theme Help {
    h2 font_size=26
}
View v {
    Label help wrap=true, width=fill, font_size=20, text_theme=Help, text=rich"""
            ## Saving {save}
            Press **{$file}** to keep it.

            - See [the guide](https://example.com/guide)
            - or the [settings](settings)
        """ {
        Rectangle save 12x12
        Run settings font_color=#FF0000, on:activate=openSettings
    }
}
"#;
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert!(c.page.sentences[0].is_markdown, "a heading and a list: Markdown's reader");
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    let help: NodeId = page.find("help").expect("help");
    assert_eq!(rt.text_of(&page, help), Some("Saving \u{FFFC}\n\nPress notes.md to keep it.\n\n• See the guide\n• or the settings"));
    let heading: TextFormat = format_starting(&page, &rt, help, "Saving");
    assert_eq!((heading.font_size, heading.is_bold), (Some(Epx(26.0)), true));
    assert_eq!(rt.rich_of(&page, help).expect("rich").boxes()[0].node, page.find("save").expect("save"));
    let value: TextFormat = format_starting(&page, &rt, help, "notes.md");
    assert_eq!((value.is_bold, value.is_isolated), (true, true));
    let guide: TextFormat = format_starting(&page, &rt, help, "the guide");
    assert_eq!((guide.tap, guide.is_underlined), (Some(Tap::Link(LinkId(0))), true));
    assert_eq!(rt.link_url(&page, help, LinkId(0)), Some("https://example.com/guide"));
    let settings: TextFormat = format_starting(&page, &rt, help, "settings");
    assert_eq!((settings.color, settings.tap), (Some(red()), Some(Tap::Run(page.find("settings").expect("settings")))));
}

/// Code picks another text theme for a Label: the file's Markdown text is
/// built again, its headings in the new size.
///
/// Red when the text theme is no part of what tells a text's formats
/// changed, and the text keeps the old size.
#[test]
fn another_text_theme_code_picks_builds_the_text_again() {
    let src: &str = r#"
text_theme Small {
    h2 font_size=26
}
text_theme Large {
    h2 font_size=32
}
View v {
    Label help text_theme=Small, text=rich"""
            ## Saving
            Press the button.
        """
}
"#;
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    let help: NodeId = page.find("help").expect("help");
    assert_eq!(format_starting(&page, &rt, help, "Saving").font_size, Some(Epx(26.0)));
    let large: Value = Value::VIdent(page.intern_lookup("Large"));
    rt.set_prop_raw(help, PropKey::TextTheme, large);
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    assert_eq!(format_starting(&page, &rt, help, "Saving").font_size, Some(Epx(32.0)));
}

/// A file's sentence links to an address: the words are a link with an
/// id and its address, underlined, in the color the Label's text theme's
/// `link` gives.
///
/// Red when `[words](https://…)` is refused, has no id, or takes no format
/// from the text theme.
#[test]
fn a_files_sentence_links_to_an_address() {
    let src: &str = "text_theme Links { link font_color=#FF0000 }\nView v { Label l text_theme=Links, text=rich\"Read [the guide](https://example.com/g).\" }";
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert!(!c.page.sentences[0].is_markdown, "one sentence: the sentence reader");
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    rt.tick(&mut page, 0.0);
    kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
    let label: NodeId = page.find("l").expect("l");
    let guide: TextFormat = format_starting(&page, &rt, label, "the guide");
    assert_eq!((guide.tap, guide.is_underlined, guide.color), (Some(Tap::Link(LinkId(0))), true, Some(red())));
    assert_eq!(rt.link_url(&page, label, LinkId(0)), Some("https://example.com/g"));
}

/// A sentence written over several lines, with no block, stays one
/// sentence: each line end is a space.
///
/// Red when the lexer keeps a rich text's lines and the build does not
/// make one line of a sentence.
#[test]
fn a_sentence_over_several_lines_is_one_line_of_words() {
    let src: &str = r#"
View v {
    Label l wrap=true, text=rich"""
            Add a note with the **first button**.
            Pick a language.
        """
}
"#;
    let c = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert!(!c.page.sentences[0].is_markdown);
    assert_eq!(c.page.str(c.page.sentences[0].english), "Add a note with the **first button**. Pick a language.");
}

/// A file's Markdown text is checked as a sentence is: a `Run`, a child
/// or a value it names must be there, a mark must mark something, and a
/// picture is a box.
///
/// Red when a file's Markdown text builds with a name that stands for
/// nothing, a stray mark, or Markdown's picture.
#[test]
fn a_files_markdown_text_is_checked_as_a_sentence_is() {
    for (code, text) in [
        ("G2027", "# Help\nsee [x](nothing)"),
        ("G2029", "# Help\npress {nobox}"),
        ("G2026", "# Help\n2 * 3"),
        ("G2026", "# Help\n{two words}"),
        ("G2026", "# Help\n![x](y.png)"),
    ] {
        let src: String = format!("View v {{ Label l text=rich\"\"\"\n{text}\n\"\"\" }}");
        assert!(codes(&src).contains(&code.to_string()), "{text:?}: {:?}", codes(&src));
    }
}

/// Markdown code writes reads no names: `{name}` shows as written, and a
/// link's target is an address, even one that is a `Run`'s name.
///
/// Red when text that arrives at run time can place a box or take a
/// `Run`'s format and press.
#[test]
fn markdown_code_writes_reads_no_names() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&mut fx.page, notes, "Press {save} or [here](link)");
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("Press {save} or here"));
    assert_eq!(fx.format_of("here").tap, Some(Tap::Link(LinkId(0))));
    assert_eq!(fx.rt.link_url(&fx.page, notes, LinkId(0)), Some("link"));
}

/// A Label's first Markdown shows in the frame after `set_markdown`, at
/// its size, as `set_text` does: no frame shows the old words.
///
/// Red when that frame lays the Label out with its old text.
#[test]
fn a_labels_first_markdown_shows_in_the_next_frame() {
    let c = compile("View v {\n    Column col halign=left, valign=top {\n        Label notes text=\"Hi\", font_size=20\n    }\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let rt: Runtime = Runtime::new(&c.page);
    let mut fx: Fx = Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() };
    fx.frame();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&mut fx.page, notes, "Hello **there** friend");
    fx.frame();
    // 18 letters of 11 epx: the Markdown's words, not `Hi`.
    assert_eq!(fx.kept.rects()[notes.index()].w, Epx(18.0 * 11.0));
    assert_eq!(fx.rt.rich_of(&fx.page, notes).map(|rich| rich.text().to_string()).as_deref(), Some("Hello there friend"));
}
