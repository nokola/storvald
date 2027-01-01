//! A page as a screen reader is told of it (`gogo_ui::access`): what each
//! control is, its name, its state and its place among others.

use gogo_ui::access::{outline, read_page};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{DISABLED, Item, ItemKey, ItemValue, SELECTED};
use gogo_ui::{AccessAsk, AccessCaret, AccessId, AccessNode, AccessPoint, AccessRole, AccessValue, Buttons, Draw, Epx, EventKind, Input, KeptFrame, NodeId, Page, Phase, PointEpx, Runtime, Touch, Value, compile};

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

    /// The mouse's `button` goes down and up on `name`. Returns what that
    /// raised, but for the press itself.
    fn press(&mut self, name: &str, button: Buttons) -> Vec<(NodeId, EventKind)> {
        let at: PointEpx = self.kept.rects()[self.id(name).index()].center();
        let mut heard: Vec<(NodeId, EventKind)> = Vec::new();
        for (phase, buttons) in [(Phase::Down, button), (Phase::Up, Buttons::NONE)] {
            heard.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, 0.0, buttons)).into_iter().map(|event| (event.node, event.kind)));
        }
        self.frame();
        self.frame();
        heard.retain(|(_, kind)| !matches!(kind, EventKind::Press | EventKind::Release));
        heard
    }

    /// A reader asks `ask` of `name`. Returns what that raised.
    fn ask(&mut self, name: &str, ask: AccessAsk) -> Vec<(NodeId, EventKind)> {
        let node: NodeId = self.id(name);
        let heard = self.input.carry_out_ask(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, node, &ask);
        self.frame();
        self.frame();
        heard.into_iter().map(|event| (event.node, event.kind)).collect()
    }

    fn read(&self) -> Vec<AccessNode> {
        read_page(&self.page, &self.rt, self.kept.frame(), &[])
    }

    /// What is in the page, a line each.
    fn lines(&self) -> Vec<String> {
        outline(&self.read()).lines().skip(1).map(|line| line.strip_prefix("  ").expect("in the page").to_string()).collect()
    }
}

fn row(id: i64, title: &str) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string()))])
}

/// Each control a person presses, with the words on it and what it is
/// switched to.
#[test]
fn what_is_pressed_says_its_words_and_its_state() {
    let mut fx = Fx::new("View v {\n Column {\n  Button undo text=\"Undo\"\n  Button bold text=\"Bold\", toggle=true, selected=true\n  Button off text=\"Off\", disabled=true\n  Check sound text=\"Sound\"\n  Toggle night text=\"Night\"\n  choice size value=small {\n   Radio small text=\"S\"\n   Radio big text=\"L\"\n  }\n }\n}");
    let lines = ["Button \"Undo\"", "Button \"Bold\" on", "Button \"Off\" disabled", "Check \"Sound\" off", "Switch \"Night\" off", "Radio \"S\" on 1 of 2", "Radio \"L\" off 2 of 2"];
    assert_eq!(fx.lines(), lines);
    let (sound, undo): (NodeId, NodeId) = (fx.id("sound"), fx.id("undo"));
    fx.rt.set_state(sound, SELECTED, true);
    fx.rt.set_state(undo, DISABLED, true);
    fx.frame();
    assert_eq!(fx.lines()[0], "Button \"Undo\" disabled");
    assert_eq!(fx.lines()[3], "Check \"Sound\" on");
    let read: Vec<AccessNode> = fx.read();
    assert_eq!((read[0].role, read[0].parent), (AccessRole::Page, None));
    let undo: &AccessNode = read.iter().find(|node| node.node == fx.id("undo")).expect("it is read");
    assert_eq!((undo.parent, undo.rect, undo.takes_keys), (Some(0), fx.kept.rects()[fx.id("undo").index()], true));
}

