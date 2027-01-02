//! A saved file with other boxes than the page was built with, shown in the
//! page while it runs (`gogo_ui::reload`): the picture is the one a new build
//! would show, every box the program's code knows keeps its number, and what
//! the person and the code did stays. What the code would not hold for is
//! refused, with the reason.
#![cfg(feature = "hot-reload")]

#[path = "reload_kit/mod.rs"]
mod reload_kit;

use gogo_ui::draw::{Draw, hit};
use gogo_ui::input::{Buttons, EventKind, Input, Key, Mods, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Action, ArrangementId, Kind, NodeId};
use gogo_ui::prop;
use gogo_ui::reload::{self, Reloader, ShapeChange, Why};
use gogo_ui::runtime::{Item, ItemValue, Runtime, SELECTED};
use gogo_ui::{Epx, ItemKey, KeptFrame, NewNumbers, Page, PointEpx, Rows, StaticPage};
use reload_kit::{Kit, build};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 600.0);

/// Places all over the view, a few epx apart.
fn places() -> impl Iterator<Item = PointEpx> {
    (0..120).flat_map(|y| (0..80).map(move |x| PointEpx::new(x as f32 * 5.0 + 2.5, y as f32 * 5.0 + 2.5)))
}

/// A page as a program shows it, following its file.
struct Shown {
    kit: Kit,
    reload: Reloader,
    built: &'static StaticPage,
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
}

impl Shown {
    fn new(text: &str) -> Shown {
        let kit: Kit = build(&[("page.gogo", text)], &[], &[]);
        let mut reload = Reloader::new(kit.tables, kit.sources());
        let built: &'static StaticPage = kit.built("page.gogo");
        let page: Page = reload.open(built);
        let rt = Runtime::new(&page);
        let mut shown = Shown { kit, reload, built, page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new() };
        shown.frame();
        shown
    }

    /// One frame, checked against the page drawn anew.
    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        assert_eq!(self.draws, gogo_ui::draw::draw(&self.page, self.kept.frame()), "what is drawn is what the page drawn anew shows");
    }

    /// Saves `text` and shows the next frame.
    fn save(&mut self, text: &str) -> Result<bool, Why> {
        self.kit.save("page.gogo", text);
        self.reload.mark_changed();
        let result = self.reload.refresh(&mut self.page, &mut self.rt).map_err(|refused| refused.why);
        self.frame();
        result
    }

    /// Saves the file with `old` replaced by `new`.
    fn edit(&mut self, old: &str, new: &str) -> Result<bool, Why> {
        let text: String = self.kit.text("page.gogo");
        assert!(text.contains(old), "the file holds no `{old}`");
        self.save(&text.replace(old, new))
    }

    /// Why a save of the file with `old` replaced by `new` cannot show; the
    /// file is put back after.
    fn refusal(&mut self, old: &str, new: &str) -> String {
        let good: String = self.kit.text("page.gogo");
        let before: Vec<Draw> = self.draws.clone();
        let nodes: usize = self.page.nodes.len();
        let Err(why) = self.edit(old, new) else { panic!("`{new}` was shown") };
        assert_eq!((&self.draws, self.page.nodes.len()), (&before, nodes), "a refused save changes nothing");
        assert_eq!(self.save(&good), Ok(true), "the file as it was again");
        match why {
            Why::Shape(change) => change.to_string(),
            other => format!("{other:?}"),
        }
    }

    /// The number the program's code knows `name` by.
    fn code(&self, name: &str) -> NodeId {
        Page::from_static(self.built).find(name).unwrap_or_else(|| panic!("no `{name}` in the build"))
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    fn text(&self, node: NodeId) -> &str {
        self.rt.text_of(&self.page, node).unwrap_or("")
    }

    /// The handler a click on `node` reaches, where it is drawn.
    fn click(&mut self, node: NodeId) -> Option<String> {
        let at: PointEpx = places().find(|at| hit(&self.page, self.kept.frame(), *at, false) == Some(node)).expect("the box takes a press somewhere");
        let mut heard: Option<String> = None;
        for (phase, t) in [(Phase::Down, 1.0), (Phase::Up, 1.1)] {
            let buttons = if phase == Phase::Down { Buttons::PRIMARY } else { Buttons::NONE };
            for event in &self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, t, buttons)) {
                if let (Some(Action::Named(name)), EventKind::Activate) = (event.action, event.kind) {
                    heard = Some(self.page.str(name).to_string());
                }
            }
            self.frame();
        }
        heard
    }

    /// Holds the picture against the one a new build of the file shows, and
    /// each named box, and the box under the mouse all over the page, against
    /// the same one there. For a page no code wrote on.
    fn assert_as_built_anew(&self) {
        let mut page: Page = self.kit.recompile("page.gogo").expect("the file compiles");
        let mut rt = Runtime::new(&page);
        let mut kept = KeptFrame::default();
        let mut draws: Vec<Draw> = Vec::new();
        rt.tick(&mut page, 0.016);
        kept.frame_retained(&mut rt, &mut page, VIEW, &FixedAdvance, &mut draws, None);
        assert_eq!(self.draws, draws, "the picture of a new build of\n{}", self.kit.text("page.gogo"));
        for (at, node) in page.nodes.iter().enumerate().filter(|(_, node)| !page.str(node.name).is_empty()) {
            let name: &str = page.str(node.name);
            let here: NodeId = self.page.find(name).unwrap_or_else(|| panic!("`{name}` is on the page"));
            assert_eq!(self.rect(here), kept.rects()[at], "`{name}`");
        }
        for at in places() {
            let name_of = |page: &Page, kept: &KeptFrame| -> Option<String> { hit(page, kept.frame(), at, true).map(|node| page.str(page.nodes[node.index()].name).to_string()) };
            assert_eq!(name_of(&self.page, &self.kept), name_of(&page, &kept), "the box under {at:?}");
        }
    }
}

const PAGE: &str = r#"View root {
    Column col spacing=8 {
        Label title text="Title"/_
        Row tools spacing=4 {
            Button save text="Save"/_, on:activate=Save
            Button undo text="Undo"/_, on:activate=Undo
        }
        Label note text="Note"/_
    }
}
"#;

