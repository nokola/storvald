//! `DropDown`: one of several in the room of one. What its box shows, how its
//! list opens, is picked from and closes, with the mouse, a finger and the
//! keys, where the list goes, rows from code, and what a build writes for it.

use gogo_ui::draw::{Draw, Mark};
use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_names};
use gogo_ui::input::{Buttons, Event, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Action, Kind, NO_NODE, NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{FOCUSED, Item, ItemValue, MENU_OPENED, Runtime, SELECTED};
use gogo_ui::{DropDown, Epx, KeptFrame, PickName, PointEpx, compile};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);

/// A drop-down between two Buttons, its widest row not the picked one.
const SIZES: &str = "View v {
    Column width=fill, height=fill {
        Button top text=\"Top\", height=30, on:activate=TopPressed
        DropDown size value=medium, on:change=SizePicked {
            Radio small text=\"Small\"
            Radio medium text=\"Mid\"
            Divider
            Radio large text=\"Larger than all\"
            Radio odd text=\"Odd\", disabled=true
            Radio most text=\"Most\"
        }
        Button after text=\"After\", height=30, on:activate=AfterPressed
    }
}
";

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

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
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    /// One frame, checked against the page drawn anew.
    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        assert_eq!(self.draws, gogo_ui::draw::draw(&self.page, self.kept.frame()), "what is drawn is what a page drawn anew shows");
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.node(name).index()]
    }

    /// What events say: the handler, and what a pick carries.
    fn heard(&self, events: &EventList) -> Vec<String> {
        let named = |event: &Event| match (event.action, event.kind) {
            (Some(Action::Named(name)), EventKind::Change(Value::VPick(place))) => Some(format!("{} {place}", self.page.str(name))),
            (Some(Action::Named(name)), _) => Some(self.page.str(name).to_string()),
            (None, _) => None,
            _ => Some(format!("{:?}", event.kind)),
        };
        events.iter().filter_map(named).collect()
    }

    fn touch(&mut self, touch: Touch) -> Vec<String> {
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, touch);
        let heard: Vec<String> = self.heard(&events);
        self.frame();
        heard
    }

    fn press(&mut self, at: PointEpx) -> Vec<String> {
        self.touch(Touch::mouse(Phase::Down, at, 1.0, Buttons::PRIMARY))
    }

    fn drag(&mut self, at: PointEpx) -> Vec<String> {
        self.touch(Touch::mouse(Phase::Move, at, 1.05, Buttons::PRIMARY))
    }

    fn lift(&mut self, at: PointEpx) -> Vec<String> {
        self.touch(Touch::mouse(Phase::Up, at, 1.1, Buttons::NONE))
    }

    fn click(&mut self, at: PointEpx) -> Vec<String> {
        let mut heard: Vec<String> = self.press(at);
        heard.extend(self.lift(at));
        heard
    }

    fn finger(&mut self, phase: Phase, at: PointEpx, t: f64) -> Vec<String> {
        self.touch(Touch { phase, at, t, id: 7, tool: Tool::Finger, ..Touch::PLAIN })
    }

    fn key(&mut self, k: Key, mods: Mods) -> Vec<String> {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, k, mods);
        let heard: Vec<String> = self.heard(&events);
        self.frame();
        heard
    }

    fn plain(&mut self, k: Key) -> Vec<String> {
        self.key(k, Mods::NONE)
    }

    fn shown_words(&self, node: NodeId) -> String {
        match self.kept.look().prop(&self.page, node, PropKey::Text) {
            Some(Value::VText { text, .. }) => self.page.str(text).to_string(),
            None => String::new(),
            other => panic!("words are a text: {other:?}"),
        }
    }

    /// The words the box of `name` shows.
    fn words(&self, name: &str) -> String {
        self.shown_words(self.node(name))
    }

    /// The rows that show, top to bottom.
    fn rows(&self) -> Vec<NodeId> {
        let mut rows: Vec<NodeId> = Vec::new();
        for node in self.page.node_ids().filter(|node| self.page.nodes[node.index()].is_drop_row) {
            let mut at: NodeId = node;
            let mut is_shown: bool = true;
            while at != NO_NODE {
                is_shown &= !self.kept.look().gone(&self.page, at);
                at = self.page.declared_parent(at);
            }
            if is_shown {
                rows.push(node);
            }
        }
        rows.sort_by(|one, two| self.kept.rects()[one.index()].y.0.total_cmp(&self.kept.rects()[two.index()].y.0));
        rows
    }

    fn row_words(&self) -> Vec<String> {
        self.rows().into_iter().map(|row| self.shown_words(row)).collect()
    }

    fn row(&self, words: &str) -> NodeId {
        self.rows().into_iter().find(|row| self.shown_words(*row) == words).unwrap_or_else(|| panic!("no row {words} among {:?}", self.row_words()))
    }

    fn middle_of_row(&self, words: &str) -> PointEpx {
        self.kept.rects()[self.row(words).index()].center()
    }

    /// The words of the row Enter takes.
    fn lit(&self) -> Option<String> {
        self.rows().into_iter().find(|row| self.rt.has(*row, FOCUSED)).map(|row| self.shown_words(row))
    }

    fn list_of(&self, name: &str) -> RectEpx {
        self.rect(&format!("{name}#list"))
    }

    fn focus(&mut self, name: &str) {
        for _ in 0..20 {
            if self.rt.has(self.node(name), FOCUSED) {
                return;
            }
            self.plain(Key::Tab);
        }
        panic!("Tab reaches no {name}");
    }
}

