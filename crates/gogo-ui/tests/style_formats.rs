//! Code reads the format a `.gogo` style gives text (`Runtime::style_format`),
//! for a rich text it writes (`Runtime::set_rich`).

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::rich::{RichText, TextFormat};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, KeptFrame, NodeId, Page, Runtime, StrId, TextStyleName, compile};

/// Styles that give text a format, one that starts from another, and two the
/// page keeps no format for: one for a control, one with no text word.
const PAGE: &str = r#"
$accent = #2060FF
theme dark { $accent = #8AB4F8 }
style Link font_color=$accent, underline=true
style Loud font_color=accent
style Heading font_size=20, font_weight=bold
style Title .Heading, italic=true, font_size=24
style Note background=#FFF4C0, margin=4
style Pressed for=Button, font_color=#FF0000
style Gap margin=8
View v { Label l text="x" }
"#;

/// A style by its name: what a build's `TextStyle` enum names.
#[derive(Clone, Copy)]
struct Style(StrId);

impl TextStyleName for Style {
    fn id(self) -> StrId {
        self.0
    }
}

fn built(source: &str) -> Page {
    let compiled = compile(source, &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    compiled.page
}

fn style(page: &Page, name: &str) -> Style {
    Style(page.intern_lookup(name))
}

/// A style's text words make the format: its color from the theme, in the
/// shown variant; a style it starts from gives the words it does not write;
/// a word that is not a text word is left out.
///
/// Red when a word is lost, the variant is not read, or a parent's word
/// wins over the style's own.
#[test]
fn code_reads_the_format_a_style_gives_text() {
    let page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let blue: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF);
    assert_eq!(rt.style_format(&page, style(&page, "Link")), TextFormat { color: Some(blue), is_underlined: true, ..TextFormat::PLAIN });
    assert_eq!(rt.style_format(&page, style(&page, "Title")), TextFormat { font_size: Some(gogo_ui::Epx(24.0)), is_bold: true, is_italic: true, ..TextFormat::PLAIN });
    assert_eq!(rt.style_format(&page, style(&page, "Note")), TextFormat { background: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFF4C0)), ..TextFormat::PLAIN });
    rt.set_theme_variant(&page, "dark");
    assert_eq!(rt.style_format(&page, style(&page, "Link")).color, Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x8AB4F8)));
}

/// A rich text whose format names a style shows the style's words, and
/// the dark ones from the first frame after the theme turns dark. One in the
/// `accent` has the accent code picks from the next frame on.
///
/// Red when the page keeps code's empty format, or a theme change or another
/// accent leaves the old color.
#[test]
fn a_rich_text_in_a_styles_format_follows_the_theme() {
    let mut page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let label: NodeId = page.find("l").expect("the Label `l`");
    let link: TextFormat = TextFormat::of_style(style(&page, "Link"));
    let mut text: RichText = RichText::new();
    text.push("Read the ");
    text.push_with("guide", &link);
    rt.set_rich(&mut page, label, text.as_rich_str());
    let link_color = |rt: &Runtime, page: &Page| rt.rich_of(page, label).expect("a rich text").formats().iter().find(|format| format.style.is_some()).map(|format| (format.color, format.is_underlined));
    let blue: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF);
    let dark: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x8AB4F8);
    assert_eq!(link_color(&rt, &page), Some((Some(blue), true)), "the style's words, read at the write");
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    let view: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
    kept.frame_retained(&mut rt, &mut page, view, &FixedAdvance, &mut draws, None);
    rt.set_theme_variant(&page, "dark");
    kept.frame_retained(&mut rt, &mut page, view, &FixedAdvance, &mut draws, None);
    assert_eq!(link_color(&rt, &page), Some((Some(dark), true)), "the dark words, read again at the frame");
    rt.set_rich(&mut page, label, text.as_rich_str());
    assert_eq!(link_color(&rt, &page), Some((Some(dark), true)), "written again: the shown variant's words");

    text.clear();
    text.push_with("loud", &TextFormat::of_style(style(&page, "Loud")));
    rt.set_rich(&mut page, label, text.as_rich_str());
    assert_eq!(link_color(&rt, &page), Some((gogo_ui::page::palette_color("accent"), false)));
    rt.set_accent(&mut page, dark);
    kept.frame_retained(&mut rt, &mut page, view, &FixedAdvance, &mut draws, None);
    assert_eq!(link_color(&rt, &page), Some((Some(dark), false)), "the accent picked");
}

/// The page keeps a format only for a style that can give one: a style for
/// a control, and one with no text word, are not among them.
///
/// Red when every style is kept.
#[test]
fn a_style_with_no_text_word_gives_no_format() {
    let page: Page = built(PAGE);
    let mut names: Vec<&str> = page.style_formats.iter().map(|format| page.str(format.name)).collect();
    names.sort();
    assert_eq!(names, ["Heading", "Link", "Loud", "Note", "Title"]);
}

/// A style whose word does not compile is reported once, where it is
/// worn, and its format leaves the word out.
///
/// Red when the word is reported twice.
#[test]
fn a_word_that_does_not_compile_is_reported_once() {
    let compiled = compile("style Bad font_color=notacolor, font_size=14\nView v { Label l .Bad text=\"x\" }", &|_: &str| None::<String>);
    let codes: Vec<String> = compiled.diags.iter().map(|diag| diag.code.to_string()).collect();
    assert_eq!(codes, ["G2007"]);
    let size: Option<gogo_ui::Epx> = Runtime::new(&compiled.page).style_format(&compiled.page, style(&compiled.page, "Bad")).font_size;
    assert_eq!(size, Some(gogo_ui::Epx(14.0)), "the words that compile are kept");
}
