//! `row_height=` on a List and a Tree: rows are made only for the items
//! in view, and nothing a person sees or does tells it from a List that
//! makes them all; types of row (`for_type=`, `type=`); what the build
//! refuses.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{FOCUSED, HELD, HOVERED, Item, ItemKey, ItemValue, OPENED, RowAtTop, Runtime, SELECTED, resolve};
use gogo_ui::{Epx, KeptFrame, PointEpx, prop};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 600.0);

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

/// A Tree with three types of row. `heights` writes each type's height on
/// its template, so rows are made for the items in view; without it every
/// row is made, as tall as its item says.
fn tree_page(heights: bool) -> String {
    let (on_tree, on_note, on_row): (&str, &str, &str) = if heights { (", row_height=20", ", row_height=44", "") } else { ("", "", ", height=$item.tall") };
    format!(
        "View v {{
    Tree list width=fill, height=fill, spacing=2, indent=10, select=many{on_tree}, on:change=Picked, on:open=Opened, on:activate=Pressed {{
        template TreeItem for_type=folder, $title=\"\" {{
            Row {{ Label arrow text=\">\"
Label title text=$title }}
            when opened arrow.text=\"v\"
        }}
        template TreeItem for_type=note{on_note}, $title=\"\", $done=\"\" {{
            Column {{ Label title text=$title
Label done text=$done }}
        }}
        template TreeItem $title=\"\" {{ Label title text=$title }}
        Label above text=\"Files\", height=30
        empty {{ Label text=\"None\" }}
        repeat rows by $item.path {{
            TreeItem type=$item.type, level=$item.level, leaf=$item.is_file, title=$item.title, done=$item.done{on_row}
        }}
    }}
}}
"
    )
}

fn text(s: impl Into<String>) -> ItemValue {
    ItemValue::Str(s.into())
}

/// One file of the tree. Every seventh is a folder, every fifth of the
/// others a note.
fn file(number: i64, level: i64, kind: &str) -> Item {
    Item::Record(vec![
        ("path".to_string(), text(format!("p{number:05}"))),
        ("title".to_string(), text(format!("file {number}"))),
        ("type".to_string(), text(kind)),
        ("done".to_string(), text(format!("{}%", number % 101))),
        ("level".to_string(), ItemValue::Int(level)),
        ("is_file".to_string(), ItemValue::Bool(kind != "folder")),
        ("tall".to_string(), ItemValue::Len(Epx(if kind == "note" { 44.0 } else { 20.0 }))),
    ])
}

/// `count` files in folders of six, folders in folders now and then.
fn files(count: i64) -> Vec<Item> {
    let mut level: i64 = 0;
    (0..count)
        .map(|number| {
            if number % 7 == 0 {
                let at: i64 = if number % 3 == 0 { 0 } else { level.min(2) };
                level = at + 1;
                file(number, at, "folder")
            } else {
                file(number, level, if number % 5 == 0 { "note" } else { "code" })
            }
        })
        .collect()
}

/// A page whose List or Tree is named `list` and whose repeat `rows`.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    list: NodeId,
    rows: NodeId,
    time: f64,
}

fn hundredths(at: Epx) -> Epx {
    Epx((at.0 * 100.0).round() / 100.0)
}

/// What a person sees of one row: its key, its box, its looks, its words.
type Shown = (ItemKey, RectEpx, u16, Vec<String>);

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let (list, rows): (NodeId, NodeId) = (page.find("list").expect("a List named list"), page.find("rows").expect("a repeat named rows"));
        Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), list, rows, time: 1.0 }
    }

    fn with(src: &str, items: &[Item]) -> Fx {
        let mut fx = Fx::new(src);
        fx.rt.set_items(&mut fx.page, fx.rows, items).unwrap();
        fx.frame();
        fx
    }

    /// One frame of the road a host draws by.
    fn frame(&mut self) {
        self.time += 0.016;
        if !self.kept.rects().is_empty() && self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.016);
        }
        self.rt.tick(&mut self.page, 0.016);
        self.draws.clear();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    /// `node`'s box, to a hundredth: the two Lists sum their rows'
    /// heights in another order.
    fn rect(&self, node: NodeId) -> RectEpx {
        let rect: RectEpx = self.kept.rects()[node.index()];
        let [x, y, w, h] = [rect.x, rect.y, rect.w, rect.h].map(hundredths);
        RectEpx { x, y, w, h }
    }

    fn key_of(&self, node: NodeId) -> Option<ItemKey> {
        self.rt.item_key(&self.page, node).cloned()
    }

    /// The rows a person sees, top to bottom.
    fn shown(&self) -> Vec<Shown> {
        let view: RectEpx = self.rect(self.list);
        let look = self.kept.look();
        let mut out: Vec<Shown> = self
            .rt
            .list_rows(&self.page, self.list)
            .into_iter()
            .filter(|row| !look.gone(&self.page, *row))
            .map(|row| (row, self.rect(row)))
            .filter(|(_, rect)| rect.bottom() > view.y && rect.y < view.bottom())
            .map(|(row, rect)| {
                let words: Vec<String> = self
                    .page
                    .descendants(row)
                    .filter(|node| self.page.nodes[*node].kind == Kind::Label && !self.is_gone_under(*node, row))
                    .map(|node| match look.prop(&self.page, node, PropKey::Text) {
                        Some(Value::VText { text, .. }) => format!("{} {:?}", self.page.str(text), self.rect(node)),
                        other => format!("{other:?}"),
                    })
                    .collect();
                (self.key_of(row).expect("a row has a key"), rect, look.states[row.index()] & (SELECTED | OPENED | FOCUSED | HELD | HOVERED), words)
            })
            .collect();
        out.sort_by(|a, b| a.1.y.partial_cmp(&b.1.y).unwrap());
        out
    }

    fn is_gone_under(&self, node: NodeId, row: NodeId) -> bool {
        let mut at: NodeId = node;
        while at != row {
            if self.kept.look().gone(&self.page, at) {
                return true;
            }
            at = self.page.declared_parent(at);
        }
        false
    }

    fn key(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    /// One sample of a pointer, then a frame.
    fn point(&mut self, phase: Phase, x: f32, y: f32, tool: Tool, mods: Mods) -> EventList {
        let id: u64 = if tool == Tool::Mouse { gogo_ui::MOUSE_ID } else { 7 };
        let touch: Touch = Touch { phase, at: PointEpx::new(x, y), t: self.time, id, tool, buttons: if phase == Phase::Up { Buttons::NONE } else { Buttons::PRIMARY }, mods, ..Touch::PLAIN };
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, touch);
        self.frame();
        events
    }

    fn scroll_to(&mut self, y: f32) {
        self.rt.set_scroll(self.list, PointEpx::new(0.0, y));
        self.frame();
        self.frame();
    }

    /// The List's scroll bar, as drawn.
    fn bar(&self) -> Option<[Epx; 4]> {
        self.draws.iter().find_map(|draw| match draw {
            Draw::Quad { rect, .. } if rect.w == Epx(4.0) => Some([rect.x, rect.y, rect.w, rect.h].map(hundredths)),
            _ => None,
        })
    }

    fn offset(&self) -> f32 {
        hundredths(self.rt.scroll_of(self.list).y).0
    }

    /// What `events` say, by key: no node, as two pages have others.
    fn said(&self, events: &EventList) -> Vec<String> {
        events.iter().map(|ev| format!("{:?} {:?} {:?}", self.page.handler_name(ev), self.key_of(ev.node), if let EventKind::Change(_) = ev.kind { "Change".to_string() } else { format!("{:?}", ev.kind) })).collect()
    }

    fn focused(&self) -> Option<ItemKey> {
        self.input.focused().and_then(|node| self.key_of(node))
    }
}

