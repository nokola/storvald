//! `Menu` and `MenuItem`: what a right click opens. Which Menu opens, where,
//! what closes it, the keys in it and the keys of its items, the row's item
//! in it, and the code a build writes for its handlers.

use gogo_ui::draw::{Draw, TextAlign};
use gogo_ui::emit::{WidgetCode, emit_rust_with};
use gogo_ui::input::{Buttons, Event, EventKind, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Action, Kind, NO_NODE, NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{FOCUSED, HOVERED, Item, ItemKey, ItemValue, MENU_OPENED, Runtime, SELECTED};
use gogo_ui::{CompileOptions, Compiled, Epx, KeptFrame, PointEpx, compile, compile_with};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 600.0);

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

/// A tree of files: a Menu for a file's row, another for a folder's, and one
/// for the Tree itself, whose free room is below its rows.
const FILES: &str = "View v {
    Column width=fill, height=fill {
        Button top text=\"Top\", height=30, on:activate=TopPressed
        Tree files width=fill, height=fill, on:change=FilePicked, on:activate=FilePressed {
            Menu on:open=ListMenuOpened {
                MenuItem text=\"New file\", on:activate=NewFile
            }
            template TreeItem for_type=file, $title=\"\", $can_rename=\"visible\", $is_old=false {
                Label text=$title, height=20
                Menu on:open=FileMenuOpened {
                    MenuItem text=\"Rename\", keys=F2, visibility=$can_rename, on:activate=RenameFile
                    MenuItem text=$title, disabled=$is_old, on:activate=OpenFile
                    Divider
                    MenuItem text=\"Delete\", keys=Delete, on:activate=DeleteFile
                }
            }
            template TreeItem for_type=folder, $title=\"\" {
                Label text=$title, height=20
                Menu {
                    MenuItem text=\"New file here\", on:activate=NewFileIn
                }
            }
            empty { Label text=\"No files\" }
            repeat rows by $item.path {
                TreeItem type=$item.type, leaf=true, title=$item.title, can_rename=$item.can_rename, is_old=$item.is_old
            }
        }
    }
}
";

fn file(path: &str, can_rename: bool, is_old: bool) -> Item {
    Item::Record(vec![
        ("path".to_string(), ItemValue::Str(path.to_string())),
        ("type".to_string(), ItemValue::Str("file".to_string())),
        ("title".to_string(), ItemValue::Str(format!("the {path}"))),
        ("can_rename".to_string(), ItemValue::Str(if can_rename { "visible" } else { "gone" }.to_string())),
        ("is_old".to_string(), ItemValue::Bool(is_old)),
    ])
}

/// A folder's record: the fields of a file's Menu are not in it.
fn folder(path: &str) -> Item {
    Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string())), ("type".to_string(), ItemValue::Str("folder".to_string())), ("title".to_string(), ItemValue::Str(path.to_string()))])
}

fn key(path: &str) -> ItemKey {
    ItemKey::Str(path.to_string())
}

/// What an event says: the handler the file names, and the key of the row.
type Heard = (String, Option<ItemKey>);

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        Fx::of(compile(src, &|_| None))
    }

    fn of(c: Compiled) -> Fx {
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    /// `FILES` with a folder, three files and free room under them.
    fn files() -> Fx {
        let mut fx = Fx::new(FILES);
        fx.set(&[folder("docs"), file("a.md", true, false), file("b.md", false, false), file("c.md", true, true)]);
        fx
    }

    fn set(&mut self, items: &[Item]) {
        self.set_of("rows", items);
    }

    fn set_of(&mut self, repeat: &str, items: &[Item]) {
        let repeat: NodeId = self.page.find(repeat).unwrap_or_else(|| panic!("the repeat {repeat}"));
        self.rt.set_items(&mut self.page, repeat, items).unwrap();
        self.frame();
    }

    /// One frame, checked against the page drawn anew.
    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        assert_eq!(self.draws, gogo_ui::draw::draw(&self.page, self.kept.frame()), "what is drawn is what a page drawn anew shows");
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    fn row(&self, path: &str) -> NodeId {
        let files: NodeId = self.page.find("files").expect("the Tree");
        self.rt.list_rows(&self.page, files).into_iter().find(|row| self.rt.item_key(&self.page, *row) == Some(&key(path))).unwrap_or_else(|| panic!("no row for {path}"))
    }

    fn heard(&self, events: &EventList) -> Vec<Heard> {
        events
            .iter()
            .map(|event: &Event| {
                let name: String = match event.action {
                    Some(Action::Named(name)) => self.page.str(name).to_string(),
                    _ => format!("{:?}", event.kind),
                };
                (name, self.rt.item_key(&self.page, event.node).cloned())
            })
            .collect()
    }

    fn touch(&mut self, touch: Touch) -> Vec<Heard> {
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, touch);
        let heard: Vec<Heard> = self.heard(&events);
        self.frame();
        heard
    }

    /// A click of `button` at `at`: what its press and its lift say.
    fn click(&mut self, button: Buttons, at: PointEpx) -> Vec<Heard> {
        let mut heard: Vec<Heard> = self.touch(Touch::mouse(Phase::Down, at, 1.0, button));
        heard.extend(self.touch(Touch::mouse(Phase::Up, at, 1.1, Buttons::NONE)));
        heard
    }

    fn right_click(&mut self, at: PointEpx) -> Vec<Heard> {
        self.click(Buttons::SECONDARY, at)
    }

    fn right_click_row(&mut self, path: &str) -> Vec<Heard> {
        let at: PointEpx = self.rect(self.row(path)).center();
        self.right_click(at)
    }

    fn key(&mut self, k: Key, mods: Mods) -> Vec<Heard> {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, k, mods);
        let heard: Vec<Heard> = self.heard(&events);
        self.frame();
        heard
    }

    /// The items that show, top to bottom, with their words.
    fn items(&self) -> Vec<(NodeId, String)> {
        let frame = self.kept.frame();
        let mut items: Vec<(f32, NodeId, String)> = Vec::new();
        for node in self.page.node_ids().filter(|node| self.page.nodes[node.index()].kind == Kind::MenuItem) {
            let mut at: NodeId = node;
            let mut is_shown: bool = !self.page.repeats.iter().any(|repeat| repeat.template == node);
            while at != NO_NODE {
                is_shown &= !frame.look().gone(&self.page, at);
                at = self.page.declared_parent(at);
            }
            if !is_shown {
                continue;
            }
            let Some(Value::VText { text, .. }) = frame.look().prop(&self.page, node, PropKey::Text) else { panic!("an item with no words") };
            items.push((self.rect(node).y.0, node, self.page.str(text).to_string()));
        }
        items.sort_by(|one, two| one.0.total_cmp(&two.0));
        items.into_iter().map(|(_, node, words)| (node, words)).collect()
    }

    fn words(&self) -> Vec<String> {
        self.items().into_iter().map(|(_, words)| words).collect()
    }

    fn item(&self, words: &str) -> NodeId {
        self.items().into_iter().find(|(_, of)| of == words).unwrap_or_else(|| panic!("no item {words}")).0
    }

    /// The words of the item Enter takes.
    fn lit(&self) -> Option<String> {
        self.items().into_iter().find(|(node, _)| self.rt.has(*node, FOCUSED)).map(|(_, words)| words)
    }

    /// The box of the open Menu.
    fn menu_box(&self) -> RectEpx {
        let mut at: NodeId = self.items().first().expect("a menu is open").0;
        while self.page.nodes[at.index()].kind != Kind::Menu {
            at = self.page.declared_parent(at);
        }
        self.rect(at)
    }

    fn pick(&mut self, words: &str) -> Vec<Heard> {
        let at: PointEpx = self.rect(self.item(words)).center();
        self.click(Buttons::PRIMARY, at)
    }
}

