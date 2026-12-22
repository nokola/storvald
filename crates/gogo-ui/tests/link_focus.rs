//! The keyboard on a link in a text (`Runtime::focused_link`): Tab goes from
//! link to link, Enter presses the one it is on, a ring says which.

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::rich::{LinkId, Tap};
use gogo_ui::{AccessAsk, Draw, Epx, EventKind, Input, KeptFrame, Key, Mods, NodeId, Page, PointEpx, Runtime, access::ReadAt, compile};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        if self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.016);
        }
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    /// Returns what the key raised.
    fn key(&mut self, key: Key) -> Vec<(NodeId, EventKind)> {
        let heard = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, Mods::NONE);
        self.frame();
        self.frame();
        heard.into_iter().map(|event| (event.node, event.kind)).collect()
    }

    /// Where the keyboard is after `key`: a name, and the link in it.
    fn after(&mut self, key: Key) -> (String, Option<Tap>) {
        self.key(key);
        let node: NodeId = self.input.focused().expect("something has it");
        assert!(self.rt.focused_link().is_none_or(|(text, _)| text == node), "the link of what has the focus");
        (self.page.str(self.page.nodes[node].name).to_string(), self.rt.focused_link().map(|(_, link)| link))
    }

    /// The boxes with a border and nothing in them: the rings.
    fn rings(&self) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| match draw {
            Draw::Quad { rect, border, color, .. } if *border > Epx::ZERO && color.0[3] == 0 => Some(*rect),
            _ => None,
        }).collect()
    }
}

/// Tab goes to each link of a sentence, to the box after it, and round;
/// Shift+Tab the same way back. The arrows pass a sentence by.
///
/// Red when a link is reached by the mouse alone.
#[test]
fn tab_goes_from_link_to_link_of_a_sentence() {
    let mut fx = Fx::new(
        r#"
View v {
    Column halign=left, valign=top {
        Button first text="First", height=30
        Label note text=rich"Read the [**terms** of use](terms) and the [help](help)." {
            Run terms on:activate=Terms
            Run help url="https://example.com/help"
        }
        Label plain text=rich"**Bold** words"
        Label hidden visibility=gone, text=rich"See [more](more)" {
            Run more on:activate=More
        }
        Button last text="Last", height=30
    }
}
"#,
    );
    let (terms, help): (NodeId, NodeId) = (fx.id("terms"), fx.id("help"));
    let on = |name: &str, link: Option<NodeId>| (name.to_string(), link.map(Tap::Run));
    let round = [on("first", None), on("note", Some(terms)), on("note", Some(help)), on("last", None)];
    for stop in round.iter().chain(&round) {
        assert_eq!(fx.after(Key::Tab), *stop);
    }
    for stop in round.iter().rev().skip(1).chain(round.iter().rev()) {
        assert_eq!(fx.after(Key::TabBack), *stop);
    }
    assert_eq!(fx.after(Key::Tab), on("note", Some(terms)));
    assert_eq!(fx.key(Key::Enter), [(terms, EventKind::Activate)], "as a click on it");
    assert_eq!(fx.key(Key::Char(' ')), []);
    assert_eq!(fx.input.read_at(&fx.rt), Some(ReadAt { node: terms, link: None }), "a reader is at the link");
    assert_eq!(fx.after(Key::Down), on("last", None));
    assert_eq!(fx.key(Key::Enter), [(fx.id("last"), EventKind::Activate)]);
    assert_eq!(fx.after(Key::Up), on("first", None), "an arrow goes from control to control");
}

/// The ring is around the whole link, on each line it is folded onto, and
/// goes as the keyboard does.
#[test]
fn a_ring_is_around_the_link() {
    let mut fx = Fx::new(
        r#"
View v {
    Column halign=left, valign=top {
        Label note wrap=true, width=120, text=rich"Read the [terms **of** use](terms) and [privacy](privacy) now." {
            Run terms on:activate=Terms
            Run privacy on:activate=Privacy
        }
        Button last text="Last", height=30
    }
}
"#,
    );
    // "Read the terms" / "of use and" / "privacy now.": 8.25 epx a letter,
    // 18.75 epx a line, the ring 3 epx beside the letters and 2 over the line.
    let ring = |x: f32, line: f32, letters: f32| RectEpx::new(x * 8.25 - 3.0, line * 18.75 - 2.0, letters * 8.25 + 6.0, 22.75);
    assert_eq!(fx.rings(), []);
    fx.key(Key::Tab);
    let rings: Vec<RectEpx> = fx.rings();
    assert_eq!(rings.len(), 2, "{rings:?}");
    assert_eq!(rings[1], ring(0.0, 1.0, 6.0), "the bold words with the others");
    assert_eq!((rings[0].x, rings[0].y), (ring(9.0, 0.0, 5.0).x, Epx(-2.0)));
    fx.key(Key::Tab);
    assert_eq!(fx.rings(), [ring(0.0, 2.0, 7.0)]);
    fx.key(Key::Tab);
    assert_eq!(fx.input.focused(), Some(fx.id("last")));
    assert_eq!(fx.rings(), []);
}

