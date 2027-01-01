//! `Tree` and `TreeItem`: rows at levels that open and close; what the
//! build asks of one, a tap, the keys, the rows kept open by key, and
//! what the page hears.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, Event, EventKind, EventList, Input, Key, Mods, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page, PropKey, Value};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, LEAF, OPENED, Runtime, SELECTED};
use gogo_ui::{KeptFrame, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

/// A tree of files: a row's body from a template, its arrow turned by
/// `when opened` and hidden by `when leaf`.
const FILES: &str = "View v {
    Tree files width=fill, height=fill, indent=20, on:change=FilePicked, on:open=FolderOpened, on:activate=FilePressed {
        template TreeItem $title=\"\" {
            Row spacing=6 {
                Label arrow text=\">\"
                Label title text=$title
            }
            when opened arrow.text=\"v\"
            when leaf arrow.visibility=space_only
        }
        empty { Label text=\"No files\" }
        repeat rows by $item.path {
            TreeItem level=$item.level, leaf=$item.is_file, title=$item.title
        }
    }
}
";

/// One row's item: its path is its key.
fn item(path: &str, level: i64, is_folder: bool) -> Item {
    let title: &str = path.rsplit('/').next().unwrap_or(path);
    Item::Record(vec![
        ("path".to_string(), ItemValue::Str(path.to_string())),
        ("title".to_string(), ItemValue::Str(title.to_string())),
        ("level".to_string(), ItemValue::Int(level)),
        ("is_file".to_string(), ItemValue::Bool(!is_folder)),
    ])
}

/// The files of a small project, in the order they show with every
/// folder open.
fn project() -> Vec<Item> {
    vec![
        item("src", 0, true),
        item("src/main.rs", 1, false),
        item("src/ui", 1, true),
        item("src/ui/home.gogo", 2, false),
        item("src/ui/list.gogo", 2, false),
        item("src/lib.rs", 1, false),
        item("docs", 0, true),
        item("docs/readme.md", 1, false),
        item("Cargo.toml", 0, false),
    ]
}

fn key(path: &str) -> ItemKey {
    ItemKey::Str(path.to_string())
}

/// A page whose Tree is named `files` and whose repeat is named `rows`,
/// drawn through the kept frame a host uses.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    files: NodeId,
    rows: NodeId,
}

impl Fx {
    fn new(src: &str, items: &[Item]) -> Fx {
        let mut fx = Fx::named(src, "files", "rows");
        fx.set(items);
        fx
    }

    /// A page whose Tree is named `tree` and whose repeat `rows`, with
    /// no items yet.
    fn named(src: &str, tree: &str, rows: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let files: NodeId = page.find(tree).unwrap_or_else(|| panic!("a Tree named {tree}"));
        let rows: NodeId = page.find(rows).unwrap_or_else(|| panic!("a repeat named {rows}"));
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), files, rows };
        fx.frame();
        fx
    }

    fn set(&mut self, items: &[Item]) {
        self.rt.set_items(&mut self.page, self.rows, items).unwrap();
        self.frame();
    }

    /// One frame of the road a host draws by.
    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut draws, None);
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    /// The row with key `path`.
    fn row(&self, path: &str) -> NodeId {
        let wanted: ItemKey = key(path);
        self.rt.list_rows(&self.page, self.files).into_iter().find(|row| self.rt.item_key(&self.page, *row) == Some(&wanted)).unwrap_or_else(|| panic!("no row for {path}"))
    }

    /// The node named `name` in the body of the row with key `path`.
    fn part(&self, path: &str, name: &str) -> NodeId {
        let row: NodeId = self.row(path);
        self.page.descendants(row).find(|d| self.page.str(self.page.nodes[d.index()].name).rsplit('/').next() == Some(name)).unwrap_or_else(|| panic!("no `{name}` in the row of {path}"))
    }

    /// The text the node named `name` shows, in the row with key `path`.
    fn shown_text(&self, path: &str, name: &str) -> String {
        match self.kept.frame().look().prop(&self.page, self.part(path, name), PropKey::Text) {
            Some(Value::VText { text, .. }) => self.page.str(text).to_string(),
            other => panic!("`{name}` shows no plain text: {other:?}"),
        }
    }

    /// The keys of the rows that show, top to bottom.
    fn shown(&self) -> Vec<String> {
        let look = self.kept.frame().look();
        let mut rows: Vec<(f32, String)> = Vec::new();
        for row in self.rt.list_rows(&self.page, self.files) {
            if look.gone(&self.page, row) {
                continue;
            }
            let Some(ItemKey::Str(path)) = self.rt.item_key(&self.page, row) else { panic!("a row with no key") };
            assert!(self.rect(row).h.0 > 0.0, "a row that shows has room: {path}");
            rows.push((self.rect(row).y.0, path.clone()));
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, path)| path).collect()
    }

    /// A press and a lift at `at`.
    fn click(&mut self, at: PointEpx) -> EventList {
        let mut events: EventList = EventList::new();
        for (phase, t) in [(Phase::Down, 1.0), (Phase::Up, 1.05)] {
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t, id: gogo_ui::MOUSE_ID, tool: gogo_ui::Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }

    /// A tap on the row with key `path`, at its right end: clear of its
    /// content and of the scroll bar, so the row's own box takes it.
    fn tap(&mut self, path: &str) -> EventList {
        let r: RectEpx = self.rect(self.row(path));
        self.click(PointEpx::new(r.x.0 + r.w.0 - 14.0, r.y.0 + r.h.0 / 2.0))
    }

    fn key(&mut self, key: Key) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, Mods::NONE);
        self.frame();
        events
    }

    /// The handler names of `events`, each with what its event is and
    /// the key of the row it is on.
    fn heard(&self, events: &EventList) -> Vec<(String, EventKind, Option<ItemKey>)> {
        events.iter().filter_map(|ev: &Event| self.page.handler_name(ev).map(|name| (name.to_string(), ev.kind, self.rt.item_key(&self.page, ev.node).cloned()))).collect()
    }

    fn focused_path(&self) -> Option<String> {
        let focused: NodeId = self.input.focused()?;
        match self.rt.item_key(&self.page, focused) {
            Some(ItemKey::Str(path)) => Some(path.clone()),
            _ => None,
        }
    }
}

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|path| path.to_string()).collect()
}