fn said(name: &str, path: &str) -> Vec<Heard> {
    vec![(name.to_string(), Some(key(path)))]
}

#[test]
fn each_kind_of_row_opens_its_own_menu_and_the_free_room_the_trees() {
    let mut fx = Fx::files();
    assert!(fx.words().is_empty(), "closed until it is asked for");
    assert_eq!(fx.right_click_row("a.md"), said("FileMenuOpened", "a.md"));
    assert_eq!(fx.words(), ["Rename", "the a.md", "Delete"], "with the words of the row's item");
    assert_eq!(fx.right_click_row("docs"), [], "this Menu hears no opening");
    assert_eq!(fx.words(), ["New file here"]);
    let below: PointEpx = PointEpx::new(200.0, 500.0);
    assert_eq!(fx.right_click(below), [("ListMenuOpened".to_string(), None)]);
    assert_eq!(fx.words(), ["New file"]);
    // No Menu is written around the Button.
    assert_eq!(fx.right_click(PointEpx::new(20.0, 10.0)), []);
    assert!(fx.words().is_empty() && !fx.rt.is_menu_open());
}

#[test]
fn an_item_is_made_once_and_its_handler_gets_the_row() {
    let mut fx = Fx::files();
    let items: usize = fx.page.nodes.iter().filter(|node| node.kind == Kind::MenuItem).count();
    assert_eq!(items, 5, "four rows, and no item is made twice");
    for path in ["c.md", "a.md"] {
        fx.right_click_row(path);
        assert_eq!(fx.pick("Delete"), said("DeleteFile", path));
        assert!(fx.words().is_empty() && !fx.rt.is_menu_open(), "picked: it is closed");
    }
    let before: usize = fx.page.nodes.len();
    for _ in 0..5 {
        fx.right_click_row("a.md");
        fx.right_click_row("docs");
    }
    assert_eq!(fx.page.nodes.len(), before);
}

/// Red when a picked `Delete` takes the file that is in the row by now.
#[test]
fn the_item_the_menu_was_opened_on_is_the_one_it_is_about() {
    let mut fx = Fx::files();
    fx.right_click_row("a.md");
    fx.set(&[file("new.md", true, false), file("b.md", true, false), folder("docs")]);
    assert_eq!(fx.words(), ["Rename", "the a.md", "Delete"], "it stays open");
    assert_eq!(fx.pick("Delete"), said("DeleteFile", "a.md"));
}

#[test]
fn a_field_of_the_item_takes_an_item_away_or_turns_it_off() {
    let mut fx = Fx::files();
    fx.right_click_row("b.md");
    assert_eq!(fx.words(), ["the b.md", "Delete"], "b.md cannot be renamed");
    fx.right_click_row("a.md");
    assert_eq!(fx.words(), ["Rename", "the a.md", "Delete"], "and the next row can");
    fx.key(Key::Escape, Mods::NONE);
    fx.right_click_row("c.md");
    assert_eq!(fx.pick("the c.md"), [], "turned off");
    assert!(fx.rt.is_menu_open(), "a press on it does not close the menu");
    for lit in ["Rename", "Delete", "Rename"] {
        fx.key(Key::Down, Mods::NONE);
        assert_eq!(fx.lit().as_deref(), Some(lit), "the keys pass it by");
    }
}

/// Red when a right click on a row none of whose items shows leaves an empty
/// plate on the page, or the next row's Menu with it.
#[test]
fn a_menu_with_nothing_to_pick_stays_closed() {
    let src: String = FILES.replace("MenuItem text=$title, disabled=$is_old, on", "MenuItem text=$title, visibility=$can_rename, on").replace("MenuItem text=\"Delete\", keys", "MenuItem text=\"Delete\", visibility=$can_rename, keys");
    let mut fx = Fx::new(&src);
    fx.set(&[file("a.md", true, false), file("b.md", false, false)]);
    fx.right_click_row("b.md");
    assert!(!fx.rt.is_menu_open() && !fx.rt.has(fx.row("b.md"), MENU_OPENED));
    assert_eq!(fx.key(Key::Delete, Mods::NONE), [], "nothing has the keyboard");
    fx.right_click_row("a.md");
    assert_eq!(fx.words(), ["Rename", "the a.md", "Delete"]);
}

