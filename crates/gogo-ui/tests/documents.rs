//! A Document: a long text code writes, laid out a few blocks at a time
//! and scrolled by itself (docs/todo-richtext.md, RT7).
#![cfg(feature = "markdown")]

use std::cell::Cell;

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::page::Action;
use gogo_ui::rich::{FormatId, LinkId, RichStr};
use gogo_ui::runtime::Runtime;
use gogo_ui::page::{Color_Straight_Srgb_4xU8_RGBA, RichId};
use gogo_ui::{Buttons, CodeColors, CodeWord, Draw, Epx, EventKind, EventList, Input, KeptFrame, Key, Mods, NodeId, Page, Phase, PointEpx, SizeEpx, SourceByte, Syntax, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A Document 300 epx tall in 15 epx text, its headings 1 in 40 epx, with
/// a title above its text.
const PAGE: &str = r#"
text_theme Big {
    h1 font_size=40
}
View v {
    Column col valign=top {
        Document doc height=300, text_theme=Big, on:run_activate=opened {
            Label title text="Title", height=40
        }
    }
}
"#;

/// `FixedAdvance` with every text `TALLER` taller, counting the rich
/// texts it lays out.
///
/// Taller so a Document's guess (half an em a letter, 1.25 ems a line,
/// which `FixedAdvance` meets for a paragraph) is wrong by as much for
/// every block it lays out: a test then sees the guesses corrected.
struct Counting {
    rich_measures: Cell<u32>,
    /// The times a selection's rectangles were asked for.
    range_asks: Cell<u32>,
}

const TALLER: Epx = Epx(7.0);

impl TextMeasure for Counting {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let size: SizeEpx = FixedAdvance.measure(text, font_size, max_width, font);
        SizeEpx { h: size.h + TALLER, ..size }
    }
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        self.rich_measures.set(self.rich_measures.get() + 1);
        let size: SizeEpx = FixedAdvance.measure_rich(rich, font_size, max_width, font);
        SizeEpx { h: size.h + TALLER, ..size }
    }
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        FixedAdvance.rich_places(shown, places);
    }
    fn rich_index_at(&self, shown: ShownRich<'_>, at: PointEpx) -> usize {
        FixedAdvance.rich_index_at(shown, at)
    }
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        FixedAdvance.rich_word_at(shown, at)
    }
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        self.range_asks.set(self.range_asks.get() + 1);
        FixedAdvance.rich_range_rects(shown, ranges, rects);
    }
}

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    text: Counting,
    now: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), text: Counting { rich_measures: Cell::new(0), range_asks: Cell::new(0) }, now: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.frame_after(0.0);
    }

    /// A frame `dt` seconds after the one before: a glide steps on.
    fn frame_after(&mut self, dt: f32) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt);
        self.rt.tick(&mut self.page, dt);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &self.text, &mut self.draws, None);
    }

    /// The page's file is saved as `src`, and the page shows it.
    fn save(&mut self, src: &str) {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        gogo_ui::reload::swap(&mut self.page, &mut self.rt, c.page).expect("the same nodes");
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// The rich texts drawn, each with its rectangle.
    fn texts(&self) -> Vec<(String, RectEpx)> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::RichText { rect, rich, .. } => Some((self.page.rich(*rich).text().to_string(), *rect)),
                _ => None,
            })
            .collect()
    }

    /// The format of the first words of the drawn text `words`.
    fn first_format(&self, words: &str) -> gogo_ui::rich::TextFormat {
        let texts = self.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(self.page.rich(*rich)) } else { None });
        let rich = texts.filter(|rich| rich.text() == words).last().unwrap_or_else(|| panic!("`{words}` shows"));
        rich.format(rich.runs()[0].format).clone()
    }

    /// Where the drawn block whose words start with `start` sits.
    fn rect_of(&self, start: &str) -> Option<RectEpx> {
        self.texts().into_iter().find(|(text, _)| text.starts_with(start)).map(|(_, rect)| rect)
    }

    /// Lays out the next frames with the counter at 0, and returns how many
    /// rich texts they laid out.
    fn measured(&mut self, frames: u32) -> u32 {
        self.text.rich_measures.set(0);
        for _ in 0..frames {
            self.frame();
        }
        self.text.rich_measures.get()
    }

    fn scroll_to(&mut self, y: f32) {
        let doc: NodeId = self.id("doc");
        self.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(y) });
    }

    fn touch(&mut self, touch: Touch) -> EventList {
        self.now += 1.0;
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { t: self.now, ..touch });
        self.frame();
        events
    }

    /// The mouse's left button, `after` seconds after the sample before,
    /// with `mods` held; a frame after it.
    fn mouse(&mut self, phase: Phase, at: PointEpx, after: f64, mods: Mods) {
        self.now += after;
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { mods, ..Touch::mouse(phase, at, self.now, Buttons::PRIMARY) });
        self.frame();
    }

    /// A click: the mouse's button down and up at `at`, `after` seconds
    /// after the click before.
    fn click(&mut self, at: PointEpx, after: f64, mods: Mods) {
        self.mouse(Phase::Down, at, after, mods);
        self.mouse(Phase::Up, at, 0.01, mods);
    }

    /// Where letter `letter` of the shown block whose words start with
    /// `start` sits: its left half, on its first line. `FixedAdvance`
    /// gives each letter 8.25 epx in 15 epx text.
    fn letter(&self, start: &str, letter: usize) -> PointEpx {
        let words: RectEpx = self.rect_of(start).unwrap_or_else(|| panic!("`{start}` shows"));
        PointEpx { x: words.x + Epx(8.25 * letter as f32 + 2.0), y: words.y + Epx(5.0) }
    }

    /// The text code wrote between the Document's selection's places.
    fn selected(&self) -> Option<String> {
        self.rt.selected_source(self.id("doc")).map(str::to_string)
    }

    /// The highlights drawn under selected words: the quads in the
    /// default selection color, the text's color at a quarter.
    fn highlights(&self) -> Vec<RectEpx> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Quad { rect, color, .. } if color.0[3] > 0 && color.0[3] < 128 => Some(*rect),
                _ => None,
            })
            .collect()
    }

    /// The selection's handles drawn.
    fn handles(&self) -> Vec<RectEpx> {
        self.draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Circle { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect()
    }
}

/// A Markdown text of `count` paragraphs, each two lines long in the
/// Document's width: "Paragraph 0 …", "Paragraph 1 …".
fn paragraphs(count: u32) -> String {
    let mut text: String = String::new();
    for index in 0..count {
        text.push_str(&format!("Paragraph {index} of a long text, with words enough to wrap onto a second line here.\n\n"));
    }
    text
}

/// A Document of 10,000 paragraphs lays out the paragraphs near its view
/// at its first frame, not all of them, and draws the ones in view: the
/// first under its title.
///
/// Red when the Document lays its whole text out, or draws blocks out of
/// its view.
#[test]
fn a_long_document_lays_out_only_the_blocks_near_its_view() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(10_000));
    let measured: u32 = fx.measured(1);
    assert!((5..60).contains(&measured), "the paragraphs near a 300 epx view: {measured}");
    let shown: Vec<(String, RectEpx)> = fx.texts().into_iter().filter(|(text, _)| text.starts_with("Paragraph")).collect();
    assert!((3..12).contains(&shown.len()), "the paragraphs in view: {}", shown.len());
    let title: RectEpx = fx.kept.rects()[fx.id("title").index()];
    let first: RectEpx = fx.rect_of("Paragraph 0 ").expect("the first paragraph shows");
    assert!(first.y >= title.y + title.h, "under the title: {first:?} {title:?}");
    // A frame with nothing new lays nothing out.
    assert_eq!(fx.measured(1), 0);
}

/// Scrolled to its end, a Document lays out and draws its last
/// paragraphs, and lays out no more than a view of them.
///
/// Red when the end is not reached, or the blocks between are laid out
/// on the way.
#[test]
fn a_document_scrolled_to_its_end_shows_its_last_block() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(10_000));
    fx.frame();
    fx.scroll_to(1.0e9);
    // The input clamps the offset to the end, then frames settle the
    // guesses near the end.
    let measured: u32 = fx.measured(4);
    assert!(measured < 120, "a view near the end, not the text: {measured}");
    assert!(fx.rect_of("Paragraph 9999 ").is_some(), "the last paragraph shows: {:?}", fx.texts().iter().map(|(text, _)| &text[..16.min(text.len())]).collect::<Vec<_>>());
    let view: RectEpx = fx.kept.rects()[doc.index()];
    let last: RectEpx = fx.rect_of("Paragraph 9999 ").unwrap();
    assert!(last.y + last.h <= view.y + view.h + Epx(0.5), "its bottom in the view: {last:?} {view:?}");
}

/// Scrolled up into paragraphs whose heights were only guessed, the
/// paragraph the reader looks at moves down by the scroll alone: a guess
/// corrected above it moves nothing on screen.
///
/// Red when a corrected guess above the view moves what shows in it.
#[test]
fn a_document_keeps_what_shows_still_when_a_guess_above_is_corrected() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(10_000));
    fx.frame();
    fx.scroll_to(200_000.0);
    fx.frame();
    fx.frame();
    let (shown, before): (String, RectEpx) = fx.texts().into_iter().find(|(text, _)| text.starts_with("Paragraph")).expect("a paragraph in view");
    let start: String = shown.split(" of").next().unwrap().to_string() + " ";
    // Up by 200 epx, into paragraphs only guessed.
    let offset: Epx = fx.rt.scroll_of(doc).y;
    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: offset - Epx(200.0) });
    let measured: u32 = fx.measured(1);
    assert!(measured > 0, "the paragraphs above were laid out");
    let after: RectEpx = fx.rect_of(&start).expect("the same paragraph still shows");
    assert!((after.y - before.y - Epx(200.0)).0.abs() < 0.01, "moved down by the scroll alone: {before:?} → {after:?}");
}