/// Where a name comes from, the first there is: `accessibility_name=`, its own
/// words, the Labels in it, the words before it, a field's placeholder. A
/// Label that names a control is said once.
///
/// Red when a Slider beside its Label has no name, or an icon's sign is read
/// out in place of its name.
#[test]
fn a_name_is_the_nearest_words() {
    let fx = Fx::new("View v {\n Column {\n  Button undo text=\"<\", accessibility_name=\"Undo\"\n  Button open { Row { Label text=\"Open\"; Label text=\"Ctrl+O\" } }\n  Row { Label text=\"Volume\"; Slider volume value=40, min=0, max=100 }\n  Row {\n   Column { Label text=\"Night\"; Label text=\"Dark colors\" }\n   Toggle night\n   Toggle day\n  }\n  Input name placeholder_text=\"Your name\"\n  Rectangle plain width=10, height=10\n  Rectangle red width=10, height=10, accessibility_name=\"Red\"\n  Panel tools accessibility_name=\"Tools\" { Label text=\"Pen\" }\n }\n}");
    assert_eq!(
        fx.lines(),
        [
            "Button \"Undo\"",
            "Button \"Open, Ctrl+O\"",
            "Text \"Volume\"",
            "Slider \"Volume\" 40 (0 to 100)",
            "Text \"Night\"",
            "Text \"Dark colors\"",
            "Switch \"Night\" off",
            "Switch off",
            "Field \"Your name\" \"\"",
            "Image \"Red\"",
            "Group \"Tools\"",
            "  Text \"Pen\"",
        ]
    );
}

/// An Image is told to a screen reader by what its picture's file says
/// it shows (an SVG's `aria-label`), unless its line gives it words of
/// its own. `accessibility_name=""` on the line keeps it unsaid.
///
/// Red when a picture's words never reach the reader, when they win
/// over the words on the Image's line, or when an Image that is to be
/// left out is said.
#[test]
fn an_image_is_named_by_its_pictures_words() {
    let mut fx = Fx::new("View v {\n Column {\n  Image a 20x20, source=\"res://sun.svg\"\n  Image b 20x20, source=\"res://sun.svg\", accessibility_name=\"Weather today\"\n  Image c 20x20, source=\"res://sun.svg\", accessibility_name=\"\"\n  Image d 20x20, source=\"res://plain.svg\"\n }\n}");
    assert_eq!(fx.lines(), ["Image \"Weather today\""], "before the host says any picture's words");
    let Some(Value::VImage(sun)) = fx.page.node_props(fx.id("a")).iter().find(|prop| prop.key == gogo_ui::PropKey::Source).map(|prop| prop.value) else { panic!("the Image's picture") };
    fx.rt.set_picture_accessibility_names([(sun, "A sun behind a cloud")].into_iter());
    assert_eq!(fx.lines(), ["Image \"A sun behind a cloud\"", "Image \"Weather today\""]);
}

/// A Label with `accessibility_name=""` is not said, by itself or in the name
/// of the control it is in.
///
/// Red when a tab with the first letter of its name in front of it is read
/// as "S, Storvald".
#[test]
fn a_label_that_says_nothing_new_is_left_out() {
    let fx = Fx::new("View v {\n Column {\n  Button open { Row { Label text=\"S\", accessibility_name=\"\"; Label text=\"Storvald\" } }\n  Label text=\"M\", accessibility_name=\"\"\n  Label text=\"3\", accessibility_name=\"3 new messages\"\n }\n}");
    assert_eq!(fx.lines(), ["Button \"Storvald\"", "Text \"3 new messages\""]);
}

/// What does not show is not read, nor what is in it: gone, only its room
/// kept, or a text with no words yet.
#[test]
fn what_does_not_show_is_not_read() {
    let mut fx = Fx::new("View v {\n Column {\n  Panel one visibility=gone { Button a text=\"A\" }\n  Panel two visibility=space_only { Button b text=\"B\" }\n  Label empty text=\"\"\n  Button c text=\"C\"\n }\n}");
    assert_eq!(fx.lines(), ["Button \"C\""]);
    let (one, empty): (NodeId, NodeId) = (fx.id("one"), fx.id("empty"));
    fx.rt.set_visible(&mut fx.page, one, true);
    fx.rt.set_text(&mut fx.page, empty, "Now");
    fx.frame();
    assert_eq!(fx.lines(), ["Button \"A\"", "Text \"Now\"", "Button \"C\""]);
}

/// A name is in the language that shows.
#[test]
fn a_name_is_translated() {
    static KEYS: &[(&str, &str)] = &[("undo", "Undo")];
    let mut fx = Fx::new("View v { Button u text=\"<\", accessibility_name=\"Undo\"/undo }");
    fx.rt.set_locale(Some(std::sync::Arc::new(gogo_ui::Locale::build(KEYS, &[(gogo_ui::KeyId::new(0), "Rückgängig")]))));
    fx.frame();
    assert_eq!(fx.lines(), ["Button \"Rückgängig\""]);
}

