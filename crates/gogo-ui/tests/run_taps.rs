//! A press on a part of a sentence: a `Run` with `on:activate=` or
//! `url=` is pressed where its words are drawn, as a Button is
//! (docs/todo-richtext.md, RT10).
//!
//! `FixedAdvance` lays the letters out: 8.25 epx a letter at the default
//! size, 18.75 epx a line, from the text box's top left.

use std::cell::Cell;
use std::sync::Arc;

use gogo_ui::layout::{FixedAdvance, RectEpx, ShownRich, TextMeasure};
use gogo_ui::locale::Locale;
use gogo_ui::page::Action;
use gogo_ui::rich::{FormatId, RichStr};
use gogo_ui::runtime::{HELD, HOVERED, Runtime};
use gogo_ui::{Buttons, Color_Straight_Srgb_4xU8_RGBA, Draw, EventKind, EventList, Input, KeptFrame, KeyId, NodeId, Page, Phase, Touch, compile, has_errors};
use gogo_ui::{Epx, PointEpx, SizeEpx, prop};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// One letter of `FixedAdvance` at the default size.
const LETTER: f32 = 8.25;
/// One line of `FixedAdvance` at the default size.
const LINE: f32 = 18.75;

/// A sentence 120 epx wide, so `FixedAdvance` breaks it in three lines:
/// "Read the terms" / "of use and" / "privacy now." — the terms' words
/// on the first two, the privacy link on the third.
const PAGE: &str = r#"
View v {
    Column col halign=left, valign=top {
        Label legal wrap=true, width=120, text=rich"Read the [terms of use](terms) and [privacy](privacy) now." {
            Run terms underline=true, on:activate=openTerms {
                when hovered { font_color=#FF0000 }
            }
            Run privacy url="https://example.com/privacy"
        }
    }
}
"#;

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    now: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), now: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// The point at letter `column` of line `line` of the Label `legal`,
    /// half a line down into it, plus `below` epx.
    fn at(&self, column: f32, line: f32, below: f32) -> PointEpx {
        let r: RectEpx = self.kept.rects()[self.id("legal").index()];
        PointEpx { x: r.x + Epx((column + 0.5) * LETTER), y: r.y + Epx((line + 0.5) * LINE + below) }
    }

    fn touch(&mut self, touch: Touch) -> EventList {
        self.now += 1.0;
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { t: self.now, ..touch });
        self.frame();
        events
    }

    /// A finger's tap at `at`: its down and its lift.
    fn tap(&mut self, at: PointEpx) -> EventList {
        let mut events: EventList = self.touch(Touch { phase: Phase::Down, at, id: 1, ..Touch::PLAIN });
        events.extend(self.touch(Touch { phase: Phase::Up, at, id: 1, ..Touch::PLAIN }));
        events
    }

    /// A mouse's click at `at`.
    fn click(&mut self, at: PointEpx) -> EventList {
        let mut events: EventList = self.touch(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY));
        events.extend(self.touch(Touch::mouse(Phase::Up, at, 0.0, Buttons::NONE)));
        events
    }

    /// The `activate`s among `events`: each one's node and handler.
    fn activates(&self, events: &EventList) -> Vec<(String, Option<String>)> {
        events
            .iter()
            .filter(|event| event.kind == EventKind::Activate)
            .map(|event| {
                let handler: Option<String> = match event.action {
                    Some(Action::Named(id)) => Some(self.page.str(id).to_string()),
                    _ => None,
                };
                (self.page.str(self.page.nodes[event.node].name).to_string(), handler)
            })
            .collect()
    }
}

/// A tap on a `Run`'s words is the `Run`'s `activate`, with its handler,
/// on each line the words are on; a tap on the sentence's other words
/// is nothing.
///
/// Red when the frame keeps no place for a run, a hit reads none, or a
/// run's second line is lost.
#[test]
fn a_tap_on_a_runs_words_activates_it_on_every_line() {
    let mut fx: Fx = Fx::new(PAGE);
    let terms: Vec<(String, Option<String>)> = vec![("terms".to_string(), Some("openTerms".to_string()))];
    let events: EventList = fx.tap(fx.at(10.0, 0.0, 0.0));
    assert_eq!(fx.activates(&events), terms, "\"terms\" on the first line");
    let events: EventList = fx.tap(fx.at(3.0, 1.0, 0.0));
    assert_eq!(fx.activates(&events), terms, "\"use\" on the second line");
    let events: EventList = fx.tap(fx.at(1.0, 0.0, 0.0));
    assert_eq!(fx.activates(&events), vec![], "\"Read\" is no link");
    let events: EventList = fx.tap(fx.at(8.0, 1.0, 0.0));
    assert_eq!(fx.activates(&events), vec![], "\"and\" is no link");
}