#[test]
fn the_box_shows_the_row_picked_and_is_as_wide_as_its_widest() {
    let mut fx = Fx::new("View v { DropDown size value=medium, halign=left, valign=top, on:change=SizePicked { Radio small text=\"Small\"; Radio medium text=\"Mid\"; Radio large text=\"Larger than all\" } }");
    assert_eq!(fx.words("size"), "Mid");
    let closed: RectEpx = fx.rect("size");
    let alone = Fx::new("View v { Label size text=\"Larger than all\", halign=left, valign=top }");
    assert!(closed.w > alone.rect("size").w, "the widest row fits beside the arrow: {closed:?}");
    assert!(fx.rows().is_empty(), "closed, no row shows");
    assert_eq!(fx.draws.iter().filter(|draw| matches!(draw, Draw::Mark { mark: Mark::Arrow, .. })).count(), 1);
    for (pick, words) in [("large", "Larger than all"), ("small", "Small")] {
        let row: NodeId = fx.node(pick);
        fx.rt.set_state(row, SELECTED, true);
        fx.frame();
        assert_eq!((fx.words("size").as_str(), fx.rect("size")), (words, closed), "a pick moves nothing beside it");
    }
    let row: NodeId = fx.node("small");
    fx.rt.set_state(row, SELECTED, false);
    fx.frame();
    assert_eq!((fx.words("size").as_str(), fx.rect("size")), ("", closed), "none picked");
}

#[test]
fn a_click_opens_the_list_and_a_click_on_a_row_picks_it() {
    let mut fx = Fx::new(SIZES);
    let on_it: PointEpx = fx.rect("size").center();
    let size: NodeId = fx.node("size");
    assert!(fx.press(on_it).is_empty() && fx.rt.has(size, MENU_OPENED), "open as the button goes down");
    assert_eq!(fx.row_words(), ["Small", "Mid", "Larger than all", "Odd", "Most"]);
    assert_eq!(fx.lit().as_deref(), Some("Mid"), "the one picked");
    assert!(fx.lift(on_it).is_empty() && fx.rt.is_menu_open(), "the lift on the box leaves it open");
    let marks: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| if let Draw::Mark { rect, mark: Mark::Check, .. } = draw { Some(*rect) } else { None }).collect();
    assert!(marks.len() == 1 && fx.kept.rects()[fx.row("Mid").index()].contains(marks[0].center()), "a check mark at the row picked: {marks:?}");
    let (list, size_box): (RectEpx, RectEpx) = (fx.list_of("size"), fx.rect("size"));
    assert!(list.y == size_box.bottom() && list.x == size_box.x && list.w >= size_box.w, "under the box: {list:?} {size_box:?}");
    let on_row: PointEpx = fx.middle_of_row("Small");
    assert_eq!(fx.click(on_row), ["SizePicked 0"]);
    assert!(!fx.rt.is_menu_open() && fx.rows().is_empty() && !fx.rt.has(size, MENU_OPENED), "picked: closed");
    assert_eq!(fx.words("size"), "Small");
    // The one that is picked already is no change.
    fx.click(on_it);
    let on_row: PointEpx = fx.middle_of_row("Small");
    assert!(fx.click(on_row).is_empty() && !fx.rt.is_menu_open());
    assert_eq!(fx.plain(Key::Down), ["SizePicked 1"], "a press on a row leaves the keyboard with the box");
}

