//! A `Surface` with `on:key=`: it takes the keyboard at a press on it and
//! hears every key, as a terminal's program needs.

use gogo_ui::layout::FixedAdvance;
use gogo_ui::runtime::Runtime;
use gogo_ui::{Buttons, Draw, EventKind, EventList, Input, KeptFrame, Key, Mods, NodeId, Page, Phase, PointEpx, RectEpx, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 400.0);

/// Two tabs, a Surface under them that hears the keys (`words` end its
/// line), and a button.
fn source(words: &str) -> String {
    format!("View v {{ Column {{ Tabs tabs on:close=Closed {{ layout Row {{ Tab one {{ Label text=\"One\" }}; Tab two {{ Label text=\"Two\" }} }} }} Surface grid draw=commands, width=200, height=100, interactive=true, on:pointer=Pressed{words}; Button under text=\"ok\", width=80, height=30 }} }}")
}

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(words: &str) -> Fx {
        let compiled = compile(&source(words), &|_| None);
        assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let rt: Runtime = Runtime::new(&compiled.page);
        let mut fx: Fx = Fx { page: compiled.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn press(&mut self, name: &str) {
        let at: PointEpx = self.kept.rects()[self.id(name).index()].center();
        for (phase, buttons) in [(Phase::Down, Buttons::PRIMARY), (Phase::Up, Buttons::NONE)] {
            self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, 0.0, buttons));
        }
        self.frame();
    }

    fn key(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    /// Whether the Surface alone hears `key`.
    fn is_heard(&mut self, key: Key, mods: Mods) -> bool {
        let grid: NodeId = self.id("grid");
        let events: EventList = self.key(key, mods);
        events.len() == 1 && events[0].node == grid && events[0].kind == EventKind::Key { key, mods } && events[0].action.is_some()
    }
}

/// Every key goes to the Surface's code, those a control, a page's tabs or
/// the host have a use for too, and the keyboard stays with it.
#[test]
fn a_surface_hears_every_key() {
    let mut fx: Fx = Fx::new(", on:key=Typed");
    assert!(!fx.input.takes_every_key(&fx.page), "nothing has the keyboard");
    fx.press("grid");
    let grid: NodeId = fx.id("grid");
    assert_eq!(fx.input.focused(), Some(grid), "a press gives it the keyboard");
    assert!(fx.input.takes_every_key(&fx.page));
    for key in [Key::Char('a'), Key::Char(' '), Key::Enter, Key::Tab, Key::TabBack, Key::Escape, Key::Insert, Key::F(5), Key::Up, Key::Left, Key::Home, Key::PageDown, Key::Backspace, Key::Delete] {
        assert!(fx.is_heard(key, Mods::NONE), "{key:?}");
    }
    assert!(fx.is_heard(Key::Char('w'), Mods::CTRL), "Ctrl+W closes no tab: a shell deletes a word with it");
    assert!(fx.is_heard(Key::Char('c'), Mods::CTRL) && fx.is_heard(Key::Tab, Mods::ALT));
    assert_eq!(fx.input.focused(), Some(grid));

    // The one key that goes by: the way to another tab.
    let two: NodeId = fx.id("two");
    let events: EventList = fx.key(Key::Tab, Mods::CTRL);
    assert!(events.iter().all(|event| event.node != grid) && events.iter().any(|event| event.node == two), "{events:?}");
}

/// Without `on:key=` a Surface takes no keyboard; a press on it takes it from
/// the control that had it. `keyboard_target=off` takes it out too.
#[test]
fn a_surface_with_no_key_line_takes_no_keyboard() {
    for words in ["", ", on:key=Typed, keyboard_target=off"] {
        let mut fx: Fx = Fx::new(words);
        fx.press("under");
        assert_eq!(fx.input.focused(), Some(fx.id("under")));
        fx.press("grid");
        assert_eq!(fx.input.focused(), None, "{words}");
        assert!(!fx.input.takes_every_key(&fx.page));
    }
}

/// Tab reaches it as any control, and a disabled one hears nothing.
#[test]
fn tab_reaches_it() {
    let mut fx: Fx = Fx::new(", on:key=Typed");
    fx.press("under");
    fx.key(Key::TabBack, Mods::NONE);
    let grid: NodeId = fx.id("grid");
    assert_eq!(fx.input.focused(), Some(grid));
    fx.rt.set_state(grid, gogo_ui::runtime::DISABLED, true);
    assert!(fx.key(Key::Char('a'), Mods::NONE).is_empty());
}