#[test]
fn a_box_added_to_the_file_shows_at_once_and_the_others_keep_their_numbers() {
    let mut shown = Shown::new(PAGE);
    let (title, save, undo, note) = (shown.code("title"), shown.code("save"), shown.code("undo"), shown.code("note"));
    shown.rt.set_text(&mut shown.page, title, "From code");
    shown.rt.set_state(undo, SELECTED, true);

    assert_eq!(shown.edit("        Row tools", "        Label extra text=\"Extra\"/_, height=30\n        Rectangle width=50, height=20, color=red\n        Row tools"), Ok(true));
    for (name, node) in [("title", title), ("save", save), ("undo", undo), ("note", note)] {
        assert_eq!(shown.page.find(name), Some(node), "`{name}` has the number the code knows it by");
    }
    let extra: NodeId = shown.page.find("extra").expect("the new box is on the page");
    assert!(shown.rect(extra).y > shown.rect(title).y && shown.rect(extra).bottom() < shown.rect(save).y, "where the file has it");
    assert_eq!(shown.text(title), "From code", "what code wrote stays");
    assert!(shown.rt.has(undo, SELECTED));
    assert_eq!(shown.click(save).as_deref(), Some("Save"), "a press reaches the box under it");

    // The code goes on with the numbers it was built with.
    shown.rt.set_text(&mut shown.page, note, "Written after");
    shown.frame();
    assert_eq!(shown.text(shown.page.find("note").unwrap()), "Written after");

    // One more save, with nothing the code wrote taken back.
    assert_eq!(shown.edit("text=\"Extra\"/_", "text=\"Extra again\"/_"), Ok(true));
    assert_eq!((shown.page.find("extra"), shown.text(extra), shown.text(note)), (Some(extra), "Extra again", "Written after"));
    assert_eq!(shown.reload.refresh(&mut shown.page, &mut shown.rt), Ok(false), "one save, shown once");
}

#[test]
fn every_picture_is_the_one_a_new_build_shows() {
    let mut shown = Shown::new(PAGE);
    let row: &str = "        Row tools spacing=4 {\n            Button save text=\"Save\"/_, on:activate=Save\n            Button undo text=\"Undo\"/_, on:activate=Undo\n        }\n";
    let steps: [(&str, String); 9] = [
        ("a box before, after and between", PAGE.replace("        Label title", "        Rectangle height=10, color=red\n        Label title").replace("            Button undo", "            Label mid text=\"|\"/_\n            Button undo").replace("text=\"Note\"/_\n", "text=\"Note\"/_\n        Label last text=\"Last\"/_\n")),
        ("a box around others", PAGE.replace(row, &format!("        Panel plate padding=6, background=#203040 {{\n{row}        }}\n"))),
        ("a box moved out", PAGE.replace("            Button undo text=\"Undo\"/_, on:activate=Undo\n", "").replace("        Label note", "        Button undo text=\"Undo\"/_, on:activate=Undo\n        Label note")),
        ("the order turned around", PAGE.replace("        Label title text=\"Title\"/_\n", "").replace("text=\"Note\"/_\n", "text=\"Note\"/_\n        Label title text=\"Title\"/_\n")),
        ("a Row that is a Column", PAGE.replace("Row tools", "Column tools")),
        ("boxes gone", PAGE.replace(row, "")),
        ("and back", PAGE.to_string()),
        ("one with a scale around one that moves", PAGE.replace(row, &format!("        Panel turned scale=1.5, translate.x=30, pivot=0x0 {{\n{row}        }}\n")).replace("Button save", "Button save translate.y=40,")),
        ("the page as built", PAGE.to_string()),
    ];
    for (what, text) in steps {
        assert_eq!(shown.save(&text), Ok(true), "{what}");
        shown.assert_as_built_anew();
        let save: Option<NodeId> = shown.page.find("save");
        if let Some(save) = save {
            assert_eq!(save, shown.code("save"), "{what}");
            assert_eq!(shown.click(save).as_deref(), Some("Save"), "{what}");
        }
    }
}

#[test]
fn a_box_that_is_gone_takes_calls_in_silence_and_comes_back_as_it_was() {
    let mut shown = Shown::new(PAGE);
    let (note, save) = (shown.code("note"), shown.code("save"));
    shown.rt.set_text(&mut shown.page, note, "From code");
    assert_eq!(shown.edit("        Label note text=\"Note\"/_\n", ""), Ok(true));
    assert_eq!(shown.page.find("note"), None);
    let before: Vec<Draw> = shown.draws.clone();
    shown.rt.set_text(&mut shown.page, note, "Written while it is gone");
    shown.rt.set_visible(&mut shown.page, note, true);
    shown.rt.set_prop(note, prop::OPACITY, 0.5);
    shown.frame();
    assert_eq!(shown.draws, before, "nothing of it shows");
    assert_eq!(shown.click(save).as_deref(), Some("Save"));

    // Another box is added in the meantime, then the edit is undone.
    assert_eq!(shown.edit("        Row tools", "        Label other text=\"Other\"/_\n        Row tools"), Ok(true));
    assert_eq!(shown.save(PAGE), Ok(true));
    assert_eq!(shown.page.find("note"), Some(note), "the number the code knows it by");
    assert_eq!(shown.text(note), "Written while it is gone");
}

const LIST: &str = r#"View root {
    Column col {
        Label head text="Tasks"/_
        List picker width=200, height=200, select=one {
            empty { }
            repeat tasks by $item.id {
                ListItem { Label title text=$item.title, height=20 }
            }
        }
        repeat sliders capacity=2 {
            Row srow height=20 { Label cap text="x"/_ }
        }
    }
}
"#;

fn task(id: i64, title: &str) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string()))])
}