/// A List with `row_height=` and one that makes every row do the same
/// through hundreds of steps picked at random: scrolls, drags, taps,
/// clicks with Ctrl and Shift, keys, folders opened by tap, by key and by
/// code, items taken out, added, moved and changed. After each step the
/// rows in view (their boxes, looks and words), the offset, the picked
/// rows, the open ones, the keyboard's cursor and the events are equal.
///
/// Red when a row is not written with its item in the frame it comes into
/// view, when a look stays on a row that shows another item, and when a
/// key stops at the edge of the rows made.
#[test]
fn a_list_of_rows_in_view_does_what_a_list_of_all_rows_does() {
    for seed in [1u64, 2] {
        let mut state: u64 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut random = move |below: u64| -> u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let mut items: Vec<Item> = files(90);
        let mut few: Fx = Fx::with(&tree_page(true), &items);
        let mut all: Fx = Fx::with(&tree_page(false), &items);
        let mut done: Vec<String> = Vec::new();
        let mut fresh: i64 = 10_000;
        let mut down: Option<(f32, f32)> = None;
        for step in 0..120 {
            let what: u64 = random(26);
            let y: f32 = 2.0 + random(596) as f32;
            let mods: Mods = match random(4) {
                0 => Mods { ctrl: true, ..Mods::NONE },
                1 => Mods { shift: true, ..Mods::NONE },
                _ => Mods::NONE,
            };
            let tool: Tool = if random(2) == 0 { Tool::Mouse } else { Tool::Finger };
            let key: Key = [Key::Down, Key::Up, Key::Home, Key::End, Key::PageDown, Key::PageUp, Key::Left, Key::Right, Key::Enter, Key::Tab, Key::TabBack, Key::Right][random(12) as usize];
            let to: f32 = random(9000) as f32 * 0.5;
            let pick: usize = if items.is_empty() { 0 } else { random(items.len() as u64) as usize };
            let path: ItemKey = match items.get(pick) {
                Some(Item::Record(fields)) => match &fields[0].1 {
                    ItemValue::Str(path) => ItemKey::Str(path.clone()),
                    _ => unreachable!(),
                },
                _ => ItemKey::from("none"),
            };
            let name: String = match what {
                0..=2 => format!("scroll to {to}"),
                3..=8 => format!("tap {y} {tool:?} {mods:?}"),
                9..=15 => format!("key {key:?} {mods:?}"),
                16 => "press and keep".to_string(),
                17 => "drag on or lift".to_string(),
                18 => format!("open or close {path:?}"),
                19 => "take an item out".to_string(),
                20 => "add an item".to_string(),
                21 => "move an item".to_string(),
                22 => "change an item".to_string(),
                23 => format!("scroll to the key {path:?}"),
                _ => format!("move the mouse to {y}"),
            };
            done.push(name);
            match what {
                19 if !items.is_empty() => {
                    items.remove(pick);
                }
                20 => {
                    items.insert(pick, file(fresh, random(3) as i64, ["code", "note", "folder"][random(3) as usize]));
                    fresh += 1;
                }
                21 if items.len() > 1 => {
                    let item: Item = items.remove(pick);
                    items.insert(random(items.len() as u64) as usize, item);
                }
                22 if !items.is_empty() => {
                    let Item::Record(fields) = &mut items[pick] else { unreachable!() };
                    fields[1].1 = text(format!("renamed {step}"));
                }
                _ => {}
            }
            let before: Option<ItemKey> = few.focused();
            let mut said: Vec<Vec<String>> = Vec::new();
            for fx in [&mut few, &mut all] {
                let mut events: Vec<String> = Vec::new();
                match what {
                    0..=2 => fx.scroll_to(to),
                    3..=8 if down.is_none() => {
                        for phase in [Phase::Down, Phase::Up] {
                            let heard: EventList = fx.point(phase, 380.0, y, tool, mods);
                            events.extend(fx.said(&heard));
                        }
                    }
                    9..=15 => {
                        let heard: EventList = fx.key(key, mods);
                        events.extend(fx.said(&heard));
                    }
                    16 if down.is_none() => {
                        let heard: EventList = fx.point(Phase::Down, 380.0, y, Tool::Finger, Mods::NONE);
                        events.extend(fx.said(&heard));
                    }
                    17 => {
                        if let Some((from, turn)) = down {
                            if turn > 0.0 {
                                let heard: EventList = fx.point(Phase::Move, 380.0, from - turn, Tool::Finger, Mods::NONE);
                                events.extend(fx.said(&heard));
                            }
                            let heard: EventList = fx.point(Phase::Up, 380.0, from - turn, Tool::Finger, Mods::NONE);
                            events.extend(fx.said(&heard));
                            // The glide that follows comes to rest.
                            for _ in 0..400 {
                                fx.frame();
                                if !fx.input.is_gliding() {
                                    break;
                                }
                            }
                        }
                    }
                    18 => {
                        let on: bool = !fx.rt.is_opened(fx.list, &path);
                        fx.rt.set_opened(&fx.page, fx.list, &path, on);
                        fx.frame();
                    }
                    19..=22 => {
                        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
                        fx.frame();
                    }
                    23 => {
                        fx.rt.scroll_to_key(&fx.page, fx.list, &path);
                        fx.frame();
                    }
                    24.. => {
                        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), PointEpx::new(380.0, y));
                        fx.frame();
                    }
                    _ => {}
                }
                // An offset past the end comes back at the next tick.
                fx.frame();
                fx.frame();
                said.push(events);
            }
            match what {
                16 if down.is_none() => down = Some((y, if random(2) == 0 { 0.0 } else { random(300) as f32 })),
                17 => down = None,
                _ => {}
            }
            let story = || format!("seed {seed}, step {step}: {:?}\nthe cursor was on {before:?}, is on {:?} and {:?}; picked {:?}", &done[done.len().saturating_sub(6)..], few.focused(), all.focused(), few.rt.selected_keys(&few.page, few.list));
            assert_eq!(said[0], said[1], "the events\n{}", story());
            assert_eq!(few.offset(), all.offset(), "the offset\n{}", story());
            assert_eq!(few.bar(), all.bar(), "the scroll bar\n{}", story());
            assert_eq!(few.focused(), all.focused(), "the keyboard's cursor\n{}", story());
            assert_eq!(few.rt.selected_keys(&few.page, few.list), all.rt.selected_keys(&all.page, all.list), "the picked rows\n{}", story());
            assert_eq!(few.rt.opened_keys(few.list), all.rt.opened_keys(all.list), "the open rows\n{}", story());
            let (shown, wanted): (Vec<Shown>, Vec<Shown>) = (few.shown(), all.shown());
            for (a, b) in shown.iter().zip(&wanted) {
                assert_eq!(a, b, "a row in view\n{}", story());
            }
            assert_eq!(shown.len(), wanted.len(), "how many rows are in view\n{}", story());
            // What the frame kept is what a layout and a draw from nothing
            // give.
            if step % 10 == 0 {
                let fresh: KeptFrame = KeptFrame::fresh(&few.page, resolve(&few.page, &few.rt), VIEW, &FixedAdvance);
                for row in few.rt.list_rows(&few.page, few.list) {
                    for node in std::iter::once(row).chain(few.page.descendants(row)) {
                        assert_eq!(few.kept.rects()[node.index()], fresh.rects()[node.index()], "{node:?}\n{}", story());
                    }
                }
                assert_eq!(format!("{:?}", few.draws), format!("{:?}", gogo_ui::draw::draw(&few.page, fresh.frame())), "the draws\n{}", story());
            }
        }
        assert!(few.rt.row_slots(few.rows).len() < 60, "rows for the items in view: {}", few.rt.row_slots(few.rows).len());
    }
}