/// A finger that drags a Document up into paragraphs whose heights were
/// only guessed keeps the words under it: each move moves them by the
/// finger's move, whatever the guesses corrected above.
///
/// Red when a drag pulls the view back by a correction the Document
/// made, or loses it.
#[test]
fn a_drag_keeps_the_words_under_the_finger_while_guesses_are_corrected() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(10_000));
    fx.frame();
    fx.scroll_to(200_000.0);
    fx.frame();
    fx.frame();
    let (shown, _) = fx.texts().into_iter().find(|(text, _)| text.starts_with("Paragraph")).expect("a paragraph in view");
    let start: String = shown.split(" of").next().unwrap().to_string() + " ";
    let view: RectEpx = fx.kept.rects()[doc.index()];
    let at = |y: f32| PointEpx { x: view.x + Epx(100.0), y: view.y + Epx(y) };
    fx.touch(Touch { phase: Phase::Down, at: at(60.0), id: 1, ..Touch::PLAIN });
    // Past the dead zone: the drag has started.
    fx.touch(Touch { phase: Phase::Move, at: at(90.0), id: 1, ..Touch::PLAIN });
    let mut was: RectEpx = fx.rect_of(&start).expect("the paragraph shows");
    let mut corrected: u32 = 0;
    for step in 1..=6 {
        let before: u32 = fx.text.rich_measures.get();
        fx.touch(Touch { phase: Phase::Move, at: at(90.0 + 30.0 * step as f32), id: 1, ..Touch::PLAIN });
        corrected += u32::from(fx.text.rich_measures.get() > before);
        let now: RectEpx = fx.rect_of(&start).expect("the paragraph still shows");
        assert!((now.y - was.y - Epx(30.0)).0.abs() < 0.01, "move {step}: down by the finger's 30 epx: {was:?} → {now:?}");
        was = now;
    }
    assert!(corrected > 0, "the drag laid out paragraphs above the view");
    fx.touch(Touch { phase: Phase::Up, at: at(270.0), id: 1, ..Touch::PLAIN });
}

/// A quick swipe that sets a Document gliding up into paragraphs whose
/// heights were only guessed glides on while the guesses are corrected.
///
/// Red when a correction the Document makes stops the glide, as an offset
/// code writes does.
#[test]
fn a_glide_goes_on_while_guesses_are_corrected() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(10_000));
    fx.frame();
    fx.scroll_to(200_000.0);
    fx.frame();
    fx.frame();
    let view: RectEpx = fx.kept.rects()[doc.index()];
    let at = |y: f32| PointEpx { x: view.x + Epx(100.0), y: view.y + Epx(y) };
    let mut t: f64 = 100.0;
    let mut swipe = |fx: &mut Fx, phase: Phase, y: f32| {
        t += 0.016;
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at: at(y), id: 1, t, ..Touch::PLAIN });
        fx.frame_after(0.016);
    };
    swipe(&mut fx, Phase::Down, 40.0);
    for step in 1..=5 {
        swipe(&mut fx, Phase::Move, 40.0 + 40.0 * step as f32);
    }
    swipe(&mut fx, Phase::Up, 240.0);
    let (mut moves, mut corrections): (u32, u32) = (0, 0);
    let mut last: Epx = fx.rt.scroll_of(doc).y;
    for _ in 0..30 {
        let before: u32 = fx.text.rich_measures.get();
        fx.frame_after(0.016);
        corrections += u32::from(fx.text.rich_measures.get() > before);
        let now: Epx = fx.rt.scroll_of(doc).y;
        moves += u32::from(now < last - Epx(0.5));
        last = now;
    }
    assert!(corrections > 0, "the glide laid out paragraphs above the view");
    assert!(moves >= 25, "glides on: {moves} frames of 30 moved");
}

/// A Document draws from a few of the page's rich texts however far it
/// scrolls and however often its text is written: a block that leaves
/// the view gives its rich text back.
///
/// Red when each block that comes into view, or each read, takes a new
/// rich text of the page's.
#[test]
fn a_document_keeps_few_rich_texts_however_far_it_scrolls() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(2_000));
    fx.frame();
    let first: usize = fx.page.rich_texts.len();
    for step in 1..=40 {
        fx.scroll_to(step as f32 * 1_000.0);
        fx.frame();
    }
    for round in 0..20 {
        fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(2_000 + round));
        fx.frame();
    }
    assert!(fx.page.rich_texts.len() <= first + 12, "{first} rich texts at the first frame, {} after", fx.page.rich_texts.len());
}

/// A press on a link of a Document's Markdown sends its id to the
/// Document's `on:run_activate=` handler, and the link's address is read
/// from the Document; after a scroll the link is pressed where it shows.
///
/// Red when a Document's link takes no press, or its press stays where
/// the link was before the scroll.
#[test]
fn a_link_in_a_document_is_pressed_where_it_shows() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &("Read [why](https://example.com/why) now.\n\n".to_string() + &paragraphs(20)));
    fx.frame();
    let words: RectEpx = fx.rect_of("Read why").expect("the paragraph shows");
    // "Read " is 5 letters of 8.25 epx: "why" starts at 41.25.
    let at = |words: RectEpx| PointEpx { x: words.x + Epx(45.0), y: words.y + Epx(5.0) };
    let mut events: EventList = fx.touch(Touch { phase: Phase::Down, at: at(words), id: 1, ..Touch::PLAIN });
    events.extend(fx.touch(Touch { phase: Phase::Up, at: at(words), id: 1, ..Touch::PLAIN }));
    let presses: Vec<(LinkId, Option<String>)> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::RunActivate(link) => Some((link, if let Some(Action::Named(id)) = event.action { Some(fx.page.str(id).to_string()) } else { None })),
            _ => None,
        })
        .collect();
    assert_eq!(presses, vec![(LinkId(0), Some("opened".to_string()))]);
    assert_eq!(fx.rt.link_url(&fx.page, doc, LinkId(0)), Some("https://example.com/why"));
    // Scrolled by 20 epx, the link is pressed where it shows now.
    fx.scroll_to(20.0);
    fx.frame();
    let moved: RectEpx = fx.rect_of("Read why").expect("still shows");
    assert_eq!(moved.y, words.y - Epx(20.0));
    let mut events: EventList = fx.touch(Touch { phase: Phase::Down, at: at(moved), id: 2, ..Touch::PLAIN });
    events.extend(fx.touch(Touch { phase: Phase::Up, at: at(moved), id: 2, ..Touch::PLAIN }));
    assert!(events.iter().any(|event| event.kind == EventKind::RunActivate(LinkId(0))), "pressed where it shows");
}

/// Plain text on a Document (`set_text`) shows a block a line, each
/// line right under the one before.
///
/// Red when plain text is read as Markdown, or lines get room between
/// them.
#[test]
fn plain_text_on_a_document_shows_a_line_a_block() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "one *star*\ntwo\n\nfour");
    fx.frame();
    let one: RectEpx = fx.rect_of("one *star*").expect("the star stays a letter");
    let two: RectEpx = fx.rect_of("two").expect("line two");
    let four: RectEpx = fx.rect_of("four").expect("line four");
    assert_eq!(two.y, one.y + one.h, "no room between lines");
    assert_eq!(four.y, two.y + two.h * 2.0, "an empty line is one line tall");
}

/// A Document with `line_numbers=true` shows each line of its plain text
/// with its number at its left, on the line's row, in a margin as wide as
/// the largest number; the words move right by it. A drag over words
/// still selects the words under the mouse, and the highlight lies under
/// them. A Markdown text shows no numbers.
///
/// Red when a line has no number or another line's, a number lies over
/// the words, the margin does not grow with the digits, a press lands a
/// margin away from the words under it, or Markdown is numbered.
#[test]
fn a_plain_texts_lines_show_their_numbers() {
    let mut fx: Fx = Fx::new(&PAGE.replace("Document doc height=300,", "Document doc height=300, line_numbers=true,"));
    let doc: NodeId = fx.id("doc");
    let lines = |count: u32| (1..=count).map(|line| format!("line {line}")).collect::<Vec<String>>().join("\n");
    fx.rt.set_text(&mut fx.page, doc, &lines(9));
    fx.frame();
    let nine_x: Epx = fx.rect_of("line 1").expect("line 1").x;
    fx.rt.set_text(&mut fx.page, doc, &lines(10));
    fx.frame();
    let texts: Vec<(String, RectEpx)> = fx.texts();
    let number = |of: &str| texts.iter().find(|(text, _)| text == of).map(|(_, rect)| *rect).unwrap_or_else(|| panic!("the number {of} shows"));
    let (one, ten): (RectEpx, RectEpx) = (fx.rect_of("line 1").expect("line 1"), fx.rect_of("line 10").expect("line 10"));
    assert!(number("1").right() <= one.x && number("1").y == one.y, "1 left of its line, on its row: {:?} {one:?}", number("1"));
    assert!(number("10").right() <= ten.x && number("10").y == ten.y, "10 on line 10's row");
    // 8.25 epx a digit in 15 epx text: one more digit, the words that much
    // further right.
    assert_eq!(one.x - nine_x, Epx(8.25), "the margin grows by a digit");
    fx.mouse(Phase::Down, fx.letter("line 3", 0), 1.0, Mods::NONE);
    fx.mouse(Phase::Move, fx.letter("line 3", 4), 0.05, Mods::NONE);
    fx.mouse(Phase::Up, fx.letter("line 3", 4), 0.05, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("line"), "the words under the mouse");
    let three: RectEpx = fx.rect_of("line 3").expect("line 3");
    assert!(fx.highlights().iter().all(|rect| rect.x >= three.x), "the highlight under the words: {:?} {three:?}", fx.highlights());
    // Code turns them off: the words move back in the same frame.
    fx.rt.set_prop(doc, gogo_ui::prop::LINE_NUMBERS, false);
    fx.frame();
    assert!(fx.rect_of("line 1").expect("line 1").x + Epx(20.0) < nine_x && !fx.texts().iter().any(|(text, _)| text == "1"), "no numbers, no margin");
    fx.rt.set_prop(doc, gogo_ui::prop::LINE_NUMBERS, true);
    fx.rt.set_markdown(&mut fx.page, doc, "# Title\n\nWords.");
    fx.frame();
    assert!(!fx.texts().iter().any(|(text, _)| text == "1" || text == "2"), "no numbers on Markdown: {:?}", fx.texts());
    assert!(fx.rect_of("Words.").expect("the words").x + Epx(20.0) < nine_x, "no margin for numbers on Markdown");
}