const TASKS: &str = "View v {\n List list height=100, row_height=20 {\n  empty { }\n  repeat tasks by $item.id {\n   ListItem { Label text=$item.title }\n  }\n }\n}";

/// A List of 10,000 rows makes the few in view: those are read, each with its
/// place among all.
#[test]
fn a_rows_place_is_among_all_rows() {
    let mut fx = Fx::new(TASKS);
    let items: Vec<Item> = (0..10_000).map(|at| row(at, &format!("Task {at}"))).collect();
    let tasks: NodeId = fx.id("tasks");
    fx.rt.set_items(&mut fx.page, tasks, &items).unwrap();
    fx.frame();
    fx.frame();
    let lines: Vec<String> = fx.lines();
    assert_eq!(lines[..3], ["PickList", "  PickRow \"Task 0\" 1 of 10000", "  PickRow \"Task 1\" 2 of 10000"]);
    assert!(lines.len() < 20, "{lines:#?}");
}

/// A row keeps its id while the List scrolls and its boxes go from item to
/// item; each thing on a page has an id of its own.
///
/// Red when a reader that stands on a row finds itself on another after a
/// scroll.
#[test]
fn an_id_stays_with_its_item() {
    let mut fx = Fx::new(TASKS);
    let items: Vec<Item> = (0..200).map(|at| row(at, &format!("Task {at}"))).collect();
    let tasks: NodeId = fx.id("tasks");
    fx.rt.set_items(&mut fx.page, tasks, &items).unwrap();
    fx.frame();
    fx.frame();
    let mut of_title: std::collections::HashMap<String, AccessId> = std::collections::HashMap::new();
    let mut boxes_of_task_6: Vec<NodeId> = Vec::new();
    for step in 0..40 {
        fx.rt.set_scroll(fx.id("list"), PointEpx { x: Epx::ZERO, y: Epx(step as f32 * 15.0) });
        fx.frame();
        fx.frame();
        let read: Vec<AccessNode> = fx.read();
        let ids: std::collections::HashSet<AccessId> = read.iter().map(|node| node.id).collect();
        assert_eq!(ids.len(), read.len(), "no two alike");
        for node in read.into_iter().filter(|node| node.role == AccessRole::PickRow) {
            assert_eq!(*of_title.entry(node.name.clone()).or_insert(node.id), node.id, "{}", node.name);
            assert_eq!(fx.rt.item_key(&fx.page, node.node), Some(&ItemKey::Int(node.name["Task ".len()..].parse().unwrap())));
            if node.name == "Task 6" && !boxes_of_task_6.contains(&node.node) {
                boxes_of_task_6.push(node.node);
            }
        }
    }
    let ids: std::collections::HashSet<AccessId> = of_title.values().copied().collect();
    assert!(of_title.len() > 30 && ids.len() == of_title.len(), "each item has its own");
    // The same rows in another order keep theirs.
    let reversed: Vec<Item> = items.into_iter().rev().collect();
    fx.rt.set_items(&mut fx.page, tasks, &reversed).unwrap();
    fx.rt.set_scroll(fx.id("list"), PointEpx { x: Epx::ZERO, y: Epx(190.0 * 20.0) });
    fx.frame();
    fx.frame();
    let six: AccessNode = fx.read().into_iter().find(|node| node.name == "Task 6").expect("in view");
    assert_eq!(Some(&six.id), of_title.get("Task 6"));
}

/// A Tree's rows with their depth, open or closed; the rows of a List that
/// picks none are plain rows; the tabs of a strip.
#[test]
fn lists_trees_and_tabs() {
    let mut fx = Fx::new("View v {\n Column {\n  List plain select=off { empty { }; repeat ones by $item.id { ListItem { Label text=$item.title } } }\n  List many select=many { empty { }; repeat letters by $item.id { ListItem { Label text=$item.title } } }\n  Tree files {\n   TreeItem docs { Label text=\"docs\" }\n   TreeItem plan level=1, leaf=true { Label text=\"plan.md\" }\n   TreeItem src { Label text=\"src\" }\n  }\n  Tabs pages { layout Row { Tab home selected=true { Label text=\"Home\" }; Tab about { Label text=\"About\" } } }\n }\n}");
    for (repeat, titles) in [("ones", ["One", "Two"]), ("letters", ["A", "B"])] {
        let rows: NodeId = fx.id(repeat);
        fx.rt.set_items(&mut fx.page, rows, &[row(1, titles[0]), row(2, titles[1])]).unwrap();
    }
    let many: NodeId = fx.id("many");
    fx.rt.set_selected(&fx.page, many, &[ItemKey::Int(1)]).unwrap();
    fx.frame();
    fx.press("docs", Buttons::PRIMARY);
    assert_eq!(
        fx.lines(),
        [
            "List",
            "  Row \"One\" 1 of 2",
            "  Row \"Two\" 2 of 2",
            "PickList takes many",
            "  PickRow \"A\" picked 1 of 2",
            "  PickRow \"B\" 2 of 2",
            "Tree",
            "  TreeRow \"docs\" picked open level 0 1 of 3",
            "  TreeRow \"plan.md\" level 1 2 of 3",
            "  TreeRow \"src\" closed level 0 3 of 3",
            "TabStrip",
            "  Tab \"Home\" picked 1 of 2",
            "  Tab \"About\" 2 of 2",
        ]
    );
}