#[test]
fn a_press_a_drag_and_a_lift_pick_in_one_go() {
    let mut fx = Fx::new(SIZES);
    let on_it: PointEpx = fx.rect("size").center();
    fx.press(on_it);
    let most: PointEpx = fx.middle_of_row("Most");
    fx.drag(most);
    assert_eq!(fx.lit().as_deref(), Some("Most"), "the row under the mouse is the one a lift picks");
    assert_eq!(fx.lift(most), ["SizePicked 4"]);
    assert!(!fx.rt.is_menu_open());
    // A lift beside the box and its list picks nothing, and closes it.
    fx.press(on_it);
    let beside = PointEpx::new(390.0, 290.0);
    fx.drag(beside);
    assert_eq!(fx.lit().as_deref(), Some("Most"), "beside the rows, the last one stays lit");
    assert!(fx.lift(beside).is_empty() && !fx.rt.is_menu_open());
    // One on a row that is off picks nothing, and the list stays.
    fx.press(on_it);
    let odd: PointEpx = fx.middle_of_row("Odd");
    fx.drag(odd);
    assert!(fx.lift(odd).is_empty() && fx.rt.is_menu_open());
    assert_eq!(fx.words("size"), "Most");
}

#[test]
fn a_press_beside_an_open_list_only_closes_it() {
    let mut fx = Fx::new(SIZES);
    let (on_it, top): (PointEpx, PointEpx) = (fx.rect("size").center(), fx.rect("top").center());
    fx.click(on_it);
    assert!(fx.click(top).is_empty(), "the Button under the press hears nothing");
    assert!(!fx.rt.is_menu_open());
    assert_eq!(fx.click(top), ["TopPressed"]);
    fx.click(on_it);
    assert!(fx.click(on_it).is_empty() && !fx.rt.is_menu_open(), "a click on its box closes it");
    // Back does too.
    fx.click(on_it);
    assert!(fx.input.hide_top_popup(&fx.page, &mut fx.rt).is_some_and(|events| events.is_empty()) && !fx.rt.is_menu_open());
}

#[test]
fn a_finger_opens_it_as_it_lifts_and_scrolls_over_it() {
    let src = "View v { Scroll all width=fill, height=fill { Column width=fill {
        DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" }
        Rectangle tall width=10, height=2000
    } } }";
    let mut fx = Fx::new(src);
    let at: PointEpx = fx.rect("size").center();
    fx.finger(Phase::Down, at, 1.0);
    assert!(!fx.rt.is_menu_open(), "it may be about to scroll");
    fx.finger(Phase::Up, at, 1.1);
    assert!(fx.rt.is_menu_open());
    let row: PointEpx = fx.middle_of_row("Large");
    fx.finger(Phase::Down, row, 2.0);
    assert_eq!(fx.finger(Phase::Up, row, 2.1), ["SizePicked 1"]);
    for (step, t) in [(0.0, 3.0), (20.0, 3.05), (60.0, 3.1)] {
        fx.finger(if t == 3.0 { Phase::Down } else { Phase::Move }, PointEpx::new(at.x.0, at.y.0 - step), t);
    }
    fx.finger(Phase::Up, PointEpx::new(at.x.0, at.y.0 - 60.0), 3.2);
    assert!(!fx.rt.is_menu_open() && fx.rt.scroll_of(fx.node("all")).y > Epx(10.0), "it scrolled the page");
}