/// A List of one height, its rows with a press of their own and a field.
const PLAIN: &str = "View v {
    List list width=fill, height=fill, row_height=24, on:activate=Pressed {
        empty { }
        repeat rows by $item.path {
            ListItem { Row {
                Label title text=$item.title
                Button more text=\"…\", width=30, on:activate=More
            } }
        }
    }
}
";

fn plain(count: i64) -> Vec<Item> {
    (0..count).map(|number| Item::Record(vec![("path".to_string(), ItemValue::Int(number)), ("title".to_string(), text(format!("row {number}")))])).collect()
}

/// 10,000 items: the first frame shows the first rows, and places and
/// measures the rows in view and no more. A scroll to the middle shows
/// the rows there in its own frame, with the rows there are.
///
/// Red when rows are made for items out of view, and when the rows come a
/// frame late.
#[test]
fn ten_thousand_items_make_the_rows_in_view() {
    let mut fx = Fx::with(PLAIN, &plain(10_000));
    let made: usize = fx.rt.row_slots(fx.rows).len();
    assert_eq!(made, 600 / 24 + 3, "25 rows fit, and three past them");
    assert_eq!(fx.shown().first().unwrap().0, ItemKey::Int(0));
    assert_eq!(fx.shown().len(), 25, "the first frame shows the first rows");
    assert!(fx.page.nodes.len() < 200, "{} nodes", fx.page.nodes.len());

    fx.rt.set_scroll(fx.list, PointEpx::new(0.0, 24.0 * 5000.0));
    fx.frame();
    let shown: Vec<Shown> = fx.shown();
    assert_eq!((shown[0].0.clone(), shown[0].1.y), (ItemKey::Int(5000), Epx(0.0)), "the frame of the scroll shows the rows there");
    assert!(shown[0].3[0].starts_with("row 5000"), "{:?}", shown[0].3);
    assert_eq!(fx.rt.row_slots(fx.rows).len(), made, "no row was made for it");

    // One row on: one row is laid out again.
    fx.rt.set_scroll(fx.list, PointEpx::new(0.0, 24.0 * 5001.0));
    fx.frame();
    let stats = fx.rt.debug_layout_stats();
    assert!(!stats.full, "the page is not laid out whole for a scroll");
    assert_eq!(stats.placed, 4, "the one row that took another item: its box, its Row, its Label and its Button: {stats:?}");
    assert_eq!(fx.shown()[0].0, ItemKey::Int(5001));
    // Half a row on: nothing is laid out.
    fx.rt.set_scroll(fx.list, PointEpx::new(0.0, 24.0 * 5001.5));
    fx.frame();
    assert_eq!(fx.rt.debug_layout_stats().placed, 0);

    // The end is the last row's end: the length of all rows is known.
    fx.scroll_to(1.0e9);
    assert_eq!(fx.offset(), 24.0 * 10_000.0 - 600.0);
    assert_eq!(fx.shown().last().unwrap().0, ItemKey::Int(9999));
}