/// With no row open, only the rows of the first level show; a tap on a
/// folder shows the rows that belong to it, and no deeper.
#[test]
fn rows_under_a_closed_row_take_no_room_and_a_tap_opens_one() {
    let mut fx = Fx::new(FILES, &project());
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]));
    assert_eq!(fx.shown_text("src", "arrow"), ">");

    let events: EventList = fx.tap("src");
    assert_eq!(fx.shown(), paths(&["src", "src/main.rs", "src/ui", "src/lib.rs", "docs", "Cargo.toml"]), "the rows inside `src` show; `src/ui` is closed, so its own stay away");
    assert!(fx.rt.has(fx.row("src"), OPENED));
    assert_eq!(fx.shown_text("src", "arrow"), "v", "`when opened` turns the arrow");
    // The page hears the pick, then the row's new side, then the press:
    // each on the row, whose key is the tapped row's.
    let heard = fx.heard(&events);
    assert_eq!(heard.len(), 3, "{heard:?}");
    assert_eq!(heard[0].0, "FilePicked");
    assert_eq!((heard[1].0.as_str(), heard[1].1), ("FolderOpened", EventKind::Open(true)));
    assert_eq!((heard[2].0.as_str(), heard[2].1), ("FilePressed", EventKind::Activate));
    assert!(heard.iter().all(|h| h.2 == Some(key("src"))), "{heard:?}");
    assert!(fx.rt.has(fx.row("src"), SELECTED), "a tap picks the row, as in a List");
    assert_eq!(fx.rt.selected_keys(&fx.page, fx.files), vec![key("src")]);

    // The same tap closes it.
    let events: EventList = fx.tap("src");
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]));
    let heard = fx.heard(&events);
    assert_eq!(heard.len(), 2, "the row was picked already: its new side, then the press: {heard:?}");
    assert_eq!(heard[0].1, EventKind::Open(false));
}

/// A row that does not open is picked and pressed, and nothing opens.
#[test]
fn a_tap_on_a_row_that_does_not_open_only_presses_it() {
    let mut fx = Fx::new(FILES, &project());
    let events: EventList = fx.tap("Cargo.toml");
    let heard = fx.heard(&events);
    assert_eq!(heard.iter().map(|h| h.0.as_str()).collect::<Vec<&str>>(), vec!["FilePicked", "FilePressed"], "{heard:?}");
    assert!(!fx.rt.has(fx.row("Cargo.toml"), OPENED));
    assert!(fx.rt.opened_keys(fx.files).is_empty());
}

/// `on:drag_out=`: the mouse drags a row, and the page hears the row with the
/// pointer's place, once, as the drag starts. The pointer holds nothing after
/// it: no row is pressed or picked, and the Tree does not scroll. A press that
/// shook is a press. A finger drags a row it held still for half a second; a
/// quick one scrolls. Without the line the mouse's drag scrolls, as in any
/// list.
///
/// Red when a file dragged out of a project's tree opens as if it was
/// pressed, or scrolls the tree, or a swipe on a phone takes a row along.
#[test]
fn a_row_is_dragged_out() {
    let src: String = FILES.replace("on:activate=FilePressed {", "on:activate=FilePressed, on:drag_out=FileDraggedOut {");
    let many: Vec<Item> = (0..100).map(|at| item(&format!("{at}.rs"), 0, false)).collect();
    let touch = |fx: &mut Fx, id: u64, phase: Phase, at: PointEpx, t: f64| -> Vec<(String, EventKind, Option<ItemKey>)> {
        let tool: gogo_ui::Tool = if id == gogo_ui::MOUSE_ID { gogo_ui::Tool::Mouse } else { gogo_ui::Tool::Finger };
        let events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch { phase, at, t, id, tool, buttons: Buttons::PRIMARY, ..Touch::PLAIN });
        fx.frame();
        fx.heard(&events)
    };
    const FINGER: u64 = 1;
    // The pointer, when it moves after its press, and whether the row goes.
    for (id, moves_at, is_dragged) in [(gogo_ui::MOUSE_ID, 1.1, true), (FINGER, 1.7, true), (FINGER, 1.1, false)] {
        let mut fx = Fx::new(&src, &many);
        let start: PointEpx = fx.rect(fx.row("8.rs")).center();
        let to = |by: f32| PointEpx::new(start.x.0, start.y.0 - by);
        assert_eq!(touch(&mut fx, id, Phase::Down, start, 1.0), []);
        assert_eq!(touch(&mut fx, id, Phase::Move, to(1.0), 1.05), [], "the hand shook");
        let heard = touch(&mut fx, id, Phase::Move, to(40.0), moves_at);
        let wanted = if is_dragged { vec![("FileDraggedOut".to_string(), EventKind::DragOut(to(40.0)), Some(key("8.rs")))] } else { vec![] };
        assert_eq!(heard, wanted, "{id} at {moves_at}");
        // It moves on, and lifts over another row.
        assert_eq!(touch(&mut fx, id, Phase::Move, to(90.0), moves_at + 0.1), []);
        assert_eq!(touch(&mut fx, id, Phase::Up, to(90.0), moves_at + 0.2), []);
        assert_eq!(fx.rt.scroll[fx.files].y.0 > 0.0, !is_dragged, "{id} at {moves_at}");
        assert!(fx.rt.selected_keys(&fx.page, fx.files).is_empty());
    }
    // A shake of the hand is a press.
    let mut fx = Fx::new(&src, &many);
    let start: PointEpx = fx.rect(fx.row("8.rs")).center();
    touch(&mut fx, gogo_ui::MOUSE_ID, Phase::Down, start, 1.0);
    touch(&mut fx, gogo_ui::MOUSE_ID, Phase::Move, PointEpx::new(start.x.0 + 2.0, start.y.0), 1.05);
    let heard: Vec<String> = touch(&mut fx, gogo_ui::MOUSE_ID, Phase::Up, start, 1.1).into_iter().map(|(name, _, _)| name).collect();
    assert_eq!(heard, ["FilePicked", "FilePressed"]);
    // No line: the drag scrolls.
    let mut fx = Fx::new(FILES, &many);
    touch(&mut fx, gogo_ui::MOUSE_ID, Phase::Down, start, 1.0);
    assert_eq!(touch(&mut fx, gogo_ui::MOUSE_ID, Phase::Move, PointEpx::new(start.x.0, start.y.0 - 40.0), 1.1), []);
    assert!(fx.rt.scroll[fx.files].y.0 > 0.0);
}

/// A row's content moves in by its level; the row's own box keeps the
/// Tree's width.
#[test]
fn a_rows_content_moves_in_by_its_level() {
    let mut fx = Fx::new(FILES, &project());
    fx.rt.set_opened_keys(&fx.page, fx.files, &[key("src"), key("src/ui")]);
    fx.frame();
    assert_eq!(fx.shown().len(), 8, "every row but `docs`' own: {:?}", fx.shown());
    let x = |fx: &Fx, path: &str| fx.rect(fx.part(path, "arrow")).x.0;
    let base: f32 = x(&fx, "src");
    assert_eq!(x(&fx, "src/main.rs"), base + 20.0, "level 1: one `indent=`");
    assert_eq!(x(&fx, "src/ui/home.gogo"), base + 40.0, "level 2: two");
    assert_eq!(x(&fx, "Cargo.toml"), base);
    let tree: RectEpx = fx.rect(fx.files);
    for path in ["src", "src/main.rs", "src/ui/home.gogo"] {
        let row: RectEpx = fx.rect(fx.row(path));
        assert_eq!((row.x.0, row.w.0), (tree.x.0, tree.w.0), "the row's own box is the Tree's width: {path}");
    }
    // The Tree's `indent=` from code: the rows follow in the same frame.
    fx.rt.set_prop(fx.files, gogo_ui::prop::INDENT, gogo_ui::Epx(8.0));
    fx.frame();
    assert_eq!(x(&fx, "src/ui/home.gogo"), x(&fx, "src") + 16.0);
}