#[test]
fn keys_pick_while_it_is_closed() {
    let mut fx = Fx::new(SIZES);
    fx.focus("size");
    assert_eq!(fx.plain(Key::Down), ["SizePicked 2"]);
    assert_eq!(fx.plain(Key::Down), ["SizePicked 4"], "past the line and the row that is off");
    assert!(fx.plain(Key::Down).is_empty(), "the last one: it goes around nothing");
    assert_eq!(fx.plain(Key::Home), ["SizePicked 0"]);
    assert!(fx.plain(Key::Up).is_empty());
    assert_eq!(fx.plain(Key::End), ["SizePicked 4"]);
    assert_eq!(fx.plain(Key::Char('m')), ["SizePicked 1"], "the next row that starts with it, around the end");
    assert_eq!(fx.plain(Key::Char('M')), ["SizePicked 4"]);
    assert!(fx.plain(Key::Char('o')).is_empty(), "a row that is off is passed over");
    assert!(fx.plain(Key::Char('x')).is_empty());
    assert_eq!(fx.words("size"), "Most");
    assert!(!fx.rt.is_menu_open());
    // Left and Right are no keys of its own: they go on to the next box.
    assert!(fx.rt.has(fx.node("size"), FOCUSED));
    fx.plain(Key::Tab);
    assert!(fx.rt.has(fx.node("after"), FOCUSED), "its rows are no stops of Tab");
    assert!(fx.page.nodes[fx.node("size").index()].focusable && !fx.page.nodes[fx.node("small").index()].focusable);
}

#[test]
fn keys_open_the_list_and_pick_in_it() {
    let mut fx = Fx::new(SIZES);
    let alt = Mods { shift: false, ctrl: false, alt: true };
    for (k, mods) in [(Key::Enter, Mods::NONE), (Key::Char(' '), Mods::NONE), (Key::Down, alt)] {
        fx.focus("size");
        assert!(fx.key(k, mods).is_empty() && fx.rt.is_menu_open(), "{k:?}");
        assert!(fx.plain(Key::Escape).is_empty() && !fx.rt.is_menu_open());
        assert!(fx.rt.has(fx.node("size"), FOCUSED), "the keyboard stays on it");
    }
    fx.plain(Key::Enter);
    assert!(fx.plain(Key::Down).is_empty(), "open, a key picks nothing yet");
    assert_eq!(fx.lit().as_deref(), Some("Larger than all"));
    fx.plain(Key::Char('s'));
    assert_eq!((fx.lit().as_deref(), fx.words("size").as_str()), (Some("Small"), "Mid"));
    assert_eq!(fx.plain(Key::Enter), ["SizePicked 0"]);
    assert!(!fx.rt.is_menu_open());
    fx.key(Key::Down, alt);
    fx.plain(Key::Down);
    assert!(fx.key(Key::Up, alt).is_empty() && !fx.rt.is_menu_open(), "the key that opens it closes it");
    assert_eq!(fx.words("size"), "Small", "with the pick from before");
}

/// A host offers each key to the menus first (`Input::menu_key`): an open list
/// takes it, a closed one leaves it to `Input::key`.
#[test]
fn an_open_list_takes_every_key_the_host_offers() {
    let mut fx = Fx::new(SIZES);
    fx.focus("size");
    let offer = |fx: &mut Fx, k: Key| fx.input.menu_key(&mut fx.page, &mut fx.rt, fx.kept.frame(), k, Mods::NONE).is_some();
    assert!(!offer(&mut fx, Key::Down) && fx.words("size") == "Mid");
    fx.plain(Key::Enter);
    assert!(offer(&mut fx, Key::Down) && offer(&mut fx, Key::Enter) && !fx.rt.is_menu_open());
    fx.frame();
    assert_eq!(fx.words("size"), "Larger than all");
}

