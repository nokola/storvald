//! Code reads the look a `.gogo` style gives text (`Runtime::style_look`),
//! for a rich text it writes (`Runtime::set_rich`).

use gogo_ui::rich::TextLook;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Page, Runtime, StrId, TextStyleName, compile};

/// Styles that give text a look, one that extends another, and two the
/// page keeps no look for: one for a control, one with no text word.
const PAGE: &str = r#"
$accent = #2060FF
theme dark { $accent = #8AB4F8 }
style Link font_color=$accent, underline=true
style Heading font_size=20, bold=true
style Title extends=Heading, italic=true, font_size=24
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

/// A style's text words make the look: its color from the theme, in the
/// shown variant; a style it extends gives the words it does not write;
/// a word that is not a text word is left out.
///
/// Red when a word is lost, the variant is not read, or a parent's word
/// wins over the style's own.
#[test]
fn code_reads_the_look_a_style_gives_text() {
    let page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let blue: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF);
    assert_eq!(rt.style_look(&page, style(&page, "Link")), TextLook { color: Some(blue), is_underlined: true, ..TextLook::PLAIN });
    assert_eq!(rt.style_look(&page, style(&page, "Title")), TextLook { font_size: Some(gogo_ui::Epx(24.0)), is_bold: true, is_italic: true, ..TextLook::PLAIN });
    assert_eq!(rt.style_look(&page, style(&page, "Note")), TextLook { background: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFF4C0)), ..TextLook::PLAIN });
    rt.set_theme_variant(&page, "dark");
    assert_eq!(rt.style_look(&page, style(&page, "Link")).color, Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x8AB4F8)));
}

/// The page keeps a look only for a style that can give one: a style for
/// a control, and one with no text word, are not among them.
///
/// Red when every style is kept.
#[test]
fn a_style_with_no_text_word_gives_no_look() {
    let page: Page = built(PAGE);
    let mut names: Vec<&str> = page.style_looks.iter().map(|look| page.str(look.name)).collect();
    names.sort();
    assert_eq!(names, ["Heading", "Link", "Note", "Title"]);
}

/// A style whose word does not compile is reported once, where it is
/// worn, and its look leaves the word out.
///
/// Red when the word is reported twice.
#[test]
fn a_word_that_does_not_compile_is_reported_once() {
    let compiled = compile("style Bad font_color=notacolor, font_size=14\nView v { Label l .Bad text=\"x\" }", &|_: &str| None::<String>);
    let codes: Vec<String> = compiled.diags.iter().map(|diag| diag.code.to_string()).collect();
    assert_eq!(codes, ["G2007"]);
    let size: Option<gogo_ui::Epx> = Runtime::new(&compiled.page).style_look(&compiled.page, style(&compiled.page, "Bad")).font_size;
    assert_eq!(size, Some(gogo_ui::Epx(14.0)), "the words that compile are kept");
}
