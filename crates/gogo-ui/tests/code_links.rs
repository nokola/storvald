//! A press on the words of a link code wrote in a Label's rich text
//! (`RichText::push_link`): the Label's `on:run_activate=` handler gets
//! the link's id, and the link's address is handed out for a host to open
//! (docs/todo-richtext.md, RT10).
//!
//! `FixedAdvance` lays the letters out: 8.25 epx a letter at the default
//! size, 18.75 epx a line, from the text box's top left.

use gogo_ui::emit::emit_rust;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::Action;
use gogo_ui::rich::{LinkId, RichText, TextFormat};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, EventKind, EventList, Input, KeptFrame, NodeId, Page, Phase, Touch, compile, has_errors, input_boxes};
use gogo_ui::{Epx, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// One letter of `FixedAdvance` at the default size.
const LETTER: f32 = 8.25;
/// One line of `FixedAdvance` at the default size.
const LINE: f32 = 18.75;

const PAGE: &str = "View v { Column col halign=left, valign=top { Label status on:run_activate=retry } }";

/// The address of the second link.
const WHY: &str = "https://example.com/why";

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    now: f64,
}

impl Fx {
    /// `PAGE`, its Label showing "Not sent. Try again or read why." with
    /// "Try again" link 7 (columns 10 to 18) and "read why" link 8
    /// (columns 23 to 30), the second with an address.
    fn new() -> Fx {
        let c = compile(PAGE, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), now: 0.0 };
        let mut text: RichText = RichText::new();
        text.push("Not sent. ");
        text.push_link("Try again", LinkId(7), &link_format());
        text.push(" or ");
        text.push_link("read why", LinkId(8), &link_format());
        text.set_link_url(LinkId(8), WHY);
        text.push(".");
        fx.write(&text);
        fx
    }

    fn write(&mut self, text: &RichText) {
        let status: NodeId = self.id("status");
        self.rt.set_rich(&mut self.page, status, text.as_rich_str());
        self.frame();
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// The middle of letter `column` of the Label's first line.
    fn at(&self, column: f32) -> PointEpx {
        let r: RectEpx = self.kept.rects()[self.id("status").index()];
        PointEpx { x: r.x + Epx((column + 0.5) * LETTER), y: r.y + Epx(0.5 * LINE) }
    }

    fn touch(&mut self, touch: Touch) -> EventList {
        self.now += 1.0;
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { t: self.now, ..touch });
        self.frame();
        events
    }

    /// A finger's down at `down` and its lift at `up`.
    fn press(&mut self, down: PointEpx, up: PointEpx) -> EventList {
        let mut events: EventList = self.touch(Touch { phase: Phase::Down, at: down, id: 1, ..Touch::PLAIN });
        events.extend(self.touch(Touch { phase: Phase::Up, at: up, id: 1, ..Touch::PLAIN }));
        events
    }

    /// The `run_activate`s among `events`: each one's node, link and
    /// handler.
    fn run_activates(&self, events: &EventList) -> Vec<(String, LinkId, Option<String>)> {
        events
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::RunActivate(link) => {
                    let handler: Option<String> = match event.action {
                        Some(Action::Named(id)) => Some(self.page.str(id).to_string()),
                        _ => None,
                    };
                    Some((self.page.str(self.page.nodes[event.node].name).to_string(), link, handler))
                }
                _ => None,
            })
            .collect()
    }
}

fn link_format() -> TextFormat {
    TextFormat { is_underlined: true, ..TextFormat::PLAIN }
}

/// A tap on a link's words sends its id to the Label's handler; a tap on
/// the other words sends nothing.
///
/// Red when the frame keeps no place for code's links, a hit on them is
/// not the Label's, or the event loses the link's id.
#[test]
fn a_tap_on_a_code_link_sends_its_id_to_the_labels_handler() {
    let mut fx: Fx = Fx::new();
    let retry = |link: u32| vec![("status".to_string(), LinkId(link), Some("retry".to_string()))];
    let events: EventList = fx.press(fx.at(12.0), fx.at(12.0));
    assert_eq!(fx.run_activates(&events), retry(7), "\"Try again\"");
    let events: EventList = fx.press(fx.at(25.0), fx.at(25.0));
    assert_eq!(fx.run_activates(&events), retry(8), "\"read why\"");
    let events: EventList = fx.press(fx.at(2.0), fx.at(2.0));
    assert_eq!(fx.run_activates(&events), vec![], "\"Not\" is no link");
}