/// `n` rows from code, each with its words and whether it is the one picked.
fn lines(n: usize, picked: usize) -> Vec<Item> {
    (0..n).map(|at| Item::Record(vec![("id".to_string(), ItemValue::Int(at as i64)), ("label".to_string(), ItemValue::Str(format!("{} row {at}", ["Red", "Green", "Blue"][at % 3]))), ("is_shown".to_string(), ItemValue::Bool(at == picked))])).collect()
}

const FROM_CODE: &str = "View v {
    Column width=fill, height=fill {
        gap 120
        DropDown colors halign=left {
            repeat rows by $item.id {
                Radio text=$item.label, selected=$item.is_shown, on:activate=ColorPicked
            }
        }
    }
}
";

#[test]
fn rows_from_code_are_the_rows_of_a_repeat() {
    let mut fx = Fx::new(FROM_CODE);
    assert_eq!(fx.words("colors"), "");
    let rows: NodeId = fx.node("rows");
    fx.rt.set_items(&mut fx.page, rows, &lines(3, 1)).unwrap();
    fx.frame();
    assert_eq!(fx.words("colors"), "Green row 1");
    let (narrow, at): (Epx, PointEpx) = (fx.rect("colors").w, fx.rect("colors").center());
    fx.click(at);
    assert_eq!(fx.row_words(), ["Red row 0", "Green row 1", "Blue row 2"]);
    let blue: NodeId = fx.row("Blue row 2");
    let on_it: PointEpx = fx.middle_of_row("Blue row 2");
    assert_eq!(fx.click(on_it), ["ColorPicked"]);
    assert_eq!(fx.rt.row_of(&fx.page, blue), Some(2), "its handler gets the row");
    assert_eq!(fx.words("colors"), "Blue row 2");
    // Other rows: the words, and the width of the widest.
    fx.rt.set_items(&mut fx.page, rows, &lines(12, 11)).unwrap();
    fx.frame();
    assert_eq!(fx.words("colors"), "Blue row 11");
    assert!(fx.rect("colors").w > narrow);
    fx.rt.set_items(&mut fx.page, rows, &lines(1, 0)).unwrap();
    fx.frame();
    assert!(fx.words("colors") == "Red row 0" && fx.rect("colors").w < narrow);
    // The same pick beside a wider row: the box's words stay, its width grows.
    fx.rt.set_items(&mut fx.page, rows, &lines(12, 0)).unwrap();
    fx.frame();
    assert!(fx.words("colors") == "Red row 0" && fx.rect("colors").w > narrow);
    fx.rt.set_items(&mut fx.page, rows, &[]).unwrap();
    fx.frame();
    assert_eq!(fx.words("colors"), "");
}

#[test]
fn a_long_list_takes_the_larger_room_and_opens_at_the_row_picked() {
    let mut fx = Fx::new(FROM_CODE);
    let rows: NodeId = fx.node("rows");
    fx.rt.set_items(&mut fx.page, rows, &lines(40, 30)).unwrap();
    fx.frame();
    fx.focus("colors");
    fx.plain(Key::Enter);
    let (list, own): (RectEpx, RectEpx) = (fx.list_of("colors"), fx.rect("colors"));
    assert!(list.y == own.bottom() && list.bottom() <= VIEW.bottom() + Epx(0.01) && list.h > Epx(120.0), "under it, as high as the room there: {list:?}");
    let is_in_view = |fx: &Fx, words: &str| -> bool {
        let row: RectEpx = fx.kept.rects()[fx.row(words).index()];
        row.y >= list.y && row.bottom() <= list.bottom()
    };
    assert!(is_in_view(&fx, "Red row 30") && !is_in_view(&fx, "Red row 0"));
    fx.plain(Key::Home);
    assert!(is_in_view(&fx, "Red row 0") && !is_in_view(&fx, "Red row 30"), "a key brings the row it goes to into view");
    fx.plain(Key::End);
    assert!(is_in_view(&fx, "Red row 39"));
}

