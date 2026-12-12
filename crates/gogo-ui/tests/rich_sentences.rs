//! A Label's `text=rich"…"`: the sentence read for its marks at build
//! (`crate::sentence`), its `Run`s and values found, and the sentence
//! built by the frame road in the shown language, each word in its format.

use std::sync::Arc;

use gogo_ui::draw::Draw;
use gogo_ui::layout::RectEpx;
use gogo_ui::locale::Locale;
use gogo_ui::rich::{RichStr, TextFormat};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, CompileOptions, FixedAdvance, KeptFrame, NodeId, Page, Runtime, StrId, ThemeName, compile, compile_with, prop};

const SCREEN: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
const BLUE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF);

/// A sentence with a page value, a bold mark and a link `Run`, and a
/// plain Label that shows the same page value.
const PAGE: &str = r#"
$file_name = "notes.md"
View v {
    Column col halign=left, valign=top {
        Label saved wrap=true, text=rich"Saved to **{$file_name}** in [your docs](docs)."/savedTo {
            Run docs font_color=#2060FF, underline=true
        }
        Label plain text=$file_name
    }
}
"#;

/// The page's one key, as a build's `KEYS` lists it.
static KEYS: [(&str, &str); 1] = [("savedTo", "Saved to **{$file_name}** in [your docs](docs).")];

/// A page value by its id: what a build's `Theme` enum names.
#[derive(Clone, Copy)]
struct PageValue(StrId);

impl ThemeName for PageValue {
    fn id(self) -> StrId {
        self.0
    }
}

fn built(source: &str) -> Page {
    let compiled = compile(source, &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    compiled.page
}

fn id(page: &Page, name: &str) -> NodeId {
    page.find(name).unwrap_or_else(|| panic!("no node {name}"))
}

/// One frame of the host's road.
fn frame(kept: &mut KeptFrame, rt: &mut Runtime, page: &mut Page) -> Vec<Draw> {
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(rt, page, SCREEN, &FixedAdvance, &mut draws, None);
    draws
}

/// The words of a rich text, each with its format.
fn words(rich: RichStr<'_>) -> Vec<(String, TextFormat)> {
    rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect()
}

/// The format of `[your docs](docs)`.
fn link() -> TextFormat {
    TextFormat { color: Some(BLUE), is_underlined: true, ..TextFormat::PLAIN }
}

/// A sentence shows its words: a value kept apart by isolate marks, a
/// bold mark bold, and the words a `Run` names in the `Run`'s format. The
/// Label draws it as a rich text, and the `Run` draws nothing.
///
/// Red when the frame road builds no sentence, a mark or a `Run`'s format
/// is lost, or the `Run` takes room or draws.
#[test]
fn a_sentence_shows_its_words_in_their_formats() {
    let mut page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let saved: NodeId = id(&page, "saved");
    let draws: Vec<Draw> = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rt.text_of(&page, saved), Some("Saved to \u{2068}notes.md\u{2069} in your docs."));
    let rich: RichStr<'_> = rt.rich_of(&page, saved).expect("a rich text");
    assert_eq!(words(rich), vec![
        ("Saved to ".to_string(), TextFormat::PLAIN),
        ("\u{2068}notes.md\u{2069}".to_string(), TextFormat { is_bold: true, ..TextFormat::PLAIN }),
        (" in ".to_string(), TextFormat::PLAIN),
        ("your docs".to_string(), link()),
        (".".to_string(), TextFormat::PLAIN),
    ]);
    assert_eq!(draws.iter().filter(|draw| matches!(draw, Draw::RichText { .. })).count(), 1);
    let docs: NodeId = id(&page, "docs");
    assert_eq!(kept.frame().rects()[docs.index()].w, gogo_ui::Epx(0.0), "a Run takes no room");
}

/// A page value code writes shows in the sentence and in a plain Label
/// that shows it, from the next frame, laid out again.
///
/// Red when a page value written by code leaves the sentence or the
/// plain Label as they were.
#[test]
fn a_page_value_code_writes_shows_in_the_sentence() {
    let mut page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let (saved, plain): (NodeId, NodeId) = (id(&page, "saved"), id(&page, "plain"));
    let _ = frame(&mut kept, &mut rt, &mut page);
    let short: gogo_ui::Epx = kept.frame().rects()[plain.index()].w;
    let file_name: PageValue = PageValue(page.intern_lookup("file_name"));
    rt.set_theme_text(&mut page, file_name, "a much longer name.md");
    let _ = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rt.text_of(&page, saved), Some("Saved to \u{2068}a much longer name.md\u{2069} in your docs."));
    assert_eq!(rt.text_of(&page, plain), Some("a much longer name.md"));
    assert!(kept.frame().rects()[plain.index()].w > short, "the plain Label is laid out again");
}