/// A row given another item starts fresh: not pressed or hovered, with no
/// word typed into it and nothing code wrote on it for the item before.
#[test]
fn a_row_given_another_item_starts_fresh() {
    let mut fx = Fx::with(PLAIN, &plain(1000));
    let row: NodeId = fx.rt.row_for_key(&fx.page, fx.list, &ItemKey::Int(3)).expect("a row in view");
    let more: NodeId = fx.page.descendants(row).find(|node| fx.page.nodes[*node].kind == Kind::Button).unwrap();
    fx.rt.set_prop(more, prop::OPACITY, 0.25);
    fx.rt.set_state(row, HOVERED, true);
    fx.rt.set_text(&mut fx.page, more, "gone?");
    fx.frame();
    fx.scroll_to(24.0 * 500.0);
    assert!(fx.rt.row_for_key(&fx.page, fx.list, &ItemKey::Int(3)).is_none(), "item 3 is out of view: no row");
    let another: ItemKey = fx.key_of(row).expect("the row shows another item");
    assert_ne!(another, ItemKey::Int(3));
    assert!(!fx.rt.has(row, HOVERED));
    assert_eq!(fx.kept.look().prop(&fx.page, more, PropKey::Opacity), None, "what code wrote for item 3 is gone");
    assert_eq!(fx.rt.text_of(&fx.page, more), Some("…"));
    // The same words written again show again.
    fx.rt.set_text(&mut fx.page, more, "gone?");
    fx.frame();
    assert_eq!(fx.rt.text_of(&fx.page, more), Some("gone?"));
}

/// The row with the keyboard's cursor keeps it while out of view, and the
/// next arrow goes on from there.
#[test]
fn the_cursor_stays_on_its_item_out_of_view() {
    let mut fx = Fx::with(PLAIN, &plain(1000));
    fx.key(Key::Tab, Mods::NONE);
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.focused(), Some(ItemKey::Int(1)));
    fx.scroll_to(24.0 * 700.0);
    assert_eq!(fx.focused(), Some(ItemKey::Int(1)), "the cursor is on item 1, out of view");
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.focused(), Some(ItemKey::Int(2)));
    assert_eq!(fx.offset(), 24.0 * 2.0, "and its row is scrolled into view");
    fx.key(Key::End, Mods::NONE);
    assert_eq!(fx.focused(), Some(ItemKey::Int(999)));
    assert_eq!(fx.shown().last().unwrap().0, ItemKey::Int(999));
    // Tab on a row goes to the button in it, then to the next row.
    fx.key(Key::Home, Mods::NONE);
    fx.scroll_to(24.0 * 300.0);
    fx.scroll_to(0.0);
    let mut walked: Vec<(Option<ItemKey>, Kind)> = Vec::new();
    for _ in 0..4 {
        fx.key(Key::Tab, Mods::NONE);
        let node: NodeId = fx.input.focused().unwrap();
        walked.push((fx.key_of(node), fx.page.nodes[node].kind));
    }
    assert_eq!(walked, [(Some(ItemKey::Int(0)), Kind::Button), (Some(ItemKey::Int(1)), Kind::ListItem), (Some(ItemKey::Int(1)), Kind::Button), (Some(ItemKey::Int(2)), Kind::ListItem)]);
    fx.key(Key::TabBack, Mods::NONE);
    assert_eq!((fx.focused(), fx.page.nodes[fx.input.focused().unwrap()].kind), (Some(ItemKey::Int(1)), Kind::Button), "Shift+Tab the same way back");
}

/// The place `row_at_top` says is where `set_row_at_top` scrolls to, in one
/// frame: in another List with the same rows before its first layout, and
/// when rows above came and went. A List too short for it stops at its end.
#[test]
fn a_list_comes_back_to_its_row_at_top() {
    // With `row_height=`, and with a row made for every item.
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut fx = Fx::with(&src, &plain(200));
        assert_eq!(fx.rt.row_at_top(&fx.page, fx.list, fx.kept.rects()).map(|at| at.key), Some(ItemKey::Int(0)));
        fx.scroll_to(24.0 * 70.0 + 10.0);
        let at: RowAtTop = fx.rt.row_at_top(&fx.page, fx.list, fx.kept.rects()).expect("rows in view");
        assert_eq!((at.key.clone(), hundredths(at.hidden)), (ItemKey::Int(70), Epx(10.0)), "{src}");
        let shown: Vec<Shown> = fx.shown();

        let mut again = Fx::new(&src);
        again.rt.set_items(&mut again.page, again.rows, &plain(200)).unwrap();
        assert!(again.rt.set_row_at_top(&again.page, again.list, &at));
        again.frame();
        assert_eq!(again.shown(), shown, "in the first frame");

        // The first 30 items are gone: the same rows show.
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(200)[30..]).unwrap();
        fx.rt.set_row_at_top(&fx.page, fx.list, &at);
        fx.frame();
        assert_eq!(fx.shown(), shown);
        assert_eq!(fx.offset(), 24.0 * 40.0 + 10.0);

        // The items change twice before the next frame.
        for items in [&plain(200)[10..], &plain(200)[60..]] {
            let at: RowAtTop = fx.rt.row_at_top(&fx.page, fx.list, fx.kept.rects()).expect("rows in view");
            fx.rt.set_items(&mut fx.page, fx.rows, items).unwrap();
            fx.rt.set_row_at_top(&fx.page, fx.list, &at);
        }
        fx.frame();
        assert_eq!(fx.shown(), shown);

        // Hardly a row under it: the List stops at its end.
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(71)).unwrap();
        fx.rt.set_row_at_top(&fx.page, fx.list, &at);
        fx.frame();
        let (last, rect) = fx.shown().last().map(|row| (row.0.clone(), row.1)).expect("rows in view");
        assert_eq!((last, rect.bottom()), (ItemKey::Int(70), fx.rect(fx.list).bottom()));

        assert!(!fx.rt.set_row_at_top(&fx.page, fx.list, &RowAtTop { key: ItemKey::Int(5000), hidden: Epx::ZERO }));
        fx.rt.set_items(&mut fx.page, fx.rows, &[]).unwrap();
        fx.frame();
        assert_eq!(fx.rt.row_at_top(&fx.page, fx.list, fx.kept.rects()), None);
    }
}