/// Code read as gogo (`TextReader::read_code`) shows each word in its
/// color, on the lines a plain read gives, with the same letters. Its
/// colors follow the text's color: text turned dark reads the text again
/// in a light page's colors.
///
/// Red when a word shows in the text's own color, a line's letters
/// change, or a text whose color turned keeps the colors it was read in.
#[test]
fn gogo_code_shows_its_words_in_their_colors() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let read = fx.rt.text_reader(&fx.page, doc).read_code("Button copy text=\"Copy\"\n// a tool".to_string(), Syntax::Gogo);
    fx.rt.set_read_text(&mut fx.page, doc, read);
    fx.frame();
    let colors = |fx: &Fx, start: &str| -> Vec<(String, Option<[u8; 4]>)> {
        let rich: RichId = fx.draws.iter().find_map(|draw| match draw {
            Draw::RichText { rich, .. } if fx.page.rich(*rich).text().starts_with(start) => Some(*rich),
            _ => None,
        }).unwrap_or_else(|| panic!("`{start}` shows"));
        let shown: RichStr<'_> = fx.page.rich(rich);
        shown.spans().map(|(range, format)| (shown.text()[range].to_string(), shown.format(format).color.map(|color| color.0))).collect()
    };
    // gogo's text color is light: a dark page's colors.
    let dark_page = |word: CodeWord| CodeColors::new(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF)).of(word).color.map(|color| color.0);
    let light_page_kind: Option<[u8; 4]> = CodeColors::new(Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020)).of(CodeWord::Kind).color.map(|color| color.0);
    assert_eq!(colors(&fx, "Button"), [("Button".to_string(), dark_page(CodeWord::Kind)), (" ".to_string(), None), ("copy".to_string(), dark_page(CodeWord::Name)), (" ".to_string(), None), ("text".to_string(), dark_page(CodeWord::Property)), ("=".to_string(), dark_page(CodeWord::Symbol)), ("\"Copy\"".to_string(), dark_page(CodeWord::Quoted))]);
    assert_eq!(colors(&fx, "// a tool"), [("// a tool".to_string(), dark_page(CodeWord::Comment))]);
    fx.rt.set_prop(doc, gogo_ui::prop::FONT_COLOR, Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
    fx.frame();
    assert_eq!(colors(&fx, "Button")[0], ("Button".to_string(), light_page_kind), "dark text: a light page's colors");
    // A text read in the colors before the text turned light again is
    // read again in the colors it shows in.
    let read = fx.rt.text_reader(&fx.page, doc).read_code("Label late\n".to_string(), Syntax::Gogo);
    fx.rt.set_prop(doc, gogo_ui::prop::FONT_COLOR, Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF));
    fx.frame();
    fx.rt.set_read_text(&mut fx.page, doc, read);
    fx.frame();
    assert_eq!(colors(&fx, "Label")[0], ("Label".to_string(), dark_page(CodeWord::Kind)), "a read in old colors is read again");
}

/// `source_of` gives the text code wrote on a Document as written, marks
/// and all, with what `append_markdown` added; and a Label's Markdown until
/// a `set_text` replaces it.
///
/// Red when a Document's text cannot be read back, or a Label's replaced
/// Markdown still reads.
#[test]
fn source_of_gives_the_text_code_wrote() {
    let mut fx: Fx = Fx::new(PAGE);
    let (doc, title): (NodeId, NodeId) = (fx.id("doc"), fx.id("title"));
    assert_eq!((fx.rt.source_of(doc), fx.rt.source_of(title)), (None, None), "nothing written yet");
    fx.rt.set_markdown(&mut fx.page, doc, "# Notes\n\nSee **this**.");
    fx.rt.append_markdown(&mut fx.page, doc, " And more.");
    assert_eq!(fx.rt.source_of(doc), Some("# Notes\n\nSee **this**. And more."));
    fx.rt.set_text(&mut fx.page, doc, "a log *line*");
    assert_eq!(fx.rt.source_of(doc), Some("a log *line*"));
    fx.rt.set_markdown(&mut fx.page, title, "**Title**");
    fx.frame();
    assert_eq!(fx.rt.source_of(title), Some("**Title**"));
    fx.rt.set_text(&mut fx.page, title, "Title");
    assert_eq!(fx.rt.source_of(title), None, "the Markdown is dropped");
}

/// Markdown added to a Document's end lays out the block it changed, not
/// the blocks before it.
///
/// Red when a reply that grows lays its whole text out again.
#[test]
fn a_reply_that_grows_lays_out_its_last_block_again() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "First paragraph.\n\nSecond paragraph.\n\nThe last one");
    fx.frame();
    fx.rt.append_markdown(&mut fx.page, doc, " grows");
    assert_eq!(fx.measured(1), 1, "the last paragraph alone");
    assert!(fx.rect_of("The last one grows").is_some());
}

/// A reply that grows while the Document is scrolled to its end keeps
/// its newest words in view; one that still fits its view keeps its start
/// in view.
///
/// Red when the words a reply adds go on below the view of a reader at
/// its end, or a short reply scrolls its start away.
#[test]
fn a_reply_that_grows_at_the_end_keeps_its_end_in_view() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "Short.");
    fx.frame();
    fx.rt.append_markdown(&mut fx.page, doc, &("\n\n".to_string() + &paragraphs(30)));
    fx.frame();
    assert!(fx.rect_of("Short.").is_some(), "a reply that fit its view keeps its start in view");
    fx.scroll_to(1.0e9);
    fx.frame();
    fx.frame();
    fx.rt.append_markdown(&mut fx.page, doc, "The newest words.");
    fx.frame();
    let view: RectEpx = fx.kept.rects()[doc.index()];
    let newest: RectEpx = fx.rect_of("The newest words.").expect("the newest words show");
    assert!(newest.y + newest.h <= view.y + view.h + Epx(0.5), "in the view: {newest:?} {view:?}");
}

/// A Document with `scroll_past_end=true` scrolls on until its last line, or
/// the last block of a Markdown text, is at the top of the view; without the
/// word, until it is at the bottom. A short text scrolls on too.
///
/// Red when the text stops with its last words at the bottom, or scrolls
/// away whole.
#[test]
fn a_document_scrolls_past_its_end_when_its_file_says_so() {
    let lines: String = (0..60).map(|line| format!("line {line}\n")).collect::<String>().trim_end().to_string();
    let shown_at = |more: &str, is_markdown: bool, text: &str, last: &str| -> (Epx, Epx) {
        let mut fx: Fx = Fx::new(&format!("View v {{ Column col valign=top {{ Document doc height=300, font_size=20{more} }} }}"));
        let doc: NodeId = fx.id("doc");
        if is_markdown { fx.rt.set_markdown(&mut fx.page, doc, text) } else { fx.rt.set_text(&mut fx.page, doc, text) }
        fx.frame();
        fx.scroll_to(1.0e6);
        for _ in 0..4 {
            fx.frame();
        }
        let rect: RectEpx = fx.rect_of(last).expect("the last words show");
        (rect.y, rect.bottom())
    };
    let past: &str = ", scroll_past_end=true";
    assert_eq!(shown_at("", false, &lines, "line 59").1, Epx(300.0), "at the bottom");
    assert_eq!(shown_at(past, false, &lines, "line 59").0, Epx::ZERO, "at the top");
    assert_eq!(shown_at("", true, &paragraphs(60), "Paragraph 59 ").1, Epx(300.0));
    assert_eq!(shown_at(past, true, &paragraphs(60), "Paragraph 59 ").0, Epx::ZERO);
    assert_eq!(shown_at("", false, "one\ntwo\nthree", "three").0, Epx(64.0), "a short text stays");
    assert_eq!(shown_at(past, false, "one\ntwo\nthree", "three").0, Epx::ZERO, "a short text too");
    assert_eq!(shown_at(past, false, "one", "one").0, Epx::ZERO, "one line has nowhere to go");
}

/// A text that another program writes while the reader is past its end: what
/// is added shows in the empty room, and nothing moves until it is full; then
/// the newest words stay in view. A text that got shorter than where it was
/// scrolled to shows its end.
///
/// Red when an added line moves what the reader looks at, when the words added
/// later are under the view, or when a file made short shows nothing.
#[test]
fn a_text_changes_while_its_reader_is_past_its_end() {
    for past in [", scroll_past_end=true", ""] {
        let mut fx: Fx = Fx::new(&format!("View v {{ Column col valign=top {{ Document doc height=320, font_size=20{past} }} }}"));
        let doc: NodeId = fx.id("doc");
        // 32 a line (`TALLER`): ten show.
        let text = |lines: usize| -> String { (0..lines).map(|line| format!("line {line}.\n")).collect::<String>().trim_end().to_string() };
        let write = |fx: &mut Fx, lines: usize| {
            fx.rt.set_text(&mut fx.page, doc, &text(lines));
            fx.frame();
            fx.frame();
        };
        write(&mut fx, 60);
        if !past.is_empty() {
            // To its end, then four lines back.
            for lines_back in [None, Some(4.0)] {
                fx.scroll_to(lines_back.map_or(1.0e6, |lines: f32| fx.rt.scroll_of(doc).y.0 - lines * 32.0));
                for _ in 0..4 {
                    fx.frame();
                }
            }
            assert_eq!(fx.rect_of("line 55.").map(|rect| rect.y), Some(Epx::ZERO));
            write(&mut fx, 64);
            assert_eq!((fx.rect_of("line 55.").map(|rect| rect.y), fx.rect_of("line 63.").map(|rect| rect.y)), (Some(Epx::ZERO), Some(Epx(8.0 * 32.0))), "in the empty room");
            write(&mut fx, 80);
            assert_eq!(fx.rect_of("line 79.").map(|rect| rect.bottom()), Some(Epx(320.0)), "the newest words");
        }
        fx.scroll_to(40.0 * 32.0);
        fx.frame();
        fx.frame();
        write(&mut fx, 20);
        let last: RectEpx = fx.rect_of("line 19.").unwrap_or_else(|| panic!("its end shows: {:?}", fx.texts()));
        assert!(if past.is_empty() { last.bottom() == Epx(320.0) } else { last.y == Epx::ZERO }, "{past}: {last:?}");
    }
}

