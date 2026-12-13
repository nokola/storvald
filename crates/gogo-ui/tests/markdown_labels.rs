//! A Label that shows Markdown code writes (`markdown=true`,
//! `Runtime::set_markdown`): each part in the format of the Label's
//! `Run` of that part, over gogo's (docs/todo-richtext.md, RT9).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::rich::{LinkId, RichStr, Tap, TextFormat};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, KeptFrame, NodeId, Page, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A Markdown Label in 20 epx text whose heading 1 is 40 epx and whose
/// link is `$accent`, red in the light theme, blue in the dark one.
const PAGE: &str = r#"
$accent = #FF0000
theme dark {
    $accent = #0000FF
}
View v {
    Label notes markdown=true, font_size=20, font_color=#202020 {
        Run h1 font_size=40
        Run link font_color=$accent, underline=false
    }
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
/// `Run`'s size and gogo's bold, a link in its `Run`'s color and no
/// underline, pressed as a link with its address, a heading with no `Run`
/// in gogo's size for the Label's.
///
/// Red when the frame reads no Markdown, a part's `Run` gives no words, or
/// gogo's defaults do not follow the Label's size.
#[test]
fn markdown_on_a_label_shows_each_part_in_its_runs_format() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&fx.page, notes, NOTES);
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("Notes\n\nSee why.\n\nMore"));
    // Laid out in that same frame: the next frame finds nothing to move.
    let height: Epx = fx.kept.rects()[notes.index()].h;
    fx.frame();
    assert!(height > Epx(0.0) && fx.kept.rects()[notes.index()].h == height, "laid out in the frame that read it: {height:?}");
    let heading: TextFormat = fx.format_of("Notes");
    assert_eq!((heading.font_size, heading.is_bold), (Some(Epx(40.0)), true), "the Run's size, gogo's bold");
    let link: TextFormat = fx.format_of("why");
    assert_eq!((link.color, link.is_underlined, link.tap), (Some(red()), false, Some(Tap::Link(LinkId(0)))));
    assert_eq!(fx.rt.link_url(&fx.page, notes, LinkId(0)), Some("https://example.com/why"));
    let more: TextFormat = fx.format_of("More");
    assert_eq!(more.font_size, Some(Epx(30.0)), "a heading 2 with no Run: 1.5 times the Label's 20 epx");
}

/// A theme change reads the Markdown again: the link takes the dark
/// theme's `$accent`.
///
/// Red when the parts' formats keep the theme they were read in.
#[test]
fn a_theme_change_reads_the_markdown_again() {
    let mut fx: Fx = Fx::new();
    let notes: NodeId = fx.notes();
    fx.rt.set_markdown(&fx.page, notes, NOTES);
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
    fx.rt.set_markdown(&fx.page, notes, NOTES);
    fx.frame();
    fx.rt.set_text(&mut fx.page, notes, "Saved.");
    fx.frame();
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, notes), Some("Saved."));
}

/// What a Markdown Label's file cannot give it does not build (G2037); a
/// part's `Run` that no sentence names builds.
///
/// Red when a `Run` of another name, a pressable part, a part with states,
/// a child that is no `Run`, or a sentence beside `markdown=true` builds.
#[test]
fn a_markdown_labels_file_gives_formats_of_parts_only() {
    let codes = |src: &str| -> Vec<String> { compile(src, &|_| None).diags.iter().filter(|diag| diag.code.starts_with('G')).map(|diag| diag.code.to_string()).collect() };
    assert_eq!(codes("View v { Label l markdown=true { Run code font_size=12; Run quote italic=true } }"), Vec::<String>::new());
    for src in [
        "View v { Label l markdown=true { Run title font_size=30 } }",
        "View v { Label l markdown=true { Run link url=\"https://example.com\" } }",
        "View v { Label l markdown=true { Run link on:activate=open } }",
        "View v { Label l markdown=true { Run link { when hovered { font_color=#FF0000 } } } }",
        "View v { Label l markdown=true { Rectangle r 10x10 } }",
        "View v { Label l markdown=true, text=rich\"see [x](link)\" { Run link underline=true } }",
    ] {
        assert!(codes(src).contains(&"G2037".to_string()), "{src}: {:?}", codes(src));
    }
    assert!(!codes("View v { Button b markdown=true }").is_empty(), "a Button takes no `markdown=`");
}