/// A DropDown says the row picked, and shows its list while it is open. A
/// Menu's items say their keys.
#[test]
fn what_opens_over_the_page() {
    let mut fx = Fx::new("View v {\n Column {\n  Row { Label text=\"Size\"; DropDown size value=small { Radio small text=\"Small\"; Radio large text=\"Large\" } }\n  Panel note width=100, height=100, background=#222222 { Menu { MenuItem text=\"Rename\", keys=F2, on:activate=Rename; MenuItem text=\"Delete\", on:activate=Delete } }\n }\n}");
    fx.frame();
    assert_eq!(fx.lines(), ["Text \"Size\"", "DropDown \"Size\" \"Small\" closed"]);
    fx.press("size", Buttons::PRIMARY);
    assert_eq!(fx.lines(), ["Text \"Size\"", "DropDown \"Size\" \"Small\" open", "PickList", "  PickRow \"Small\" picked 1 of 2", "  PickRow \"Large\" 2 of 2"]);
    fx.rt.close_menu();
    fx.frame();
    fx.press("note", Buttons::SECONDARY);
    assert_eq!(fx.lines()[2..], ["Menu", "  MenuItem \"Rename\" 1 of 2 F2", "  MenuItem \"Delete\" 2 of 2"]);
}

/// A field's text, and a control whose behavior is gogo's own in a widget.
#[test]
fn fields_and_widgets() {
    let mut fx = Fx::new("widget Dial $value=20, $min=0, $max=50, $step=1, $title=\"\" {\n behavior slider by $value in $min..$max, step=$step\n state_builtin focused\n Layers width=100, height=20 {\n  slot track width=fill, height=10 { Rectangle width=fill, height=fill, color=#FF0000FF }\n  Label text=$title\n  Label text=$value\n }\n}\nView v {\n Column {\n  Label text=\"Notes\"\n  Input notes multiline=true, placeholder_text=\"Write\"\n  Dial speed value=30, title=\"Speed\"\n }\n}");
    let notes: NodeId = fx.id("notes");
    fx.rt.set_text(&mut fx.page, notes, "one\ntwo");
    fx.frame();
    let lines: Vec<String> = fx.lines();
    assert_eq!(lines, ["Text \"Notes\"", "Field \"Notes\" \"one\\ntwo\"", "Slider \"Speed\" 30 (0 to 50)"]);
    let read: Vec<AccessNode> = fx.read();
    assert_eq!(read[2].value, AccessValue::Text { text: "one\ntwo".to_string(), placeholder: "Write".to_string(), is_multiline: true, is_read_only: false });
}

/// What a reader presses is heard as a click is, by the same handlers, and
/// looks the same after it.
///
/// Red when a pressed Button stays silent, or a Check flips with no `change`.
#[test]
fn a_press_asked_for_is_a_click() {
    let src: &str = "View v {\n Column {\n  Button plain text=\"Go\"\n  Button bold text=\"Bold\", toggle=true\n  Check sound text=\"Sound\"\n  Toggle night width=60, height=30\n  choice size value=small { Radio small text=\"S\"; Radio big text=\"L\" }\n  Tree files {\n   TreeItem docs { Label text=\"docs\" }\n   TreeItem plan level=1, leaf=true { Label text=\"plan.md\" }\n  }\n  Tabs pages { layout Row { Tab home selected=true { Label text=\"Home\" }; Tab about { Label text=\"About\" } } }\n }\n}";
    for name in ["plain", "bold", "sound", "night", "big", "docs", "about"] {
        let (mut clicked, mut asked): (Fx, Fx) = (Fx::new(src), Fx::new(src));
        let by_click: Vec<(NodeId, EventKind)> = clicked.press(name, Buttons::PRIMARY);
        assert!(!by_click.is_empty(), "{name}");
        assert_eq!(asked.ask(name, AccessAsk::Press), by_click, "{name}");
        assert_eq!(asked.lines(), clicked.lines(), "{name}");
    }
}