/// A closed row folds away every row under it, however deep, and a row
/// under it that was open is open again when it shows.
#[test]
fn a_closed_row_folds_every_row_under_it_and_keeps_which_were_open() {
    let mut fx = Fx::new(FILES, &project());
    fx.tap("src");
    fx.tap("src/ui");
    assert_eq!(fx.shown(), paths(&["src", "src/main.rs", "src/ui", "src/ui/home.gogo", "src/ui/list.gogo", "src/lib.rs", "docs", "Cargo.toml"]));
    assert_eq!(fx.rt.opened_keys(fx.files), &[key("src"), key("src/ui")]);
    fx.tap("src");
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]), "the rows of `src/ui` go with it");
    assert_eq!(fx.rect(fx.row("src/main.rs")).h.0, 0.0, "a row folded away keeps no room from when it showed");
    assert_eq!(fx.rt.opened_keys(fx.files), &[key("src/ui")], "`src/ui` is still open, under a closed row");
    fx.tap("src");
    assert_eq!(fx.shown().len(), 8, "and shows open: {:?}", fx.shown());
}

/// The rows that are open are kept by key: handed again in another
/// order, or with a row gone and back, the same rows are open.
#[test]
fn open_rows_follow_their_keys_through_new_items() {
    let mut fx = Fx::new(FILES, &project());
    fx.tap("docs");
    assert_eq!(fx.shown(), paths(&["src", "docs", "docs/readme.md", "Cargo.toml"]));
    // `docs` first now.
    let mut items: Vec<Item> = project();
    let docs: Vec<Item> = items.drain(6..8).collect();
    items.splice(0..0, docs);
    fx.set(&items);
    assert_eq!(fx.shown(), paths(&["docs", "docs/readme.md", "src", "Cargo.toml"]));
    assert!(fx.rt.has(fx.row("docs"), OPENED));
    assert!(!fx.rt.has(fx.row("src"), OPENED), "the row that took `docs`' old place is not open");
    // `docs` gone, then back: it comes back open.
    fx.set(&project()[..6]);
    assert_eq!(fx.shown(), paths(&["src"]));
    assert_eq!(fx.rt.opened_keys(fx.files), &[key("docs")], "a key with no row is kept");
    fx.set(&project());
    assert_eq!(fx.shown(), paths(&["src", "docs", "docs/readme.md", "Cargo.toml"]));
}

/// A folder whose rows are not read yet: no leaf, and no row under
/// it. Opening it tells the page, and the rows the page hands
/// then show under it.
#[test]
fn a_folder_with_no_rows_yet_opens_and_shows_the_rows_handed_after() {
    let unread: Vec<Item> = vec![item("src", 0, true), item("docs", 0, true)];
    let mut fx = Fx::new(FILES, &unread);
    let events: EventList = fx.tap("docs");
    let heard = fx.heard(&events);
    assert!(heard.iter().any(|h| h.0 == "FolderOpened" && h.1 == EventKind::Open(true) && h.2 == Some(key("docs"))), "{heard:?}");
    assert_eq!(fx.shown(), paths(&["src", "docs"]));
    // The page read the folder: its rows come after it.
    fx.set(&[item("src", 0, true), item("docs", 0, true), item("docs/readme.md", 1, false)]);
    assert_eq!(fx.shown(), paths(&["src", "docs", "docs/readme.md"]));
}

/// Right opens a row and then goes inside; Left goes to the row a row
/// belongs to and then closes it; Up and Down walk the rows that show.
#[test]
fn the_arrows_open_close_and_walk_the_rows_that_show() {
    let mut fx = Fx::new(FILES, &project());
    fx.key(Key::Tab);
    assert_eq!(fx.focused_path().as_deref(), Some("src"), "Tab lands on the first row");
    let events: EventList = fx.key(Key::Right);
    assert_eq!(fx.heard(&events).iter().map(|h| (h.0.as_str(), h.1)).collect::<Vec<_>>(), vec![("FolderOpened", EventKind::Open(true))]);
    assert_eq!(fx.focused_path().as_deref(), Some("src"), "Right on a closed row opens it, and stays");
    assert_eq!(fx.shown().len(), 6);
    fx.key(Key::Right);
    assert_eq!(fx.focused_path().as_deref(), Some("src/main.rs"), "Right on an open row goes to its first row inside");
    // A row that does not open: Right does nothing.
    let events: EventList = fx.key(Key::Right);
    assert!(fx.heard(&events).is_empty());
    assert_eq!(fx.focused_path().as_deref(), Some("src/main.rs"));
    fx.key(Key::Down);
    assert_eq!(fx.focused_path().as_deref(), Some("src/ui"));
    fx.key(Key::Down);
    assert_eq!(fx.focused_path().as_deref(), Some("src/lib.rs"), "Down skips the rows a closed row folds away");
    fx.key(Key::Left);
    assert_eq!(fx.focused_path().as_deref(), Some("src"), "Left on a row that is not open goes to the row it belongs to");
    let events: EventList = fx.key(Key::Left);
    assert_eq!(fx.heard(&events).iter().map(|h| h.1).collect::<Vec<_>>(), vec![EventKind::Open(false)], "Left on an open row closes it");
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]));
    fx.key(Key::Left);
    assert_eq!(fx.focused_path().as_deref(), Some("src"), "a row of the first level belongs to none");
    // Enter does what a tap does.
    let events: EventList = fx.key(Key::Enter);
    assert!(fx.heard(&events).iter().any(|h| h.1 == EventKind::Open(true)));
    assert_eq!(fx.shown().len(), 6);
}

/// A tap that closes a folder while the keyboard's cursor is on a row
/// inside it brings the cursor to the folder (a tap takes the cursor):
/// it does not stay on a row that no longer shows.
#[test]
fn the_cursor_leaves_a_row_a_tap_folded_away() {
    let mut fx = Fx::new(FILES, &project());
    fx.key(Key::Tab);
    fx.key(Key::Right);
    fx.key(Key::Right);
    assert_eq!(fx.focused_path().as_deref(), Some("src/main.rs"));
    fx.tap("src");
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]));
    assert_eq!(fx.focused_path().as_deref(), Some("src"));
    fx.key(Key::Down);
    assert_eq!(fx.focused_path().as_deref(), Some("docs"), "and the arrows go on from there");
}

