//! The keys an Input does not use (Up, Down, Page Up, Page Down): with
//! `unused_keys_to=` they pick the rows of a List or a Tree, with
//! `on:key=` the field hears them (and every Enter). Either way the field
//! keeps the keyboard and its typing.

use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventKind, EventList, Input, Key, Mods, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::runtime::{FOCUSED, Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{KeptFrame, PointEpx, compile};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 600.0);

/// A field over a List of rows 20 epx tall, five in view, and a second
/// field that sends its keys nowhere.
const PAGE: &str = "View v {
    Column halign=left, valign=top {
        Input field width=200, height=30, unused_keys_to=files
        List files width=200, height=100, select=one, on:change=Picked {
            empty { }
            repeat rows by $item.id {
                ListItem height=20 { Label text=$item.id }
            }
        }
        Input plain width=200, height=30
    }
}";

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    now: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt: Runtime = Runtime::new(&page);
        let mut fx: Fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), now: 0.0 };
        fx.frame();
        fx
    }

    /// Hands the repeat `rows` the rows `r0` to `r<count - 1>`.
    fn rows(&mut self, repeat: &str, count: usize) {
        let items: Vec<Item> = (0..count).map(|at| Item::Record(vec![("id".to_string(), ItemValue::Str(format!("r{at}")))])).collect();
        let repeat: NodeId = self.id(repeat);
        self.rt.set_items(&mut self.page, repeat, &items).expect("the rows fit");
        self.frame();
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no `{name}`"))
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    fn click(&mut self, node: NodeId) {
        let at: PointEpx = self.rect(node).center();
        for phase in [Phase::Down, Phase::Up] {
            self.now += 1.0;
            self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t: self.now, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
            self.frame();
        }
    }

    fn key(&mut self, key: Key) -> EventList {
        self.key_with(key, Mods::NONE)
    }

    fn key_with(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    /// The key of the row picked in `list`.
    fn picked(&self, list: &str) -> Option<String> {
        match self.rt.selected_keys(&self.page, self.id(list)).first() {
            Some(ItemKey::Str(key)) => Some(key.clone()),
            _ => None,
        }
    }

    fn text(&self, node: &str) -> String {
        self.rt.text_of(&self.page, self.id(node)).unwrap_or_default().to_string()
    }

    /// The row of `list` with key `key`, in view now.
    fn row_in_view(&self, list: &str, key: &str) -> bool {
        let list: NodeId = self.id(list);
        let wanted: ItemKey = ItemKey::Str(key.to_string());
        let view: RectEpx = self.rect(list);
        self.rt.list_rows(&self.page, list).into_iter().find(|row| self.rt.item_key(&self.page, *row) == Some(&wanted)).is_some_and(|row| {
            let at: RectEpx = self.rect(row);
            at.y >= view.y && at.bottom() <= view.bottom()
        })
    }
}

/// With the keyboard in a field that sends its unused keys to a List,
/// Down picks the first row, then the next, Up the one before, and Page
/// Down a view's length, the row scrolled into view; each changed pick
/// raises the List's `change`. The field keeps the keyboard, its typing
/// and its Left and Right. A field with no `unused_keys_to=` moves the
/// keyboard on Up, as always.
///
/// Red when a key moves the keyboard out of the field, picks no row or
/// another, leaves the row out of view, raises no `change`, or the field
/// loses its typing or its caret's keys.
#[test]
fn a_fields_unused_keys_pick_the_rows_of_its_list() {
    let mut fx: Fx = Fx::new(PAGE);
    fx.rows("rows", 20);
    let field: NodeId = fx.id("field");
    fx.click(field);
    fx.key(Key::Char('a'));
    let events: EventList = fx.key(Key::Down);
    assert_eq!(fx.picked("files").as_deref(), Some("r0"), "Down with none picked: the first");
    assert!(events.iter().any(|event| matches!(event.kind, EventKind::Change(_))), "the List's change: {events:?}");
    fx.key(Key::Down);
    fx.key(Key::Down);
    fx.key(Key::Up);
    assert_eq!(fx.picked("files").as_deref(), Some("r1"), "Down, Down, Up");
    assert!(fx.rt.has(field, FOCUSED) && fx.input.focused() == Some(field), "the field keeps the keyboard");
    fx.key(Key::Up);
    assert!(fx.key(Key::Up).is_empty() && fx.picked("files").as_deref() == Some("r0"), "no row above the first: nothing");
    // Five rows in view: from r0, the last whole in view, then a view on.
    fx.key(Key::PageDown);
    assert_eq!(fx.picked("files").as_deref(), Some("r4"), "Page Down: the last row in view");
    fx.key(Key::PageDown);
    assert_eq!(fx.picked("files").as_deref(), Some("r9"), "Page Down again: a view's length on");
    assert!(fx.row_in_view("files", "r9"), "scrolled into view");
    for _ in 0..12 {
        fx.key(Key::Down);
    }
    assert!(fx.picked("files").as_deref() == Some("r19") && fx.row_in_view("files", "r19"), "the last, in view");
    fx.key(Key::PageUp);
    assert_eq!(fx.picked("files").as_deref(), Some("r15"), "Page Up: the first row in view");
    // Typing and the caret's keys stay the field's.
    fx.key(Key::Char('b'));
    fx.key(Key::Left);
    fx.key(Key::Char('x'));
    assert_eq!(fx.text("field"), "axb", "typed, the caret moved left");
    // A field that names no list: Up moves the keyboard.
    let plain: NodeId = fx.id("plain");
    fx.click(plain);
    fx.key(Key::Up);
    assert_ne!(fx.input.focused(), Some(plain), "Up leaves a field that sends its keys nowhere");
    assert_eq!(fx.picked("files").as_deref(), Some("r15"), "and picks nothing");
}

/// The events a key raised, in order, in words: `change`, `key Enter`,
/// `key Enter shift`, etc.
fn said(events: &EventList) -> Vec<String> {
    events
        .iter()
        .map(|event| match &event.kind {
            EventKind::Change(_) => "change".to_string(),
            EventKind::Key { key, mods } => format!("key {key:?}{}", if mods.shift { " shift" } else { "" }),
            other => format!("{other:?}"),
        })
        .collect()
}

/// A field with `on:key=` hears every Enter, Shift told apart, after a
/// `change` when the text changed, and the keys it does not use (Up,
/// Down, Page Up, Page Down), keeping the keyboard and its typing. A
/// field without the line hears Enter only as `change`, once per new
/// text, and Up moves the keyboard on.
///
/// Red when a second Enter on the same text raises nothing, Shift is
/// lost, `key` comes before `change`, an arrow leaves the field or raises
/// nothing, or a field without the line raises `key`.
#[test]
fn a_field_with_on_key_hears_every_enter_and_its_unused_keys() {
    let mut fx: Fx = Fx::new("View v {
    Column halign=left, valign=top {
        Input field width=200, height=30, on:key=Stepped, on:change=Committed
        Input plain width=200, height=30, on:change=Committed
    }
}");
    let field: NodeId = fx.id("field");
    fx.click(field);
    fx.key(Key::Char('a'));
    assert_eq!(said(&fx.key(Key::Enter)), ["change", "key Enter"], "a new text: change, then key");
    assert_eq!(said(&fx.key(Key::Enter)), ["key Enter"], "the same text again: key alone");
    assert_eq!(said(&fx.key_with(Key::Enter, Mods::SHIFT)), ["key Enter shift"], "Shift+Enter");
    for k in [Key::Down, Key::Up, Key::PageDown, Key::PageUp] {
        assert_eq!(said(&fx.key(k)), [format!("key {k:?}")], "{k:?}");
        assert!(fx.rt.has(field, FOCUSED) && fx.input.focused() == Some(field), "{k:?}: the field keeps the keyboard");
    }
    fx.key(Key::Char('b'));
    assert_eq!(fx.text("field"), "ab", "typing goes on");
    let plain: NodeId = fx.id("plain");
    fx.click(plain);
    fx.key(Key::Char('c'));
    assert_eq!(said(&fx.key(Key::Enter)), ["change"], "no `on:key=`: change alone");
    assert!(fx.key(Key::Enter).is_empty(), "no `on:key=`, the same text: nothing");
    fx.key(Key::Up);
    assert_ne!(fx.input.focused(), Some(plain), "Up leaves a field without the line");
}

/// In a widget used twice, each field sends its keys to its own List.
///
/// Red when the name is looked up in the page and not in the widget's
/// body: the second field would pick in the first one's List.
#[test]
fn a_widgets_field_picks_in_its_own_list() {
    let mut fx: Fx = Fx::new("widget Picker {
    signal typed
    Column halign=left, valign=top {
        Input field width=200, height=30, unused_keys_to=files, on:edit=emit(typed)
        List files width=200, height=60, select=one {
            empty { }
            repeat rows by $item.id { ListItem height=20 { Label text=$item.id } }
        }
    }
}
View v {
    Column halign=left, valign=top {
        Picker one
        Picker two
    }
}");
    fx.rows("one/rows", 3);
    fx.rows("two/rows", 3);
    let field: NodeId = fx.id("two/field");
    fx.click(field);
    fx.key(Key::Down);
    fx.key(Key::Down);
    assert_eq!((fx.picked("one/files"), fx.picked("two/files").as_deref()), (None, Some("r1")), "its own List");
}

/// The build refuses `unused_keys_to=` naming no List or Tree, written as
/// a string, or in a `when`, each with G2039, and on any kind but an
/// Input with G2002.
///
/// Red when one of them builds.
#[test]
fn unused_keys_to_names_a_list_or_a_tree() {
    let codes = |line: &str| -> Vec<String> {
        let src: String = format!("View v {{\n    Column {{\n        Label note text=\"a\"\n        List files {{ empty {{ }} repeat rows by $item.id {{ ListItem {{ Label text=$item.id }} }} }}\n        {line}\n    }}\n}}");
        compile(&src, &|_| None).diags.iter().map(|diag| diag.code.to_string()).collect()
    };
    assert!(codes("Input f unused_keys_to=files").is_empty(), "a List: {:?}", codes("Input f unused_keys_to=files"));
    for (line, code) in [
        ("Input f unused_keys_to=nothing", "G2039"),
        ("Input f unused_keys_to=note", "G2039"),
        ("Input f unused_keys_to=\"files\"", "G2039"),
        ("Input f { when focused unused_keys_to=files }", "G2039"),
        ("Label f text=\"x\", unused_keys_to=files", "G2002"),
    ] {
        assert!(codes(line).iter().any(|got| got == code), "{line}: {:?}", codes(line));
    }
}