/// One that is disabled does nothing for a reader, nor does one that does not
/// show, whatever is asked.
#[test]
fn what_is_off_does_nothing() {
    let mut fx = Fx::new("View v {\n Column {\n  Button off text=\"Off\", disabled=true\n  Panel gone visibility=gone { Button under text=\"Under\" }\n  Slider volume value=40, min=0, max=100, disabled=true\n }\n}");
    let before: Vec<String> = fx.lines();
    for name in ["off", "under", "volume"] {
        for ask in [AccessAsk::Press, AccessAsk::Focus, AccessAsk::StepUp, AccessAsk::SetNumber(80.0)] {
            assert_eq!(fx.ask(name, ask.clone()), [], "{name} {ask:?}");
        }
        assert_eq!(fx.input.focused(), None);
    }
    assert_eq!(fx.lines(), before);
}

/// A slider goes a step or to a number, a field takes a text, and each says so
/// as by the keyboard.
#[test]
fn a_number_and_a_text_are_set() {
    let mut fx = Fx::new("widget Dial $value=20, $min=0, $max=50, $step=5 {\n behavior slider by $value in $min..$max, step=$step\n state_builtin focused\n Layers width=100, height=20 { slot track width=fill, height=10 { Rectangle width=fill, height=fill, color=#FF0000FF } }\n}\nView v {\n Column {\n  Slider volume value=40, min=0, max=100, step=10\n  Dial speed value=30\n  Input name max_length=5\n  Row width=fill, height=100 { Panel left width=100; Splitter bar; Panel right width=fill }\n }\n}");
    let (volume, speed, name): (NodeId, NodeId, NodeId) = (fx.id("volume"), fx.id("speed"), fx.id("name"));
    assert_eq!(fx.ask("volume", AccessAsk::StepUp), [(volume, EventKind::Change(Value::VNum(50.0)))]);
    assert_eq!(fx.ask("volume", AccessAsk::SetNumber(83.0)), [(volume, EventKind::Change(Value::VNum(80.0)))]);
    assert_eq!(fx.ask("volume", AccessAsk::SetNumber(80.0)), [], "it stands there");
    assert_eq!(fx.ask("speed", AccessAsk::SetNumber(500.0)), [(speed, EventKind::Change(Value::VNum(50.0)))]);
    assert_eq!(fx.ask("speed", AccessAsk::StepDown), [(speed, EventKind::Change(Value::VNum(45.0)))]);
    assert!(matches!(fx.ask("name", AccessAsk::SetText("Marie-Ann".to_string())).as_slice(), [(node, EventKind::Edit(_))] if *node == name));
    assert_eq!(fx.lines(), ["Slider 80 (0 to 100)", "Slider 45 (0 to 50)", "Field \"Marie\" caret 1:6", "Splitter"]);
    let left = |fx: &Fx| fx.kept.rects()[fx.id("left").index()].w;
    let before: Epx = left(&fx);
    fx.ask("bar", AccessAsk::StepUp);
    assert!(left(&fx) > before, "the pane before the bar has more room");
}