#[test]
fn the_rows_on_screen_stay_the_rows_they_were() {
    let mut shown = Shown::new(LIST);
    let (tasks, sliders, picker) = (shown.code("tasks"), shown.code("sliders"), shown.code("picker"));
    shown.rt.set_items(&mut shown.page, tasks, &[task(1, "one"), task(2, "two")]).unwrap();
    shown.rt.set_count(&mut shown.page, sliders, 2);
    // A row made after another repeat's.
    shown.rt.set_items(&mut shown.page, tasks, &[task(1, "one"), task(2, "two"), task(3, "three")]).unwrap();
    assert_eq!(shown.rt.set_selected(&shown.page, picker, &[ItemKey::Int(2)]), Ok(true));
    let caption: NodeId = shown.page.children(shown.rt.items(&shown.page, sliders)[1]).next().unwrap();
    shown.rt.set_text(&mut shown.page, caption, "from code");
    shown.frame();
    let (task_rows, slider_rows) = (shown.rt.items(&shown.page, tasks), shown.rt.items(&shown.page, sliders));
    let titles = |shown: &Shown| -> Vec<String> { shown.rt.items(&shown.page, tasks).iter().map(|row| shown.text(shown.page.children(*row).next().unwrap()).to_string()).collect() };

    for (old, new) in [("        List picker", "        Button add text=\"Add\"/_, on:activate=Add\n        List picker"), ("        Label head text=\"Tasks\"/_\n", ""), ("        List picker", "        Label head text=\"Tasks\"/_\n        List picker")] {
        assert_eq!(shown.edit(old, new), Ok(true));
        assert_eq!((shown.rt.items(&shown.page, tasks), shown.rt.items(&shown.page, sliders)), (task_rows.clone(), slider_rows.clone()), "each row is the box it was");
        assert_eq!(titles(&shown), ["one", "two", "three"]);
        assert_eq!(shown.text(caption), "from code", "what code wrote on a row");
        assert!(shown.rt.has(task_rows[1], SELECTED) && !shown.rt.has(task_rows[0], SELECTED));
        let list: RectEpx = shown.rect(picker);
        assert!(shown.rect(task_rows[2]).y >= list.y + Epx(40.0) && shown.rect(task_rows[2]).bottom() <= list.bottom(), "the third row lies in its List: {:?} in {list:?}", shown.rect(task_rows[2]));
        // Each row holds its own Label: the list of children goes with it.
        for row in &task_rows {
            let label: NodeId = shown.page.children(*row).next().unwrap();
            assert_eq!(shown.page.declared_parent(label), *row);
        }
    }

    // The code goes on: a row more, one less, a pick by press.
    shown.rt.set_items(&mut shown.page, tasks, &[task(4, "four"), task(2, "two!"), task(3, "three"), task(1, "one"), task(5, "five")]).unwrap();
    shown.rt.set_count(&mut shown.page, sliders, 3);
    shown.frame();
    assert_eq!(titles(&shown), ["four", "two!", "three", "one", "five"]);
    assert_eq!(shown.rt.items(&shown.page, tasks)[1], task_rows[1], "a kept item keeps its row");
    let fifth: NodeId = shown.rt.items(&shown.page, tasks)[4];
    shown.click(fifth);
    assert_eq!(shown.rt.selected_keys(&shown.page, picker), [ItemKey::Int(5)]);
    // An edit of the row's look, with the page's boxes numbered anew before.
    assert_eq!(shown.edit("text=$item.title, height=20", "text=$item.title, height=26"), Ok(true));
    assert_eq!(shown.rect(shown.page.children(fifth).next().unwrap()).h, Epx(26.0));
    assert_eq!(shown.rt.selected_keys(&shown.page, picker), [ItemKey::Int(5)]);
}

/// A widget used twice with no name, and once with one.
const WIDGETS: &str = r#"widget Meter {
    arrangement wide
    when wide { bar.width=60 }
    anim grow { bar.opacity from=0, to=1, duration=1 }
    Row { Label name text="Meter"/_; Rectangle bar width=20, height=10, color=red }
}
View root {
    Column col {
        Meter { }
        Meter mine { }
        Meter { }
    }
}
"#;

#[test]
fn a_widget_with_no_name_added_above_others_leaves_them_as_they_are() {
    let mut shown = Shown::new(WIDGETS);
    let mine: NodeId = shown.code("mine");
    let wide: ArrangementId = shown.page.widget_arrangement(mine, "wide").unwrap();
    shown.rt.go_in_instant_id(mine, wide);
    shown.frame();
    let bar: NodeId = shown.code("mine/bar");
    assert_eq!(shown.rect(bar).w, Epx(60.0));
    assert_eq!(shown.edit("        Meter { }\n        Meter mine", "        Meter { }\n        Meter { }\n        Meter first { }\n        Meter mine"), Ok(true));
    assert_eq!((shown.page.find("mine"), shown.page.find("mine/bar")), (Some(mine), Some(bar)));
    assert_eq!(shown.rect(bar).w, Epx(60.0), "the arrangement code set");
    let first: NodeId = shown.page.find("first/bar").unwrap();
    assert_eq!(shown.rect(first).w, Epx(20.0), "a new one starts as its file says");
    // A new one takes its own arrangement and its own anim.
    let root: NodeId = shown.page.find("first").unwrap();
    shown.rt.go_in_instant_id(root, wide);
    shown.frame();
    assert_eq!(shown.rect(first).w, Epx(60.0));
    // A part added to the widget shows in every one of them.
    assert_eq!(shown.edit("Rectangle bar", "Label unit text=\"%\"/_; Rectangle bar"), Ok(true));
    assert_eq!(shown.page.nodes.iter().filter(|node| shown.page.str(node.name).ends_with("/unit")).count(), 5);
    assert_eq!((shown.page.find("mine/bar"), shown.rect(bar).w), (Some(bar), Epx(60.0)));
}