#[test]
fn it_opens_at_the_mouse_and_inside_the_page() {
    let mut fx = Fx::files();
    let row: RectEpx = fx.rect(fx.row("a.md"));
    let at: PointEpx = PointEpx::new(50.0, row.center().y.0);
    fx.right_click(at);
    let menu: RectEpx = fx.menu_box();
    assert_eq!(menu.origin(), at);
    assert!(menu.w.0 > 100.0 && menu.h.0 > 60.0, "{menu:?}");
    let widths: Vec<Epx> = fx.items().iter().map(|(node, _)| fx.rect(*node).w).collect();
    assert!(widths.iter().all(|width| *width == widths[0]), "every item is as wide as the widest: {widths:?}");
    // At the right edge it opens to the left.
    let edge: PointEpx = PointEpx::new(390.0, at.y.0);
    fx.right_click(edge);
    assert_eq!((fx.menu_box().right(), fx.menu_box().y), (edge.x, edge.y));
    // At the bottom, up.
    fx.right_click(PointEpx::new(50.0, 595.0));
    assert_eq!(fx.menu_box().bottom(), Epx(595.0));
}

#[test]
fn its_keys_stand_at_the_right_of_the_words() {
    let mut fx = Fx::files();
    fx.right_click_row("a.md");
    let texts: Vec<(String, RectEpx, TextAlign)> = fx
        .draws
        .iter()
        .filter_map(|draw| if let Draw::Text { text, rect, halign, .. } = draw { Some((fx.page.str(*text).to_string(), *rect, *halign)) } else { None })
        .collect();
    let of = |words: &str, side: TextAlign| texts.iter().find(|(text, _, halign)| text == words && *halign == side).unwrap_or_else(|| panic!("{words} at {side:?} is not drawn: {texts:?}")).1;
    for (words, keys) in [("Rename", "F2"), ("Delete", "Delete")] {
        let item: RectEpx = fx.rect(fx.item(words));
        for at in [of(words, TextAlign::Start), of(keys, TextAlign::End)] {
            assert_eq!((at.x, at.right()), (item.x + Epx(12.0), item.right() - Epx(12.0)), "{words}: the room around them");
            assert!(at.y >= item.y && at.bottom() <= item.bottom());
        }
    }
    // Wide enough for the words, the keys and the room between them.
    let letter: f32 = 0.5 * 16.0;
    let widest: f32 = "Delete".len() as f32 * letter * 2.0 + 32.0 + 24.0;
    assert!(fx.rect(fx.item("Delete")).w.0 >= widest, "{:?} against {widest}", fx.rect(fx.item("Delete")));
}