/// A tap on a `Run` with `url=` is its `activate` with no handler, and
/// the runtime hands out its address for a host to open.
///
/// Red when a `url=` run takes no press, or its address is lost.
#[test]
fn a_tap_on_a_url_run_hands_its_address_to_the_host() {
    let mut fx: Fx = Fx::new(PAGE);
    let events: EventList = fx.tap(fx.at(2.0, 2.0, 0.0));
    assert_eq!(fx.activates(&events), vec![("privacy".to_string(), None)]);
    let privacy: NodeId = fx.id("privacy");
    assert_eq!(fx.rt.url_of(&fx.page, privacy), Some("https://example.com/privacy"));
}

/// A finger pressed on a link and lifted on the sentence's other words
/// takes nothing, as a finger lifted off a Button does, even where the
/// link's grown place reaches those words.
///
/// Red when a lift reads a link's grown place over other words.
#[test]
fn a_press_on_a_link_lifted_on_other_words_takes_nothing() {
    let mut fx: Fx = Fx::new(PAGE);
    // Down on "use" (second line), up on "Read" (first line), which the
    // grown place of "of use" reaches.
    let mut events: EventList = fx.touch(Touch { phase: Phase::Down, at: fx.at(3.0, 1.0, 0.0), id: 1, ..Touch::PLAIN });
    events.extend(fx.touch(Touch { phase: Phase::Up, at: fx.at(1.0, 0.0, 0.0), id: 1, ..Touch::PLAIN }));
    assert_eq!(fx.activates(&events), vec![]);
}

/// A `Run`'s address takes a key like any text, so a language can open
/// a page of its own.
///
/// Red when `url_of` hands out the English address in every language.
#[test]
fn a_runs_address_follows_the_shown_language() {
    static KEYS: [(&str, &str); 1] = [("privacyUrl", "https://example.com/privacy")];
    let mut fx: Fx = Fx::new(r#"View v { Label legal text=rich"See [privacy](privacy)." { Run privacy url="https://example.com/privacy"/privacyUrl } }"#);
    let privacy: NodeId = fx.id("privacy");
    assert_eq!(fx.rt.url_of(&fx.page, privacy), Some("https://example.com/privacy"));
    fx.rt.set_locale(Some(Arc::new(Locale::build(&KEYS, &[(KeyId::from_index(0), "https://example.com/de/privacy")]))));
    fx.frame();
    assert_eq!(fx.rt.url_of(&fx.page, privacy), Some("https://example.com/de/privacy"));
}

/// A finger a little below a link's line still takes it, where a mouse
/// at the same point takes nothing.
///
/// Red when a finger's place is the letters alone.
#[test]
fn a_finger_takes_a_link_a_little_off_its_letters() {
    let mut fx: Fx = Fx::new(PAGE);
    // Below the last line ("privacy now."), 8 epx under its letters.
    let near: PointEpx = fx.at(2.0, 2.0, LINE / 2.0 + 8.0);
    let clicked: EventList = fx.click(near);
    assert_eq!(fx.activates(&clicked), vec![], "a mouse takes the letters alone");
    let tapped: EventList = fx.tap(near);
    assert_eq!(fx.activates(&tapped), vec![("privacy".to_string(), None)], "a finger reaches it");
}

/// A mouse over a `Run`'s words hovers it: its `when hovered` format shows
/// on those words at the next frame; held while pressed.
///
/// Red when a run takes no states, or its new format does not reach the
/// sentence.
#[test]
fn a_mouse_over_a_run_hovers_it_and_its_format_shows() {
    let mut fx: Fx = Fx::new(PAGE);
    let legal: NodeId = fx.id("legal");
    let run: NodeId = fx.id("terms");
    let over: PointEpx = fx.at(10.0, 0.0, 0.0);
    fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), over);
    fx.frame();
    assert!(fx.rt.has(run, HOVERED), "the run is hovered");
    let rich: RichStr<'_> = fx.rt.rich_of(&fx.page, legal).expect("a rich text");
    let red: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);
    let link_color: Option<Color_Straight_Srgb_4xU8_RGBA> = rich.spans().find(|(bytes, _)| &rich.text()[bytes.clone()] == "terms of use").map(|(_, format)| rich.format(format).color).expect("the link's words");
    assert_eq!(link_color, Some(red));
    fx.touch(Touch::mouse(Phase::Down, over, 0.0, Buttons::PRIMARY));
    assert!(fx.rt.has(run, HELD), "the run is held while pressed");
}