#[test]
fn what_the_programs_code_would_not_hold_for_is_refused_with_its_reason() {
    const HELD: &str = r#"View root {
    Column col {
        Label title text="Title"/_
        Slider size width=100, height=20, value=1
        choice mode value=one, on:change=ModeChanged { Row { Radio one text="One"/_; Radio two text="Two"/_ } }
        Tabs views on:change=ViewPicked { layout Row { Tab code { Label text="Code"/_ }; Tab picture { Label text="Picture"/_ } } }
        List picker width=200, height=60 {
            empty { }
            repeat tasks by $item.id { ListItem { Label title text=$item.title, height=20 } }
        }
        repeat meters { Row meter height=5 { } }
        Dock work width=300, height=100 {
            template Tab $title="" { Label text=$title }
            layout Row { Pane left title="Left"/_ { Label l text="l"/_ }; Pane right title="Right"/_ { Label r text="r"/_ } }
        }
    }
}
"#;
    let mut shown = Shown::new(HELD);
    for (old, new, says) in [
        ("        Slider size width=100, height=20, value=1\n", "", "Slider `size` is gone"),
        ("Slider size width=100, height=20, value=1", "Label size text=\"x\"/_", "Slider `size` -> Label `size`"),
        ("Radio one text=\"One\"/_; ", "Radio zero text=\"Zero\"/_; Radio one text=\"One\"/_; ", "Radio `one` moved to another choice or place"),
        ("Radio two text=\"Two\"/_", "Radio two text=\"Two\"/_; Radio three text=\"Three\"/_", "Radio `three`"),
        ("Tab code {", "Tab first { Label text=\"First\"/_ }; Tab code {", "Tab `code` was added to a Tabs, or moved in it"),
        ("{ Label text=\"Picture\"/_ }", "{ Label text=\"Picture\"/_ }; Tab last { Label text=\"Last\"/_ }", "Tab `last`"),
        ("Label title text=$item.title, height=20", "Label title text=$item.title, height=20; Label more text=\"more\"/_", "the row of repeat `tasks` holds other nodes"),
        ("        repeat meters { Row meter height=5 { } }\n", "", "Repeat `meters` is gone"),
        ("; Pane right title=\"Right\"/_ { Label r text=\"r\"/_ }", "", "Pane `right`"),
        ("Pane left title", "Pane top title=\"Top\"/_ { Label t text=\"t\"/_ }; Pane left title", "Dock `work` holds other panes"),
    ] {
        let why: String = shown.refusal(old, new);
        assert!(why.contains(says) && why.contains("needs a rebuild"), "{new}: {why}");
    }
    let whole: String = shown.kit.text("page.gogo");
    assert!(shown.refusal(&whole, "$gap = 4\n").contains("needs a rebuild"), "a file with no page in it");
    // A choice and Tabs of its own the code knows nothing of are shown, and
    // so is a box in a Pane and in a Tab.
    assert_eq!(shown.edit("        Label title text=\"Title\"/_\n", "        Label title text=\"Title\"/_\n        choice size2 value=small { Row { Radio small text=\"Small\"/_; Radio big text=\"Big\"/_ } }\n        Tabs more { layout Row { Tab a { Label text=\"A\"/_ }; Tab b { Label text=\"B\"/_ } } }\n"), Ok(true));
    assert_eq!(shown.edit("Label l text=\"l\"/_", "Column { Label l text=\"l\"/_; Label under text=\"under\"/_ }"), Ok(true));
    let (l, under): (NodeId, NodeId) = (shown.code("l"), shown.page.find("under").unwrap());
    assert_eq!(shown.page.find("l"), Some(l));
    assert!(shown.rect(under).y > shown.rect(l).y && shown.rect(under).h > Epx::ZERO);
}

/// The strip of tools too narrow for all: the ones that do not fit lie in the
/// list of its "…" button, in the file's order, a new one in its place too;
/// and the list of a DropDown added among them lies where a new build has it.
#[test]
fn boxes_in_one_seat_lie_in_the_files_order() {
    const TOOLS: &str = r#"View root {
    Toolbar tools width=120, height=30, overflow=more {
        template More text="…"
        Button one text="First tool"/_, on:activate=One
        Button two text="Second tool"/_, on:activate=Two
        Button three text="Third tool"/_, on:activate=Three
    }
}
"#;
    let mut shown = Shown::new(TOOLS);
    assert_eq!(shown.edit("        Button two", "        Button added text=\"Added tool\"/_, on:activate=Added\n        Button two"), Ok(true));
    let more: NodeId = shown.page.find("tools#more").unwrap();
    shown.click(more);
    let at = |name: &str| -> Epx { shown.rect(shown.page.find(name).unwrap()).y };
    let (added, two, three): (Epx, Epx, Epx) = (at("added"), at("two"), at("three"));
    assert!(added < two && two < three, "{added:?} {two:?} {three:?}");
    shown.click(more);
    assert_eq!(shown.edit("        Button three", "        DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"/_; Radio large text=\"Large\"/_ }\n        Button three"), Ok(true));
    let mut fresh = Shown::new(&shown.kit.text("page.gogo"));
    let names = |shown: &mut Shown| -> Vec<String> {
        let (more, size): (NodeId, NodeId) = (shown.page.find("tools#more").unwrap(), shown.page.find("size").unwrap());
        shown.click(more);
        shown.click(size);
        assert!(shown.rt.is_menu_open() && shown.rt.has(more, SELECTED), "both lists are open");
        shown.kept.look().tree.paint_order().iter().map(|node| shown.page.str(shown.page.nodes[node.index()].name).to_string()).collect()
    };
    assert!(shown.page.find("size").unwrap().index() > shown.page.find("tools#list").unwrap().index(), "the DropDown's list has a number after the list of the \"…\" button");
    assert_eq!(names(&mut shown), names(&mut fresh), "the lists lie over each other as in a new build");
}

/// A page whose text shows tasks holds a Check for each, made while it runs:
/// no box of the file, and no row.
#[cfg(feature = "markdown")]
#[test]
fn a_page_that_shows_tasks_takes_a_save() {
    let mut shown = Shown::new("View root {\n    Column col {\n        Document notes width=300, height=200\n        repeat sliders { Row srow height=20 { Label cap text=\"x\"/_ } }\n    }\n}\n");
    let (notes, sliders) = (shown.code("notes"), shown.code("sliders"));
    shown.rt.set_count(&mut shown.page, sliders, 1);
    shown.rt.set_markdown(&mut shown.page, notes, "- [ ] one\n- [x] two\n");
    shown.frame();
    shown.rt.set_count(&mut shown.page, sliders, 2);
    shown.frame();
    let rows: Vec<NodeId> = shown.rt.items(&shown.page, sliders);
    let checks = |shown: &Shown| -> usize { shown.draws.iter().filter(|draw| matches!(draw, Draw::Mark { .. })).count() };
    assert_eq!(checks(&shown), 1);
    for (old, new) in [("height=200", "height=210"), ("        Document", "        Label head text=\"Notes\"/_\n        Document"), ("height=210", "height=220")] {
        assert_eq!(shown.edit(old, new), Ok(true));
        assert_eq!(shown.rt.items(&shown.page, sliders), rows);
        assert_eq!(checks(&shown), 1, "the text code wrote stays: {new}");
    }
    shown.rt.set_markdown(&mut shown.page, notes, "- [ ] one\n- [x] two\n- [x] three\n");
    shown.frame();
    assert_eq!(checks(&shown), 2);
}