/// What the theme says of every Menu, every MenuItem and every Button is what
/// is drawn, rounded corners included; a word on the node's own line wins.
#[test]
fn a_theme_dresses_every_menu() {
    let src: &str = "theme {
    Menu background=#101010FF, corner_radius=6
    MenuItem background=#202020FF, corner_radius=4
    Button background=#303030FF, corner_radius=3
}
View v {
    Column halign=left, valign=top {
        Button one text=\"One\", corner_radius_top_left=1
        Panel box width=200, height=200 {
            Menu {
                MenuItem text=\"a\", on:activate=A
                MenuItem text=\"b\", corner_radius=0, on:activate=B
            }
        }
    }
}
";
    let mut fx = Fx::new(src);
    let at: PointEpx = fx.rect(fx.page.find("box").expect("the box")).center();
    fx.right_click(at);
    let corners = |of: u8| fx.draws.iter().filter_map(|draw| match draw {
        Draw::Quad { color, corner, .. } if color.0[0] == of => Some([*corner; 4]),
        Draw::QuadCorners { color, corners, .. } if color.0[0] == of => Some(*corners),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(corners(0x10), [[Epx(6.0); 4]]);
    assert_eq!(corners(0x20), [[Epx(4.0); 4], [Epx(0.0); 4]]);
    assert_eq!(corners(0x30), [[Epx(1.0), Epx(3.0), Epx(3.0), Epx(3.0)]]);
}

#[test]
fn a_press_beside_it_closes_it_and_does_nothing_else() {
    let mut fx = Fx::files();
    fx.right_click_row("a.md");
    let top: PointEpx = fx.rect(fx.page.find("top").expect("the Button")).center();
    assert_eq!(fx.click(Buttons::PRIMARY, top), [], "the Button under it is not pressed");
    assert!(!fx.rt.is_menu_open() && fx.words().is_empty());
    assert_eq!(fx.click(Buttons::PRIMARY, top)[0].0, "TopPressed", "the next press is the page's again");
    // A back request closes it, as any Popup.
    fx.right_click_row("a.md");
    assert!(fx.input.hide_top_popup(&fx.page, &mut fx.rt).is_some());
    assert!(!fx.rt.is_menu_open());
    fx.frame();
    assert!(fx.input.hide_top_popup(&fx.page, &mut fx.rt).is_none());
    // Between two items, on the line and on the menu's edge, nothing happens.
    fx.right_click_row("a.md");
    let menu: RectEpx = fx.menu_box();
    let (delete, title): (RectEpx, RectEpx) = (fx.rect(fx.item("Delete")), fx.rect(fx.item("the a.md")));
    for at in [PointEpx::new(menu.x.0 + 1.0, menu.y.0 + 1.0), PointEpx::new(title.center().x.0, (title.bottom().0 + delete.y.0) / 2.0)] {
        assert_eq!(fx.click(Buttons::PRIMARY, at), [], "{at:?}");
        assert!(fx.rt.is_menu_open(), "{at:?}");
    }
    assert_eq!(fx.right_click(delete.center()), [], "the right button picks nothing");
    assert!(fx.rt.is_menu_open());
}

#[test]
fn the_row_has_a_line_around_it_and_the_picked_row_stays() {
    let lines = |fx: &Fx| fx.draws.iter().filter(|draw| matches!(draw, Draw::Quad { rect, color, border, .. } if *rect == fx.rect(fx.row("a.md")) && color.0[3] == 0 && *border == Epx(1.0))).count();
    let mut fx = Fx::files();
    let docs: PointEpx = fx.rect(fx.row("docs")).center();
    fx.click(Buttons::PRIMARY, docs);
    assert_eq!(lines(&fx), 0);
    fx.right_click_row("a.md");
    assert_eq!(lines(&fx), 1);
    assert!(fx.rt.has(fx.row("docs"), SELECTED) && !fx.rt.has(fx.row("a.md"), SELECTED));
    assert!(fx.rt.has(fx.row("a.md"), MENU_OPENED));
    fx.key(Key::Escape, Mods::NONE);
    assert_eq!((lines(&fx), fx.rt.has(fx.row("a.md"), MENU_OPENED)), (0, false));
    // A look of the file's own takes the line's place.
    let src: String = FILES.replace("is_old=$item.is_old\n", "is_old=$item.is_old { when menu_opened background=#FF0000FF }\n");
    assert_ne!(src, FILES);
    let mut own = Fx::new(&src);
    own.set(&[file("a.md", true, false)]);
    own.right_click_row("a.md");
    assert_eq!(lines(&own), 0);
    assert!(own.draws.iter().any(|draw| matches!(draw, Draw::Quad { color, .. } if color.0 == [255, 0, 0, 255])));
}

#[test]
fn the_mouse_lights_items_and_nothing_under_the_menu() {
    let mut fx = Fx::files();
    let under: PointEpx = fx.rect(fx.row("b.md")).center();
    fx.right_click_row("a.md");
    let hover = |fx: &mut Fx, at: PointEpx| {
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
        fx.frame();
        fx.lit()
    };
    let rename: PointEpx = fx.rect(fx.item("Rename")).center();
    assert_eq!(hover(&mut fx, rename).as_deref(), Some("Rename"));
    assert_eq!(fx.key(Key::Down, Mods::NONE), []);
    assert_eq!(fx.lit().as_deref(), Some("the a.md"), "the keys go on from the mouse's");
    let beside: PointEpx = PointEpx::new(5.0, under.y.0);
    assert_eq!(hover(&mut fx, beside), None);
    assert!(!fx.rt.has(fx.row("b.md"), HOVERED), "a row beside the menu is not lit");
    fx.key(Key::Escape, Mods::NONE);
    hover(&mut fx, beside);
    assert!(fx.rt.has(fx.row("b.md"), HOVERED));
}

#[test]
fn the_keyboard_opens_it_walks_it_and_picks() {
    let mut fx = Fx::files();
    let at: PointEpx = fx.rect(fx.row("a.md")).center();
    fx.click(Buttons::PRIMARY, at);
    for (k, mods) in [(Key::Menu, Mods::NONE), (Key::F(10), Mods::SHIFT)] {
        assert_eq!(fx.key(k, mods), said("FileMenuOpened", "a.md"));
        assert_eq!(fx.menu_box().y, fx.rect(fx.row("a.md")).bottom(), "under the row");
        assert_eq!(fx.lit().as_deref(), Some("Rename"), "the first item");
        for (k, lit) in [(Key::Up, "Delete"), (Key::Up, "the a.md"), (Key::Home, "Rename"), (Key::End, "Delete"), (Key::Down, "Rename"), (Key::Tab, "the a.md"), (Key::TabBack, "Rename")] {
            assert_eq!(fx.key(k, Mods::NONE), []);
            assert_eq!(fx.lit().as_deref(), Some(lit), "{k:?}");
        }
        assert_eq!(fx.key(Key::Char('x'), Mods::NONE), [], "every key is the menu's");
        assert_eq!(fx.key(Key::Enter, Mods::NONE), said("RenameFile", "a.md"));
        assert!(!fx.rt.is_menu_open());
    }
    assert_eq!(fx.input.focused(), Some(fx.row("a.md")), "the keyboard stays on the row");
    fx.key(Key::Menu, Mods::NONE);
    assert_eq!(fx.key(Key::Menu, Mods::NONE), [], "the same key closes it");
    assert!(!fx.rt.is_menu_open());
    // In the open menu its items' keys work too.
    fx.right_click_row("c.md");
    assert_eq!(fx.key(Key::Delete, Mods::NONE), said("DeleteFile", "c.md"));
}

/// Red when `keys=` is drawn and not heard, when Delete on a folder's row
/// takes the keys of a file's Menu, or when an item that is gone is picked by
/// its keys.
#[test]
fn the_keys_of_an_item_work_on_the_row_with_the_menu_closed() {
    let mut fx = Fx::files();
    assert_eq!(fx.key(Key::Delete, Mods::NONE), [], "nothing has the keyboard");
    for (path, k, heard) in [("a.md", Key::F(2), Some("RenameFile")), ("a.md", Key::Delete, Some("DeleteFile")), ("b.md", Key::F(2), None), ("b.md", Key::Delete, Some("DeleteFile")), ("docs", Key::Delete, None), ("docs", Key::F(2), None)] {
        let at: PointEpx = fx.rect(fx.row(path)).center();
        fx.click(Buttons::PRIMARY, at);
        assert_eq!(fx.key(k, Mods::NONE), heard.map(|name| said(name, path)).unwrap_or_default(), "{k:?} on {path}");
        assert!(!fx.rt.is_menu_open());
        assert_eq!(fx.key(k, Mods::SHIFT), [], "Shift+{k:?} is another key");
    }
}

/// Red when Delete in a field of the row deletes the row's file.
#[test]
fn a_field_that_is_typed_in_keeps_its_keys() {
    let src: &str = "View v {
    Panel box width=300, height=200 {
        Input name text=\"abc\", halign=left, valign=top, width=200, height=30, on:change=Named
        Menu {
            MenuItem text=\"Delete\", keys=Delete, on:activate=DeleteIt
            MenuItem text=\"New\", keys=\"Ctrl+Shift+N\", on:activate=NewOne
        }
    }
}
";
    let mut fx = Fx::new(src);
    let field: NodeId = fx.page.find("name").expect("the Input");
    let at: PointEpx = PointEpx::new(fx.rect(field).x.0 + 9.0, fx.rect(field).center().y.0);
    fx.click(Buttons::PRIMARY, at);
    assert_eq!(fx.input.focused(), Some(field));
    let heard: Vec<Heard> = fx.key(Key::Delete, Mods::NONE);
    assert!(heard.iter().all(|(name, _)| name != "DeleteIt"), "{heard:?}");
    let Some(Value::VText { text, .. }) = fx.kept.frame().look().prop(&fx.page, field, PropKey::Text) else { panic!("the field's text") };
    assert_eq!(fx.page.str(text).len(), 2, "a letter is gone");
    let free: PointEpx = PointEpx::new(fx.rect(field).right().0 + 50.0, fx.rect(field).bottom().0 + 50.0);
    fx.right_click(free);
    assert_eq!(fx.words(), ["Delete", "New"]);
    assert_eq!(fx.key(Key::Char('N'), Mods { shift: true, ctrl: true, alt: false }), [("NewOne".to_string(), None)]);
}

