//! A rich text written by code on a Label (`Runtime::set_rich`): the
//! page keeps it, the layout measures it with its formats
//! (`TextMeasure::measure_rich`), and the draw list hands it to the
//! renderer as a command of its own (`Draw::RichText`).

use gogo_ui::draw::Draw;
use gogo_ui::layout::{RectEpx, TextMeasure};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Epx, KeptFrame, NodeId, Page, RichId, RichStr, RichText, Runtime, SizeEpx, TextFormat, Value, PropKey};

/// Measures a text as `FixedAdvance` does on one line, and a rich text
/// run by run, each in its format's own size: so a label measured as its
/// plain letters is told from one measured with its formats.
struct RunMeasure;

impl TextMeasure for RunMeasure {
    fn measure(&self, text: &str, font_size: Epx, _max_width: Option<Epx>, _font: Option<&str>) -> SizeEpx {
        SizeEpx { w: text.chars().count() as f32 * font_size * 0.5, h: font_size * 1.25 }
    }

    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, _max_width: Option<Epx>, _font: Option<&str>) -> SizeEpx {
        let mut size: SizeEpx = SizeEpx { w: Epx::ZERO, h: font_size * 1.25 };
        for (bytes, format) in rich.spans() {
            let run_size: Epx = rich.format(format).font_size.unwrap_or(font_size);
            size.w += rich.text()[bytes].chars().count() as f32 * run_size * 0.5;
            size.h = size.h.max(run_size * 1.25);
        }
        size
    }
}

const PAGE: &str = "View v { Column col halign=left, valign=top { Label words text=\"plain\", font_size=10 \n Button press text=\"Go\" } }";

fn page() -> Page {
    let compiled = gogo_ui::compile(PAGE, &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    compiled.page
}

fn id(page: &Page, name: &str) -> NodeId {
    page.find(name).unwrap_or_else(|| panic!("no node {name}"))
}

/// One frame of the host's road: the rects and the draw list.
fn frame(kept: &mut KeptFrame, rt: &mut Runtime, page: &mut Page) -> Vec<Draw> {
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(rt, page, RectEpx::new(0.0, 0.0, 400.0, 300.0), &RunMeasure, &mut draws, None);
    draws
}

fn fresh_kept(page: &Page, rt: &Runtime) -> KeptFrame {
    KeptFrame::fresh(page, gogo_ui::resolve(page, rt), RectEpx::new(0.0, 0.0, 400.0, 300.0), &RunMeasure)
}

/// The rich texts of a draw list.
fn rich_draws(draws: &[Draw]) -> Vec<RichId> {
    draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(*rich) } else { None }).collect()
}

fn saved_to(file: &str) -> RichText {
    let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push("Saved to ");
    rich.push_with(file, &bold);
    rich
}

/// A Label shows a rich text code wrote: the draw list has it as a
/// rich command, its plain text is gone from the list, and code reads
/// its letters back.
///
/// Red when the draw walk reads only a plain text: the label draws
/// nothing.
#[test]
fn a_label_shows_the_rich_text_code_wrote() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    let mut kept: KeptFrame = fresh_kept(&page, &rt);
    let rich: RichText = saved_to("notes.md");
    rt.set_rich(&mut page, words, rich.as_rich_str());
    let draws: Vec<Draw> = frame(&mut kept, &mut rt, &mut page);
    let shown: Vec<RichId> = rich_draws(&draws);
    assert_eq!(shown.len(), 1, "{draws:#?}");
    assert_eq!(page.rich(shown[0]), rich.as_rich_str());
    assert!(!draws.iter().any(|draw| matches!(draw, Draw::Text { text, .. } if page.str(*text) == "plain")), "the plain text is not drawn");
    assert_eq!(rt.text_of(&page, words), Some("Saved to notes.md"));
    assert_eq!(rt.rich_of(&page, words), Some(rich.as_rich_str()));
}

/// The layout measures a rich label with its formats: a run in a bigger
/// size makes the label wider than its letters in the label's size.
///
/// Red when the layout measures the plain letters: the label is cut to
/// the width of its small letters.
#[test]
fn a_rich_label_is_measured_with_its_formats() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    let mut kept: KeptFrame = fresh_kept(&page, &rt);
    let mut rich: RichText = RichText::new();
    rich.push("ab");
    rich.push_with("cd", &TextFormat { font_size: Some(Epx(30.0)), ..TextFormat::PLAIN });
    rt.set_rich(&mut page, words, rich.as_rich_str());
    let _ = frame(&mut kept, &mut rt, &mut page);
    let rect: RectEpx = kept.frame().rects()[words.index()];
    // 2 letters at 10 and 2 at 30, half a size each.
    assert_eq!((rect.w, rect.h), (Epx(40.0), Epx(37.5)), "{rect:?}");
}