/// What opens is opened and closed by the reader, a row is picked in the open
/// list, and a Menu opens on its box.
#[test]
fn a_reader_opens_and_closes() {
    let mut fx = Fx::new("View v {\n Column {\n  DropDown size value=small { Radio small text=\"Small\"; Radio large text=\"Large\" }\n  Tree files {\n   TreeItem docs { Label text=\"docs\" }\n   TreeItem plan level=1, leaf=true { Label text=\"plan.md\" }\n  }\n  Button note text=\"Note\" { Menu { MenuItem rename text=\"Rename\", on:activate=Rename } }\n }\n}");
    let has = |fx: &Fx, line: &str| fx.lines().iter().any(|other| other.trim() == line);
    fx.ask("size", AccessAsk::Open);
    assert!(has(&fx, "DropDown \"Small\" open"), "{:#?}", fx.lines());
    fx.ask("size", AccessAsk::Close);
    assert!(has(&fx, "DropDown \"Small\" closed"));
    fx.ask("size", AccessAsk::Open);
    let large: NodeId = fx.id("large");
    let heard = fx.ask("large", AccessAsk::Press);
    assert_eq!(heard.last(), Some(&(large, EventKind::Activate)));
    assert!(has(&fx, "DropDown \"Large\" closed"));

    let docs: NodeId = fx.id("docs");
    assert_eq!(fx.ask("docs", AccessAsk::Close), [], "it is closed");
    assert_eq!(fx.ask("docs", AccessAsk::Open), [(docs, EventKind::Open(true))]);
    assert_eq!(fx.ask("docs", AccessAsk::Open), [], "it is open");
    assert_eq!(fx.ask("docs", AccessAsk::Close), [(docs, EventKind::Open(false))]);

    fx.ask("note", AccessAsk::OpenMenu);
    assert!(has(&fx, "MenuItem \"Rename\" 1 of 1"), "{:#?}", fx.lines());
    let rename: NodeId = fx.id("rename");
    assert_eq!(fx.ask("rename", AccessAsk::Press), [(rename, EventKind::Activate)]);
    assert!(!has(&fx, "Menu"));
}

/// A row out of view is scrolled into it, and the keyboard goes where it is
/// asked to.
#[test]
fn what_is_asked_for_is_shown() {
    let mut fx = Fx::new("View v {\n Scroll page height=100 {\n  Column {\n   Rectangle tall width=10, height=500\n   Button last text=\"Last\"\n  }\n }\n}");
    fx.ask("last", AccessAsk::Show);
    let (page, last): (RectEpx, RectEpx) = (fx.kept.rects()[fx.id("page").index()], fx.kept.rects()[fx.id("last").index()]);
    assert!(last.y >= page.y && last.bottom() <= page.bottom(), "{last:?} in {page:?}");
    assert_eq!(fx.input.focused(), None, "shown, no more");
    fx.ask("last", AccessAsk::Focus);
    assert_eq!(fx.input.focused(), Some(fx.id("last")));
}

/// A Document's headings with their level, its words, a list's numbers, its
/// tasks as Checks by their words, and its links with their address. A press
/// on a link is the Document's, as a click on its words is.
///
/// Red when a chat is one empty box to a reader.
#[test]
fn a_documents_headings_words_and_links() {
    let mut fx = Fx::new("View v {\n Document doc width=fill, height=fill, on:run_activate=Open\n}");
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "# Trip\n\nBook a **train** or [a **slow** boat](https://example.com/boat).\n\n## To do\n\n- [ ] Buy tickets\n- [x] Pack\n\n---\n\n3. Go\n4. Come [back](https://example.com/back)\n\n> Bring a map\n");
    fx.frame();
    fx.frame();
    assert_eq!(
        fx.lines(),
        [
            "Document",
            "  Heading \"Trip\" level 0",
            "  Text \"Book a train or a slow boat.\"",
            "    Link \"a slow boat\" to https://example.com/boat",
            "  Heading \"To do\" level 1",
            "  Check \"Buy tickets\" off",
            "  Check \"Pack\" on",
            "  Text \"3. Go\"",
            "  Text \"4. Come back\"",
            "    Link \"back\" to https://example.com/back",
            "  Text \"Bring a map\"",
        ]
    );
    let read: Vec<AccessNode> = fx.read();
    let ids: std::collections::HashSet<AccessId> = read.iter().map(|node| node.id).collect();
    assert_eq!(ids.len(), read.len(), "no two alike");
    let of = |name: &str| read.iter().find(|node| node.name == name).unwrap_or_else(|| panic!("{name}"));
    let (words, link): (RectEpx, RectEpx) = (of("Book a train or a slow boat.").rect, of("a slow boat").rect);
    assert!(link.w > Epx::ZERO && link.x > words.x && link.y >= words.y && link.bottom() <= words.bottom(), "{link:?} in {words:?}");
    assert!(of("Trip").rect.bottom() <= words.y);
    let id = of("a slow boat").link.expect("a link code wrote");
    assert_eq!(fx.ask("doc", AccessAsk::PressLink(id)), [(doc, EventKind::RunActivate(id))]);
}