/// The boxes over a text's blocks of code after saves that add a box before
/// them, one after them, and a template, and that take both out again. A save
/// that puts a box before one with a name waits for a build: the program's code
/// finds the named one by its place, and would write to the other.
///
/// Red when such a save shows, and a press on "Preview" in a running chat opens
/// the page in the wrong box.
#[cfg(feature = "markdown")]
#[test]
fn a_page_with_boxes_over_code_takes_a_save() {
    let mut shown = Shown::new("View root {\n    Column col {\n        Document talk width=300, height=300 {\n            template CodeBlock for_type=sh {\n                Row halign=right, valign=top {\n                    Button copy text=\"Copy\"/_, width=50, height=20, on:activate=CopyCode\n                }\n            }\n        }\n    }\n}\n");
    let talk = shown.code("talk");
    shown.rt.set_markdown(&mut shown.page, talk, "```sh\nls\n```\n\n```sh\npwd\n```\n\n```rust\nfn main() {}\n```\n");
    shown.frame();
    let words = |shown: &Shown, words: &str| -> usize { shown.draws.iter().filter(|draw| matches!(draw, Draw::Text { text, .. } if shown.page.str(*text) == words)).count() };
    assert_eq!(words(&shown, "Copy"), 2);
    for (old, new, copies, runs) in [
        ("        Document talk", "        Label head text=\"Talk\"/_\n        Document talk", 2, 0),
        ("on:activate=CopyCode\n", "on:activate=CopyCode\n                    Button run text=\"Run\"/_, width=40, height=20, on:activate=RunCode\n", 2, 2),
        ("            template CodeBlock for_type=sh {", "            template CodeBlock {\n                Button copy halign=right, text=\"Copy\"/_, width=50, height=20, on:activate=CopyCode\n            }\n            template CodeBlock for_type=sh {", 3, 2),
        ("                    Button run text=\"Run\"/_, width=40, height=20, on:activate=RunCode\n", "", 3, 0),
        ("            template CodeBlock {\n                Button copy halign=right, text=\"Copy\"/_, width=50, height=20, on:activate=CopyCode\n            }\n", "", 2, 0),
    ] {
        assert_eq!(shown.edit(old, new), Ok(true), "{new}");
        assert_eq!((words(&shown, "Copy"), words(&shown, "Run")), (copies, runs), "after {new:?}");
    }
    shown.rt.set_markdown(&mut shown.page, talk, "```sh\nls\n```\n");
    shown.frame();
    assert_eq!(words(&shown, "Copy"), 1);
    let why: String = shown.refusal("                    Button copy", "                    Button run text=\"Run\"/_\n                    Button copy");
    assert!(why.contains(&ShapeChange::TemplateBox { name: "copy".to_string() }.to_string()), "{why}");
}

/// A Document's own text (`text=`) after saves: new words show at once, from the
/// place the reader was at, and a text that code or the person wrote stays.
///
/// Red when a saved help page still shows its old words, jumps to its top, or
/// writes over the file that the person has open.
#[cfg(feature = "markdown")]
#[test]
fn a_documents_own_text_takes_a_save() {
    let lines: String = (0..60).map(|at| format!("            Line {at}\n\n")).collect();
    let mut shown = Shown::new(&format!("View root {{\n    Column col {{\n        Document help width=300, height=200, text=rich\"\"\"\n            # Help\n\n{lines}        \"\"\"/_\n        Document file width=300, height=100, text=\"Its own\"/_\n        Document bare width=300, height=100\n    }}\n}}\n"));
    let (help, file, bare) = (shown.code("help"), shown.code("file"), shown.code("bare"));
    let said = |shown: &Shown| -> Vec<String> { shown.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(shown.page.rich(*rich).text().to_string()) } else { None }).collect() };
    assert_eq!(said(&shown)[0], "Help");
    shown.rt.set_markdown(&mut shown.page, file, "Code's");
    shown.rt.set_scroll(help, PointEpx { x: Epx(0.0), y: Epx(600.0) });
    shown.frame();
    let first: String = said(&shown).into_iter().next().expect("a line shows");
    assert!(first.starts_with("Line "), "{first}");
    for (old, new) in [
        ("# Help", "# Help for all\n\n            And more"),
        ("Its own", "Its new own"),
        ("height=100\n    }", "height=100, text=\"Now it has one\"/_\n    }"),
        ("        Document help", "        Label head text=\"Talk\"/_\n        Document help"),
    ] {
        assert_eq!(shown.edit(old, new), Ok(true), "{new}");
    }
    shown.frame();
    let now: Vec<String> = said(&shown);
    assert_eq!(now[0], first, "the reader's place");
    assert!(now.contains(&"Code's".to_string()) && now.contains(&"Now it has one".to_string()), "{now:?}");
    let [help, file, bare] = [("help", help), ("file", file), ("bare", bare)].map(|(name, was)| shown.page.find(name).unwrap_or(was));
    assert!(shown.rt.source_of(help).is_some_and(|text| text.starts_with("# Help for all\n\nAnd more\n")), "{:?}", shown.rt.source_of(help));
    assert_eq!(shown.rt.source_of(file), Some("Code's"));
    assert_eq!(shown.edit(", text=\"Now it has one\"/_", ""), Ok(true));
    assert_eq!(shown.rt.source_of(bare).unwrap_or_default(), "", "a text taken out of the file is gone");
}

/// The bullets of a text after saves that name one anew, add one and take one
/// away: the text is read again by the names the file has.
///
/// Red when a person adds `template Bullet for_type=waits` to a page that runs
/// live, and its items still say `[waits]`.
#[cfg(feature = "markdown")]
#[test]
fn a_page_with_boxes_for_bullets_takes_a_save() {
    let mut shown = Shown::new("View root {\n    Column col {\n        Document talk width=300, height=300 {\n            template Bullet for_type=worked {\n                Label mark text=\"W\"/_\n            }\n        }\n    }\n}\n");
    let talk = shown.code("talk");
    shown.rt.set_markdown(&mut shown.page, talk, "- [worked] One\n- [waits] Two\n- [done] Three\n");
    shown.frame();
    let marks = |shown: &Shown| -> String { shown.draws.iter().filter_map(|draw| if let Draw::Text { text, .. } = draw { Some(shown.page.str(*text)) } else { None }).collect() };
    let items = |shown: &Shown| -> Vec<String> { shown.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(shown.page.rich(*rich).text().to_string()) } else { None }).filter(|words| words != "•").collect() };
    assert_eq!((marks(&shown).as_str(), items(&shown)), ("W", vec!["One".to_string(), "[waits] Two".to_string(), "[done] Three".to_string()]));
    let waits: &str = "            template Bullet for_type=waits {\n                Label mark text=\"-\"/_\n            }\n";
    for (old, new, shows, words) in [
        ("for_type=worked", "for_type=done", "W", ["[worked] One", "[waits] Two", "Three"]),
        ("            template Bullet for_type=done", &format!("{waits}            template Bullet for_type=done"), "-W", ["[worked] One", "Two", "Three"]),
        (waits, "", "W", ["[worked] One", "[waits] Two", "Three"]),
    ] {
        assert_eq!(shown.edit(old, new), Ok(true), "{new}");
        assert_eq!((marks(&shown).as_str(), items(&shown)), (shows, words.map(str::to_string).to_vec()), "after {new:?}");
    }
}