/// A page value code writes lays out again a plain Label that shows it,
/// on a page with no sentence to lay its column out again.
///
/// Red when a write leaves the Label at its old width.
#[test]
fn a_page_value_code_writes_lays_a_plain_label_out_again() {
    let mut page: Page = built("$file_name = \"notes.md\"\nView v {\n    Column col halign=left, valign=top {\n        Label plain text=$file_name\n        Label other text=\"x\"\n    }\n}");
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let plain: NodeId = id(&page, "plain");
    let _ = frame(&mut kept, &mut rt, &mut page);
    let short: gogo_ui::Epx = kept.frame().rects()[plain.index()].w;
    let file_name: PageValue = PageValue(page.intern_lookup("file_name"));
    rt.set_theme_text(&mut page, file_name, "a much longer name.md");
    let _ = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rt.text_of(&page, plain), Some("a much longer name.md"));
    assert!(kept.frame().rects()[plain.index()].w > short, "the plain Label is laid out again");
}

/// A translation shows in its own word order, its marks and its `Run`s
/// kept; one that lost a name shows the English sentence.
///
/// Red when a sentence ignores the shown language, or shows a
/// translation that lost a part.
#[test]
fn a_sentence_shows_its_translation_and_falls_back_to_english() {
    let mut page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let saved: NodeId = id(&page, "saved");
    let key = gogo_ui::KeyId::from_index(0);
    rt.set_locale(Some(Arc::new(Locale::build(&KEYS, &[(key, "**{$file_name}** liegt in [deinen Dokumenten](docs).")]))));
    let _ = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rt.text_of(&page, saved), Some("\u{2068}notes.md\u{2069} liegt in deinen Dokumenten."));
    let rich: RichStr<'_> = rt.rich_of(&page, saved).expect("a rich text");
    assert_eq!(words(rich)[2], ("deinen Dokumenten".to_string(), link()));
    rt.set_locale(Some(Arc::new(Locale::build(&KEYS, &[(key, "**{$file_name}** liegt hier.")]))));
    let _ = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rt.text_of(&page, saved), Some("Saved to \u{2068}notes.md\u{2069} in your docs."), "the translation lost `[…](docs)`");
}

/// A `Run`'s format written by code shows at the next frame.
///
/// Red when a sentence is built again only for new words, not for a
/// `Run` whose format changed.
#[test]
fn a_runs_new_format_shows_at_the_next_frame() {
    let mut page: Page = built(PAGE);
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let (saved, docs): (NodeId, NodeId) = (id(&page, "saved"), id(&page, "docs"));
    let _ = frame(&mut kept, &mut rt, &mut page);
    let red: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);
    rt.set_prop(docs, prop::FONT_COLOR, red);
    let _ = frame(&mut kept, &mut rt, &mut page);
    let rich: RichStr<'_> = rt.rich_of(&page, saved).expect("a rich text");
    assert_eq!(words(rich)[3], ("your docs".to_string(), TextFormat { color: Some(red), is_underlined: true, ..TextFormat::PLAIN }));
}

/// The diagnostics of `source`, by code.
fn codes(source: &str) -> Vec<String> {
    compile(source, &|_: &str| None::<String>).diags.into_iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code).collect()
}