/// A rich text written again keeps the node's one rich text in the page:
/// later writes copy into it, and the retained layout measures the new
/// letters.
///
/// Red when a write adds a rich text each time (a reply that grows word
/// by word fills the page), or when the retained layout does not learn
/// of a write in place (the label keeps its old width).
#[test]
fn a_rich_text_written_again_is_written_in_place_and_laid_out_again() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    let mut kept: KeptFrame = fresh_kept(&page, &rt);
    rt.set_rich(&mut page, words, saved_to("a.md").as_rich_str());
    let _ = frame(&mut kept, &mut rt, &mut page);
    let short: Epx = kept.frame().rects()[words.index()].w;
    rt.set_rich(&mut page, words, saved_to("a much longer name.md").as_rich_str());
    let draws: Vec<Draw> = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(page.rich_texts.len(), 1, "one rich text for the node");
    assert_eq!(page.rich(rich_draws(&draws)[0]).text(), "Saved to a much longer name.md");
    let long: Epx = kept.frame().rects()[words.index()].w;
    assert_eq!(long - short, Epx(17.0 * 5.0), "17 letters more at 10 epx");
}

/// `set_text` after `set_rich` shows the plain text, and the same rich
/// text written again after it shows the rich text again.
///
/// Red when a write of the rich text the node already owns is taken for
/// no change: the label keeps showing the plain text.
#[test]
fn the_last_write_of_text_or_rich_text_shows() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    let mut kept: KeptFrame = fresh_kept(&page, &rt);
    let rich: RichText = saved_to("notes.md");
    rt.set_rich(&mut page, words, rich.as_rich_str());
    rt.set_text(&mut page, words, "plain again");
    let draws: Vec<Draw> = frame(&mut kept, &mut rt, &mut page);
    assert!(rich_draws(&draws).is_empty());
    assert_eq!(rt.rich_of(&page, words), None);
    rt.set_rich(&mut page, words, rich.as_rich_str());
    let draws: Vec<Draw> = frame(&mut kept, &mut rt, &mut page);
    assert_eq!(rich_draws(&draws).len(), 1, "the rich text shows again");
}

/// `append_rich` adds words to the last run, in its format, and starts a
/// rich text on a Label that has none.
///
/// Red when the words take another format than the run they follow.
#[test]
fn append_rich_grows_the_last_run() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    rt.append_rich(&mut page, words, "Thinking");
    rt.set_rich(&mut page, words, saved_to("notes").as_rich_str());
    rt.append_rich(&mut page, words, ".md");
    let rich: RichStr<'_> = rt.rich_of(&page, words).expect("a rich text");
    assert_eq!(rich.text(), "Saved to notes.md");
    assert_eq!(rich.runs().last().map(|run| run.len), Some(8), "notes.md in one bold run");
    assert_eq!(page.rich_texts.len(), 1, "the started one is the node's own");
}

/// A rich text is a Label's alone: a write on another kind stops the
/// program at the write, not at a draw that shows nothing.
#[test]
#[should_panic(expected = "`set_rich` shows a rich text on a Label")]
fn set_rich_on_a_button_stops_the_program() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let press: NodeId = id(&page, "press");
    rt.set_rich(&mut page, press, saved_to("x").as_rich_str());
}

/// A rich text is no value of another property.
#[test]
#[should_panic(expected = "takes no rich text")]
fn a_rich_text_is_no_value_of_another_property() {
    let mut page: Page = page();
    let mut rt: Runtime = Runtime::new(&page);
    let words: NodeId = id(&page, "words");
    rt.set_rich(&mut page, words, saved_to("x").as_rich_str());
    // The node's own rich text, the page's first.
    rt.set_prop_raw(words, PropKey::Font, Value::VRich(RichId::new(0)));
}

/// A hot reload carries a rich text code wrote into the new page.
///
/// Red when the carry skips it: the label shows its file's text after a
/// save of the page.
#[test]
fn a_hot_reload_carries_a_rich_text() {
    let mut old_page: Page = page();
    let mut old: Runtime = Runtime::new(&old_page);
    let words: NodeId = id(&old_page, "words");
    let rich: RichText = saved_to("notes.md");
    old.set_rich(&mut old_page, words, rich.as_rich_str());
    let mut new_page: Page = page();
    let rt: Runtime = old.carried_to(&old_page, &mut new_page).expect("the same page");
    assert_eq!(rt.rich_of(&new_page, words), Some(rich.as_rich_str()));
    let draws: Vec<Draw> = gogo_ui::draw(&new_page, fresh_kept(&new_page, &rt).frame());
    assert_eq!(rich_draws(&draws).len(), 1);
}

/// A format's color is faded by the label's alpha, and a format with none
/// takes the label's color.
#[test]
fn a_formats_color_fades_with_its_label() {
    let label: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 128]);
    let red: TextFormat = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), background: Some(Color_Straight_Srgb_4xU8_RGBA([0, 0, 255, 128])), ..TextFormat::PLAIN };
    assert_eq!(red.color_in(label), Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 128]));
    assert_eq!(red.background_in(label), Some(Color_Straight_Srgb_4xU8_RGBA([0, 0, 255, 64])));
    assert_eq!(TextFormat::PLAIN.color_in(label), label);
    assert_eq!(TextFormat::PLAIN.background_in(label), None);
}