#[test]
fn a_finger_held_still_opens_it_and_its_lift_taps_nothing() {
    let mut fx = Fx::files();
    let at: PointEpx = fx.rect(fx.row("a.md")).center();
    let finger = |phase: Phase, at: PointEpx, t: f64| Touch { id: 7, tool: Tool::Finger, ..Touch::mouse(phase, at, t, Buttons::PRIMARY) };
    let wait = |fx: &mut Fx, secs: f32| -> Vec<Heard> {
        for _ in 0..(secs / 0.05).round() as i32 {
            fx.input.tick(&fx.page, &mut fx.rt, fx.kept.frame(), 0.05);
        }
        let events: EventList = fx.input.take_autorepeats();
        fx.frame();
        fx.heard(&events)
    };
    fx.touch(finger(Phase::Down, at, 1.0));
    assert_eq!(wait(&mut fx, 0.4), []);
    assert!(!fx.rt.is_menu_open());
    assert_eq!(wait(&mut fx, 0.2), said("FileMenuOpened", "a.md"));
    assert!(fx.rt.is_menu_open());
    assert_eq!(fx.touch(finger(Phase::Up, at, 1.7)), [], "the row is not picked");
    assert!(fx.rt.is_menu_open() && !fx.rt.has(fx.row("a.md"), SELECTED));
    let rename: PointEpx = fx.rect(fx.item("Rename")).center();
    let mut heard: Vec<Heard> = fx.touch(finger(Phase::Down, rename, 2.0));
    heard.extend(fx.touch(finger(Phase::Up, rename, 2.1)));
    assert_eq!(heard, said("RenameFile", "a.md"));
    // A finger that moves, or lifts early, opens nothing.
    for moves in [true, false] {
        fx.touch(finger(Phase::Down, at, 3.0));
        if moves {
            fx.touch(finger(Phase::Move, PointEpx::new(at.x.0, at.y.0 + 40.0), 3.1));
        } else {
            fx.touch(finger(Phase::Up, at, 3.1));
        }
        wait(&mut fx, 1.0);
        assert!(!fx.rt.is_menu_open(), "moves: {moves}");
        fx.touch(finger(Phase::Up, at, 4.2));
    }
}

/// A Menu in no `repeat`'s row and one in a row, each with items made from
/// data.
#[test]
fn a_menu_holds_items_made_from_data() {
    let src: &str = "View v {
    Column {
        Panel box width=200, height=100 {
            Menu on:open=RecentOpened {
                MenuItem text=\"Other\", on:activate=OpenOther
                repeat recent by $item.id {
                    MenuItem text=$item.name, on:activate=OpenRecent
                }
            }
        }
        repeat cards by $item.id {
            Panel card width=200, height=50 {
                Label text=$item.name
                Menu {
                    MenuItem text=$item.name, on:activate=OpenCard
                    repeat pages by $item.id {
                        MenuItem text=$item.title, on:activate=OpenPage
                    }
                }
            }
        }
    }
}
";
    let mut fx = Fx::new(src);
    let named = |id: i64, field: &str, words: &str| Item::Record(vec![("id".to_string(), ItemValue::Int(id)), (field.to_string(), ItemValue::Str(words.to_string()))]);
    fx.set_of("cards", &[named(1, "name", "one"), named(2, "name", "two")]);
    let center = |fx: &Fx, name: &str| fx.rect(fx.page.find(name).expect("the box")).center();
    let box_at: PointEpx = center(&fx, "box");
    assert_eq!(fx.right_click(box_at), [("RecentOpened".to_string(), None)]);
    assert_eq!(fx.words(), ["Other"]);
    fx.set_of("recent", &[named(7, "name", "seven"), named(8, "name", "eight")]);
    assert_eq!(fx.words(), ["Other", "seven", "eight"]);
    assert_eq!(fx.key(Key::Up, Mods::NONE), []);
    assert_eq!(fx.lit().as_deref(), Some("eight"));
    assert_eq!(fx.pick("seven"), [("OpenRecent".to_string(), Some(ItemKey::Int(7)))]);
    // A row's own.
    fx.set_of("pages", &[named(70, "title", "a page")]);
    let cards: NodeId = fx.page.find("cards").expect("the repeat");
    let second: PointEpx = fx.rect(fx.rt.items(&fx.page, cards)[1]).center();
    fx.right_click(second);
    assert_eq!(fx.words(), ["two", "a page"]);
    assert_eq!(fx.pick("two"), [("OpenCard".to_string(), Some(ItemKey::Int(2)))]);
    fx.right_click(second);
    assert_eq!(fx.pick("a page"), [("OpenPage".to_string(), Some(ItemKey::Int(70)))]);
}