/// A Document's text theme gives its headings their format.
///
/// Red when a Document's part takes gogo's format over its text theme's.
#[test]
fn a_documents_text_theme_formats_its_headings() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "# Big\n\nWords.");
    fx.frame();
    let heading: RichStr<'_> = fx
        .draws
        .iter()
        .find_map(|draw| match draw {
            Draw::RichText { rich, .. } if fx.page.rich(*rich).text() == "Big" => Some(fx.page.rich(*rich)),
            _ => None,
        })
        .expect("the heading shows");
    assert_eq!(heading.format(heading.runs()[0].format).font_size, Some(Epx(40.0)));
}

/// The codes `src` builds with.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.code.starts_with('G')).map(|diag| diag.code.to_string()).collect()
}

/// A Document takes statics, a text theme, a text and `on:run_activate=`; it
/// refuses a `Run` (G2028: its parts' looks are its text theme's),
/// `on:hover=` (G0072: it scrolls under the mouse, as a Scroll does) and
/// `clip_text=` (G2002: it folds or scrolls); it warns when its text has no
/// room (G9015).
///
/// Red when a Document refuses what it takes, or builds what it refuses.
#[test]
fn a_document_builds_with_its_words_and_refuses_the_rest() {
    assert_eq!(codes("text_theme T { h2 font_size=20 }\nView v { Document d text_theme=T, on:run_activate=x { Label t text=\"Hi\" } }"), Vec::<String>::new());
    assert_eq!(codes("View v { Document d { Run note font_weight=bold } }"), vec!["G2028"]);
    assert_eq!(codes("View v { Document d { Run h2 font_size=20 } }"), vec!["G2028"]);
    // As a Scroll's: and with no `interactive=true`, a dead wire (G0073).
    assert_eq!(codes("View v { Document d on:hover=x }"), vec!["G0072", "G0073"]);
    assert_eq!(codes("View v { Document d text=\"words\" }"), Vec::<String>::new());
    assert_eq!(codes("View v { Document d clip_text=end }"), vec!["G2002"]);
    // Its text with no room: a centered stack, a Scroll, its own hug.
    assert_eq!(codes("View v { Column c valign=center { Document d } }"), vec!["G9015"]);
    assert_eq!(codes("View v { Scroll s { Document d } }"), vec!["G9015"]);
    // Its hug needs its cap, and its cap its hug (G1018).
    assert_eq!(codes("View v { Document d height=hug }"), vec!["G1018"]);
    assert_eq!(codes("View v { Document d max_height=200 }"), vec!["G1018"]);
    assert_eq!(codes("View v { Column c valign=center { Document d height=hug, max_height=200 } }"), Vec::<String>::new());
    assert_eq!(codes("View v { Column c valign=center { Document d height=300 } }"), Vec::<String>::new());
    assert_eq!(codes("View v { Document d selection_color=#3366FF55 }"), Vec::<String>::new());
}

/// A Document that hugs its words, under its cap.
const HUGGING: &str = r#"
View v {
    Column col valign=top {
        Document doc width=300, height=hug, max_height=200
        Label after text="after", height=20
    }
}
"#;

/// A Document with `height=hug, max_height=…` is as tall as its text, in
/// the frame its text changes, and the boxes under it move with it; a
/// text taller than the cap makes it as tall as the cap, and it scrolls.
/// Its lines past the cap are not measured to find its height.
///
/// Red when the Document keeps its statics' size (nothing), is a frame
/// late, grows past its cap, or measures a long text whole.
#[test]
fn a_hugging_document_is_as_tall_as_its_words_to_its_cap() {
    let mut fx: Fx = Fx::new(HUGGING);
    let (doc, after): (NodeId, NodeId) = (fx.id("doc"), fx.id("after"));
    fx.rt.set_text(&mut fx.page, doc, "one\ntwo\nthree");
    fx.frame();
    let (one, three): (RectEpx, RectEpx) = (fx.rect_of("one").expect("line one"), fx.rect_of("three").expect("line three"));
    let shown: RectEpx = fx.kept.rects()[doc.index()];
    assert!(shown.h > Epx(0.0) && shown.h == three.bottom() - one.y, "as tall as its three lines, in the frame they came: {shown:?} {one:?} {three:?}");
    assert_eq!(fx.kept.rects()[after.index()].y, shown.bottom(), "the Label under it moves with it");
    fx.rt.set_text(&mut fx.page, doc, &(0..1000).map(|line| format!("line {line}")).collect::<Vec<String>>().join("\n"));
    let measured: u32 = fx.measured(1);
    assert_eq!(fx.kept.rects()[doc.index()].h, Epx(200.0), "as tall as its cap");
    assert!(fx.rect_of("line 999").is_none(), "its end is scrolled out of view");
    assert!(measured < 100, "the lines that fit in its cap, and those near its view, not 1000: {measured}");
    fx.rt.set_text(&mut fx.page, doc, "one");
    fx.frame();
    assert_eq!(fx.kept.rects()[doc.index()].h, fx.rect_of("one").expect("line one").h, "back to one line");
}

/// A Document that hugs its words wraps a line of several words at the
/// width its layout gives it, in the frame its first text comes: before
/// its view laid them out at any width. It is one line tall, the box
/// under it right below.
///
/// Red when it wraps them at the width of its view's last layout: before
/// the first, a word a line, as tall as its cap until the next full
/// layout (a resize).
#[test]
fn a_hugging_documents_first_words_wrap_at_its_width() {
    let mut fx: Fx = Fx::new(HUGGING);
    let (doc, after): (NodeId, NodeId) = (fx.id("doc"), fx.id("after"));
    fx.rt.set_text(&mut fx.page, doc, "several words on one line");
    fx.frame();
    let line: RectEpx = fx.rect_of("several").expect("the line");
    let shown: RectEpx = fx.kept.rects()[doc.index()];
    assert_eq!(shown.h, line.h, "one line tall, its words fit its 300 wide: {shown:?} {line:?}");
    assert_eq!(fx.kept.rects()[after.index()].y, shown.bottom(), "the Label under it right below");
}

/// A press of the mouse on a Document's words and a drag to a later line
/// select the words between: code reads the places in its text and the
/// text between them, a copy gets the words a line each, and a highlight
/// shows under them. The drag scrolls nothing.
///
/// Red when a mouse's drag on a Document scrolls it instead, a drag moves
/// no end, or the selected words are not marked.
#[test]
fn a_mouse_drag_selects_words_on_a_document() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "alpha beta gamma\nsecond line here\nthird");
    fx.frame();
    let from: PointEpx = fx.letter("alpha", 6);
    let to: PointEpx = fx.letter("second", 6);
    fx.mouse(Phase::Down, from, 1.0, Mods::NONE);
    fx.mouse(Phase::Move, PointEpx { x: from.x + Epx(30.0), ..from }, 0.02, Mods::NONE);
    fx.mouse(Phase::Move, to, 0.02, Mods::NONE);
    fx.mouse(Phase::Up, to, 0.02, Mods::NONE);
    assert_eq!(fx.rt.selected_places(doc), Some(SourceByte(6)..SourceByte(23)));
    assert_eq!(fx.selected().as_deref(), Some("beta gamma\nsecond"));
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("beta gamma\nsecond"));
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some("beta gamma\nsecond"), "a pressed Document has the keyboard: a copy reads it");
    assert_eq!(fx.rt.scroll_of(doc).y, Epx::ZERO, "the mouse selected, it scrolled nothing");
    let line: RectEpx = fx.rect_of("alpha").unwrap();
    let marks: Vec<RectEpx> = fx.highlights();
    assert_eq!(marks.len(), 2, "one highlight a line: {marks:?}");
    assert!((marks[0].x - line.x - Epx(8.25 * 6.0)).0.abs() < 0.01 && (marks[0].w - Epx(8.25 * 10.0)).0.abs() < 0.01, "under `beta gamma`: {:?}", marks[0]);
    // A click selects nothing.
    fx.click(from, 1.0, Mods::NONE);
    assert_eq!(fx.rt.selected_places(doc), None);
    assert!(fx.highlights().is_empty());
}

/// A Document 300 epx tall that says when its selection changes.
const SELECTING: &str = "View v {\n    Document doc height=300, on:select=moved\n}\n";