/// Each sentence that cannot be built is a build error, with a code of
/// its own.
///
/// Red when a mistake in a sentence builds clean.
#[test]
fn a_sentence_that_cannot_be_built_is_a_build_error() {
    let label = |text: &str, children: &str| format!("$file_name = \"x\"\nView v {{ Label saved text=rich\"{text}\" {{ {children} }} }}");
    assert_eq!(codes("View v { Button b text=rich\"a **b**\" }"), ["G2025"], "a rich text on a Button");
    assert_eq!(codes("$t = rich\"a\"\nView v { Label l text=$t }"), ["G2025"], "a rich text as a page value");
    assert_eq!(codes(&label("a **b", "")), ["G2026"], "a mark with no end");
    assert_eq!(codes(&label("2 * 3", "")), ["G2026"], "a star that marks nothing");
    assert_eq!(codes(&label("[docs](docs)", "")), ["G2027"], "a part with no Run");
    assert_eq!(codes(&label("plain", "Run docs underline=true")), ["G2028"], "a Run the sentence does not name");
    assert_eq!(codes(&label("[d](docs)", "Run underline=true")), ["G2028", "G2027"], "a Run with no name");
    assert_eq!(codes("View v { Run docs underline=true }"), ["G2028"], "a Run outside a Label");
    assert_eq!(codes(&label("[d](docs)", "Run docs width=10")), ["G2002"], "a box word on a Run");
    assert_eq!(codes("View v { Label l text=\"a\", underline=true }"), ["G2002"], "a Run's word on a Label");
    assert_eq!(codes(&label("see {icon}", "")), ["G2029"], "a child in the line");
    assert_eq!(codes("$n = 3\nView v { Label l text=rich\"{$n} files\" }"), ["G2030"], "a value that holds no text");
    assert_eq!(codes("View v { Label l text=rich\"{$missing}\" }"), ["G6001"], "a value the page lacks");
    let options: CompileOptions<'_> = CompileOptions { require_keys: true, ..CompileOptions::default() };
    let keyless = compile_with("View v { Label l text=rich\"Saved **now**\" }", &|_: &str| None::<String>, options);
    assert_eq!(keyless.diags.into_iter().map(|diag| diag.code).collect::<Vec<_>>(), ["G8002"], "a sentence with no key");
}

/// A sentence in a row of a `repeat` is refused: each row would show the
/// first row's sentence.
///
/// Red when it builds.
#[test]
fn a_sentence_in_a_repeat_row_is_a_build_error() {
    assert!(codes("View v { Column c { repeat tasks by $item.id { Label l text=rich\"a **b**\"/k } } }").contains(&"G2031".to_string()));
}

/// The English sentence of a key is the sentence as written, marks and
/// all: what a translator translates.
///
/// Red when the key carries the built letters.
#[test]
fn a_sentences_key_carries_the_sentence_as_written() {
    let compiled = compile(PAGE, &|_: &str| None::<String>);
    let english: Vec<(String, String)> = compiled.keys.names.iter().cloned().zip(compiled.keys.english.iter().cloned()).collect();
    assert_eq!(english, vec![("savedTo".to_string(), KEYS[0].1.to_string())]);
}

/// The format of a `.Link` style is a `Run`'s too: a style written on a
/// `Run` gives the words its format.
///
/// Red when a style on a `Run` is lost.
#[test]
fn a_style_gives_a_run_its_format() {
    let mut page: Page = built("style Link font_color=#2060FF, underline=true\nView v { Label saved text=rich\"go to [docs](docs)\" { Run docs .Link } }");
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    let _ = frame(&mut kept, &mut rt, &mut page);
    let rich: RichStr<'_> = rt.rich_of(&page, id(&page, "saved")).expect("a rich text");
    assert_eq!(words(rich), vec![("go to ".to_string(), TextFormat::PLAIN), ("docs".to_string(), link())]);
}

/// A page value code wrote is written again into the page a hot reload
/// makes: the sentence and the plain Label keep showing it.
///
/// Red when a hot reload drops the page values code wrote.
#[test]
fn a_hot_reload_carries_a_page_value() {
    let mut old_page: Page = built(PAGE);
    let mut old: Runtime = Runtime::new(&old_page);
    let file_name: PageValue = PageValue(old_page.intern_lookup("file_name"));
    old.set_theme_text(&mut old_page, file_name, "draft.md");
    let mut new_page: Page = built(PAGE);
    let mut rt: Runtime = old.carried_to(&old_page, &mut new_page).expect("the same page");
    let mut kept: KeptFrame = KeptFrame::default();
    let _ = frame(&mut kept, &mut rt, &mut new_page);
    assert_eq!(rt.text_of(&new_page, id(&new_page, "plain")), Some("draft.md"));
    assert_eq!(rt.text_of(&new_page, id(&new_page, "saved")), Some("Saved to \u{2068}draft.md\u{2069} in your docs."));
}