/// `scroll_to_key` brings a row into view in the next frame, whichever way
/// it lies; a key with no item changes nothing.
#[test]
fn code_scrolls_to_a_key() {
    let mut fx = Fx::with(PLAIN, &plain(1000));
    assert!(fx.rt.scroll_to_key(&fx.page, fx.list, &ItemKey::Int(400)));
    fx.frame();
    assert_eq!(fx.offset(), 24.0 * 401.0 - 600.0, "just enough: the row is the last one in view");
    let row: NodeId = fx.rt.row_for_key(&fx.page, fx.list, &ItemKey::Int(400)).expect("it has a row now");
    assert_eq!(fx.rect(row).bottom(), Epx(600.0));
    assert!(fx.rt.scroll_to_key(&fx.page, fx.list, &ItemKey::Int(10)));
    fx.frame();
    assert_eq!(fx.offset(), 240.0, "upward: the first one in view");
    assert!(!fx.rt.scroll_to_key(&fx.page, fx.list, &ItemKey::Int(5000)));
    fx.frame();
    assert_eq!(fx.offset(), 240.0);
}

/// A List with no room, as in a pane behind another tab, scrolls to the row
/// code asked for once it has some.
///
/// Red when a file opened from elsewhere puts its row over the top of a tree
/// that did not show then.
#[test]
fn a_list_with_no_room_scrolls_to_a_key_once_it_shows() {
    let mut fx = Fx::with(PLAIN, &plain(1000));
    fx.rt.set_prop_instant(fx.list, gogo_ui::prop::HEIGHT, Epx::ZERO);
    fx.frame();
    assert!(fx.rt.scroll_to_key(&fx.page, fx.list, &ItemKey::Int(400)));
    fx.frame();
    assert_eq!(fx.offset(), 0.0);
    fx.rt.set_prop_instant(fx.list, gogo_ui::prop::HEIGHT, Epx(600.0));
    fx.frame();
    assert_eq!(fx.offset(), 24.0 * 401.0 - 600.0, "just enough: the row is the last one in view");
}

/// An item's type picks its body: the fields of the other bodies are not
/// asked of it, and a type no template is for refuses the items.
#[test]
fn an_items_type_picks_its_body() {
    for height in ["", "row_height=20, "] {
        let src: String = format!(
            "View v {{ List list {height}width=fill, height=fill {{
        template ListItem for_type=person, $name=\"\" {{ Label name text=$name }}
        template ListItem for_type=place, $city=\"\" {{ Button city text=$city }}
        empty {{ }}
        repeat rows by $item.id {{ ListItem type=$item.kind, name=$item.name, city=$item.city }}
    }} }}"
        );
        let record = |id: i64, fields: &[(&str, &str)]| -> Item { Item::Record(std::iter::once(("id".to_string(), ItemValue::Int(id))).chain(fields.iter().map(|(k, v)| (k.to_string(), text(*v)))).collect()) };
        let mut fx = Fx::with(&src, &[record(1, &[("kind", "person"), ("name", "Ann")]), record(2, &[("kind", "place"), ("city", "Rome")])]);
        let kinds = |fx: &Fx| -> Vec<Vec<Kind>> { fx.rt.list_rows(&fx.page, fx.list).into_iter().map(|row| fx.page.children(row).filter(|body| !fx.kept.look().gone(&fx.page, *body)).map(|body| fx.page.nodes[body].kind).collect()).collect() };
        assert_eq!(kinds(&fx), [vec![Kind::Label], vec![Kind::Button]], "`{height}`");
        // An item changes its type: its row changes its body.
        fx.rt.set_items(&mut fx.page, fx.rows, &[record(1, &[("kind", "place"), ("city", "Oslo")])]).unwrap();
        fx.frame();
        assert_eq!(kinds(&fx), [vec![Kind::Button]], "`{height}`");
        // A type with no template, and an item with no type.
        let wrong: String = fx.rt.set_items(&mut fx.page, fx.rows, &[record(1, &[("kind", "planet")])]).unwrap_err();
        assert!(wrong.contains("G9101") && wrong.contains("its type is `planet`") && wrong.contains("`person`, `place`"), "{wrong}");
        let none: String = fx.rt.set_items(&mut fx.page, fx.rows, &[record(1, &[])]).unwrap_err();
        assert!(none.contains("no field `kind`"), "{none}");
        // A field its own body reads is still asked for.
        let missing: String = fx.rt.set_items(&mut fx.page, fx.rows, &[record(1, &[("kind", "person")])]).unwrap_err();
        assert!(missing.contains("no field `name`"), "{missing}");
        assert_eq!(kinds(&fx), [vec![Kind::Button]], "refused items change no row");
    }
}

/// A Tree's rows the file writes out take the body and the height of the
/// type their line names.
#[test]
fn a_written_row_names_its_type() {
    let src: &str = "View v { Tree list width=fill, height=fill, row_height=20 {
        template TreeItem for_type=group, row_height=36, $title=\"\" { Button title text=$title }
        template TreeItem $title=\"\" { Label title text=$title }
        empty { }
        TreeItem fonts type=group, title=\"Fonts\"
        repeat rows by $item.path { TreeItem level=1, leaf=true, title=$item.title }
        TreeItem colors title=\"Colors\", leaf=true
    } }";
    let mut fx = Fx::with(src, &plain(500));
    let (fonts, colors): (NodeId, NodeId) = (fx.page.find("fonts").unwrap(), fx.page.find("colors").unwrap());
    assert_eq!((fx.rect(fonts).h, fx.rect(colors).h), (Epx(36.0), Epx(20.0)));
    assert_eq!(fx.page.children(fonts).map(|c| fx.page.nodes[c].kind).collect::<Vec<_>>(), [Kind::Button], "one body: the file says its type");
    assert_eq!(fx.rect(colors).y, Epx(36.0), "`fonts` is closed");
    fx.rt.set_opened(&fx.page, fx.list, &ItemKey::from("fonts"), true);
    fx.frame();
    assert_eq!(fx.rect(colors).y, Epx(36.0 + 500.0 * 20.0), "open: its 500 rows lie before `colors`");
    assert!(fx.rt.row_slots(fx.rows).len() < 40);
    // The keys walk the written rows and the items as one list.
    fx.key(Key::Tab, Mods::NONE);
    fx.key(Key::End, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(colors));
    fx.key(Key::Up, Mods::NONE);
    assert_eq!(fx.focused(), Some(ItemKey::Int(499)));
    fx.key(Key::Left, Mods::NONE);
    assert_eq!(fx.input.focused(), Some(fonts), "Left goes to the row it belongs to");
}