/// A Document says when its selection changes, in the frame that changed
/// it: a click on a line, with where it put the selection; a line far
/// below that code selects, which comes into view. The same click again
/// says nothing, and a line in view stays where it is.
///
/// Red when a click or code's selection raises no `select`, the same click
/// raises one, `selection_start` is not where the click was, or the line
/// code selected stays out of view.
#[test]
fn a_document_says_when_its_selection_changes() {
    let mut fx: Fx = Fx::new(SELECTING);
    let doc: NodeId = fx.id("doc");
    let text: String = (0..100).map(|line| format!("line {line}\n")).collect();
    fx.rt.set_text(&mut fx.page, doc, &text);
    fx.frame();
    assert!(fx.rt.take_document_events(&fx.page).is_empty(), "nothing selected yet");
    let at: PointEpx = fx.letter("line 2", 2);
    fx.click(at, 1.0, Mods::NONE);
    let events: EventList = fx.rt.take_document_events(&fx.page);
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(events[0].node == doc && events[0].kind == EventKind::Select && matches!(events[0].action, Some(Action::Named(name)) if fx.page.str(name) == "moved"), "{events:?}");
    assert_eq!(fx.rt.selection_start(doc), Some(SourceByte(text.find("line 2").expect("a line 2") + 2)), "where the click was");
    assert_eq!(fx.rt.selected_places(doc), None, "a click selects nothing");
    fx.click(at, 1.0, Mods::NONE);
    assert!(fx.rt.take_document_events(&fx.page).is_empty(), "the same place: no change");
    let start: usize = text.find("line 80").expect("a line 80");
    assert!(fx.rect_of("line 80").is_none(), "far below the view");
    fx.rt.select_places(doc, SourceByte(start)..SourceByte(start + 7));
    fx.frame();
    assert_eq!(fx.rt.selected_places(doc), Some(SourceByte(start)..SourceByte(start + 7)));
    let shown: RectEpx = fx.rect_of("line 80").expect("the line code selected shows");
    assert!(shown.y >= Epx::ZERO && shown.y + shown.h <= Epx(300.0), "in the Document's view: {shown:?}");
    assert_eq!(fx.rt.take_document_events(&fx.page).len(), 1, "code's selection says so too");
    let scroll: PointEpx = fx.rt.scroll_of(doc);
    fx.rt.select_places(doc, SourceByte(start)..SourceByte(start + 4));
    fx.frame();
    assert_eq!(fx.rt.scroll_of(doc), scroll, "a line in view stays where it is");
}

/// Two quick clicks on two lines are two clicks: the second puts the caret
/// where it landed, and nothing is selected. Nor do they count for the click
/// after them. On one place, a little apart, they are a double click.
///
/// Red when gogo compares only when the clicks came (the user: "clicking line X
/// and then quickly clicking line Y registers it as double-click").
#[test]
fn quick_clicks_on_two_lines_are_no_double_click() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "alpha beta\nsecond line\nthird");
    fx.frame();
    let (first, second): (PointEpx, PointEpx) = (fx.letter("alpha", 1), fx.letter("second", 3));
    fx.click(first, 1.0, Mods::NONE);
    fx.click(second, 0.1, Mods::NONE);
    assert_eq!((fx.selected(), fx.rt.selection_start(doc)), (None, Some(SourceByte(14))), "where the second landed");
    fx.click(first, 0.1, Mods::NONE);
    assert_eq!(fx.selected(), None, "back on the first line: not its second");
    // On one line, two words apart.
    fx.click(fx.letter("alpha", 7), 0.1, Mods::NONE);
    assert_eq!(fx.selected(), None);
    // A hand moves a little between the two.
    fx.click(second, 1.0, Mods::NONE);
    fx.click(PointEpx { x: second.x + Epx(2.0), y: second.y + Epx(1.0) }, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("second"));
}

/// A find bar gets every place where the words show, with no notice of
/// capitals: across the marks of a bold word, in code and in a table's cell,
/// not in a link's address. The places are of the text as it is written, and
/// light and select there.
///
/// Red when what nobody sees is found, when a place is off by the marks before
/// it, or when a text that did not show yet is answered with the one before.
#[test]
fn words_are_found_where_they_show() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let text: &str = "# Find me\n\nA [link to it](word:find/me) and **fi**nd `find=1`.\n\n| a | b |\n|---|---|\n| find | x |\n";
    fx.rt.set_markdown(&mut fx.page, doc, text);
    assert_eq!(fx.rt.find_words(&fx.page, doc, "find"), None, "it did not show yet");
    fx.frame();
    let found = |fx: &Fx, words: &str| -> Vec<String> { fx.rt.find_words(&fx.page, doc, words).expect("it shows").into_iter().map(|place| text[place.start.0..place.end.0].to_string()).collect() };
    assert_eq!(found(&fx, "find"), ["Find", "fi**nd", "find", "find"]);
    assert_eq!(found(&fx, "LINK TO"), ["link to"]);
    assert_eq!((found(&fx, "word:"), found(&fx, "me a"), found(&fx, "")), (Vec::new(), Vec::new(), Vec::new()), "an address, two paragraphs, no words");
    let places = fx.rt.find_words(&fx.page, doc, "find").unwrap();
    fx.rt.highlight_places(doc, &places);
    fx.rt.select_places(doc, places[1].clone());
    fx.frame();
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("find"));
    // A plain text, at once, and what is typed in it.
    fx.rt.set_text(&mut fx.page, doc, "one\nONE two");
    assert_eq!(fx.rt.find_words(&fx.page, doc, "one"), Some(vec![SourceByte(0)..SourceByte(3), SourceByte(4)..SourceByte(7)]));
}

/// A double click selects a word, a triple click its block, and a shift
/// click moves the selection's end; the places stand in Markdown's text,
/// a selected bold word without its stars, code without its backticks.
///
/// Red when a click's count is not kept, a place falls on the wrong side
/// of Markdown's marks, or a shift click starts a new selection.
#[test]
fn double_and_triple_clicks_select_a_word_and_a_block() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "Some **bold** words here.\n\nNext `code` block.");
    fx.frame();
    let bold: PointEpx = fx.letter("Some bold", 6);
    fx.click(bold, 1.0, Mods::NONE);
    fx.click(bold, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("bold"));
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("bold"));
    fx.click(bold, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("Some **bold** words here."));
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("Some bold words here."));
    // Again a word, then a shift click after `Next`.
    fx.click(bold, 1.0, Mods::NONE);
    fx.click(bold, 0.1, Mods::NONE);
    fx.click(fx.letter("Next", 4), 1.0, Mods::SHIFT);
    assert_eq!(fx.selected().as_deref(), Some("bold** words here.\n\nNext"));
    assert_eq!(fx.rt.selected_words(&fx.page, doc).as_deref(), Some("bold words here.\n\nNext"));
    // Code's letters inside their backticks.
    let code: PointEpx = fx.letter("Next", 6);
    fx.click(code, 1.0, Mods::NONE);
    fx.click(code, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("code"));
}

/// Ctrl+A on a Document selects its whole text; a copy of it has no
/// bullet, a line break between two items and an empty line before the
/// paragraph; an entity copies as its letter.
///
/// Red when a copy keeps a list's bullets, puts the wrong room between
/// blocks, or gives an entity's source.
#[test]
fn ctrl_a_selects_a_document_and_a_copy_has_its_words() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let source: &str = "- one\n- two\n\nFish &amp; chips.";
    fx.rt.set_markdown(&mut fx.page, doc, source);
    fx.frame();
    fx.click(fx.letter("one", 1), 1.0, Mods::NONE);
    fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
    fx.frame();
    assert_eq!(fx.selected().as_deref(), Some(source));
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some("one\ntwo\n\nFish & chips."));
    // A word after the entity: its own letters.
    let chips: PointEpx = fx.letter("Fish", 8);
    fx.click(chips, 1.0, Mods::NONE);
    fx.click(chips, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("chips"));
}

/// A selection keeps its places while a reply grows at its end; a new
/// text drops it.
///
/// Red when a reply's growth moves or drops the selection, or a new text
/// keeps places of the old one.
#[test]
fn a_selection_stays_while_a_reply_grows() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "Hello there, reader.");
    fx.frame();
    let there: PointEpx = fx.letter("Hello", 7);
    fx.click(there, 1.0, Mods::NONE);
    fx.click(there, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("there"));
    fx.rt.append_markdown(&mut fx.page, doc, " More words.\n\nAnd more.");
    fx.frame();
    assert_eq!(fx.selected().as_deref(), Some("there"));
    assert_eq!(fx.highlights().len(), 1, "still marked");
    fx.rt.set_markdown(&mut fx.page, doc, "Another text.");
    fx.frame();
    assert_eq!(fx.selected(), None);
    assert!(fx.highlights().is_empty());
}

