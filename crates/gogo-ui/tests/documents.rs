//! A Document: a long text code writes, laid out a few blocks at a time
//! and scrolled by itself (docs/todo-richtext.md, RT7).
#![cfg(feature = "markdown")]

use std::cell::Cell;

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::page::Action;
use gogo_ui::rich::{FormatId, LinkId, RichStr};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, Epx, EventKind, EventList, Input, KeptFrame, NodeId, Page, Phase, PointEpx, SizeEpx, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A Document 300 epx tall in 15 epx text, its headings 1 in 40 epx, with
/// a title above its text.
const PAGE: &str = r#"
View v {
    Column col valign=top {
        Document doc height=300, on:run_activate=opened {
            Label title text="Title", height=40
            Run h1 font_size=40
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
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), text: Counting { rich_measures: Cell::new(0) }, now: 0.0 };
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(10_000));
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(10_000));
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(10_000));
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(10_000));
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(10_000));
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
    fx.rt.set_markdown(&fx.page, doc, &paragraphs(2_000));
    fx.frame();
    let first: usize = fx.page.rich_texts.len();
    for step in 1..=40 {
        fx.scroll_to(step as f32 * 1_000.0);
        fx.frame();
    }
    for round in 0..20 {
        fx.rt.set_markdown(&fx.page, doc, &paragraphs(2_000 + round));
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
    fx.rt.set_markdown(&fx.page, doc, &("Read [why](https://example.com/why) now.\n\n".to_string() + &paragraphs(20)));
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

/// Markdown added to a Document's end lays out the block it changed, not
/// the blocks before it.
///
/// Red when a reply that grows lays its whole text out again.
#[test]
fn a_reply_that_grows_lays_out_its_last_block_again() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&fx.page, doc, "First paragraph.\n\nSecond paragraph.\n\nThe last one");
    fx.frame();
    fx.rt.append_markdown(&fx.page, doc, " grows");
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
    fx.rt.set_markdown(&fx.page, doc, "Short.");
    fx.frame();
    fx.rt.append_markdown(&fx.page, doc, &("\n\n".to_string() + &paragraphs(30)));
    fx.frame();
    assert!(fx.rect_of("Short.").is_some(), "a reply that fit its view keeps its start in view");
    fx.scroll_to(1.0e9);
    fx.frame();
    fx.frame();
    fx.rt.append_markdown(&fx.page, doc, "The newest words.");
    fx.frame();
    let view: RectEpx = fx.kept.rects()[doc.index()];
    let newest: RectEpx = fx.rect_of("The newest words.").expect("the newest words show");
    assert!(newest.y + newest.h <= view.y + view.h + Epx(0.5), "in the view: {newest:?} {view:?}");
}

/// A Document's `Run h1` gives its headings their format.
///
/// Red when a Document's part takes gogo's format over its `Run`'s.
#[test]
fn a_documents_run_formats_its_headings() {
    let mut fx: Fx = Fx::new(PAGE);
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&fx.page, doc, "# Big\n\nWords.");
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

/// A Document takes a part's `Run`, statics and `on:run_activate=`; it
/// refuses a `Run` of another name (G2028), `on:hover=` (G0072: it
/// scrolls under the mouse, as a Scroll does) and `text=` (code
/// writes its text, G2002); it warns when its text has no room (G9015).
///
/// Red when a Document refuses what it takes, or builds what it refuses.
#[test]
fn a_document_builds_with_its_words_and_refuses_the_rest() {
    assert_eq!(codes("View v { Document d on:run_activate=x { Run h2 font_size=20; Label t text=\"Hi\" } }"), Vec::<String>::new());
    assert_eq!(codes("View v { Document d { Run note bold=true } }"), vec!["G2028"]);
    // As a Scroll's: and with no `interactive=true`, a dead wire (G0073).
    assert_eq!(codes("View v { Document d on:hover=x }"), vec!["G0072", "G0073"]);
    assert_eq!(codes("View v { Document d text=\"words\" }"), vec!["G2002"]);
    // Its text with no room: a centered stack, a Scroll, its own hug.
    assert_eq!(codes("View v { Column c valign=center { Document d } }"), vec!["G9015"]);
    assert_eq!(codes("View v { Scroll s { Document d } }"), vec!["G9015"]);
    assert_eq!(codes("View v { Document d height=hug }"), vec!["G9015"]);
    assert_eq!(codes("View v { Column c valign=center { Document d height=300 } }"), Vec::<String>::new());
}