#[test]
fn one_menu_in_two_templates_is_a_widget() {
    let src: &str = "widget RowMenu $words=\"Open\" {
    signal opened
    Menu {
        MenuItem text=$words, on:activate=emit(opened)
    }
}
View v {
    Tree files width=fill, height=fill {
        template TreeItem for_type=file, $title=\"\" {
            Label text=$title, height=20
            RowMenu on:opened=OpenFile
        }
        template TreeItem for_type=folder, $title=\"\" {
            Label text=$title, height=20
            RowMenu words=\"Unfold\", on:opened=UnfoldFolder
        }
        empty { Label text=\"No files\" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=true, title=$item.title
        }
    }
}
";
    let mut fx = Fx::new(src);
    let of = |path: &str, of_type: &str| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string())), ("type".to_string(), ItemValue::Str(of_type.to_string())), ("title".to_string(), ItemValue::Str(path.to_string()))]);
    fx.set(&[of("a", "file"), of("b", "folder")]);
    for (path, words, heard) in [("a", "Open", "OpenFile"), ("b", "Unfold", "UnfoldFolder")] {
        fx.right_click_row(path);
        assert_eq!(fx.words(), [words]);
        assert_eq!(fx.pick(words), said(heard, path));
    }
}

#[test]
fn a_box_that_hears_every_button_keeps_the_right_one() {
    let src: &str = "View v {
    Panel outer halign=left, valign=top, width=300, height=300 {
        Layers canvas width=100, height=100, halign=left, valign=top, interactive=true, mouse_buttons=any, on:pointer=Drawn
        Menu { MenuItem text=\"One\", on:activate=One }
    }
}
";
    let mut fx = Fx::new(src);
    let heard: Vec<Heard> = fx.right_click(PointEpx::new(50.0, 50.0));
    assert!(!heard.is_empty() && heard.iter().all(|(name, _)| name == "Drawn"), "{heard:?}");
    assert!(!fx.rt.is_menu_open());
    fx.right_click(PointEpx::new(200.0, 200.0));
    assert_eq!(fx.words(), ["One"]);
}

/// A Button at the bottom of the page with a Menu of its own, whose items are
/// picks: two from data under one heading, one in the file.
const PICKS: &str = "View v {
    Button size halign=left, valign=bottom, width=100, height=30, text=\"Size\", on:activate=SizePressed {
        Menu on:open=SizesOpened {
            Label text=\"Size\"
            repeat sizes by $item.name { MenuItem text=$item.name, selected=$item.is_picked, on:activate=SizePicked }
            Divider
            MenuItem bold text=\"Bold\", selected=true, on:activate=BoldPressed
            MenuItem text=\"Reset\", on:activate=ResetPressed
        }
    }
}
";

/// A press on a Button has code open the Button's Menu, over the Button where
/// the page ends, and another press closes it. Items that say `selected=` have
/// a check mark while they are picked, and the room for one while they are not.
///
/// Red when the second press opens the Menu again, or the words of a picked
/// item stand further right than those beside it.
#[test]
fn a_button_opens_its_menu_and_the_picked_items_are_marked() {
    let mut fx = Fx::new(PICKS);
    let size = |name: &str, is_picked: bool| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string())), ("is_picked".to_string(), ItemValue::Bool(is_picked))]);
    fx.set_of("sizes", &[size("Small", false), size("Large", true)]);
    let button: NodeId = fx.page.find("size").expect("the Button");
    let on_it: PointEpx = fx.rect(button).center();
    assert_eq!(fx.click(Buttons::PRIMARY, on_it), [("SizePressed".to_string(), None)]);
    assert!(fx.rt.open_menu(&fx.page, button));
    fx.frame();
    assert!(fx.rt.has(button, MENU_OPENED));
    assert_eq!(fx.words(), ["Small", "Large", "Bold", "Reset"]);
    let (menu, under): (RectEpx, RectEpx) = (fx.menu_box(), fx.rect(button));
    assert_eq!((menu.x, menu.bottom()), (under.x, under.y), "over the Button: the page ends under it");

    let marks = |fx: &Fx| -> Vec<Epx> { fx.draws.iter().filter_map(|draw| if let Draw::Mark { rect, .. } = draw { Some(rect.center().y) } else { None }).collect() };
    let middle = |fx: &Fx, words: &str| fx.rect(fx.item(words)).center().y;
    assert_eq!(marks(&fx), [middle(&fx, "Large"), middle(&fx, "Bold")]);
    let left_of = |fx: &Fx, words: &str| fx.draws.iter().find_map(|draw| if let Draw::Text { text, rect, .. } = draw && fx.page.str(*text) == words { Some(rect.x) } else { None }).expect("drawn");
    assert_eq!(left_of(&fx, "Small"), left_of(&fx, "Large"));
    assert!(left_of(&fx, "Reset") < left_of(&fx, "Small"), "an item that is no pick has no room for a mark");

    assert_eq!(fx.click(Buttons::PRIMARY, on_it), [], "a press on the Button closes it");
    assert!(!fx.rt.is_menu_open() && !fx.rt.has(button, MENU_OPENED));
    // The keys pass the heading by.
    fx.rt.open_menu(&fx.page, button);
    fx.frame();
    fx.key(Key::Down, Mods::NONE);
    assert_eq!(fx.lit().as_deref(), Some("Small"));
    assert_eq!(fx.key(Key::Enter, Mods::NONE), said("SizePicked", "Small"));
    let page: NodeId = fx.page.find("sizes").expect("the repeat");
    assert!(!fx.rt.open_menu(&fx.page, page), "no Menu is written there");
}