/// What the build refuses.
#[test]
fn the_build_refuses_wrong_heights_and_types() {
    let list = |words: &str, body: &str| -> String { format!("arrangement side\nView v {{ List list width=fill, height=fill{words} {{\n{body}\n}} }}\n") };
    let row: &str = "empty { }\nrepeat rows by $item.id { ListItem { Label text=$item.title } }";
    let refused = |code: &str, src: String, part: &str| {
        let text: String = messages(&src);
        assert!(text.contains(code) && text.contains(part), "wanted {code} with `{part}`:\n{text}\n{src}");
    };
    assert_eq!(messages(&list(", row_height=24", row)), "");
    refused("G9022", list(", row_height=0", row), "one height above 0");
    refused("G9022", list(", row_height=fill", row), "one height above 0");
    refused("G9022", list(", row_height=24", "empty { }\nlayout Row { repeat rows by $item.id { ListItem { Label text=$item.title } } }"), "`layout Row`");
    refused("G9022", list(", row_height=24", "empty { }\nrepeat rows capacity=4 { ListItem { Label text=\"\" } }"), "needs `by`");
    refused("G9022", list(", row_height=24", "empty { }\nrepeat rows by $item.id { ListItem height=30 { Label text=$item.title } }"), "a type of its own");
    refused("G9022", list(", row_height=24", "empty { }\nlayout Column { repeat rows by $item.id { ListItem { Label text=$item.title } } }") + "when side { list.layout = Row }\n", "another way");
    refused("G9022", list("", row) + "when side { list.row_height = 20 }\n", "in a `when`");
    // What a person sets in a row is the item's to keep.
    for (control, word) in [("Check on text=\"Done\"", "selected"), ("Slider size min=0, max=9", "value"), ("Input note width=90", "text")] {
        let row = |control: &str| format!("empty {{ }}\nrepeat rows by $item.id {{ ListItem {{ {control} }} }}");
        refused("G9022", list(", row_height=24", &row(control)), &format!("`{word}=$item.…`"));
        assert_eq!(messages(&list(", row_height=24", &row(&format!("{control}, {word}=$item.held").replace("text=\"Done\", ", "")))), "");
        assert_eq!(messages(&list("", &row(control))), "", "a List that makes every row keeps them");
    }
    let types = |lines: &str, row: &str| -> String { list("", &format!("{lines}\nempty {{ }}\nrepeat rows by $item.id {{ {row} }}")) };
    let two: &str = "template ListItem for_type=a, row_height=20 { Label text=\"a\" }\ntemplate ListItem for_type=b { Label text=\"b\" }";
    refused("G9022", types(two, "ListItem type=$item.kind"), "`for_type=b`");
    let two: &str = "template ListItem for_type=a { Label text=\"a\" }\ntemplate ListItem for_type=b { Label text=\"b\" }";
    assert_eq!(messages(&types(two, "ListItem type=$item.kind")), "");
    refused("G9019", types(two, "ListItem"), "with no `type=`");
    refused("G9019", types(two, "ListItem type=c"), "no template is for that type");
    refused("G9019", types(two, "ListItem type=3"), "takes a word");
    refused("G9019", types("template ListItem { Label text=\"a\" }", "ListItem type=$item.kind"), "no template here is for one");
    refused("G9019", types("template ListItem for_type=a { Label text=\"a\" }\ntemplate ListItem for_type=a { Label text=\"b\" }", "ListItem type=$item.kind"), "one template a type");
    refused("G9019", types("template ListItem for_type=a { Label text=\"a\" }\ntemplate ListItem for_layout=Row { Label text=\"b\" }", "ListItem type=$item.kind"), "in one List");
    refused("G9019", types("template ListItem row_height=20, for_type=a { Label text=\"a\" }", "ListItem type=a"), "come first");
    refused("G2002", "View v { Panel type=a { Label text=\"a\" } }".to_string(), "picks the template");
}

/// A List with `layout Column { … }` is as tall as its line says, like
/// one with no `layout` block: its rows scroll inside it.
///
/// Red when the rows of the block count into the List's own height: it
/// is then as tall as all of them and never scrolls.
#[test]
fn a_list_with_a_layout_column_is_not_sized_by_its_rows() {
    for h in ["", "row_height=24, "] {
        let src = format!("View v {{ List list {h}width=fill, height=fill {{ empty {{ }}\nlayout Column {{ repeat rows by $item.path {{ ListItem {{ Button b text=$item.title }} }} }} }} }}");
        let fx = Fx::with(&src, &plain(300));
        assert_eq!(fx.rect(fx.list).h, Epx(600.0), "`{h}`");
    }
}

/// Taking out the item the keyboard's cursor is on takes the cursor off
/// the page: an item that comes later does not show it.
///
/// Red when the cursor stays on the row, which is free then and is given
/// to the next new item.
#[test]
fn the_cursor_and_the_press_go_with_their_item() {
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut items: Vec<Item> = plain(5);
        let mut fx = Fx::with(&src, &items);
        fx.key(Key::Tab, Mods::NONE);
        assert_eq!(fx.focused(), Some(ItemKey::Int(0)));
        let first: Item = items.remove(0);
        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
        items.push(first);
        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
        fx.frame();
        assert_eq!(fx.input.focused(), None);
        assert!(fx.shown().iter().all(|row| row.2 & FOCUSED == 0), "{:?}", fx.shown());
        // The same for a press: its item is gone, the one that takes its
        // row is not pressed, and the lift taps nothing.
        fx.point(Phase::Down, 100.0, 5.0, Tool::Finger, Mods::NONE);
        let pressed: Item = items.remove(0);
        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
        items.insert(0, pressed);
        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
        fx.frame();
        assert!(fx.shown().iter().all(|row| row.2 & HELD == 0), "{:?}", fx.shown());
        let heard: EventList = fx.point(Phase::Up, 100.0, 5.0, Tool::Finger, Mods::NONE);
        assert_eq!(fx.said(&heard), Vec::<String>::new());
        // An item that stays keeps it, wherever it is moved.
        fx.key(Key::Tab, Mods::NONE);
        items.reverse();
        fx.rt.set_items(&mut fx.page, fx.rows, &items).unwrap();
        fx.frame();
        assert_eq!(fx.focused(), Some(ItemKey::Int(1)));
    }
}