/// `FixedAdvance`, counting the times a frame asks where runs sit.
#[derive(Default)]
struct CountingPlaces {
    asked: Cell<u32>,
}

impl TextMeasure for CountingPlaces {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }

    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap(text, font_size, font)
    }

    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure_rich(rich, font_size, max_width, font)
    }

    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap_rich(rich, font_size, font)
    }

    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        self.asked.set(self.asked.get() + 1);
        FixedAdvance.rich_places(shown, places);
    }
}

/// A frame that moves no letter of a link asks the text engine nothing;
/// a Label laid out at another width asks again, and its links follow
/// their words.
///
/// Red when every frame shapes each sentence with a link again, or a
/// new width keeps the old places.
#[test]
fn a_still_frame_asks_nothing_and_a_new_width_finds_the_links_again() {
    let mut fx: Fx = Fx::new(PAGE);
    let counting: CountingPlaces = CountingPlaces::default();
    let frame = |fx: &mut Fx| {
        fx.rt.tick(&mut fx.page, 0.0);
        fx.kept.frame_retained(&mut fx.rt, &mut fx.page, VIEW, &counting, &mut fx.draws, None);
    };
    frame(&mut fx);
    let asked: u32 = counting.asked.get();
    fx.rt.dirty = true;
    frame(&mut fx);
    frame(&mut fx);
    assert_eq!(counting.asked.get(), asked, "still frames");
    // 400 epx: one line, "Read the terms of use and privacy now.".
    let legal: NodeId = fx.id("legal");
    fx.rt.set_prop(legal, prop::WIDTH, Epx(400.0));
    frame(&mut fx);
    assert!(counting.asked.get() > asked, "a new width asks again");
    let events: EventList = fx.tap(fx.at(30.0, 0.0, 0.0));
    assert_eq!(fx.activates(&events), vec![("privacy".to_string(), None)], "\"privacy\" moved up to the first line");
}

/// A `Run` takes both `url=` and `on:activate=` (its handler runs, then
/// the address opens), and `url=` on another kind is a build error.
///
/// Red when a `Run` with both does not build, or a Label takes `url=`.
#[test]
fn a_run_takes_an_address_and_a_handler_and_url_is_a_runs_word() {
    let both = compile("View v { Label l text=rich\"see [docs](docs)\" { Run docs url=\"https://example.com\", on:activate=openDocs } }", &|_| None);
    assert!(!has_errors(&both.diags), "{:#?}", both.diags);
    let label = compile("View v { Label l text=\"x\", url=\"https://example.com\" }", &|_| None);
    assert!(label.diags.iter().any(|diag| diag.code == "G2002"), "{:#?}", label.diags);
}

/// The mouse shows the hand over the words of a `Run` that takes a press
/// (`on:activate=` on the first two lines, `url=` on the third), and the
/// arrow over the sentence's other words and once it leaves the page.
///
/// Red when the mouse keeps the arrow over a link, or keeps the hand
/// after it moved off one.
#[test]
fn the_mouse_shows_a_hand_over_a_runs_words() {
    let mut fx: Fx = Fx::new(PAGE);
    let hover = |fx: &mut Fx, at: PointEpx| -> gogo_ui::MouseCursor {
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
        fx.frame();
        fx.input.mouse_cursor()
    };
    assert_eq!(fx.input.mouse_cursor(), gogo_ui::MouseCursor::Arrow, "before the mouse came");
    // "terms" on the first line, "privacy" on the third.
    let (terms, privacy): (PointEpx, PointEpx) = (fx.at(10.0, 0.0, 0.0), fx.at(2.0, 2.0, 0.0));
    assert_eq!(hover(&mut fx, terms), gogo_ui::MouseCursor::Hand, "over `terms`");
    // "Read" is no link's.
    let read: PointEpx = fx.at(1.0, 0.0, 0.0);
    assert_eq!(hover(&mut fx, read), gogo_ui::MouseCursor::Arrow, "over \"Read\"");
    assert_eq!(hover(&mut fx, privacy), gogo_ui::MouseCursor::Hand, "over `privacy`");
    fx.input.unhover(&fx.page, &mut fx.rt);
    assert_eq!(fx.input.mouse_cursor(), gogo_ui::MouseCursor::Arrow, "the mouse left");
}