#[test]
fn a_press_the_program_has_no_code_for_yet_shows() {
    let mut shown = Shown::new(PAGE);
    assert_eq!(shown.edit("on:activate=Undo", "on:activate=UndoAll"), Ok(true), "a new handler on a box that was there");
    assert_eq!(shown.edit("        Label note", "        Button more text=\"More\"/_, on:activate=More\n        Label note"), Ok(true));
    let more: NodeId = shown.page.find("more").unwrap();
    assert_eq!(shown.click(more).as_deref(), Some("More"), "the program finds no code by that name, and does nothing");
    // The name the program has code for, on another box.
    assert_eq!(shown.edit("on:activate=More", "on:activate=Save"), Ok(true));
    assert_eq!(shown.click(more).as_deref(), Some("Save"));
}

#[test]
fn a_page_opened_after_such_a_save_shows_it() {
    let mut shown = Shown::new(PAGE);
    let save: NodeId = shown.code("save");
    shown.kit.edit("page.gogo", "        Row tools", "        Label extra text=\"Extra\"/_\n        Row tools");
    let mut page: Page = shown.reload.open(shown.built);
    let mut rt = Runtime::new(&page);
    assert!(page.find("extra").is_some());
    assert_eq!(page.find("save"), Some(save));
    assert_eq!(shown.reload.refresh(&mut page, &mut rt), Ok(false), "it shows its file already");
    // Opened again after one more save, and saved while it is open.
    assert_eq!(shown.edit("        Label note", "        Label mid text=\"Mid\"/_\n        Label note"), Ok(true));
    assert_eq!(shown.reload.refresh(&mut page, &mut rt), Ok(true));
    assert!(page.find("mid").is_some() && page.find("save") == Some(save));
}

/// The mouse is down on a box, or the keyboard on it, as a save takes it
/// away: the press reaches nothing, and Tab goes on to a box that is there.
#[test]
fn a_box_that_goes_away_under_a_press_takes_it_along() {
    let mut shown = Shown::new(PAGE);
    let (save, undo) = (shown.code("save"), shown.code("undo"));
    let at: PointEpx = shown.rect(save).center();
    let touch = |shown: &mut Shown, phase: Phase, buttons: Buttons| -> usize {
        let count: usize = shown.input.touch(&shown.page, &mut shown.rt, shown.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, 1.0, buttons)).iter().filter(|event| event.kind == EventKind::Activate).count();
        shown.frame();
        count
    };
    assert_eq!(touch(&mut shown, Phase::Down, Buttons::PRIMARY), 0);
    assert_eq!(shown.edit("            Button save text=\"Save\"/_, on:activate=Save\n", ""), Ok(true));
    assert_eq!(touch(&mut shown, Phase::Up, Buttons::NONE), 0, "nothing is pressed");
    let tab = |shown: &mut Shown| {
        let _ = shown.input.key(&mut shown.page, &mut shown.rt, shown.kept.frame(), &FixedAdvance, Key::Tab, Mods::default());
        shown.frame();
        shown.input.focused()
    };
    assert_eq!(tab(&mut shown), Some(undo));
    assert_eq!(shown.edit("            Button undo text=\"Undo\"/_, on:activate=Undo\n", "            Button other text=\"Other\"/_, on:activate=Save\n"), Ok(true));
    let other: Option<NodeId> = shown.page.find("other");
    assert_eq!(tab(&mut shown), other);
}

/// A Tree's written rows fold by the row above them: a new one counts where
/// the file has it.
#[test]
fn a_written_row_of_a_tree_folds_where_the_file_has_it() {
    const TREE: &str = r#"View root {
    Tree files width=200, height=200, select=many {
        TreeItem src level=0 { Label text="src"/_, height=20 }
        TreeItem main level=1, leaf=true { Label text="main"/_, height=20 }
        TreeItem docs level=0 { Label text="docs"/_, height=20 }
        TreeItem guide level=1, leaf=true { Label text="guide"/_, height=20 }
    }
}
"#;
    let mut shown = Shown::new(TREE);
    let files: NodeId = shown.code("files");
    shown.rt.set_opened_keys(&shown.page, files, &[ItemKey::Str("src".to_string())]);
    shown.frame();
    assert_eq!(shown.edit("        TreeItem docs", "        TreeItem lib level=1, leaf=true { Label text=\"lib\"/_, height=20 }\n        TreeItem docs"), Ok(true));
    let shows = |name: &str| -> bool { let node: NodeId = shown.page.find(name).unwrap(); shown.rect(node).h > Epx::ZERO && !shown.kept.look().gone(&shown.page, node) };
    assert_eq!(["src", "main", "lib", "docs", "guide"].map(shows), [true, true, true, true, false]);
    // The rows picked are told in the order they lie.
    let key = |name: &str| ItemKey::Str(name.to_string());
    assert_eq!(shown.rt.set_selected(&shown.page, files, &[key("docs"), key("lib")]), Ok(true));
    assert_eq!(shown.rt.selected_keys(&shown.page, files), [key("lib"), key("docs")]);

    // A Tree that makes rows for its items in view, its written rows above
    // them, tells its picked rows from its list of written rows.
    const WINDOWED: &str = r#"View root {
    Tree files width=200, height=200, select=many, row_height=20 {
        TreeItem src level=0, leaf=true { Label text="src"/_ }
        TreeItem docs level=0, leaf=true { Label text="docs"/_ }
        empty { }
        repeat items by $item.id { TreeItem leaf=true { Label text=$item.title } }
    }
}
"#;
    let mut shown = Shown::new(WINDOWED);
    let (files, items): (NodeId, NodeId) = (shown.code("files"), shown.code("items"));
    shown.rt.set_items(&mut shown.page, items, &[Item::Record(vec![("id".to_string(), ItemValue::Int(1)), ("title".to_string(), ItemValue::Str("one".to_string()))])]).unwrap();
    assert_eq!(shown.edit("        TreeItem docs", "        TreeItem lib level=0, leaf=true { Label text=\"lib\"/_ }\n        TreeItem docs"), Ok(true));
    assert_eq!(shown.rt.set_selected(&shown.page, files, &[key("docs"), key("lib")]), Ok(true));
    assert_eq!(shown.rt.selected_keys(&shown.page, files), [key("lib"), key("docs")]);
}