/// Code opens and closes rows by key, reads which are open, and puts a
/// saved set back; none of it raises an event.
#[test]
fn code_opens_rows_by_key() {
    let mut fx = Fx::new(FILES, &project());
    assert!(fx.rt.set_opened(&fx.page, fx.files, &key("src"), true));
    assert!(!fx.rt.set_opened(&fx.page, fx.files, &key("src"), true), "the same side again changes nothing");
    fx.frame();
    assert_eq!(fx.shown().len(), 6);
    assert!(fx.rt.is_opened(fx.files, &key("src")));
    // A leaf stays closed, whatever code says.
    fx.rt.set_opened(&fx.page, fx.files, &key("Cargo.toml"), true);
    assert!(!fx.rt.has(fx.row("Cargo.toml"), OPENED));
    fx.rt.set_opened_keys(&fx.page, fx.files, &[key("docs")]);
    fx.frame();
    assert_eq!(fx.shown(), paths(&["src", "docs", "docs/readme.md", "Cargo.toml"]), "the set is replaced whole");
    assert!(fx.rt.set_opened(&fx.page, fx.files, &key("docs"), false));
    fx.frame();
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]));
}

/// With no items the Tree shows its `empty { }`.
#[test]
fn a_tree_with_no_rows_shows_its_empty() {
    let fx = Fx::new(FILES, &[]);
    assert!(fx.shown().is_empty());
    let empty: NodeId = fx.page.nodes.iter().position(|n| n.kind == gogo_ui::Kind::Empty).map(NodeId::from_index).expect("the Tree's empty");
    assert!(!fx.kept.frame().look().gone(&fx.page, empty));
}