/// A Document is a stop itself, for its keys, then each link of it in view:
/// one out of view is reached once it is scrolled there. Shift+Tab comes to
/// its last link. A link half in view is scrolled into it.
///
/// Red when Tab goes through every link of a long chat before the box under
/// it.
#[test]
fn tab_goes_to_the_links_of_a_document_in_view() {
    let mut fx = Fx::new("View v {\n Column {\n  Document doc width=fill, height=200, on:run_activate=Open\n  Input message width=300\n }\n}");
    let doc: NodeId = fx.id("doc");
    let text: String = (0..60).map(|at| format!("Line {at} has [a link](https://example.com/{at}) in it.\n\n")).collect();
    fx.rt.set_markdown(&mut fx.page, doc, &text);
    fx.frame();
    fx.frame();
    let on = |name: &str, link: Option<u32>| (name.to_string(), link.map(|link| Tap::Link(LinkId(link))));
    assert_eq!(fx.after(Key::Tab), on("doc", None));
    let mut last: u32 = 0;
    for link in 0..60 {
        let place = fx.after(Key::Tab);
        if place == on("message", None) {
            break;
        }
        assert_eq!(place, on("doc", Some(link)));
        last = link;
    }
    assert!((3..15).contains(&last), "{last}");
    let is_whole = |fx: &Fx| fx.rings().iter().all(|ring| ring.y >= fx.kept.rects()[doc.index()].y - Epx(2.01) && ring.bottom() <= fx.kept.rects()[doc.index()].bottom() + Epx(2.01));
    let (place, _) = fx.after(Key::TabBack);
    assert_eq!((place.as_str(), is_whole(&fx), fx.rings().len()), ("doc", true, 1), "{:?}", fx.rings());
    let Some((_, Tap::Link(LinkId(back)))) = fx.rt.focused_link() else { panic!("Shift+Tab comes to a link") };
    assert!(back >= last, "{back} after {last}");
    assert_eq!(fx.key(Key::Enter), [(doc, EventKind::RunActivate(LinkId(back)))]);

    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(1000.0) });
    fx.frame();
    fx.frame();
    assert_eq!(fx.rings(), [], "it scrolled out of view");
    assert_eq!(fx.key(Key::Enter), [], "and is not pressed");
    let Some(Tap::Link(LinkId(next))) = fx.after(Key::Tab).1 else { panic!("a link") };
    assert!(next > last + 5, "the first in view: {next}");
    for link in (0..next).rev() {
        let place = fx.after(Key::TabBack);
        if place == on("doc", None) {
            break;
        }
        assert_eq!(place, on("doc", Some(link)));
    }
    assert_eq!(fx.after(Key::TabBack), on("message", None), "from the text itself, round to the last");
}

/// A reader puts the keyboard on a link, and is told that it is there.
#[test]
fn a_reader_puts_the_keyboard_on_a_link() {
    let mut fx = Fx::new("View v {\n Column {\n  Document doc width=fill, height=200, on:run_activate=Open\n  Label note text=rich\"Get [help](help)\" {\n   Run help on:activate=Help\n  }\n }\n}");
    let (doc, note, help): (NodeId, NodeId, NodeId) = (fx.id("doc"), fx.id("note"), fx.id("help"));
    fx.rt.set_markdown(&mut fx.page, doc, "One [a](https://example.com/a) and [b](https://example.com/b).");
    fx.frame();
    fx.frame();
    fx.input.carry_out_ask(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, doc, &AccessAsk::FocusLink(LinkId(1)));
    assert_eq!((fx.input.focused(), fx.rt.focused_link()), (Some(doc), Some((doc, Tap::Link(LinkId(1))))));
    assert_eq!(fx.input.read_at(&fx.rt), Some(ReadAt { node: doc, link: Some(LinkId(1)) }));
    fx.input.carry_out_ask(&mut fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, help, &AccessAsk::Focus);
    assert_eq!((fx.input.focused(), fx.rt.focused_link()), (Some(note), Some((note, Tap::Run(help)))));
}

/// The arrows, the page keys, Home and End scroll a Document that has the
/// keyboard, and a link further down is reached after them. One that shows whole
/// leaves the arrows to go to the next box, and one that is typed in keeps them
/// for its caret.
///
/// Red when a person with the keyboard alone reads the first lines only.
#[test]
fn keys_scroll_a_document_that_is_read() {
    let mut fx = Fx::new("View v {\n Column {\n  Document doc width=fill, height=200, on:run_activate=Open\n  Document typed width=fill, height=200, editable=true\n  Input message width=300\n }\n}");
    let (doc, typed): (NodeId, NodeId) = (fx.id("doc"), fx.id("typed"));
    let text: String = (0..60).map(|at| format!("Line {at} has [a link](https://example.com/{at}) in it.\n\n")).collect();
    fx.rt.set_markdown(&mut fx.page, doc, &text);
    fx.rt.set_text(&mut fx.page, typed, &text);
    fx.frame();
    fx.frame();
    assert_eq!(fx.after(Key::Tab).0, "doc");
    let at = |fx: &mut Fx, key: Key| -> f32 {
        assert_eq!(fx.after(key).0, "doc");
        fx.rt.scroll_of(doc).y.0
    };
    assert_eq!([Key::Up, Key::Down, Key::Down, Key::Up, Key::PageDown, Key::PageDown, Key::PageUp, Key::Home].map(|key| at(&mut fx, key)), [0.0, 48.0, 96.0, 48.0, 200.0, 352.0, 200.0, 0.0]);
    let end: f32 = at(&mut fx, Key::End);
    assert!(end > 1000.0 && end == at(&mut fx, Key::Down), "{end}: it stays in the text at its end");
    let Some(Tap::Link(LinkId(link))) = fx.after(Key::Tab).1 else { panic!("a link") };
    assert!(link > 45, "{link}");

    fx.rt.set_markdown(&mut fx.page, doc, "One line.");
    fx.frame();
    fx.frame();
    assert_eq!(fx.after(Key::Down).0, "typed", "it shows whole");
    fx.key(Key::Down);
    assert_eq!((fx.input.focused(), fx.rt.scroll_of(typed)), (Some(typed), PointEpx::ZERO), "its caret has the key");
}