/// The reasons read as sentences.
#[test]
fn the_reasons_name_the_box() {
    let gone = ShapeChange::Gone { kind: Kind::Surface, name: String::new() };
    assert!(gone.to_string().starts_with("a Surface is gone"), "{gone}");
    let widget = ShapeChange::Widget { name: "size".to_string(), old: "SliderPhone".to_string(), new: "SliderBig".to_string() };
    assert!(widget.to_string().contains("`size` is another widget now (SliderPhone -> SliderBig)"), "{widget}");
}


impl Shown {
    /// Saves `text`, and the program's code comes anew with it: the page has
    /// the numbers of the new compile, as the code's new `NAMES` do. Before
    /// the next frame, as the code then writes what it shows.
    fn save_with_code(&mut self, text: &str) -> NewNumbers {
        self.kit.save("page.gogo", text);
        let fresh: Page = self.kit.recompile("page.gogo").expect("the file compiles");
        reload::renumber(&mut self.page, &mut self.rt, &mut self.input, fresh)
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no `{name}` on the page"))
    }

    fn key(&mut self, key: Key) {
        self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, Mods::NONE);
        self.frame();
    }

    /// The titles of the rows of `tasks`, as they show.
    fn titles(&self) -> Vec<String> {
        self.rt.items(&self.page, self.node("tasks")).iter().map(|row| self.page.descendants(*row).map(|node| self.text(node)).find(|text| !text.is_empty()).unwrap_or_default().to_string()).collect()
    }
}

/// One of each control that holds something of the person's or of the code's.
const EVERYTHING: &str = r#"View root {
    Column col {
        Label title text="Title"/_
        Input field width=200, height=24
        Slider size width=100, height=20, value=1
        choice mode value=one, on:change=ModeChanged { Row { Radio one text="One"/_; Radio two text="Two"/_ } }
        Tabs views on:change=ViewPicked { layout Row { Tab code { Label text="Code"/_ }; Tab picture { Label text="Picture"/_ } } }
        Tree files width=200, height=60 {
            TreeItem src level=0 { Label text="src"/_, height=20 }
            TreeItem main level=1, leaf=true { Label text="main"/_, height=20 }
        }
        List picker width=200, height=60, select=one {
            empty { }
            repeat tasks by $item.id { ListItem { Label title text=$item.title, height=20 } }
        }
        repeat meters capacity=2 { Row meter height=5 { Label cap text="x"/_ } }
        Dock work width=300, height=100 {
            template Tab $title="" { Label text=$title }
            layout Row { Pane left title="Left"/_ { Label l text="l"/_ }; Pane right title="Right"/_ { Label r text="r"/_ } }
        }
    }
}
"#;

/// Boxes come before, between and inside the controls, one moves into another
/// box, and the program's code comes anew with the file: what the person typed,
/// picked, opened and scrolled is where it was, and so is what code wrote.
#[test]
fn new_code_finds_the_page_as_the_person_left_it() {
    let mut shown = Shown::new(EVERYTHING);
    shown.rt.set_items(&mut shown.page, shown.kit.page("page.gogo").find("tasks").unwrap(), &(1..=6).map(|id| task(id, &format!("task {id}"))).collect::<Vec<Item>>()).unwrap();
    let meters: NodeId = shown.node("meters");
    shown.rt.set_count(&mut shown.page, meters, 2);
    let title: NodeId = shown.node("title");
    shown.rt.set_text(&mut shown.page, title, "From code");
    shown.frame();
    let cap: NodeId = shown.page.children(shown.rt.items(&shown.page, meters)[1]).next().unwrap();
    shown.rt.set_text(&mut shown.page, cap, "second");
    shown.rt.set_prop(shown.node("size"), prop::VALUE, 0.25);
    for name in ["two", "picture"] {
        shown.click(shown.node(name));
    }
    let (files, picker, left): (NodeId, NodeId, NodeId) = (shown.node("files"), shown.node("picker"), shown.node("left"));
    shown.rt.set_opened_keys(&shown.page, files, &[ItemKey::Str("src".to_string())]);
    shown.rt.set_selected(&shown.page, picker, &[ItemKey::Int(4)]).unwrap();
    shown.rt.scroll[picker] = PointEpx::new(0.0, 45.0);
    shown.rt.set_visible(&mut shown.page, left, false);
    shown.click(shown.node("field"));
    for key in [Key::Char('a'), Key::Char('b'), Key::Left] {
        shown.key(key);
    }
    let field: NodeId = shown.node("field");
    assert_eq!((shown.text(field), shown.rt.caret), ("ab", Some((field, 1))));

    let edited: String = EVERYTHING
        .replace("        Label title", "        Button new text=\"New\"/_, on:activate=New\n        Label title")
        .replace("        Input field width=200, height=24\n", "        Panel plate { Row { Label hint text=\"Name\"/_; Input field width=200, height=24 } }\n")
        .replace("Radio one", "Radio zero text=\"Zero\"/_; Radio one")
        .replace("Tab code", "Tab start { Label text=\"Start\"/_ }; Tab code")
        .replace("            TreeItem main", "            TreeItem lib level=1, leaf=true { Label text=\"lib\"/_, height=20 }\n            TreeItem main")
        .replace("ListItem { Label title", "ListItem { Rectangle dot width=4, height=4; Label title")
        .replace("Row meter height=5 { ", "Row meter height=5 { Rectangle width=2, height=2; ")
        .replace("Pane left", "Pane top title=\"Top\"/_ { Label t text=\"t\"/_ }; Pane left");
    let numbers: NewNumbers = shown.save_with_code(&edited);
    shown.frame();

    let field_now: NodeId = shown.node("field");
    assert_ne!(field, field_now, "the test moves numbers");
    assert_eq!(numbers.of(field), Some(field_now));
    assert_eq!((shown.text(field_now), shown.rt.caret, shown.input.focused()), ("ab", Some((field_now, 1)), Some(field_now)));
    assert_eq!(shown.text(shown.node("title")), "From code");
    assert_eq!(shown.kept.look().get(&shown.page, shown.node("size"), prop::VALUE), Some(0.25));
    let has = |name: &str| -> bool { shown.rt.has(shown.node(name), SELECTED) };
    assert_eq!(["zero", "one", "two", "start", "code", "picture"].map(has), [false, false, true, false, false, true]);
    let shows = |name: &str| -> bool { shown.rect(shown.node(name)).h > Epx::ZERO && !shown.kept.look().gone(&shown.page, shown.node(name)) };
    assert_eq!(["lib", "main", "left", "top"].map(shows), [true, true, false, true]);
    let picker: NodeId = shown.node("picker");
    assert_eq!(shown.titles(), (1..=6).map(|id| format!("task {id}")).collect::<Vec<String>>());
    assert_eq!((shown.rt.scroll[picker].y, shown.rt.selected_keys(&shown.page, picker)), (Epx(45.0), vec![ItemKey::Int(4)]));
    let meters: Vec<NodeId> = shown.rt.items(&shown.page, shown.node("meters"));
    assert_eq!(numbers.of(cap), shown.page.children(meters[1]).nth(1), "a row's node is found by its name in the row");
    assert_eq!(shown.text(shown.page.children(meters[1]).nth(1).unwrap()), "second");

    // The keyboard and the pointer go on with what is there now.
    shown.key(Key::Char('c'));
    assert_eq!(shown.text(shown.node("field")), "acb");
    assert_eq!(shown.click(shown.node("new")).as_deref(), Some("New"));
}