/// The end of a text written anew (`replace_markdown_end`) leaves the blocks
/// before it, what is selected in them, and where the reader is. In the end
/// itself what was selected stays selected, and highlighted, where its letters
/// are still there: before what changed, after it, and around it. A selection
/// of changed letters alone is gone.
///
/// Red when a line that changes at a chat's end takes the reader's selection
/// away, lays the whole chat out again, or leaves its old words.
#[test]
fn the_end_of_a_text_is_written_anew() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "Hello there, reader.\n\nIt runs");
    fx.frame();
    let select = |fx: &mut Fx, place: PointEpx| {
        fx.click(place, 1.0, Mods::NONE);
        fx.click(place, 0.1, Mods::NONE);
    };
    let there: PointEpx = fx.letter("Hello", 7);
    select(&mut fx, there);
    assert_eq!(fx.selected().as_deref(), Some("there"));
    fx.rt.replace_markdown_end(&mut fx.page, doc, "It runs".len(), "It worked\n\nNext");
    assert_eq!(fx.measured(1), 2, "the two blocks of the new end");
    assert_eq!(fx.rt.source_of(doc), Some("Hello there, reader.\n\nIt worked\n\nNext"));
    assert!(fx.rect_of("It worked").is_some() && fx.rect_of("It runs").is_none());
    assert_eq!(fx.selected().as_deref(), Some("there"));

    let next: PointEpx = fx.letter("Next", 1);
    select(&mut fx, next);
    assert_eq!(fx.selected().as_deref(), Some("Next"));
    fx.rt.replace_markdown_end(&mut fx.page, doc, "Next".len(), "Later");
    fx.frame();
    assert_eq!(fx.selected(), None, "its words are gone");

    // A time that counts in the middle of the last line.
    let counted = |seconds: u32| format!("It tests ✓ {seconds}s in folder");
    fx.rt.replace_markdown_end(&mut fx.page, doc, "Later".len(), &counted(9));
    fx.frame();
    let highlight = |fx: &mut Fx, words: &str| {
        let start: usize = fx.rt.source_of(doc).expect("its text").find(words).expect("the words");
        let place = gogo_ui::SourceByte(start)..gogo_ui::SourceByte(start + words.len());
        fx.rt.highlight_places(doc, std::slice::from_ref(&place));
    };
    highlight(&mut fx, "folder");
    for (letter, word) in [(4, "tests"), (18, "folder")] {
        let place: PointEpx = fx.letter("It tests", letter);
        select(&mut fx, place);
        assert_eq!(fx.selected().as_deref(), Some(word));
        for (before, now) in [(9, 10), (10, 9)] {
            fx.rt.replace_markdown_end(&mut fx.page, doc, counted(before).len(), &counted(now));
            fx.frame();
            assert_eq!((fx.selected().as_deref(), fx.highlights().len()), (Some(word), 2), "selected, and the highlight: {before}s, then {now}s");
        }
    }
    // All of the line, from its first letter to its last.
    let (from, to): (PointEpx, PointEpx) = (fx.letter("It tests", 0), fx.letter("It tests", 24));
    for (phase, at) in [(Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
        fx.touch(Touch::mouse(phase, at, 9.0, if phase == Phase::Up { Buttons::NONE } else { Buttons::PRIMARY }));
    }
    let all: String = fx.selected().expect("the line");
    assert!(all.starts_with("It tests ✓ 9s in"), "{all}");
    fx.rt.replace_markdown_end(&mut fx.page, doc, counted(9).len(), &counted(10));
    fx.frame();
    assert_eq!(fx.selected(), Some(all.replace("9s", "10s")), "with the time it shows now");
}

/// A finger held still on a Document's word selects it, shows two handles
/// and raises the edit bar; that finger's drag moves the end by words; a
/// handle dragged moves its end; a tap on the text drops the selection.
///
/// Red when a long press selects nothing, shows no handle, its finger's
/// drag moves nothing, a handle takes no drag, or a tap leaves the
/// selection.
#[test]
fn a_long_press_selects_a_word_with_handles_to_drag() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "alpha beta gamma delta");
    fx.frame();
    let beta: PointEpx = fx.letter("alpha", 7);
    fx.touch(Touch { phase: Phase::Down, at: beta, id: 1, ..Touch::PLAIN });
    for _ in 0..6 {
        fx.frame_after(0.1);
    }
    assert_eq!(fx.selected().as_deref(), Some("beta"));
    assert_eq!(fx.rt.edit_bar, Some(doc));
    let handles: Vec<RectEpx> = fx.handles();
    assert_eq!(handles.len(), 2, "a handle at each end");
    // The finger, not lifted, drags the end on by words.
    fx.touch(Touch { phase: Phase::Move, at: fx.letter("alpha", 12), id: 1, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Up, at: fx.letter("alpha", 12), id: 1, ..Touch::PLAIN });
    assert_eq!(fx.selected().as_deref(), Some("beta gamma"));
    let handles: Vec<RectEpx> = fx.handles();
    let end: RectEpx = if handles[0].x > handles[1].x { handles[0] } else { handles[1] };
    let grab: PointEpx = PointEpx { x: end.x + end.w / 2.0, y: end.y + end.h / 2.0 };
    fx.touch(Touch { phase: Phase::Down, at: grab, id: 2, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Move, at: fx.letter("alpha", 22), id: 2, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Up, at: fx.letter("alpha", 22), id: 2, ..Touch::PLAIN });
    assert_eq!(fx.selected().as_deref(), Some("beta gamma delta"));
    assert_eq!(fx.rt.scroll_of(doc).y, Epx::ZERO, "the handle's drag scrolled nothing");
    let tap: PointEpx = fx.letter("alpha", 1);
    fx.touch(Touch { phase: Phase::Down, at: tap, id: 3, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Up, at: tap, id: 3, ..Touch::PLAIN });
    assert_eq!(fx.selected(), None);
    assert!(fx.handles().is_empty());
}

/// A mouse's drag past a Document's bottom scrolls it while the mouse
/// stays there, and the selection's end follows into the words scrolled
/// into view.
///
/// Red when a drag past the edge scrolls nothing, or the end stays where
/// it was.
#[test]
fn a_drag_past_the_bottom_scrolls_and_selects_on() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(50));
    fx.frame();
    let view: RectEpx = fx.kept.rects()[doc.index()];
    fx.mouse(Phase::Down, fx.letter("Paragraph 0 ", 0), 1.0, Mods::NONE);
    let below: PointEpx = PointEpx { x: view.x + Epx(100.0), y: view.bottom() + Epx(40.0) };
    fx.mouse(Phase::Move, below, 0.02, Mods::NONE);
    let first: usize = fx.rt.selected_places(doc).expect("a selection").end.0;
    for _ in 0..10 {
        fx.frame_after(0.05);
    }
    assert!(fx.rt.scroll_of(doc).y > Epx(100.0), "scrolled: {:?}", fx.rt.scroll_of(doc));
    let now: usize = fx.rt.selected_places(doc).expect("a selection").end.0;
    assert!(now > first + 200, "the end followed: {first} to {now}");
    fx.mouse(Phase::Up, below, 0.02, Mods::NONE);
}

/// The back key (Escape on a PC) drops a Document's selection first; with
/// none, it goes back.
///
/// Red when the back key leaves the selection, or keeps going back to
/// drop one that is not there.
#[test]
fn the_back_key_drops_a_documents_selection() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "alpha beta");
    fx.frame();
    let alpha: PointEpx = fx.letter("alpha", 1);
    fx.click(alpha, 1.0, Mods::NONE);
    fx.click(alpha, 0.1, Mods::NONE);
    assert_eq!(fx.selected().as_deref(), Some("alpha"));
    assert!(fx.input.drop_selection(&fx.page, &mut fx.rt));
    fx.frame();
    assert_eq!(fx.selected(), None);
    assert!(!fx.input.drop_selection(&fx.page, &mut fx.rt), "nothing to drop: the key goes back");
}

/// A selection that stands while a Document scrolls marks each block once:
/// a block that stays in view keeps its marks.
///
/// Red when every frame of a scroll asks the text engine for the marks of
/// every selected block again.
#[test]
fn a_selection_marks_a_block_once_while_it_scrolls() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, &paragraphs(50));
    fx.frame();
    fx.click(fx.letter("Paragraph 0 ", 1), 1.0, Mods::NONE);
    fx.input.key(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
    fx.frame();
    assert!(!fx.highlights().is_empty(), "marked");
    fx.text.range_asks.set(0);
    for step in 1..=10 {
        fx.scroll_to(step as f32);
        fx.frame();
    }
    assert!(fx.text.range_asks.get() <= 2, "the blocks that came into view alone: {}", fx.text.range_asks.get());
}

/// Places code highlights (`Runtime::highlight_places`) show at once,
/// each under its words, in the selection's color at half its strength
/// (`highlight_color=` when written), under the selection where a place
/// is selected too. A block that stays in view keeps its rectangles while
/// the text scrolls. An empty list, and a new text, take them away.
///
/// Red when a place shows nowhere or a word away from its words, every
/// frame asks the text engine again, the selection is drawn under a
/// highlight, `highlight_color=` is not read, or a highlight outlives
/// its places or its text.
#[test]
fn code_highlights_every_place_a_search_found() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let text: String = (0..60).map(|line| format!("alpha beta {line}")).collect::<Vec<String>>().join("\n");
    fx.rt.set_text(&mut fx.page, doc, &text);
    fx.frame();
    let places: Vec<std::ops::Range<SourceByte>> = text.match_indices("beta").map(|(at, words)| SourceByte(at)..SourceByte(at + words.len())).collect();
    fx.rt.highlight_places(doc, &places);
    fx.frame();
    let lit_in = |fx: &Fx, color: [u8; 4]| -> Vec<(usize, RectEpx)> {
        fx.draws.iter().enumerate().filter_map(|(at, draw)| match draw {
            Draw::Quad { rect, color: drawn, .. } if drawn.0 == color => Some((at, *rect)),
            _ => None,
        }).collect()
    };
    // The text's color, white, at a quarter for the selection: an eighth.
    let half: [u8; 4] = [255, 255, 255, 32];
    let lines: Vec<RectEpx> = fx.texts().into_iter().filter(|(text, _)| text.starts_with("alpha beta")).map(|(_, rect)| rect).collect();
    let lit: Vec<(usize, RectEpx)> = lit_in(&fx, half);
    assert!(lines.len() > 5 && lit.len() == lines.len(), "a place a line shown: {} lines, {:?}", lines.len(), lit);
    for (line, (_, rect)) in lines.iter().zip(&lit) {
        // 8.25 epx a letter: "beta" after "alpha ".
        assert_eq!((rect.x - line.x, rect.y, rect.w), (Epx(8.25 * 6.0), line.y, Epx(8.25 * 4.0)), "under its words");
    }
    fx.text.range_asks.set(0);
    fx.frame();
    assert_eq!(fx.text.range_asks.get(), 0, "a frame with no change asks nothing");
    for step in 1..=10 {
        fx.scroll_to(step as f32 * 2.0);
        fx.frame();
    }
    assert!(fx.text.range_asks.get() <= 3, "the lines that came into view alone: {}", fx.text.range_asks.get());
    fx.scroll_to(0.0);
    fx.rt.select_places(doc, places[1].clone());
    fx.frame();
    let selected: (usize, RectEpx) = lit_in(&fx, [255, 255, 255, 64])[0];
    assert!(lit_in(&fx, half).iter().any(|(at, rect)| *rect == selected.1 && *at < selected.0), "the highlight under the selection");
    fx.rt.set_prop(doc, gogo_ui::prop::HIGHLIGHT_COLOR, Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 200]));
    fx.frame();
    assert!(lit_in(&fx, half).is_empty() && lit_in(&fx, [255, 0, 0, 200]).len() == lines.len(), "highlight_color=");
    fx.rt.highlight_places(doc, &[]);
    fx.frame();
    assert!(lit_in(&fx, [255, 0, 0, 200]).is_empty(), "an empty list takes them away");
    fx.rt.highlight_places(doc, &places);
    fx.frame();
    assert!(!lit_in(&fx, [255, 0, 0, 200]).is_empty(), "back");
    fx.rt.set_text(&mut fx.page, doc, &text.replace("alpha", "omega"));
    fx.frame();
    assert!(lit_in(&fx, [255, 0, 0, 200]).is_empty(), "a new text takes them away");
}