#[test]
fn with_no_room_under_it_the_list_goes_over_it() {
    let mut fx = Fx::new("View v { DropDown size value=small, halign=left, valign=bottom, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" } }");
    let at: PointEpx = fx.rect("size").center();
    fx.click(at);
    let (list, own): (RectEpx, RectEpx) = (fx.list_of("size"), fx.rect("size"));
    assert_eq!(list.bottom(), own.y);
}

#[test]
fn each_row_of_a_repeat_has_a_list_and_a_pick_of_its_own() {
    let src = "View v { Column width=fill { repeat rows by $item.id { Row line { Label text=$item.label; DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" } } } } }";
    let mut fx = Fx::new(src);
    let rows: NodeId = fx.node("rows");
    fx.rt.set_items(&mut fx.page, rows, &lines(2, 0)).unwrap();
    fx.frame();
    let at: PointEpx = fx.rect("rows/1/size").center();
    fx.click(at);
    assert_eq!(fx.row_words(), ["Small", "Large"]);
    let large: PointEpx = fx.middle_of_row("Large");
    assert_eq!(fx.click(large), ["SizePicked 1"]);
    assert_eq!((fx.words("rows/0/size").as_str(), fx.words("rows/1/size").as_str()), ("Small", "Large"));
}

/// Red when a press in the list closes the Toolbar's list its DropDown is in
/// before the lift, or when a pick leaves that one open.
#[test]
fn one_in_the_list_of_a_toolbar_picks_and_closes_both() {
    let src = "View v { Toolbar tools width=120, height=30, background=#202020, overflow=more {
        template More text=\"…\"
        Button one text=\"First tool\", on:activate=One
        DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" }
    } }";
    let mut fx = Fx::new(src);
    let more: NodeId = fx.node("tools#more");
    let at: PointEpx = fx.rect("tools#more").center();
    fx.click(at);
    assert!(fx.rt.has(more, SELECTED));
    let on_it: PointEpx = fx.rect("size").center();
    fx.click(on_it);
    assert!(fx.rt.is_menu_open() && fx.rt.has(more, SELECTED));
    let large: PointEpx = fx.middle_of_row("Large");
    fx.press(large);
    assert!(fx.rt.has(more, SELECTED), "a press in its list is one in the Toolbar's");
    assert_eq!(fx.lift(large), ["SizePicked 1"]);
    assert!(!fx.rt.is_menu_open() && !fx.rt.has(more, SELECTED));
}

/// The list lies under its box and over the Toolbar's own list, however many
/// tools wait there.
///
/// Red when it opens where the box was before the "…" list went to its place,
/// or a press on one of its rows reaches the tool under it.
#[test]
fn one_in_the_list_of_a_toolbar_opens_over_it() {
    let src = "View v { Toolbar tools width=120, height=30, background=#202020, overflow=more {
        template More text=\"…\"
        Button one text=\"First\", on:activate=One
        DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" }
        DropDown paper value=plain, on:change=PaperPicked { Radio plain text=\"Plain\"; Radio lined text=\"Lined\" }
        Button two text=\"Second\", on:activate=Two
        Button three text=\"Third\", on:activate=Three
    } }";
    let mut fx = Fx::new(src);
    let on_more: PointEpx = fx.rect("tools#more").center();
    for (name, row, heard) in [("size", "Large", "SizePicked 1"), ("paper", "Lined", "PaperPicked 1")] {
        fx.click(on_more);
        let on_it: PointEpx = fx.rect(name).center();
        fx.click(on_it);
        let (list, own): (RectEpx, RectEpx) = (fx.list_of(name), fx.rect(name));
        assert_eq!((list.x, list.y), (own.x, own.bottom()), "`{name}`: {list:?} under {own:?}");
        let on_row: PointEpx = fx.middle_of_row(row);
        assert_eq!(fx.click(on_row), [heard]);
    }
}