/// Code that takes out the item the keyboard's cursor is on, and gives the
/// cursor to another control in the same frame, finds it there.
///
/// Red when a list that Esc closes leaves the keyboard nowhere: the next
/// letters are lost, and not in the field that code gave it to.
#[test]
fn the_cursor_code_moves_as_its_item_goes_stays_there() {
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut fx = Fx::with(&src, &plain(5));
        fx.key(Key::Tab, Mods::NONE);
        assert_eq!(fx.focused(), Some(ItemKey::Int(0)));
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(0)).unwrap();
        fx.input.focus_on(&fx.page, &mut fx.rt, fx.kept.frame(), Some(fx.list));
        for _ in 0..2 {
            fx.frame();
            assert_eq!(fx.input.focused(), Some(fx.list));
        }
    }
}

/// The wheel scrolls a List under a mouse that stands still: the row
/// under the mouse is the hovered one, and no other.
///
/// Red when the hovered look rides away with the row the mouse was on.
#[test]
fn the_row_under_a_still_mouse_is_the_hovered_one() {
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut fx = Fx::with(&src, &plain(300));
        let hovered = |fx: &Fx| -> Vec<ItemKey> { fx.shown().into_iter().filter(|row| row.2 & HOVERED != 0).map(|row| row.0).collect() };
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), PointEpx::new(200.0, 100.0));
        fx.frame();
        assert_eq!(hovered(&fx), [ItemKey::Int(4)]);
        for rows in [3i64, 50, 51, 2] {
            fx.rt.set_scroll(fx.list, PointEpx::new(0.0, 24.0 * rows as f32));
            fx.frame();
            assert!(fx.rt.is_moving(), "the page asks for the frame that moves the look");
            fx.frame();
            assert_eq!(hovered(&fx), [ItemKey::Int(4 + rows)]);
        }
        fx.input.unhover(&fx.page, &mut fx.rt);
        fx.scroll_to(0.0);
        assert_eq!(hovered(&fx), []);
        // The scroll bar fades out, and the page is still.
        for _ in 0..120 {
            fx.frame();
        }
        assert!(!fx.rt.is_moving());
    }
}

/// A List scrolled to its end that loses rows shows its last rows in the
/// frame it loses them, whether it makes every row or the ones in view.
///
/// Red when the List stays where it was scrolled to, past its new end.
#[test]
fn a_list_that_loses_rows_ends_at_its_last_one() {
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut fx = Fx::with(&src, &plain(100));
        fx.scroll_to(1.0e6);
        assert_eq!(fx.offset(), 24.0 * 100.0 - 600.0);
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(40)).unwrap();
        fx.frame();
        assert_eq!(fx.offset(), 24.0 * 40.0 - 600.0);
        assert_eq!(fx.shown().last().unwrap().0, ItemKey::Int(39));
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(3)).unwrap();
        fx.frame();
        assert_eq!((fx.offset(), fx.shown().len()), (0.0, 3));
    }
}

/// Up at the first row stays there, also in a List that had more rows
/// before: a row with no item is no place for the cursor.
///
/// Red when the search for the nearest box above finds such a row, at
/// the page's corner.
#[test]
fn the_cursor_goes_to_no_row_without_an_item() {
    for src in [PLAIN.to_string(), PLAIN.replace(", row_height=24", "").replace("ListItem {", "ListItem height=24 {")] {
        let mut fx = Fx::with(&src, &plain(20));
        fx.rt.set_items(&mut fx.page, fx.rows, &plain(5)).unwrap();
        fx.frame();
        fx.key(Key::Tab, Mods::NONE);
        fx.key(Key::Up, Mods::NONE);
        assert_eq!(fx.focused(), Some(ItemKey::Int(0)));
        for _ in 0..8 {
            fx.key(Key::Down, Mods::NONE);
        }
        assert_eq!(fx.focused(), Some(ItemKey::Int(4)));
    }
}