/// The buttons a Document puts over a block of code come after the code, and a
/// press on one is a press with the mouse.
///
/// Red when a reader hears the code and no way to copy it.
#[test]
fn a_documents_buttons_over_code() {
    let mut fx = Fx::new("View v {\n Document doc width=fill, height=fill {\n  template CodeBlock for_type=sh {\n   Row halign=right {\n    Button copy text=\"Copy\", on:activate=CopyCode\n    Button run text=\"Run\", on:activate=RunCode\n   }\n  }\n }\n}");
    let doc: NodeId = fx.id("doc");
    fx.rt.set_markdown(&mut fx.page, doc, "Push:\n\n```sh\ngit push\n```\n\nDone.\n");
    fx.frame();
    assert_eq!(fx.lines(), ["Document", "  Text \"Push:\"", "  Text \"git push\"", "  Button \"Copy\"", "  Button \"Run\"", "  Text \"Done.\""]);
}

/// The links of a Label: a `Run` that is pressed. A Label with words alone has
/// none.
#[test]
fn a_labels_links() {
    let mut fx = Fx::new("View v {\n Column {\n  Label note text=rich\"Read the [**terms**](terms) and the [help](help).\" {\n   Run terms on:activate=Terms\n   Run help url=\"https://example.com/help\"\n  }\n  Label plain text=rich\"**Bold** words\"\n }\n}");
    fx.frame();
    assert_eq!(fx.lines(), ["Text \"Read the terms and the help.\"", "  Link \"terms\"", "  Link \"help\"", "Text \"Bold words\""]);
    let terms: NodeId = fx.id("terms");
    assert_eq!(fx.ask("terms", AccessAsk::Press), [(terms, EventKind::Activate)]);
}

/// The lines of a field of many lines and where its caret is; a reader types
/// at it, and moves it.
#[test]
fn a_fields_lines_and_its_caret() {
    let mut fx = Fx::new("View v {\n Input note width=300, height=100, multiline=true\n}");
    let point = |line: usize, byte: usize| AccessPoint { line, byte };
    let texts = |fx: &Fx| -> Vec<String> { fx.read()[1].lines.iter().map(|line| line.text.clone()).collect() };
    assert_eq!((texts(&fx), fx.read()[1].caret), (vec![String::new()], None), "it has not the keyboard");
    fx.ask("note", AccessAsk::Type("Caf\u{e9}\nand tea\n".to_string()));
    assert_eq!(texts(&fx), ["Caf\u{e9}\n", "and tea\n", ""]);
    assert_eq!(fx.read()[1].caret, Some(AccessCaret { anchor: point(2, 0), head: point(2, 0) }), "on the empty line at the end");
    let word = AccessCaret { anchor: point(0, 3), head: point(1, 3) };
    assert_eq!(fx.ask("note", AccessAsk::Select(word)), []);
    assert_eq!(fx.read()[1].caret, Some(word));
    assert_eq!(fx.lines(), ["Field \"Caf\u{e9}\\nand tea\\n\" caret 2:4 from 1:4"]);
    fx.ask("note", AccessAsk::Type("e, milk or".to_string()));
    assert_eq!(texts(&fx), ["Cafe, milk or tea\n", ""]);
}

/// A Document that is typed in has the lines in view, however long it is, and
/// its caret while that is on one of them.
///
/// Red when a file of 50,000 lines is read whole.
#[test]
fn a_long_document_has_the_lines_in_view() {
    let mut fx = Fx::new("View v {\n Document doc width=fill, height=400, editable=true\n}");
    let doc: NodeId = fx.id("doc");
    let text: String = (0..50_000).map(|line| format!("line {line}\n")).collect();
    fx.rt.set_text(&mut fx.page, doc, &text);
    fx.frame();
    fx.frame();
    let read = |fx: &Fx| -> AccessNode { fx.read().swap_remove(1) };
    assert_eq!((read(&fx).role, read(&fx).lines[0].text.as_str(), read(&fx).caret), (AccessRole::Field, "line 0\n", None));
    assert!((10..60).contains(&read(&fx).lines.len()), "{}", read(&fx).lines.len());
    assert!(read(&fx).lines.windows(2).all(|two| two[0].rect.bottom() <= two[1].rect.y + Epx(0.5)), "one under the other");
    let at = |line: usize, byte: usize| AccessPoint { line, byte };
    fx.ask("doc", AccessAsk::Select(AccessCaret { anchor: at(30_000, 0), head: at(30_000, 4) }));
    let now: AccessNode = read(&fx);
    let caret: AccessCaret = now.caret.expect("its line was scrolled to");
    assert_eq!((now.lines[caret.head.line].text.as_str(), now.lines[caret.head.line].number), ("line 30000\n", 30_000));
    assert_eq!((caret.anchor.byte, caret.head.byte), (0, 4));
    assert!(now.lines.len() < 60);
    fx.ask("doc", AccessAsk::Type("row".to_string()));
    let now: AccessNode = read(&fx);
    assert_eq!(now.lines[now.caret.expect("where it typed").head.line].text, "row 30000\n");
}