/// The mouse shows the text cursor over words a drag selects, an Input's
/// and a Document's; the hand over a Document's link; the arrow over a
/// Label, a disabled Input and a Document's scroll bar.
///
/// Red when a text a drag selects keeps the arrow, or a link, a Label, a
/// disabled field or a bar shows the text cursor.
#[test]
fn the_mouse_shows_the_text_cursor_over_words_a_drag_selects() {
    let mut fx: Fx = Fx::new(r#"
View v {
    Column col valign=top {
        Input field width=200, height=30
        Input off width=200, height=30, disabled=true
        Document doc height=300 {
            Label title text="Title", height=40
        }
    }
}
"#);
    let doc: NodeId = fx.id("doc");
    let long: String = (0..80).map(|line| format!("Line {line}.")).collect::<Vec<String>>().join("\n\n");
    fx.rt.set_markdown(&mut fx.page, doc, &format!("[A link](https://example.com) and words.\n\n{long}"));
    fx.frame();
    let hover = |fx: &mut Fx, at: PointEpx| -> gogo_ui::MouseCursor {
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
        fx.frame();
        fx.input.mouse_cursor()
    };
    let center = |fx: &Fx, name: &str| fx.kept.rects()[fx.id(name).index()].center();
    let (field, off, title): (PointEpx, PointEpx, PointEpx) = (center(&fx, "field"), center(&fx, "off"), center(&fx, "title"));
    assert_eq!(hover(&mut fx, field), gogo_ui::MouseCursor::Text, "an Input");
    assert_eq!(hover(&mut fx, off), gogo_ui::MouseCursor::Arrow, "a disabled Input");
    assert_eq!(hover(&mut fx, title), gogo_ui::MouseCursor::Arrow, "a Label in the Document");
    let words: PointEpx = fx.letter("A link and words.", 10);
    assert_eq!(hover(&mut fx, words), gogo_ui::MouseCursor::Text, "a Document's words");
    let link: PointEpx = fx.letter("A link", 1);
    assert_eq!(hover(&mut fx, link), gogo_ui::MouseCursor::Hand, "a link");
    let view: RectEpx = fx.kept.rects()[doc.index()];
    assert_eq!(hover(&mut fx, PointEpx { x: view.right() - Epx(2.0), y: view.center().y }), gogo_ui::MouseCursor::Arrow, "the scroll bar");
}

/// A finger's sideways drag on a Document, which scrolls nothing that
/// way, leaves the selection as it was: only a long press, a handle or
/// the mouse selects.
///
/// Red when a finger's drag that no scroll takes moves the selection's
/// end.
#[test]
fn a_finger_drag_sideways_selects_nothing() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_text(&mut fx.page, doc, "alpha beta gamma delta");
    fx.frame();
    let beta: PointEpx = fx.letter("alpha", 7);
    fx.touch(Touch { phase: Phase::Down, at: beta, id: 1, ..Touch::PLAIN });
    for _ in 0..6 {
        fx.frame_after(0.1);
    }
    fx.touch(Touch { phase: Phase::Up, at: beta, id: 1, ..Touch::PLAIN });
    assert_eq!(fx.selected().as_deref(), Some("beta"));
    fx.touch(Touch { phase: Phase::Down, at: fx.letter("alpha", 1), id: 2, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Move, at: fx.letter("alpha", 9), id: 2, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Move, at: fx.letter("alpha", 16), id: 2, ..Touch::PLAIN });
    fx.touch(Touch { phase: Phase::Up, at: fx.letter("alpha", 16), id: 2, ..Touch::PLAIN });
    assert_eq!(fx.selected().as_deref(), Some("beta"), "a drag is no tap: the selection stays");
}

/// A file that is saved again while someone reads it: lines that came or
/// went above the view, or were changed there, move nothing in view, and
/// the blocks after the change keep their lay-out. In plain text, in
/// Markdown, and with a table below the change.
#[test]
fn a_text_changed_above_the_view_keeps_the_view_still() {
    let table: &str = "| a | b |\n|---|---|\n| row one | x |\n| row two | y |";
    let filler = |start: &str| -> String { (0..60).map(|i| format!("{start} {i} {}", "word ".repeat(i % 30))).collect::<Vec<_>>().join("\n\n") };
    let (above, below): (String, String) = (filler("Above"), filler("Below"));
    let read: String = format!("{above}\n\nRead me\n\n{table}\n\n{below}");
    for is_markdown in [true, false] {
        let mut fx = Fx::new(PAGE);
        let doc: NodeId = fx.id("doc");
        let show = |fx: &mut Fx, text: &str| if is_markdown { fx.rt.set_markdown(&mut fx.page, doc, text) } else { fx.rt.set_text(&mut fx.page, doc, text) };
        show(&mut fx, &read);
        fx.frame();
        // To "Read me", a step at a time: some heights above are laid out,
        // some are guesses.
        let mut at: f32 = 0.0;
        while fx.rect_of("Read me").is_none() {
            at += 170.0;
            fx.scroll_to(at);
            fx.frame();
            assert!(at < 100_000.0, "the line comes into view");
        }
        for _ in 0..3 {
            let (shown, at): (Epx, Epx) = (fx.rect_of("Read me").expect("in view").y, fx.rt.scroll_of(doc).y);
            fx.scroll_to((at + shown - Epx(60.0)).0);
            fx.frame();
        }
        let was: RectEpx = fx.rect_of("Read me").expect("in view");
        let in_view: Vec<(String, RectEpx)> = fx.texts().into_iter().filter(|(_, rect)| rect.y >= was.y).collect();
        let changed_above: String = above.replacen("Above 3 ", "Above three, with many more words than it had before ", 1);
        for text in [format!("New first line\n\nAnother\n\n{read}"), read.clone(), read.replacen("Above 0 \n\nAbove 1 word \n\n", "", 1), read.clone(), format!("New\n\n{}", read.replacen(&above, &changed_above, 1))] {
            assert!(fx.rt.source_of(doc) != Some(text.as_str()), "the text is another one");
            show(&mut fx, &text);
            let measured: u32 = fx.measured(1);
            let now: Vec<(String, RectEpx)> = fx.texts().into_iter().filter(|(_, rect)| rect.y >= was.y).collect();
            assert_eq!(now.len(), in_view.len(), "markdown: {is_markdown}");
            for ((words, rect), (words_before, rect_before)) in now.iter().zip(&in_view) {
                assert_eq!(words, words_before);
                assert!((rect.y - rect_before.y).abs() < Epx(0.1), "markdown: {is_markdown}: `{words}` was at {rect_before:?} and is at {rect:?}");
            }
            assert_eq!(measured, 0, "markdown: {is_markdown}: the blocks near the view are not laid out again");
            fx.frame();
            assert!((fx.rect_of("Read me").expect("in view").y - was.y).abs() < Epx(0.1), "and it stays");
        }
    }
}

/// A save of the page's file leaves a long text where it was, with what is
/// selected and highlighted in it, and lays none of it out again; one that
/// gives the text another look lays out what it changed.
///
/// Red when a saved `.gogo` file empties the files that are open.
#[test]
fn a_saved_page_file_leaves_a_text_as_it_was() {
    let mut fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let text: String = format!("# Head\n\n{}", paragraphs(60));
    fx.rt.set_markdown(&mut fx.page, doc, &text);
    fx.frame();
    fx.scroll_to(1500.0);
    fx.frame();
    let at: usize = text.find("Paragraph 25").unwrap();
    fx.rt.select_places(doc, SourceByte(at)..SourceByte(at + 12));
    fx.rt.highlight_places(doc, &[SourceByte(at + 16)..SourceByte(at + 20)]);
    fx.frame();
    let shows = |fx: &Fx| (fx.texts(), fx.highlights(), fx.selected(), fx.rt.scroll_of(doc), fx.rt.place_at_top(&fx.page, doc));
    let before = shows(&fx);
    assert_eq!((before.0.is_empty(), before.2.as_deref()), (false, Some("Paragraph 25")));

    fx.save(&PAGE.replace("text=\"Title\"", "text=\"Other title\""));
    assert_eq!(fx.rt.source_of(doc), Some(text.as_str()));
    assert_eq!(fx.measured(1), 0, "no block is laid out again");
    assert_eq!(shows(&fx), before);

    // A heading of another size, above what shows: that stays where it is.
    let top = |fx: &Fx| fx.texts().into_iter().find(|(text, _)| text.starts_with("Paragraph")).expect("a paragraph shows").0;
    let first: String = top(&fx);
    fx.save(&PAGE.replace("h1 font_size=40", "h1 font_size=80"));
    fx.frame();
    assert_eq!(top(&fx), first);
    fx.scroll_to(0.0);
    fx.frame();
    assert_eq!(fx.first_format("Head").font_size, Some(Epx(80.0)));

    // A new text goes in as ever, over the moved one.
    fx.rt.set_text(&mut fx.page, doc, "new");
    fx.frame();
    assert_eq!(fx.texts().into_iter().map(|(text, _)| text).filter(|text| text != "Title").collect::<Vec<String>>(), ["new"]);
}