/// A List of files, each with a bar as long as the item says, the widget
/// of the bar with a `transition` of its own. `words` go on the List's
/// line.
fn bar_page(words: &str) -> String {
    format!(
        "widget ProgressBar $value=0, $min=0, $max=100 {{
    transition duration=0.2
    Layers height=4 {{
        slot track width=fill, height=4 {{ slot progress automatic=length by $value in $min..$max {{ Rectangle fill color=#5A9BFF }} }}
        Label says text=$value
    }}
}}
View v {{
    List list width=200, height=fill{words} {{
        template ListItem $percent=0, $most=100 {{ ProgressBar bar value=$percent, max=$most, width=fill }}
        empty {{ }}
        repeat rows by $item.path {{ ListItem percent=$item.percent, most=$item.most }}
    }}
}}"
    )
}

/// An item with a bar. Its percent is a whole number in every other
/// item: both kinds of number must move the bar alike.
fn bar(path: i64, percent: f32, most: i64) -> Item {
    let is_whole: bool = path % 2 == 1 && percent.fract() == 0.0;
    let value: ItemValue = if is_whole { ItemValue::Int(percent as i64) } else { ItemValue::Num(percent) };
    Item::Record(vec![("path".to_string(), ItemValue::Int(path)), ("percent".to_string(), value), ("most".to_string(), ItemValue::Int(most))])
}

/// How long the bar of `key` is drawn, and the number beside it.
fn bar_of(fx: &Fx, key: i64) -> (f32, String) {
    let row: NodeId = fx.rt.row_for_key(&fx.page, fx.list, &ItemKey::Int(key)).expect("a row in view");
    let of = |kind: Kind| fx.page.descendants(row).find(|node| fx.page.nodes[*node].kind == kind).unwrap();
    let words: String = fx.rt.text_of(&fx.page, of(Kind::Label)).unwrap_or("").to_string();
    (fx.rect(of(Kind::Rectangle)).w.0, words)
}

/// A widget's `value=`, `min=` and `max=` from a row's item: its bar and
/// its number say what the item says in the first frame. An item that
/// changes lets the bar glide as the widget's `transition` says; a row
/// that gets ANOTHER item shows that one's bar at once.
///
/// Red when the item's field does not reach the widget's `$value`, and
/// when a row's bar slides from the length another item had.
#[test]
fn a_widgets_value_comes_from_the_item() {
    for words in ["", ", row_height=30"] {
        let items: Vec<Item> = (0..200).map(|path| bar(path, 10.0 + (path % 5) as f32 * 10.0, 100)).collect();
        let mut fx = Fx::with(&bar_page(words), &items);
        assert_eq!((bar_of(&fx, 0), bar_of(&fx, 3)), ((20.0, "10".to_string()), (80.0, "40".to_string())), "`{words}`, the first frame");
        assert!(fx.rt.set_item(&mut fx.page, fx.rows, &bar(0, 50.0, 100)).unwrap());
        fx.frame();
        assert_eq!(bar_of(&fx, 0).1, "50", "`{words}`");
        fx.frame();
        let on_its_way: f32 = bar_of(&fx, 0).0;
        assert!(on_its_way > 19.6 && on_its_way < 100.0, "`{words}`: the bar glides: {on_its_way}");
        for _ in 0..20 {
            fx.frame();
        }
        assert_eq!(bar_of(&fx, 0).0, 100.0, "`{words}`");
        // The range is the item's too.
        assert!(fx.rt.set_item(&mut fx.page, fx.rows, &bar(1, 20.0, 40)).unwrap());
        for _ in 0..20 {
            fx.frame();
        }
        assert_eq!(bar_of(&fx, 1).0, 100.0, "`{words}`: 20 of 40");
        // Other items in the same rows.
        let others: Vec<Item> = (1000..1200).map(|path| bar(path, 100.0, 100)).collect();
        fx.rt.set_items(&mut fx.page, fx.rows, &others).unwrap();
        fx.frame();
        assert_eq!(bar_of(&fx, 1002), (200.0, "100".to_string()), "`{words}`: at once");
    }
    let mut fx = Fx::with(&bar_page(", row_height=30"), &(0..200).map(|path| bar(path, (path / 2) as f32, 100)).collect::<Vec<_>>());
    fx.rt.set_scroll(fx.list, PointEpx::new(0.0, 30.0 * 100.0));
    fx.frame();
    assert_eq!(bar_of(&fx, 100), (100.0, "50".to_string()), "a row that scrolls in shows its item's bar at once");
}

/// `set_item` writes the one row of its item, says whether there is such
/// an item, and refuses one that does not fit.
#[test]
fn one_item_is_handed_anew() {
    for words in ["", ", row_height=30"] {
        let items: Vec<Item> = (0..2000).map(|path| bar(path, 10.0, 100)).collect();
        let count: usize = if words.is_empty() { 60 } else { 2000 };
        let mut fx = Fx::with(&bar_page(words), &items[..count]);
        assert_eq!(fx.rt.set_item(&mut fx.page, fx.rows, &bar(5000, 1.0, 100)), Ok(false), "no such item");
        assert_eq!(fx.rt.set_item(&mut fx.page, fx.rows, &bar(2, 10.0, 100)), Ok(true));
        fx.frame();
        assert_eq!(fx.rt.debug_layout_stats().placed, 0, "the same item again changes nothing");
        let wrong: String = fx.rt.set_item(&mut fx.page, fx.rows, &Item::Record(vec![("path".to_string(), ItemValue::Int(2)), ("percent".to_string(), text("half")), ("most".to_string(), ItemValue::Int(1))])).unwrap_err();
        assert!(wrong.contains("G9101") && wrong.contains("`percent`"), "{wrong}");
        let wrong: String = fx.rt.set_item(&mut fx.page, fx.rows, &Item::Record(vec![("name".to_string(), ItemValue::Int(2))])).unwrap_err();
        assert!(wrong.contains("G9102") && wrong.contains("`path`"), "{wrong}");
        assert_eq!(bar_of(&fx, 2).1, "10");
        // One out of view: its row says it when it comes in.
        let last: i64 = count as i64 - 1;
        assert_eq!(fx.rt.set_item(&mut fx.page, fx.rows, &bar(last, 70.0, 100)), Ok(true));
        fx.scroll_to(1.0e6);
        assert_eq!(bar_of(&fx, last).1, "70", "`{words}`");
    }
}

/// `set_item` in a Tree: an item that becomes a folder, sits at another
/// level or gets another type of row folds and places the rows after it
/// as `set_items` does.
#[test]
fn one_item_of_a_tree_changes_its_place_in_it() {
    for heights in [true, false] {
        let mut items: Vec<Item> = files(60);
        let mut by_one: Fx = Fx::with(&tree_page(heights), &items);
        let mut by_all: Fx = Fx::with(&tree_page(heights), &items);
        for (at, level, kind) in [(1usize, 1i64, "folder"), (2, 2, "code"), (0, 0, "note"), (8, 0, "folder"), (8, 0, "note"), (1, 0, "code")] {
            items[at] = file(at as i64, level, kind);
            assert_eq!(by_one.rt.set_item(&mut by_one.page, by_one.rows, &items[at]), Ok(true));
            by_all.rt.set_items(&mut by_all.page, by_all.rows, &items).unwrap();
            for fx in [&mut by_one, &mut by_all] {
                let key: ItemKey = ItemKey::from("p00000");
                fx.rt.set_opened(&fx.page, fx.list, &key, true);
                fx.frame();
            }
            assert_eq!(by_one.shown(), by_all.shown(), "{heights}, item {at} is a {kind} at {level}");
        }
    }
}