/// The file watch is quicker than the compiler of the code: the page shows the
/// save already, with the old code's numbers, when the new code comes.
#[test]
fn new_code_takes_over_a_page_that_shows_the_save_already() {
    let mut shown = Shown::new(LIST);
    let (tasks, sliders): (NodeId, NodeId) = (shown.code("tasks"), shown.code("sliders"));
    shown.rt.set_items(&mut shown.page, tasks, &[task(1, "one"), task(2, "two")]).unwrap();
    shown.rt.set_count(&mut shown.page, sliders, 2);
    let caption: NodeId = shown.page.children(shown.rt.items(&shown.page, sliders)[1]).next().unwrap();
    shown.rt.set_text(&mut shown.page, caption, "from code");
    let edited: String = LIST.replace("        List picker", "        Button add text=\"Add\"/_, on:activate=Add\n        List picker");
    assert_eq!(shown.save(&edited), Ok(true));
    let add: NodeId = shown.node("add");
    let before: Vec<Draw> = shown.draws.clone();

    let numbers: NewNumbers = shown.save_with_code(&edited);
    shown.frame();
    assert_eq!(shown.draws, before, "the same picture");
    let built_anew: Page = shown.kit.recompile("page.gogo").unwrap();
    assert_eq!((numbers.of(add), shown.page.find("add")), (built_anew.find("add"), built_anew.find("add")), "the numbers of the new code");
    assert_eq!(shown.titles(), ["one", "two"]);
    assert_eq!(numbers.of(caption).map(|caption| shown.text(caption).to_string()).as_deref(), Some("from code"));
}

/// The struct of a row's widgets holds the numbers of that row. With another
/// part in the row each row is made again elsewhere, and so is its struct.
#[test]
fn a_rows_struct_is_made_again_with_its_row() {
    let mut shown = Shown::new(LIST);
    let tasks: NodeId = shown.code("tasks");
    shown.rt.set_items(&mut shown.page, tasks, &[task(1, "one"), task(2, "two")]).unwrap();
    let mut rows: Rows<NodeId> = Rows::new();
    rows.sync(&mut shown.page, &mut shown.rt, tasks, |_, root| root, |_, _, _| {});
    let before: Vec<NodeId> = rows.to_vec();
    shown.save_with_code(&LIST.replace("Label title text=$item.title, height=20", "Label title text=$item.title, height=20; Label more text=\"more\"/_, height=20"));
    let tasks: NodeId = shown.node("tasks");
    rows.sync(&mut shown.page, &mut shown.rt, tasks, |_, root| root, |_, _, _| {});
    assert_eq!(rows.to_vec(), shown.rt.items(&shown.page, tasks));
    assert_ne!(rows.to_vec(), before);
}

/// A row that shows a field its items do not have is left for the code to fill.
/// The List stays at its scroll place, with its picked row.
#[test]
fn rows_that_do_not_fit_wait_for_the_new_code() {
    let mut shown = Shown::new(LIST);
    let (tasks, picker): (NodeId, NodeId) = (shown.code("tasks"), shown.code("picker"));
    let items: Vec<Item> = (1..=20).map(|id| task(id, &format!("task {id}"))).collect();
    shown.rt.set_items(&mut shown.page, tasks, &items).unwrap();
    shown.rt.set_selected(&shown.page, picker, &[ItemKey::Int(9)]).unwrap();
    shown.rt.scroll[picker] = PointEpx::new(0.0, 100.0);
    shown.frame();
    shown.save_with_code(&LIST.replace("Label head", "Label sub text=\"All\"/_\n        Label head").replace("Label title text=$item.title, height=20", "Label title text=$item.title, height=20; Label note text=$item.note, height=20"));
    assert!(shown.titles().is_empty());
    let with_notes: Vec<Item> = items.iter().cloned().map(|item| match item {
        Item::Record(mut fields) => {
            fields.push(("note".to_string(), ItemValue::Str("noted".to_string())));
            Item::Record(fields)
        }
        other => other,
    }).collect();
    let (tasks, picker): (NodeId, NodeId) = (shown.node("tasks"), shown.node("picker"));
    shown.rt.set_items(&mut shown.page, tasks, &with_notes).unwrap();
    shown.frame();
    assert_eq!((shown.titles().len(), shown.rt.scroll[picker].y, shown.rt.selected_keys(&shown.page, picker)), (20, Epx(100.0), vec![ItemKey::Int(9)]));
}