/// Markdown code wrote on a Label reads in the look of a saved file, and
/// can be read back.
#[test]
fn a_saved_page_file_reads_a_labels_markdown_in_its_new_look() {
    let src: &str = "text_theme Big {\n    h1 font_size=40\n}\nView v {\n    Label note text_theme=Big\n}\n";
    let mut fx = Fx::new(src);
    let note: NodeId = fx.id("note");
    fx.rt.set_markdown(&mut fx.page, note, "# Head");
    fx.frame();
    fx.save(&src.replace("40", "80"));
    fx.frame();
    assert_eq!(fx.rt.source_of(note), Some("# Head"));
    assert_eq!(fx.first_format("Head").font_size, Some(Epx(80.0)));
}

/// A block that lies whole in the Document's padding shows, as the Document
/// draws there too, over its text's view and under it.
///
/// Red when the last message of a chat with room at its foot goes as soon as
/// the person scrolls back.
#[test]
fn blocks_in_the_padding_show() {
    let mut fx = Fx::new("View v { Column col valign=top { Document doc height=300, padding=100 } }");
    let doc: NodeId = fx.id("doc");
    let lines: String = (0..40).map(|line| format!("line{line}.\n\n")).collect();
    fx.rt.set_markdown(&mut fx.page, doc, &lines);
    fx.frame();
    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(400.0) });
    fx.frame();
    let room: RectEpx = fx.kept.frame().rects()[doc.index()];
    let shown: Vec<(String, RectEpx)> = fx.texts().into_iter().filter(|(words, _)| words.starts_with("line")).collect();
    let (first, last): (&(String, RectEpx), &(String, RectEpx)) = (shown.first().expect("lines show"), shown.last().expect("lines show"));
    assert!(first.1.y < room.y + Epx(40.0) && last.1.bottom() > room.bottom() - Epx(40.0), "from its top to its foot: {first:?} {last:?} in {room:?}");
}

/// What belongs to an item of a list moves in as far as the item's words, a
/// block of code with its plate; what comes after the list does not.
///
/// Red when the output of a command stands at the text's left edge under the
/// command's line.
#[test]
fn what_belongs_to_an_item_moves_in_with_it() {
    let mut fx = Fx::new("text_theme T { code_block background=#112233, padding=8, font_size=10 }\nView v { Column col valign=top { Document doc height=700, font_size=20, text_theme=T } }");
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "- item\n\n  ```\n  code\n  ```\n\n  more\n\n  - deep\n\n    > said\n\nafter\n\n```\nlast\n```");
    fx.frame();
    let room: RectEpx = fx.kept.frame().rects()[doc.index()];
    let left_of = |words: &str| -> Epx { fx.texts().iter().find(|(text, _)| text == words).unwrap_or_else(|| panic!("`{words}` shows")).1.x - room.x };
    let item: Epx = left_of("item");
    assert!(item > Epx(10.0), "an item moves in: {item:?}");
    assert_eq!((left_of("more"), left_of("code")), (item, item + Epx(8.0)), "as its own words, code in its plate");
    assert!(left_of("deep") == item * 2.0 && left_of("said") > item * 2.0, "in a list in a list: {:?}", left_of("said"));
    assert_eq!((left_of("after"), left_of("last")), (Epx::ZERO, Epx(8.0)), "after the list");
    let plates: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| match draw { Draw::Quad { rect, color, .. } if *color == Color_Straight_Srgb_4xU8_RGBA::opaque(0x112233) => Some(*rect), _ => None }).collect();
    assert_eq!(plates.iter().map(|plate| (plate.x - room.x, plate.right())).collect::<Vec<_>>(), [(item, room.right()), (Epx::ZERO, room.right())], "a plate ends where the text does");

    // `code_block font_size=`: a block's letters alone.
    assert_eq!((fx.first_format("code").font_size, fx.first_format("more").font_size), (Some(Epx(10.0)), None));
}

/// A block of code whose fence has a link after its language shows the link's
/// words as its last line, in the text's own font, and is that link all over:
/// on its lines, and on its plate beside them. The mouse shows a hand there. A
/// drag selects, as in any text. A block with no link takes no press.
///
/// Red when a press on the output of a command does nothing, when the words are
/// in the code's font, or when nothing in the block can be selected.
#[test]
fn a_block_of_code_that_leads_somewhere_is_a_link_all_over() {
    let mut fx: Fx = Fx::new("text_theme T {\n code font=\"res://assets/Mono.ttf\"\n code_block padding=10\n}\nView v { Column col valign=top { Document doc height=600, text_theme=T, on:run_activate=opened } }");
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "```rust [48 more lines](</said/my run.txt>)\nfn main() {}\nend\n```\n\n```rust ignore\nplain\n```\n\n- item\n\n  ``` [Show less](a.txt)\n  in\n  ```");
    fx.frame();
    let words: Vec<String> = fx.texts().into_iter().map(|(words, _)| words).filter(|words| words != "•").collect();
    assert_eq!(words, ["fn main() {}\nend\n48 more lines", "plain", "item", "in\nShow less"]);
    let fonts: Vec<bool> = fx.draws.iter().find_map(|draw| match draw { Draw::RichText { rich, .. } if fx.page.rich(*rich).text().starts_with("fn main") => Some(fx.page.rich(*rich)), _ => None }).map(|rich| rich.runs().iter().map(|run| rich.format(run.format).font.is_some()).collect()).expect("it shows");
    assert_eq!((fonts.first(), fonts.last()), (Some(&true), Some(&false)), "the code's font, then the text's");

    let mouse = |fx: &mut Fx, phase: Phase, at: PointEpx| -> Vec<LinkId> {
        fx.now += 1.0;
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, fx.now, Buttons::PRIMARY));
        fx.frame();
        events.iter().filter_map(|event| if let EventKind::RunActivate(link) = event.kind { Some(link) } else { None }).collect()
    };
    let click = |fx: &mut Fx, at: PointEpx| -> Option<String> {
        mouse(fx, Phase::Down, at);
        let link: Option<LinkId> = mouse(fx, Phase::Up, at).first().copied();
        link.map(|link| fx.rt.link_url(&fx.page, doc, link).expect("its address").to_string())
    };
    let code: RectEpx = fx.rect_of("fn main").expect("the code shows");
    for (at, place) in [(PointEpx { x: code.x + Epx(5.0), y: code.y + Epx(5.0) }, "its first line"), (PointEpx { x: code.right() - Epx(3.0), y: code.center().y }, "beside its lines"), (PointEpx { x: code.x - Epx(5.0), y: code.y - Epx(5.0) }, "its plate's corner"), (PointEpx { x: code.x + Epx(5.0), y: code.bottom() - Epx(10.0) }, "the link's words")] {
        assert_eq!(click(&mut fx, at).as_deref(), Some("/said/my run.txt"), "{place}");
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
        assert_eq!(fx.input.mouse_cursor(), gogo_ui::MouseCursor::Hand, "{place}");
    }
    let (plain, inner): (PointEpx, PointEpx) = (fx.letter("plain", 1), fx.letter("in\n", 0));
    assert_eq!((click(&mut fx, plain), click(&mut fx, inner).as_deref()), (None, Some("a.txt")));

    // The mouse goes over some letters with its button down: no press.
    let (from, to): (PointEpx, PointEpx) = (fx.letter("fn main", 0), fx.letter("fn main", 7));
    let mouse = |fx: &mut Fx, phase: Phase, at: PointEpx| fx.mouse(phase, at, 1.0, Mods::NONE);
    mouse(&mut fx, Phase::Down, from);
    mouse(&mut fx, Phase::Move, to);
    fx.now += 1.0;
    let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Up, to, fx.now, Buttons::PRIMARY));
    assert!(!events.iter().any(|event| matches!(event.kind, EventKind::RunActivate(_))), "a drag is no press");
    fx.frame();
    assert_eq!(fx.selected().as_deref(), Some("fn main"));

    // Two clicks, one right after the other: the first presses, the second
    // selects a word and presses nothing.
    fx.now += 10.0;
    let mut presses: usize = 0;
    for phase in [Phase::Down, Phase::Up, Phase::Down, Phase::Up] {
        fx.now += 0.05;
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(phase, to, fx.now, Buttons::PRIMARY));
        presses += events.iter().filter(|event| matches!(event.kind, EventKind::RunActivate(_))).count();
        fx.frame();
    }
    assert_eq!((presses, fx.selected().as_deref()), (1, Some("main")));
}

/// A Document scrolled to its end, whose text changes in the middle, stays
/// where it is when code says so (`keep_view_still`); without that word it goes
/// on to its new end.
///
/// Red when a part that unfolds in a chat goes up out of view.
#[test]
fn a_changed_text_leaves_the_view_still() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    let before: String = paragraphs(30);
    let after: String = before.replace("Paragraph 29", "One more.\n\nAnd one.\n\nParagraph 29");
    for is_still in [true, false] {
        fx.rt.set_markdown(&mut fx.page, doc, &before);
        fx.frame();
        for _ in 0..3 {
            fx.scroll_to(1.0e6);
            fx.frame();
        }
        let line: RectEpx = fx.rect_of("Paragraph 28").unwrap_or_else(|| panic!("it shows: {:?}", fx.texts()));
        fx.rt.set_markdown(&mut fx.page, doc, &after);
        if is_still {
            fx.rt.keep_view_still(doc);
        }
        fx.frame();
        let now: Option<RectEpx> = fx.rect_of("Paragraph 28");
        assert_eq!(now.is_some_and(|now| (now.y - line.y).0.abs() < 0.01), is_still, "{line:?} {now:?}");
    }
}