/// Red when a Menu opened from inside a Popup is drawn under the Popup.
#[test]
fn a_menu_is_over_the_popup_it_was_opened_in() {
    let src: &str = "View v {
    Button more halign=left, valign=top, width=100, height=30, text=\"More\" {
        Popup list side=bottom, align=start {
            Column {
                repeat rows by $item.path {
                    Panel card width=200, height=40, background=#00FF00FF {
                        Label text=$item.path
                        Menu { MenuItem text=\"One\", on:activate=One }
                    }
                }
            }
        }
    }
}
";
    let mut fx = Fx::new(src);
    let of = |path: &str| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string()))]);
    fx.set(&[of("a"), of("b"), of("c")]);
    let rows: NodeId = fx.page.find("rows").expect("the repeat");
    let at: PointEpx = fx.rect(fx.rt.items(&fx.page, rows)[0]).center();
    fx.right_click(at);
    assert_eq!(fx.pick("One"), said("One", "a"));
}

#[test]
fn what_is_wrong_with_a_menu_is_said_at_build() {
    let menu = |lines: &str| messages(&format!("View v {{\n    Panel box {{\n{lines}\n    }}\n}}\n"));
    assert_eq!(menu("Menu { MenuItem text=\"a\", on:activate=A }"), "");
    for (lines, code, says) in [
        ("Menu { Button text=\"a\", on:activate=A }", "G7031", "`Button` in a Menu"),
        ("Menu { Label text=\"a\"\nDivider }", "G7031", "nothing to pick"),
        ("Menu { }", "G7031", "nothing to pick"),
        ("Menu { MenuItem text=\"a\" }", "G7031", "no `on:activate=`"),
        ("Menu { MenuItem on:activate=A }", "G7031", "no words"),
        ("Menu { MenuItem text=\"a\", on:activate=A { Label text=\"b\" } }", "G7031", "holds nothing"),
        ("MenuItem text=\"a\", on:activate=A", "G7031", "a line of a `Menu`"),
        ("Menu { MenuItem text=\"a\", on:activate=A }\nMenu { MenuItem text=\"b\", on:activate=B }", "G7031", "a second `Menu`"),
        ("Menu { MenuItem text=\"a\", keys=Del, on:activate=A }", "G7032", "`Del` is no key"),
        ("Menu { MenuItem text=\"a\", keys=N, on:activate=A }", "G7032", "`Ctrl+N`"),
        ("Menu { MenuItem text=\"a\", keys=F2, on:activate=A\nMenuItem text=\"b\", keys=F2, on:activate=B }", "G7032", "the same keys"),
        ("Menu { MenuItem text=\"a\", on:activate=A { when hovered keys=F2 } }", "G7032", "a `when` cannot change"),
        ("Menu visibility=visible { MenuItem text=\"a\", on:activate=A }", "G2002", "visibility"),
        ("Menu { MenuItem text=\"a\", wrap=true, on:activate=A }", "G2002", "wrap"),
    ] {
        let said: String = menu(lines);
        assert!(said.lines().any(|line| line.starts_with(code) && line.contains(says)), "{lines}\n{said}");
    }
    assert!(messages("Menu m { MenuItem text=\"a\", on:activate=A }").contains("G7031: a Menu is written inside the node"));
}

/// A file of a Menu for more than one page, and of a row with a Menu of its own.
const MENUS: &str = "widget FileMenu $can_change=gone, $has_path=gone {
    signal rename, delete
    Menu {
        MenuItem text=\"Rename\", keys=F2, visibility=$can_change, on:activate=emit(rename)
        Divider visibility=$can_change
        MenuItem text=\"Delete\", opacity=0.8, visibility=$has_path, on:activate=emit(delete)
        MenuItem text=\"Copy\", on:activate=emit(rename)
    }
}
widget FileRow {
    signal rename
    TreeItem {
        Label text=\"a.md\", height=20
        Menu { MenuItem text=\"Rename it\", on:activate=emit(rename) }
    }
}
widget FileCard {
    signal rename
    Panel card width=100, height=40 {
        FileMenu on:rename=emit(rename)
    }
}
";

/// Each error of `page`, which `uses` `MENUS`: its file (none for the page
/// itself), its line, and what it says.
fn errors_with_menus(page: &str) -> Vec<(String, u32, String)> {
    let loader = |_: &str| Some(MENUS.to_string());
    compile(&format!("uses \"menus.gogo\"\n{page}"), &loader).diags.into_iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| (diag.file, diag.line, format!("{}: {}", diag.code, diag.message))).collect()
}

/// Red when an item that raises a signal is said to have no `on:activate=`: the
/// line at fault is the one that leaves the signal out.
#[test]
fn a_signal_left_out_is_said_at_the_line_that_places_the_menu() {
    assert_eq!(errors_with_menus("View v {\n    Panel box { FileMenu on:rename=RenameFile, on:delete=DeleteFile }\n}\n"), []);
    let said = errors_with_menus("View v {\n    Panel box {\n        FileMenu on:rename=RenameFile\n    }\n}\n");
    assert_eq!(said, [(String::new(), 4, "G7031: `FileMenu` here has no `on:delete=`, so its \"Delete\" would do nothing when it is picked — name its handler: `on:delete=Delete`".to_string())]);
    // The line that leaves it out may be in another widget's body.
    let said = errors_with_menus("View v {\n    FileCard card on:rename=RenameFile\n}\n");
    assert_eq!(said, [("menus.gogo".to_string(), 20, "G7031: `FileMenu` here has no `on:delete=`, so its \"Delete\" would do nothing when it is picked — raise a signal there: `on:delete=emit(delete)`".to_string())]);
}