/// A row that came in later is read where it shows, not last: in a List that
/// makes boxes for the rows in view alone too (`row_height=`).
///
/// Red when a reader hears a list in the order its boxes were made.
#[test]
fn rows_are_read_as_they_show() {
    let mut fx = Fx::new("View v {\n List tasks width=300, height=400, row_height=20 {\n  empty { }\n  repeat rows by $item.id { ListItem { Label text=$item.title } }\n }\n}");
    let rows: NodeId = fx.id("rows");
    for titles in [&[(1, "One"), (3, "Three")][..], &[(1, "One"), (2, "Two"), (3, "Three")], &[(3, "Three"), (2, "Two")]] {
        let items: Vec<Item> = titles.iter().map(|(id, title)| row(*id, title)).collect();
        fx.rt.set_items(&mut fx.page, rows, &items).unwrap();
        fx.frame();
        let read: Vec<String> = fx.read().into_iter().filter(|node| node.role == AccessRole::PickRow).map(|node| node.name).collect();
        assert_eq!(read, titles.iter().map(|(_, title)| title.to_string()).collect::<Vec<String>>());
    }
}

/// A switch with a word on each side says the one it stands on: which of its
/// ends is "on" nobody but its file knows.
#[test]
fn a_switch_with_two_words_says_where_it_stands() {
    let mut fx = Fx::new("widget OnOff $value=0, $min=0, $max=1 {\n behavior toggle by $value in $min..$max\n state_builtin selected\n Layers width=72, height=22 { slot track width=fill, height=fill { slot thumb automatic=position by $value in $min..$max, height=fill { Rectangle width=36, height=fill, color=#FF0000FF } }; Row { Label text=\"On\"; Label text=\"Off\" } }\n}\nView v { Column { Row { Label text=\"Auto-build:\"; OnOff auto }; OnOff bare } }");
    assert_eq!(fx.lines(), ["Text \"Auto-build:\"", "Switch \"Auto-build:\" \"On\"", "Switch \"On\""]);
    fx.ask("auto", AccessAsk::Press);
    assert_eq!(fx.lines()[1], "Switch \"Auto-build:\" \"Off\"");
}

/// A reader hears the word gogo's own switch stands on, whose "On" is at the
/// left and counts 1; and turns it.
#[test]
fn an_on_off_switch_says_its_word() {
    let mut fx: Fx = Fx::new("View v { Row r { Label l text=\"Music\"; OnOffSwitch music value=1; OnOffSwitch sound } }");
    assert_eq!(fx.lines()[1..], ["Switch \"Music\" \"On\"", "Switch \"Off\""]);
    let heard = fx.ask("music", AccessAsk::Press);
    assert_eq!((heard, fx.lines()[1].as_str()), (vec![(fx.id("music"), EventKind::Change(Value::VBool(false)))], "Switch \"Music\" \"Off\""));
}

/// A Label right after a switch names it, when none is before it, and not what
/// comes next.
///
/// Red when `Toggle`, `Label "Dark"`, `DropDown` reads as a switch with no name
/// and a list named "Dark".
#[test]
fn a_label_after_a_switch_names_it() {
    let fx = Fx::new("View v {\n Column {\n  Row { Toggle night; Label text=\"Dark\"; DropDown size value=small { Radio small text=\"Small\"; Radio large text=\"Large\" } }\n  Row { Label text=\"Sound\"; Toggle sound; Label text=\"Music\"; Toggle music }\n  Row { Check named text=\"Own\"; Label text=\"Level\"; Slider level value=4, min=0, max=10 }\n }\n}");
    assert_eq!(
        fx.lines(),
        [
            "Switch \"Dark\" off",
            "Text \"Dark\"",
            "DropDown \"Small\" closed",
            "Text \"Sound\"",
            "Switch \"Sound\" off",
            "Text \"Music\"",
            "Switch \"Music\" off",
            "Check \"Own\" off",
            "Text \"Level\"",
            "Slider \"Level\" 4 (0 to 10)",
        ]
    );
}