/// A reload of the page's file keeps the rows that are open.
#[test]
fn a_hot_reload_keeps_the_open_rows() {
    let mut fx = Fx::new(FILES, &project());
    fx.tap("src");
    let edited: String = FILES.replace("indent=20", "indent=30");
    let c = compile(&edited, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut new_page: Page = c.page;
    let rt: Runtime = fx.rt.carried_to(&fx.page, &mut new_page).expect("the same node list");
    fx.page = new_page;
    fx.rt = rt;
    fx.kept = KeptFrame::default();
    fx.frame();
    assert_eq!(fx.shown().len(), 6, "{:?}", fx.shown());
    assert_eq!(fx.rt.opened_keys(fx.files), &[key("src")]);
    assert_eq!(fx.rect(fx.part("src/main.rs", "arrow")).x.0, fx.rect(fx.part("src", "arrow")).x.0 + 30.0, "and the new `indent=` shows");
}

/// What the build refuses of a Tree, each with the line that fixes it.
#[test]
fn the_build_names_what_a_tree_needs() {
    let tree = |body: &str| format!("View v {{\n    Tree files width=fill, height=fill {{\n{body}\n    }}\n}}\n");
    let row: &str = "        repeat rows by $item.path { TreeItem level=$item.level { Label text=$item.path } }";

    let leaf_in_when: String = messages(&tree("        empty { }\n        repeat rows by $item.path {\n            TreeItem {\n                Label text=$item.path\n                when selected leaf=true\n            }\n        }"));
    assert!(leaf_in_when.contains("G0054") && leaf_in_when.contains("`leaf=` in a `when`"), "{leaf_in_when}");

    let leaf_elsewhere: String = messages("View v {\n    Button b text=\"a\" {\n        when leaf background=#FF0000\n    }\n}\n");
    assert!(leaf_elsewhere.contains("G9021") && leaf_elsewhere.contains("`when leaf` answers a `TreeItem`"), "{leaf_elsewhere}");

    let no_empty: String = messages(&tree(row));
    assert!(no_empty.contains("G9016") && no_empty.contains("a Tree declares its zero-items view"), "{no_empty}");

    let no_by: String = messages(&tree("        empty { }\n        repeat rows { TreeItem { Label text=\"a\" } }"));
    assert!(no_by.contains("G9021") && no_by.contains("needs `by`"), "{no_by}");

    let layout: String = messages(&tree(&format!("        empty {{ }}\n        layout Row {{\n{row}\n        }}")));
    assert!(layout.contains("G9021") && layout.contains("takes no `layout` block"), "{layout}");

    let list_row: String = messages(&tree("        empty { }\n        repeat rows by $item.path { ListItem { Label text=$item.path } }"));
    assert!(list_row.contains("G9011") && list_row.contains("a Tree row's root is a `TreeItem`"), "{list_row}");

    let half: String = messages(&tree("        empty { }\n        repeat rows by $item.path { TreeItem level=1.5 { Label text=$item.path } }"));
    assert!(half.contains("G9021") && half.contains("whole number from 0"), "{half}");

    let stray: String = messages("View v {\n    Column {\n        TreeItem { Label text=\"a\" }\n    }\n}\n");
    assert!(stray.contains("G9013") && stray.contains("`TreeItem` is a Tree's row"), "{stray}");

    let on_list: String = messages("View v {\n    List picker width=fill, height=fill {\n        empty { }\n        repeat rows by $item.id {\n            ListItem {\n                Label title text=$item.id\n                when opened background=#223344\n            }\n        }\n    }\n}\n");
    assert!(on_list.contains("G9021") && on_list.contains("a ListItem never is"), "{on_list}");

    let slip: String = messages(&format!("arrangement open\n{}", tree("        empty { }\n        repeat rows by $item.path {\n            TreeItem {\n                Label title text=$item.path\n                when open background=#223344\n            }\n        }")));
    assert!(slip.contains("G9021") && slip.contains("a row that is open is `when opened`"), "{slip}");

    let as_arrangement: String = messages("arrangement opened\nView v { }\n");
    assert!(as_arrangement.contains("G0032") && as_arrangement.contains("`opened` is a state word"), "{as_arrangement}");

    let level_elsewhere: String = messages("View v {\n    Panel level=1 { }\n}\n");
    assert!(level_elsewhere.contains("`level=` is a `TreeItem`'s word"), "{level_elsewhere}");

    let open_elsewhere: String = messages("View v {\n    Button b text=\"a\", on:open=Opened\n}\n");
    assert!(open_elsewhere.contains("G0072") && open_elsewhere.contains("`on:open` is a Tree's"), "{open_elsewhere}");

    let indent_on_row: String = messages(&tree("        empty { }\n        repeat rows by $item.path { TreeItem indent=8 { Label text=$item.path } }"));
    assert!(indent_on_row.contains("`indent=` is the Tree's word"), "{indent_on_row}");

    let for_layout: String = messages(&tree("        template TreeItem for_layout=Row { Label text=\"a\" }\n        empty { }\n        repeat rows by $item.path { TreeItem }"));
    assert!(for_layout.contains("G9021") && for_layout.contains("`for_layout=` on a Tree's template"), "{for_layout}");
}

/// `when opened` answers a Tree's row only.
#[test]
fn when_opened_is_a_tree_rows() {
    let on_button: String = messages("View v {\n    Button b text=\"a\" {\n        when opened background=#FF0000\n    }\n}\n");
    assert!(on_button.contains("G9021") && on_button.contains("`when opened` answers a `TreeItem`"), "{on_button}");
    // On the row's own line it builds.
    let on_row: String = messages("View v {\n    Tree files width=fill, height=fill {\n        empty { }\n        repeat rows by $item.path {\n            TreeItem {\n                Label text=$item.path\n                when opened background=#223344\n                when leaf opacity=0.6\n            }\n        }\n    }\n}\n");
    assert_eq!(on_row, "");
}

/// A leaf's arrow is hidden by `when leaf`, and a folder's shows: the
/// arrow is the file's own, so `when opened` turns it. (A text an item
/// gave could not be turned: a value code or an item writes is over
/// every `when`.)
#[test]
fn a_leaf_hides_its_arrow() {
    let mut fx = Fx::new(FILES, &project());
    let look = |fx: &Fx, path: &str| fx.kept.frame().look().hidden(&fx.page, fx.part(path, "arrow"));
    assert!(!look(&fx, "src"), "a folder's arrow shows");
    assert!(look(&fx, "Cargo.toml"), "a file's is hidden, and keeps its room");
    fx.tap("src");
    assert!(look(&fx, "src/main.rs"));
    assert!(!look(&fx, "src/ui"));
    assert!(fx.rt.has(fx.row("src/main.rs"), LEAF) && !fx.rt.has(fx.row("src/ui"), LEAF));
    // The title of a file starts where a folder's does: the hidden
    // arrow keeps its room.
    assert_eq!(fx.rect(fx.part("src/main.rs", "title")).x.0, fx.rect(fx.part("src/ui", "title")).x.0);
}

/// What a build writes for a Tree's page: every handler of the Tree,
/// and of a line inside a row, carries the row's key first.
///
/// Red when a row's handler carries the row's number, or none: the
/// page cannot tell which file was pressed once a folder above opened.
#[test]
fn the_build_writes_handlers_that_carry_the_rows_key() {
    use gogo_ui::emit::{WidgetCode, emit_rust_with};
    let rust: String = emit_rust_with(&compile(FILES, &|_| None).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["FilePicked(gogo_ui::ItemKey),", "FolderOpened(gogo_ui::ItemKey, bool),", "FilePressed(gogo_ui::ItemKey),"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
    assert!(rust.contains("const TAKES_KEY: &'static [&'static str] = &[\"FilePicked\", \"FolderOpened\", \"FilePressed\"];"), "{rust}");
    assert!(rust.contains("\"FilePressed\" => Some(Handler::FilePressed(key)),"), "{rust}");
    assert!(rust.contains("| gogo_ui::EventKind::Open(v) => Some(Handler::FolderOpened(key, *v)),"), "{rust}");
    assert!(rust.contains("pub fn from_key_event(name: &str, kind: &gogo_ui::EventKind, key: gogo_ui::ItemKey) -> Option<Handler>"), "{rust}");

    // A dragged row, with where the pointer is.
    let rust: String = emit_rust_with(&compile(&FILES.replace("on:activate=FilePressed {", "on:drag_out=FileDraggedOut {"), &|_| None).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    assert!(rust.contains("        FileDraggedOut(gogo_ui::ItemKey, gogo_ui::PointEpx),\n"), "{rust}");
    assert!(rust.contains("gogo_ui::EventKind::DragOut(v) => Some(Handler::FileDraggedOut(key, *v)),"), "{rust}");

    // Inside a row: an `on:` line of a button, of a Check. Beside the
    // rows, in the Tree's own body: a plain handler. A name inside a
    // row is no handler, as in any repeat's row.
    let parts: &str = "View v {
    Tree files width=fill, height=fill {
        Button refresh text=\"Refresh\"
        empty { }
        repeat rows by $item.path {
            TreeItem row level=$item.level {
                Row {
                    Label text=$item.path
                    Check pin on:change=Pinned
                    Button more text=\"...\", on:activate=MorePressed
                }
            }
        }
    }
}
";
    let c = compile(parts, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let rust: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["Refresh,", "Pinned(gogo_ui::ItemKey, bool),", "MorePressed(gogo_ui::ItemKey),"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
    assert!(rust.contains("\"refresh\" => Some(Handler::Refresh),"), "a node of the Tree's body, beside its rows, carries no key: {rust}");
    assert!(!rust.contains("        Row(") && !rust.contains("        Row,\n") && !rust.contains("        More(") && !rust.contains("        More,\n"), "{rust}");
}

/// Thirty files in a Tree ten rows tall: each row 20 epx in a box of 200.
const TALL: &str = "View v {
    Tree files width=fill, height=200, select=many, on:change=FilePicked, on:open=FolderOpened, on:activate=FilePressed {
        empty { }
        repeat rows by $item.path {
            TreeItem height=20, level=$item.level, leaf=$item.is_file { Label text=$item.title }
        }
    }
}
";

/// A List of the same rows: its `change` is the List's own.
const TALL_LIST: &str = "View v {
    List files width=fill, height=200, select=many, on:change=Picked {
        empty { }
        repeat rows by $item.path {
            ListItem height=20, on:activate=Pressed { Label text=$item.title }
        }
    }
}
";

/// Files `f00` to `f29`, none in a folder.
fn thirty() -> Vec<Item> {
    (0..30).map(|i| item(&format!("f{i:02}"), 0, false)).collect()
}

impl Fx {
    fn key_with(&mut self, key: Key, mods: Mods) -> EventList {
        let events: EventList = self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, mods);
        self.frame();
        events
    }

    /// A press and a lift on the row with key `path`, by `tool`, with
    /// `mods` held.
    fn tap_with(&mut self, path: &str, tool: gogo_ui::Tool, mods: Mods) -> EventList {
        let r: RectEpx = self.rect(self.row(path));
        let at: PointEpx = PointEpx::new(r.x.0 + r.w.0 - 14.0, r.y.0 + r.h.0 / 2.0);
        let id: u64 = if tool == gogo_ui::Tool::Mouse { gogo_ui::MOUSE_ID } else { 7 };
        let mut events: EventList = EventList::new();
        for (phase, t) in [(Phase::Down, 1.0), (Phase::Up, 1.05)] {
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t, id, tool, buttons: Buttons::PRIMARY, mods, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }

    /// The keys of the rows that are selected, in the rows' order.
    fn selected(&self) -> Vec<String> {
        self.rt.selected_keys(&self.page, self.files).into_iter().map(|key| match key {
            ItemKey::Str(path) => path,
            ItemKey::Int(number) => number.to_string(),
        }).collect()
    }

    /// The names of the handlers `events` reach.
    fn names(&self, events: &EventList) -> Vec<String> {
        self.heard(events).into_iter().map(|h| h.0).collect()
    }
}

/// Home and End go to the first and the last row; Page Down goes to the
/// last row whole in view and from there one view's height on, Page Up
/// the same toward the first row. The Tree scrolls the cursor into view.
///
/// Red when a row takes no notice of the four keys, when a page key
/// moves by another length than the view's, or when the cursor goes out
/// of view.
#[test]
fn home_end_and_the_page_keys_move_the_cursor_by_rows_and_by_views() {
    let mut fx = Fx::new(TALL, &thirty());
    fx.key(Key::Tab);
    assert_eq!(fx.focused_path().as_deref(), Some("f00"));
    fx.key(Key::PageDown);
    assert_eq!(fx.focused_path().as_deref(), Some("f09"), "the last row whole in a view of ten rows");
    fx.key(Key::PageDown);
    assert_eq!(fx.focused_path().as_deref(), Some("f19"), "from the last row in view: one view on");
    let view: RectEpx = fx.rect(fx.files);
    let row: RectEpx = fx.rect(fx.row("f19"));
    assert!(row.y.0 >= view.y.0 && row.bottom().0 <= view.bottom().0, "the cursor's row is in view: {row:?} in {view:?}");
    fx.key(Key::PageDown);
    assert_eq!(fx.focused_path().as_deref(), Some("f29"));
    fx.key(Key::PageDown);
    assert_eq!(fx.focused_path().as_deref(), Some("f29"), "no row further on: the cursor stays");
    fx.key(Key::PageUp);
    assert_eq!(fx.focused_path().as_deref(), Some("f20"), "the first row whole in view");
    fx.key(Key::PageUp);
    assert_eq!(fx.focused_path().as_deref(), Some("f10"));
    fx.key(Key::End);
    assert_eq!(fx.focused_path().as_deref(), Some("f29"));
    fx.key(Key::Home);
    assert_eq!(fx.focused_path().as_deref(), Some("f00"));
    assert_eq!(fx.rect(fx.row("f00")).y, fx.rect(fx.files).y, "Home scrolls the first row into view");
    // No key selected a row: the cursor moves alone.
    assert!(fx.selected().is_empty());
}

/// End goes to the last row that SHOWS: a row under a closed row is not
/// one.
#[test]
fn end_stops_at_a_closed_rows_own_row() {
    let mut fx = Fx::new(FILES, &project());
    fx.key(Key::Tab);
    fx.key(Key::Down);
    assert_eq!(fx.focused_path().as_deref(), Some("docs"));
    fx.set(&project()[..8]);
    fx.key(Key::End);
    assert_eq!(fx.focused_path().as_deref(), Some("docs"), "`docs/readme.md` is folded away under `docs`");
    fx.key(Key::Home);
    assert_eq!(fx.focused_path().as_deref(), Some("src"));
}

/// Under `select=many`, Shift with a key that moves the cursor picks
/// the rows from the row the run began on to the cursor, and Ctrl+A
/// picks every row. Each change of the selection is one `change`, on
/// the cursor's row.
///
/// Red when Shift is not read, when a range adds to the rows picked
/// instead of taking their place, or when no `change` is raised.
#[test]
fn shift_with_a_key_picks_a_range_and_ctrl_a_every_row() {
    let mut fx = Fx::new(TALL, &thirty());
    fx.key(Key::Tab);
    fx.key(Key::Down);
    let events: EventList = fx.key_with(Key::Down, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f01", "f02"]), "from the row the cursor was on");
    assert_eq!(fx.heard(&events), vec![("FilePicked".to_string(), EventKind::Change(Value::VIdent(fx.page.nodes[fx.row("f02")].name)), Some(key("f02")))]);
    fx.key_with(Key::Down, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f01", "f02", "f03"]));
    fx.key_with(Key::Up, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f01", "f02"]), "the range ends at the cursor: it shrinks too");
    fx.key_with(Key::Home, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f00", "f01"]), "and turns over the row it began on");
    fx.key_with(Key::PageDown, Mods::SHIFT);
    assert_eq!(fx.selected().len(), 9, "f01 to f09");
    let events: EventList = fx.key_with(Key::Char('a'), Mods::CTRL);
    assert_eq!(fx.selected().len(), 30);
    assert_eq!(fx.names(&events), ["FilePicked"]);
    assert!(fx.key_with(Key::Char('a'), Mods::CTRL).is_empty(), "every row is picked already: no change");
    // A plain arrow moves the cursor and picks nothing.
    fx.key(Key::Down);
    assert_eq!(fx.selected().len(), 30);
}

/// Under `select=one` Shift and Ctrl+A pick nothing.
#[test]
fn select_one_takes_no_range() {
    let mut fx = Fx::new(&TALL.replace("select=many", "select=one"), &thirty());
    fx.key(Key::Tab);
    assert!(fx.key_with(Key::Down, Mods::SHIFT).is_empty());
    assert!(fx.key_with(Key::Char('a'), Mods::CTRL).is_empty());
    assert!(fx.selected().is_empty());
    fx.tap_with("f03", gogo_ui::Tool::Mouse, Mods::NONE);
    fx.tap_with("f05", gogo_ui::Tool::Mouse, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f05"]), "a click with Shift is a click");
}

/// Under `select=many` a mouse picks as a file list's does: a plain
/// click picks the row alone, Ctrl flips one row, Shift picks from the
/// row picked last to the row under it, and Ctrl+Shift adds that range.
/// A finger's tap flips the row. A click with Ctrl or Shift raises no
/// `activate`.
///
/// Red when a mouse's click flips as a finger's does, when a range
/// starts from another row than the one picked last, or when a click
/// with Shift presses the row.
#[test]
fn a_mouse_picks_one_row_a_flip_or_a_range() {
    let mut fx = Fx::new(TALL_LIST, &thirty());
    let events: EventList = fx.tap_with("f01", gogo_ui::Tool::Mouse, Mods::NONE);
    assert_eq!(fx.names(&events), ["Picked", "Pressed"]);
    fx.tap_with("f02", gogo_ui::Tool::Mouse, Mods::NONE);
    assert_eq!(fx.selected(), paths(&["f02"]), "a plain click picks its row alone");
    let events: EventList = fx.tap_with("f04", gogo_ui::Tool::Mouse, Mods::CTRL);
    assert_eq!(fx.selected(), paths(&["f02", "f04"]));
    assert_eq!(fx.names(&events), ["Picked"], "a click with Ctrl picks only");
    let events: EventList = fx.tap_with("f07", gogo_ui::Tool::Mouse, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f04", "f05", "f06", "f07"]), "from the row picked last, in place of the rows picked");
    assert_eq!(fx.names(&events), ["Picked"]);
    fx.tap_with("f05", gogo_ui::Tool::Mouse, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["f04", "f05"]), "a second click with Shift ends the same range elsewhere");
    fx.tap_with("f00", gogo_ui::Tool::Mouse, Mods::CTRL);
    fx.tap_with("f02", gogo_ui::Tool::Mouse, Mods { shift: true, ctrl: true, alt: false });
    assert_eq!(fx.selected(), paths(&["f00", "f01", "f02", "f04", "f05"]), "Ctrl+Shift adds the range");
    fx.tap_with("f04", gogo_ui::Tool::Mouse, Mods::CTRL);
    assert_eq!(fx.selected(), paths(&["f00", "f01", "f02", "f05"]), "Ctrl flips a picked row off");
    // A finger flips, as it did.
    let events: EventList = fx.tap_with("f09", gogo_ui::Tool::Finger, Mods::NONE);
    assert_eq!(fx.selected(), paths(&["f00", "f01", "f02", "f05", "f09"]));
    assert_eq!(fx.names(&events), ["Picked", "Pressed"]);
    fx.tap_with("f09", gogo_ui::Tool::Finger, Mods::NONE);
    assert_eq!(fx.selected(), paths(&["f00", "f01", "f02", "f05"]));
}

/// A click with Shift on a Tree's folder picks the range and leaves
/// the folder as it is; the range holds the rows that show, not the
/// rows folded away between them.
#[test]
fn a_range_in_a_tree_opens_no_row_and_skips_the_rows_folded_away() {
    let mut fx = Fx::new(&FILES.replace("indent=20", "indent=20, select=many"), &project());
    fx.tap_with("src", gogo_ui::Tool::Mouse, Mods::CTRL);
    assert_eq!(fx.shown(), paths(&["src", "docs", "Cargo.toml"]), "a click with Ctrl opens no row");
    let events: EventList = fx.tap_with("Cargo.toml", gogo_ui::Tool::Mouse, Mods::SHIFT);
    assert_eq!(fx.selected(), paths(&["src", "docs", "Cargo.toml"]));
    assert_eq!(fx.heard(&events).iter().map(|h| (h.0.as_str(), h.2.clone())).collect::<Vec<_>>(), vec![("FilePicked", Some(key("Cargo.toml")))], "one `change`, on the row under the mouse");
}

/// A tree of settings, every row written out in the file: no `repeat`,
/// no item, no code.
const SETTINGS: &str = "View v {
    Tree files width=fill, height=fill, on:change=RowPicked, on:open=RowOpened, on:activate=RowPressed {
        template TreeItem $title=\"\" {
            Row spacing=6 {
                Label arrow text=\">\"
                Label title text=$title
            }
            when opened arrow.text=\"v\"
            when leaf arrow.visibility=space_only
        }
        TreeItem general title=\"General\"
        TreeItem fonts level=1, leaf=true, title=\"Fonts\"
        TreeItem colors level=1, title=\"Colors\"
        TreeItem dark level=2, leaf=true, title=\"Dark\"
        TreeItem about leaf=true, title=\"About\"
    }
}
";

/// Rows written out around a `repeat`'s: a row the files sit under, and
/// one after them.
const MIXED: &str = "View v {
    Tree files width=fill, height=fill, on:activate=RowPressed {
        template TreeItem $title=\"\" { Label title text=$title }
        empty { Label none text=\"No files\" }
        TreeItem project title=\"Project\"
        repeat rows by $item.path {
            TreeItem level=$item.level, leaf=$item.is_file, title=$item.title
        }
        TreeItem trash leaf=true, title=\"Trash\"
    }
}
";

impl Fx {
    /// A page whose Tree, named `files`, has no `repeat`: every row is
    /// written out.
    fn written(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let page: Page = c.page;
        let rt = Runtime::new(&page);
        let files: NodeId = page.find("files").expect("a Tree named files");
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), files, rows: files };
        fx.frame();
        fx
    }
}

/// A Tree whose rows are all written out in the file opens and closes
/// by a tap and by the keys with no code: a row's key is its name, a
/// row belongs to the nearest row before it of a smaller `level=`, and
/// only the first level's rows show at the start.
///
/// Red when a written row is no row of its Tree (it does not fold, has
/// no key, takes no tap), or when the rows show unfolded in the first
/// frame.
#[test]
fn a_tree_of_written_rows_opens_and_closes_with_no_code() {
    let mut fx = Fx::written(SETTINGS);
    assert_eq!(fx.shown(), paths(&["general", "about"]), "from the first frame");
    assert_eq!(fx.shown_text("general", "arrow"), ">");
    let events: EventList = fx.tap("general");
    assert_eq!(fx.shown(), paths(&["general", "fonts", "colors", "about"]));
    assert_eq!(fx.shown_text("general", "arrow"), "v");
    assert_eq!(
        fx.heard(&events).into_iter().map(|h| (h.0, h.2)).collect::<Vec<_>>(),
        vec![("RowPicked".to_string(), Some(key("general"))), ("RowOpened".to_string(), Some(key("general"))), ("RowPressed".to_string(), Some(key("general")))],
        "each handler with the row's name for its key"
    );
    fx.tap("colors");
    assert_eq!(fx.shown(), paths(&["general", "fonts", "colors", "dark", "about"]));
    assert_eq!(fx.rt.opened_keys(fx.files), [key("general"), key("colors")]);
    assert_eq!(fx.selected(), paths(&["colors"]));
    // A row's content moves in by its level, as a `repeat`'s row's does.
    assert_eq!(fx.rect(fx.part("dark", "title")).x.0 - fx.rect(fx.part("about", "title")).x.0, 2.0 * 16.0);
    // The keys: Left on a leaf goes to the row it belongs to, Left on
    // that row closes it, End and Home walk the rows that show.
    fx.tap("dark");
    fx.key(Key::Left);
    assert_eq!(fx.focused_path().as_deref(), Some("colors"));
    fx.key(Key::Left);
    assert_eq!(fx.shown(), paths(&["general", "fonts", "colors", "about"]));
    fx.key(Key::End);
    assert_eq!(fx.focused_path().as_deref(), Some("about"));
    fx.key(Key::Home);
    assert_eq!(fx.focused_path().as_deref(), Some("general"));
    // Code writes the open rows by the same keys.
    assert!(fx.rt.set_opened(&fx.page, fx.files, &key("general"), false));
    fx.frame();
    assert_eq!(fx.shown(), paths(&["general", "about"]));
    fx.rt.set_opened_keys(&fx.page, fx.files, &[key("general"), key("colors")]);
    fx.frame();
    assert_eq!(fx.shown(), paths(&["general", "fonts", "colors", "dark", "about"]));
}

/// Rows written out lie among a `repeat`'s rows where the file writes
/// them: the rows the code hands sit under the written row before them,
/// and an item may not take a written row's name for its key.
#[test]
fn written_rows_lie_among_a_repeats_rows() {
    let mut fx = Fx::new(MIXED, &[item("src", 1, true), item("src/main.rs", 2, false), item("readme.md", 1, false)]);
    assert_eq!(fx.shown(), paths(&["project", "trash"]));
    fx.tap("project");
    assert_eq!(fx.shown(), paths(&["project", "src", "readme.md", "trash"]));
    fx.tap("src");
    assert_eq!(fx.shown(), paths(&["project", "src", "src/main.rs", "readme.md", "trash"]));
    fx.key(Key::End);
    assert_eq!(fx.focused_path().as_deref(), Some("trash"));
    // The rows handed again, one more: the open rows stay open.
    fx.set(&[item("src", 1, true), item("src/main.rs", 2, false), item("src/lib.rs", 2, false), item("readme.md", 1, false)]);
    assert_eq!(fx.shown(), paths(&["project", "src", "src/main.rs", "src/lib.rs", "readme.md", "trash"]));
    let refused: String = fx.rt.set_items(&mut fx.page, fx.rows, &[item("trash", 1, false)]).unwrap_err();
    assert!(refused.contains("G9103") && refused.contains("the name of a `TreeItem` line"), "{refused}");
    // With no item the `repeat`'s view for none shows, between the
    // written rows.
    fx.set(&[]);
    let none: NodeId = fx.page.find("none").expect("the empty's Label");
    assert!(!fx.kept.frame().look().gone(&fx.page, none));
    assert_eq!(fx.shown(), paths(&["project", "trash"]));
}

/// What the build asks of rows written out, and the Rust it writes for
/// them: a row's name is its key, so it is no handler's name.
#[test]
fn the_build_takes_written_rows_and_their_names_are_keys() {
    let tree = |body: &str| format!("View v {{\n    Tree files width=fill, height=fill {{\n{body}\n    }}\n}}\n");
    let no_name: String = messages(&tree("        TreeItem leaf=true { Label text=\"a\" }"));
    assert!(no_name.contains("G9021") && no_name.contains("needs a name"), "{no_name}");
    let with_empty: String = messages(&tree("        empty { }\n        TreeItem a leaf=true { Label text=\"a\" }"));
    assert!(with_empty.contains("G9016") && with_empty.contains("a Tree with no `repeat` has no zero-items view"), "{with_empty}");
    let no_rows: String = messages(&tree("        Label text=\"a\""));
    assert!(no_rows.contains("G9010") && no_rows.contains("`TreeItem` lines written out"), "{no_rows}");
    let half: String = messages(&tree("        TreeItem a level=0.5 { Label text=\"a\" }"));
    assert!(half.contains("G9021") && half.contains("whole number from 0"), "{half}");
    assert_eq!(messages(&tree("        TreeItem a { Label text=\"a\" }\n        TreeItem b level=1, leaf=true { Label text=\"b\" }")), "", "a body of its own, no template");

    use gogo_ui::emit::{WidgetCode, emit_rust_with};
    let rust: String = emit_rust_with(&compile(SETTINGS, &|_| None).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["RowPicked(gogo_ui::ItemKey),", "RowOpened(gogo_ui::ItemKey, bool),", "RowPressed(gogo_ui::ItemKey),"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
    for name in ["General", "Fonts", "About"] {
        assert!(!rust.contains(&format!("        {name},\n")), "a written row's name is no handler: {rust}");
    }
    // With no `on:activate=` on the Tree either, and a body of its own.
    let bare: String = emit_rust_with(&compile(&tree("        TreeItem a { Label text=\"a\" }"), &|_| None).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    assert!(!bare.contains("        A,\n"), "{bare}");
    // A row's own `on:` line carries its key, as a `repeat`'s row's.
    let own: String = emit_rust_with(&compile(&tree("        TreeItem a leaf=true, on:activate=APressed { Label text=\"a\" }"), &|_| None).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    assert!(own.contains("        APressed(gogo_ui::ItemKey),\n"), "{own}");
}

/// A widget whose body is a Tree, placed twice.
const TWO_TREES: &str = "widget FileTree {
    signal file_pressed, folder_opened(bool)
    Tree files width=fill, height=fill, on:activate=emit(file_pressed), on:open=emit(folder_opened) {
        empty { }
        repeat rows by $item.path {
            TreeItem level=$item.level, leaf=$item.is_file { Label text=$item.title }
        }
    }
}
View v {
    Row width=fill, height=fill {
        FileTree left width=200, height=fill, on:file_pressed=LeftPressed, on:folder_opened=LeftOpened
        FileTree right width=200, height=fill, on:file_pressed=RightPressed, on:folder_opened=RightOpened
    }
}
";

/// A Tree in a widget's body: each instance of the widget is a Tree of
/// its own, with its own rows and its own open rows, and its signals
/// reach the page's handlers with the row's key.
///
/// Red when the build refuses a Tree in a widget, when two instances
/// share which rows are open, or when a signal raised by a Tree's row
/// comes to the page with no key.
#[test]
fn a_tree_in_a_widget_keeps_its_own_open_rows_and_tells_the_page_the_key() {
    let c = compile(TWO_TREES, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut left = Fx::named(TWO_TREES, "left", "left/rows");
    let right_tree: NodeId = left.page.find("right").expect("the second instance's Tree");
    let right_rows: NodeId = left.page.find("right/rows").expect("the second instance's repeat");
    left.set(&project());
    left.rt.set_items(&mut left.page, right_rows, &project()).unwrap();
    left.frame();
    let events: EventList = left.tap("src");
    assert_eq!(left.shown().len(), 6, "`src` is open in the left tree");
    assert_eq!(left.rt.opened_keys(left.files), [key("src")]);
    assert!(left.rt.opened_keys(right_tree).is_empty(), "the right tree's rows are its own");
    assert_eq!(left.rt.list_rows(&left.page, right_tree).into_iter().filter(|row| !left.kept.frame().look().gone(&left.page, *row)).count(), 3);
    assert_eq!(left.heard(&events).into_iter().map(|h| (h.0, h.1, h.2)).collect::<Vec<_>>(), vec![("LeftOpened".to_string(), EventKind::Open(true), Some(key("src"))), ("LeftPressed".to_string(), EventKind::Activate, Some(key("src")))]);

    use gogo_ui::emit::{WidgetCode, emit_rust_with};
    let rust: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["LeftPressed(gogo_ui::ItemKey),", "LeftOpened(gogo_ui::ItemKey, bool),", "RightPressed(gogo_ui::ItemKey),", "RightOpened(gogo_ui::ItemKey, bool),"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
}