/// A tool shows the widgets of a file on a page of its own, which hears no
/// signal: a Menu stands open in its place, each item with its room, those it
/// hides faded, and the mouse lights the one it is over. A Menu in a row stays
/// closed, and a right click opens it.
///
/// Red when such a page does not build, its Menu takes no room or shows a part
/// of its items, or a row shows its Menu at once.
#[test]
fn a_tool_shows_a_menu_that_stands_open() {
    let page: &str = "uses \"menus.gogo\"\nView v {\n    Column width=fill, height=fill {\n        Label over text=\"FileMenu\", height=20\n        FileMenu menu\n        Label under text=\"FileRow\", height=20\n        Tree files width=fill, height=100 {\n            empty { }\n            repeat rows by $item.id { FileRow row }\n        }\n    }\n}\n";
    let loader = |_: &str| Some(MENUS.to_string());
    let mut fx: Fx = Fx::of(compile_with(page, &loader, CompileOptions { shows_widgets: true, ..CompileOptions::default() }));
    fx.set(&[Item::Record(vec![("id".to_string(), ItemValue::Str("one".to_string()))])]);
    assert_eq!(fx.words(), ["Rename", "Delete", "Copy"], "open, and the row's is not");
    let (over, under): (RectEpx, RectEpx) = (fx.rect(fx.page.find("over").expect("a Label")), fx.rect(fx.page.find("under").expect("a Label")));
    let menu: RectEpx = fx.menu_box();
    assert!(menu.x == over.x && menu.y == over.bottom() && menu.bottom() == under.y && menu.h.0 > 60.0, "in its place: {over:?} {menu:?} {under:?}");
    let opacity = |fx: &Fx, words: &str| match fx.kept.frame().look().prop(&fx.page, fx.item(words), PropKey::Opacity) {
        Some(Value::VNum(opacity)) => opacity,
        _ => 1.0,
    };
    assert_eq!((opacity(&fx, "Rename"), opacity(&fx, "Delete"), opacity(&fx, "Copy")), (0.6, 0.8 * 0.6, 1.0), "what the file hides is faded");
    let plate = |fx: &Fx, words: &str| fx.kept.frame().look().prop(&fx.page, fx.item(words), PropKey::Background);
    assert_eq!(plate(&fx, "Copy"), None);
    let at: PointEpx = fx.rect(fx.item("Copy")).center();
    fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), at);
    fx.frame();
    assert!(plate(&fx, "Copy").is_some() && plate(&fx, "Rename").is_none(), "the one under the mouse is lit");
    assert_eq!(fx.pick("Copy"), [("Activate".to_string(), None)], "no handler has a name for it");
    assert_eq!(fx.words(), ["Rename", "Delete", "Copy"], "and it stays open");
    let row: PointEpx = PointEpx::new(under.x.0 + 30.0, under.bottom().0 + 10.0);
    fx.right_click(row);
    assert!(fx.rt.is_menu_open() && fx.words().contains(&"Rename it".to_string()), "{:?}", fx.words());
}

/// Red when a saved file leaves a menu on the page that no press closes, or
/// keeps the words an item had from the row it was opened on.
#[test]
fn a_hot_reload_closes_it_and_shows_its_new_words() {
    let mut fx = Fx::files();
    fx.right_click_row("a.md");
    fx.key(Key::Down, Mods::NONE);
    let edited: String = FILES.replace("MenuItem text=$title, disabled=$is_old", "MenuItem text=\"Open\", disabled=$is_old");
    assert_ne!(edited, FILES);
    let mut page: Page = compile(&edited, &|_| None).page;
    fx.rt = fx.rt.carried_to(&fx.page, &mut page).expect("the same nodes");
    (fx.page, fx.kept, fx.input) = (page, KeptFrame::default(), Input::default());
    fx.frame();
    assert!(fx.words().is_empty() && !fx.rt.is_menu_open());
    assert!(!fx.rt.has(fx.row("a.md"), MENU_OPENED));
    fx.right_click_row("a.md");
    assert_eq!(fx.words(), ["Rename", "Open", "Delete"]);
    assert_eq!(fx.lit(), None);
}

/// A handler of a row's Menu is one of the row: it carries the key.
#[test]
fn the_build_writes_the_rows_key_into_a_menus_handlers() {
    let c = compile(FILES, &|_| None);
    let rust: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap();
    for variant in ["        RenameFile(gogo_ui::ItemKey),\n", "        DeleteFile(gogo_ui::ItemKey),\n", "        NewFileIn(gogo_ui::ItemKey),\n", "        FileMenuOpened(gogo_ui::ItemKey),\n", "        NewFile,\n", "        ListMenuOpened,\n"] {
        assert!(rust.contains(variant), "`{}`: {}", variant.trim(), &rust[rust.find("enum Handler").unwrap_or(0)..]);
    }
    assert!(rust.contains("menus: &[MenuInfo {"), "the page the build writes has them");
    // An item a `repeat` in a Menu makes has its own.
    let rust: String = emit_rust_with(&compile(PICKS, &|_| None).page, "m", &WidgetCode::default()).unwrap();
    for variant in ["        SizePicked(gogo_ui::ItemKey),\n", "        BoldPressed,\n"] {
        assert!(rust.contains(variant), "`{}`: {}", variant.trim(), &rust[rust.find("enum Handler").unwrap_or(0)..]);
    }
}

#[test]
fn an_event_code_makes_has_the_items_handler() {
    let fx = Fx::files();
    let delete: NodeId = fx.page.node_ids().rfind(|node| fx.page.nodes[node.index()].kind == Kind::MenuItem).expect("an item");
    assert!(matches!(Event::on(&fx.page, delete, EventKind::Activate).action, Some(Action::Named(_))));
}