/// A Label is one of the boxes that take the mouse while it has a link.
///
/// Red when a tool that shows what takes the mouse leaves out a Label with a
/// link or shows one of plain words, or a Label written again without its links
/// still takes a press where one was.
#[test]
fn a_label_with_a_link_takes_the_mouse() {
    let mut fx: Fx = Fx::new();
    let mut boxes: Vec<NodeId> = Vec::new();
    input_boxes(&fx.page, fx.kept.frame(), &mut boxes);
    assert_eq!(boxes, [fx.id("status")]);
    let mut plain: RichText = RichText::new();
    plain.push("Sent. Nothing to try again.");
    fx.write(&plain);
    input_boxes(&fx.page, fx.kept.frame(), &mut boxes);
    assert!(boxes.is_empty(), "{boxes:?}");
    let events: EventList = fx.press(fx.at(12.0), fx.at(12.0));
    assert_eq!(fx.run_activates(&events), vec![], "where \"Try again\" was");
}

/// A press on one link lifted on another takes neither, as a finger
/// lifted off a Button does.
///
/// Red when a lift fires whichever link is under it.
#[test]
fn a_press_on_a_code_link_lifted_on_another_takes_nothing() {
    let mut fx: Fx = Fx::new();
    let events: EventList = fx.press(fx.at(12.0), fx.at(25.0));
    assert_eq!(fx.run_activates(&events), vec![]);
}

/// The runtime hands out a link's address for a host to open; a link
/// with none has none; a Label whose text code set plain afterwards has
/// no link left to press.
///
/// Red when an address is lost on the page's copy, or a plain text keeps
/// the old links' places.
#[test]
fn a_code_links_address_is_handed_out_and_a_plain_text_has_no_links() {
    let mut fx: Fx = Fx::new();
    let status: NodeId = fx.id("status");
    assert_eq!(fx.rt.link_url(&fx.page, status, LinkId(8)), Some(WHY));
    assert_eq!(fx.rt.link_url(&fx.page, status, LinkId(7)), None);
    fx.rt.set_text(&mut fx.page, status, "Sent, nothing to try again.");
    fx.frame();
    assert_eq!(fx.rt.link_url(&fx.page, status, LinkId(8)), None);
    let events: EventList = fx.press(fx.at(12.0), fx.at(12.0));
    assert_eq!(fx.run_activates(&events), vec![], "where \"Try again\" was");
}

/// A rich text written again moves its links with their words, even
/// when the Label keeps its size.
///
/// Red when the frame keeps the places of the words written before.
#[test]
fn a_code_link_written_again_moves_with_its_words() {
    let mut fx: Fx = Fx::new();
    let retry = |link: u32| vec![("status".to_string(), LinkId(link), Some("retry".to_string()))];
    // As many letters as before: "Try again or read why. Not sent."
    let mut text: RichText = RichText::new();
    text.push_link("Try again", LinkId(7), &link_format());
    text.push(" or ");
    text.push_link("read why", LinkId(8), &link_format());
    text.push(". Not sent.");
    fx.write(&text);
    let events: EventList = fx.press(fx.at(2.0), fx.at(2.0));
    assert_eq!(fx.run_activates(&events), retry(7), "\"Try\" now starts the line");
    let events: EventList = fx.press(fx.at(14.0), fx.at(14.0));
    assert_eq!(fx.run_activates(&events), retry(8), "\"read\" moved left");
    let events: EventList = fx.press(fx.at(25.0), fx.at(25.0));
    assert_eq!(fx.run_activates(&events), vec![], "\"Not\" is no link");
}

/// `on:run_activate=` is a Label's word, and its handler carries the link
/// pressed.
///
/// Red when another kind takes the line, or the build's handler drops
/// the link.
#[test]
fn run_activate_is_a_labels_and_its_handler_carries_the_link() {
    let button = compile("View v { Button b text=\"x\", on:run_activate=retry }", &|_| None);
    assert!(button.diags.iter().any(|diag| diag.code == "G0072"), "{:#?}", button.diags);
    let label = compile(PAGE, &|_| None);
    let rust: String = emit_rust(&label.page, "status_page").expect("emits");
    assert!(rust.contains("Retry(gogo_ui::LinkId)"), "{rust}");
    assert!(rust.contains("gogo_ui::EventKind::RunActivate(v) => Some(Handler::Retry(*v))"), "{rust}");
}

/// The mouse shows the hand over the words of a link code wrote, and the
/// arrow over the Label's other words.
///
/// Red when the mouse keeps the arrow over a code link's words.
#[test]
fn the_mouse_shows_a_hand_over_a_code_links_words() {
    let mut fx: Fx = Fx::new();
    // "Try again" is columns 10 to 18; "Not sent." before it is no link.
    let (link, plain): (PointEpx, PointEpx) = (fx.at(12.0), fx.at(2.0));
    fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), link);
    assert_eq!(fx.input.mouse_cursor(), gogo_ui::MouseCursor::Hand, "over \"Try again\"");
    fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), plain);
    assert_eq!(fx.input.mouse_cursor(), gogo_ui::MouseCursor::Arrow, "over \"Not sent.\"");
}