#[test]
fn a_right_click_opens_the_menu_written_in_it() {
    let mut fx = Fx::new("View v { DropDown size value=small, halign=left, valign=top, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\"; Menu { MenuItem text=\"Copy\", on:activate=Copy } } }");
    let at: PointEpx = fx.rect("size").center();
    fx.touch(Touch::mouse(Phase::Down, at, 1.0, Buttons::SECONDARY));
    assert!(fx.rt.is_menu_open() && fx.rows().is_empty(), "the Menu, not the list");
    fx.touch(Touch::mouse(Phase::Up, at, 1.1, Buttons::NONE));
    fx.plain(Key::Escape);
    fx.click(at);
    assert_eq!(fx.row_words(), ["Small", "Large"]);
}

#[test]
fn what_cannot_work_is_refused() {
    let with = |line: &str| messages(&format!("View v {{ {line} }}\n"));
    let refused = |line: &str, code: &str, says: &str| {
        let messages: String = with(line);
        assert!(messages.contains(&format!("{code}: ")) && messages.contains(says), "{line}: {messages}");
    };
    refused("DropDown size on:change=SizePicked { }", "G7033", "nothing to pick");
    refused("DropDown on:change=SizePicked { Radio small text=\"Small\" }", "G7033", "no name");
    refused("DropDown size on:change=SizePicked { Label text=\"Small\" }", "G7033", "`Label` in a DropDown");
    refused("DropDown size on:change=SizePicked { Radio small }", "G7033", "is its words");
    refused("DropDown size on:change=SizePicked { Radio small { Label text=\"Small\" } }", "G7033", "no body");
    refused("DropDown size on:change=SizePicked { Radio text=\"Small\" }", "G0069", "needs a name");
    refused("DropDown size value=tiny, on:change=SizePicked { Radio small text=\"Small\" }", "G0069", "no Radio of that name");
    refused("DropDown size text=\"Size\", on:change=SizePicked { Radio small text=\"Small\" }", "G2002", "shows the words of the row");
    refused("DropDown size wrap=true, on:change=SizePicked { Radio small text=\"Small\" }", "G2002", "on one line");
    refused("DropDown size on:activate=SizePicked { Radio small text=\"Small\" }", "G0072", "a press opens its list");
    assert_eq!(with("DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" }"), "");
    assert_eq!(with("DropDown { Radio text=\"Small\", on:activate=Small; Radio text=\"Large\", on:activate=Large }"), "", "each row says what it does");
}

/// One theme says how every list over a page looks: a DropDown's wears the
/// `Menu` line and its rows the `MenuItem` one, words and style alike. A
/// `Radio` line is for a Radio with its round mark.
#[test]
fn its_rows_look_as_the_theme_s_menu_items() {
    let mut fx = Fx::new(
        "style RowLook for=MenuItem, font_color=#112233 {\n    when focused { background=#445566 }\n}\ntheme {\n    Menu background=#EEEEEE\n    MenuItem .RowLook, font_size=21, corner_radius=4\n    Radio font_size=9, font_color=#FF0000, corner_radius=2\n}\nView v { Column { choice one value=alone { Radio alone text=\"Alone\" }; DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\", font_color=#00FF00 } } }",
    );
    fx.focus("size");
    fx.plain(Key::Enter);
    let (small, large, alone) = (fx.row("Small"), fx.row("Large"), fx.node("alone"));
    let look = fx.kept.look();
    let color = |node: NodeId, key: PropKey| look.prop(&fx.page, node, key).and_then(|value| if let Value::VColor(color) = value { Some(color.0) } else { None });
    assert_eq!(look.font_size(&fx.page, small), Some(Epx(21.0)), "from the MenuItem line");
    assert_eq!(color(small, PropKey::FontColor), Some([0x11, 0x22, 0x33, 0xFF]), "from its style");
    assert_eq!(color(large, PropKey::FontColor), Some([0, 0xFF, 0, 0xFF]), "a row's own word comes before the theme's");
    assert_eq!(fx.lit().as_deref(), Some("Small"));
    assert_eq!(color(small, PropKey::Background), Some([0x44, 0x55, 0x66, 0xFF]), "lit, as the style says");
    assert_eq!(look.font_size(&fx.page, alone), Some(Epx(9.0)));
    assert_eq!(color(alone, PropKey::FontColor), Some([0xFF, 0, 0, 0xFF]));
    let plate: Option<Epx> = fx.draws.iter().find_map(|draw| if let Draw::Quad { color, corner, .. } = draw && color.0 == [0x44, 0x55, 0x66, 0xFF] { Some(*corner) } else { None });
    assert_eq!(plate, Some(Epx(4.0)), "its corners are the MenuItem line's");
}

/// The lines of `rust` that name things, without the page's tables.
fn names_of(rust: &str) -> String {
    rust.lines().filter(|line| line.len() < 300).collect::<Vec<&str>>().join("\n")
}

/// What a build writes: the enum of the rows, the handler that carries it, and
/// one name for the box and its rows.
#[test]
fn a_build_names_the_box_and_its_rows_at_once() {
    let code = |src: &str| -> String {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap() + &emit_widget_names(&[("m", &c.page)], &[]).unwrap()
    };
    let rust: String = code(SIZES);
    for part in ["pub size: gogo_ui::DropDown<Size, 5>", "size: gogo_ui::DropDown::from_build(", "pub enum Size {", "SizePicked(Size)", "Large = 2,"] {
        assert!(rust.contains(part), "no `{part}` in {}", names_of(&rust));
    }
    assert!(!rust.contains("gogo_ui::Choice<") && !rust.contains("pub size_list"), "the list has no name of its own");
    // Its rows hear themselves: its box is a plain node, with no enum.
    let rust: String = code(FROM_CODE);
    assert!(rust.contains("pub colors: NodeId") && rust.contains("ColorPicked(usize)") && !rust.contains("pub enum Colors"), "{}", names_of(&rust));
    // In a widget, and as the widget's root.
    let rust: String = code("widget Look {\n    code crate::Look\n    Row { DropDown size value=small, on:change=Picked { Radio small text=\"S\" } }\n}\nwidget Bare {\n    code crate::Bare\n    DropDown size value=small, on:change=Picked { Radio small text=\"S\" }\n}\nView v { Column { Look look; Bare bare } }\n");
    for part in ["pub size: gogo_ui::DropDown<LookSize, 1>", "gogo_ui::DropDown::bind(page, &format!(\"{instance}/size\"), [", "pub size: gogo_ui::DropDown<BareSize, 1>", "gogo_ui::DropDown::bind(page, instance, ["] {
        assert!(rust.contains(part), "no `{part}` in {}", names_of(&rust));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u16)]
enum Size {
    Small,
    Large,
}

impl PickName for Size {
    fn place(self) -> u16 {
        self as u16
    }

    fn from_place(place: u16) -> Option<Size> {
        [Size::Small, Size::Large].get(usize::from(place)).copied()
    }
}

#[test]
fn code_picks_a_row_and_hides_the_box_by_one_name() {
    let mut fx = Fx::new("View v { DropDown size value=small, halign=left, valign=top, on:change=SizePicked { Radio small text=\"Small\"; Radio large text=\"Large\" } }");
    let size: DropDown<Size, 2> = DropDown::bind(&fx.page, "size", ["small", "large"]).expect("it is on the page");
    fx.rt.pick(size, Size::Large);
    fx.frame();
    assert_eq!(fx.words("size"), "Large");
    // Another row gets longer words: the box is as wide as they are.
    let (small, before): (NodeId, Epx) = (fx.node("small"), fx.rect("size").w);
    fx.rt.set_text(&mut fx.page, small, "Smaller than all the others");
    fx.frame();
    assert!(fx.words("size") == "Large" && fx.rect("size").w > before);
    assert_eq!(fx.page.nodes[size.index()].kind, Kind::DropDown);
    fx.rt.set_visible(&mut fx.page, size, false);
    fx.frame();
    assert!(fx.kept.look().gone(&fx.page, size));
}
