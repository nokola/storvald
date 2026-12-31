//! A `Dock` and a `Tabs` in the body of a widget: each copy of the widget
//! has its own tabs and its own layout, the build writes one enum for all
//! of them, and their handlers reach the widget's code, or the page through
//! the widget's signals.

use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code, emit_widget_names};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{Compiled, KeptFrame, NodeId, Page, SavedLayout, TabName, TabsName, compile, has_errors};

/// A Dock in a box of a widget, with the width of its list as a parameter.
const FRAME: &str = "widget Frame $list_width=200 {
    signal closed
    Panel around width=fill, height=fill, padding=10 {
        Dock work width=fill, height=fill, on:close=emit(closed) {
            template Tab $title=\"\" { Row { Label text=$title
                Button shut text=\"x\", on:activate=emit(closed) } }
            template TabBar height=30
            layout Row {
                Pane files title=\"Files\", width=$list_width { Label list text=\"the list\" }
                Tabs editors {
                    repeat open by $item.path { Pane file title=$item.path { Label body text=$item.path } }
                    empty { Label nothing text=\"nothing is open\" }
                }
            }
        }
    }
}
";

/// Two copies of `FRAME`, one over the other, each 400 high.
fn two_frames() -> String {
    format!("{FRAME}View v {{ Column width=fill, height=fill {{ Frame top height=400, width=fill, on:closed=TopClosed\n Frame bottom height=400, width=fill, list_width=300, on:closed=BottomClosed }} }}")
}

fn compiled(src: &str) -> Compiled {
    let c: Compiled = compile(src, &|_| None);
    assert!(!has_errors(&c.diags), "{src}\n{:#?}", c.diags);
    c
}

/// The enum a build writes for `FRAME`'s Dock, by hand.
#[derive(Clone, Debug, PartialEq)]
enum FrameWorkPane {
    Files,
    File(ItemKey),
}

impl TabName for FrameWorkPane {
    fn place(&self) -> u16 {
        u16::from(matches!(self, FrameWorkPane::File(_)))
    }

    fn key(&self) -> Option<&ItemKey> {
        if let FrameWorkPane::File(key) = self { Some(key) } else { None }
    }

    fn from_tab(place: u16, key: Option<ItemKey>) -> Option<FrameWorkPane> {
        if place == 0 { Some(FrameWorkPane::Files) } else { key.map(FrameWorkPane::File) }
    }
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let page: Page = compiled(src).page;
        let rt = Runtime::new(&page);
        Fx { page, rt, kept: KeptFrame::default() }
    }

    fn open(&mut self, repeat: &str, paths: &[&str]) {
        let items: Vec<Item> = paths.iter().map(|path| Item::Record(vec![("path".to_string(), ItemValue::Str(path.to_string()))])).collect();
        let repeat: NodeId = self.id(repeat);
        self.rt.set_items(&mut self.page, repeat, &items).expect("the items fit");
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, 1021.0, 800.0), &FixedAdvance, &mut Vec::new(), None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    fn dock(&self, name: &str) -> TabsName<FrameWorkPane> {
        TabsName::bind(&self.page, name).expect("the Dock")
    }
}

/// Each copy of the widget has its own panes, sizes and picks: the
/// parameter its line gives is its Dock's, and hiding or opening a pane in
/// one leaves the other as it is.
#[test]
fn each_copy_of_a_widget_has_its_own_dock() {
    let mut fx = Fx::new(&two_frames());
    fx.open("top/open", &["a.rs", "b.rs"]);
    fx.frame();
    assert_eq!(fx.rect("top/files"), RectEpx::new(10.0, 40.0, 200.0, 350.0));
    assert_eq!(fx.rect("bottom/files"), RectEpx::new(10.0, 440.0, 300.0, 350.0));
    let file = |fx: &Fx, path: &str| -> RectEpx { fx.kept.rects()[fx.rt.row_for_key(&fx.page, fx.id("top/work"), &ItemKey::from(path)).expect("a pane").index()] };
    assert_eq!(file(&fx, "a.rs"), RectEpx::new(211.0, 40.0, 800.0, 350.0));
    assert!(fx.rect("bottom/nothing").w.0 > 0.0 && fx.rect("top/nothing").w.0 == 0.0);

    let (top, bottom): (TabsName<FrameWorkPane>, TabsName<FrameWorkPane>) = (fx.dock("top/work"), fx.dock("bottom/work"));
    assert!(fx.rt.pick_tab(&fx.page, top, &FrameWorkPane::File("b.rs".into())));
    let files: NodeId = fx.id("top/files");
    fx.rt.set_visible(&mut fx.page, files, false);
    fx.frame();
    assert_eq!(fx.rt.picked_tab(&fx.page, top), Some(FrameWorkPane::File("b.rs".into())));
    assert_eq!(fx.rt.picked_tab(&fx.page, bottom), Some(FrameWorkPane::Files));
    assert_eq!(file(&fx, "b.rs").x.0, 10.0);
    assert_eq!(fx.rect("bottom/files").w.0, 300.0);

    // Saved under the copy's name, and put back into that copy alone.
    let saved: SavedLayout = fx.rt.save_layout(&fx.page);
    assert_eq!(saved.parts.keys().collect::<Vec<_>>(), ["top/work"]);
    let mut next = Fx::new(&two_frames());
    next.rt.restore_layout(&next.page, &saved);
    next.open("top/open", &["a.rs", "b.rs"]);
    next.frame();
    for name in ["top/files", "top/nothing", "bottom/files", "bottom/nothing"] {
        assert_eq!(next.rect(name), fx.rect(name), "{name}");
    }
    assert_eq!(file(&next, "b.rs"), file(&fx, "b.rs"));
    assert!(next.rt.is_pane_hidden(next.id("top/files")) && !next.rt.is_pane_hidden(next.id("bottom/files")));
}

/// The build writes one enum for the widget's Dock, types it in the
/// widget's names, and the page hears the pane through the signal its line
/// wires: the pane's own button and Ctrl+W alike.
#[test]
fn a_page_hears_the_pane_through_the_widgets_signal() {
    let c: Compiled = compiled(&two_frames());
    let code = WidgetCode { widgets: &c.widgets };
    let page: String = emit_rust_with(&c.page, "m", &code).unwrap();
    for variant in ["        TopClosed(super::FrameWorkPane),\n", "        BottomClosed(super::FrameWorkPane),\n"] {
        assert!(page.contains(variant), "`{}`: {page}", variant.trim());
    }
    assert!(page.contains("\"TopClosed\" => <super::FrameWorkPane as gogo_ui::TabName>::from_tab(tab_place, tab_key).map(Handler::TopClosed),"), "{page}");
    assert!(page.contains("const TAKES_TAB: &'static [&'static str] = &[\"TopClosed\", \"BottomClosed\"];"), "{page}");
    let names: String = emit_widget_names(&[("m", &c.page)], &[]).unwrap();
    assert!(names.contains("    pub work: gogo_ui::TabsName<FrameWorkPane>,\n"), "{names}");
    assert!(names.contains("            work: gogo_ui::TabsName::bind(page, &format!(\"{instance}/work\"))?,\n"), "{names}");
    assert_eq!(names.matches("pub enum FrameWorkPane {\n    Files,\n    File(gogo_ui::ItemKey),\n}").count(), 1, "{names}");
    assert!(names.contains("/// The panes of widget `Frame`'s `Dock work`"), "{names}");
}

/// A widget whose whole body is the Dock: `root` is the plain node, and the
/// Dock has its own name beside it. Its enum is the widget's name and the
/// Dock's rule (`Dock panes` gives `Pane`).
#[test]
fn a_dock_is_a_widgets_whole_body() {
    let src: &str = "widget Bench {
    code crate::Bench
    signal count_changed(i32)
    Dock panes width=fill, height=fill, on:close=PaneClosed, on:change=PanePicked {
        template Tab $title=\"\" { Row { Label text=$title
            Button shut text=\"x\", on:activate=PaneClosed } }
        layout Row {
            Pane list title=\"Notes\", width=140 { Button add text=\"add\", on:activate=Add }
            Tabs editors { repeat notes by $item.title { Pane note title=$item.title { Button big text=$item.title, on:activate=NotePressed } } }
        }
    }
}
View v { Bench bench width=fill, height=fill, on:count_changed=Counted }
";
    let c: Compiled = compiled(src);
    let code = WidgetCode { widgets: &c.widgets };
    let names: String = emit_widget_names(&[("m", &c.page)], &[]).unwrap();
    assert!(names.contains("pub struct BenchNames {\n    pub root: NodeId,\n    pub panes: gogo_ui::TabsName<BenchPane>,\n"), "{names}");
    assert!(names.contains("            panes: gogo_ui::TabsName::bind(page, instance)?,\n"), "{names}");
    assert!(names.contains("            panes: self.panes.rebase(from, to),\n"), "{names}");
    assert!(names.contains("pub enum BenchPane {\n    List,\n    Note(gogo_ui::ItemKey),\n}"), "{names}");
    let shape: String = emit_widget_code(&[("m", &c.page)], &code).unwrap();
    // A tab's handler has the pane, one in a pane of a `repeat` the item's
    // key, and one in a pane written out nothing.
    let variants: &str = &shape[shape.find("pub enum BenchHandler {").unwrap()..];
    for variant in ["    PaneClosed(BenchPane),\n", "    PanePicked(BenchPane),\n", "    Add,\n", "    NotePressed(gogo_ui::ItemKey),\n"] {
        assert!(variants[..variants.find('}').unwrap()].contains(variant), "`{}`: {shape}", variant.trim());
    }
    assert!(shape.contains("\"PaneClosed\" => <BenchPane as gogo_ui::TabName>::from_tab(tab_place, tab_key).map(BenchHandler::PaneClosed),"), "{shape}");
    assert!(shape.contains(".or_else(|| rt.tab_of(page, event.node).and_then(|(place, key)| BenchHandler::from_tab_event(page.str(id), &event.kind, place, key)))"), "{shape}");
    let page: String = emit_rust_with(&c.page, "m", &code).unwrap();
    assert!(page.contains("        Counted(i32),\n") && !page.contains("BenchPane"), "what its code hears is no handler of the page: {page}");

    let mut fx = Fx::new(src);
    fx.frame();
    assert_eq!(fx.rect("bench/list").w.0, 140.0);
    let files: NodeId = fx.id("bench/list");
    fx.rt.set_visible(&mut fx.page, files, false);
    assert_eq!(fx.rt.save_layout(&fx.page).parts.keys().collect::<Vec<_>>(), ["bench"], "found by the copy's name, which is its node's");
}

/// A `Tabs` in a widget is typed the same way.
#[test]
fn a_tabs_in_a_widget_has_its_enum() {
    let c: Compiled = compiled("widget Sections {
    signal picked
    Tabs tabs width=fill, height=36, on:change=emit(picked) { layout Row { Tab work { Label text=\"Work\" }
        Tab home selected=true { Label text=\"Home\" } } }
}
View v { Column width=fill { Sections one width=fill, on:picked=SectionPicked
    Sections two width=fill, on:picked=SectionPicked } }
");
    let names: String = emit_widget_names(&[("m", &c.page)], &[]).unwrap();
    assert_eq!(names.matches("pub enum SectionsTab {\n    Work,\n    Home,\n}").count(), 1, "{names}");
    assert!(names.contains("    pub tabs: gogo_ui::TabsName<SectionsTab>,\n"), "{names}");
    let page: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(page.contains("        SectionPicked(super::SectionsTab),\n"), "{page}");
}

/// What a widget keeps around a place the page fills: the Dock is the
/// widget's, what its pane shows is the page's.
#[test]
fn a_pane_of_a_widgets_dock_holds_a_slot() {
    let c: Compiled = compiled("widget Shell {
    Dock work width=fill, height=fill { template Tab $title=\"\" { Label text=$title }
        layout Row { Pane side title=\"Side\", width=100 { Label text=\"side\" }
            Pane main title=\"Main\" { slot body width=fill, height=fill } } }
}
View v { Shell shell width=fill, height=fill { slot body { Button save text=\"Save\", on:activate=Save } } }
");
    let page: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(page.contains("        Save,\n") && page.contains("        pub save: NodeId,\n"), "{page}");
}

/// What is refused, and what to write in its place.
#[test]
fn a_dock_in_a_copy_nothing_can_name_is_refused() {
    let messages = |src: &str| -> Vec<String> { compile(src, &|_| None).diags.into_iter().map(|diag| format!("{}: {}", diag.code, diag.message)).collect() };
    let unnamed: Vec<String> = messages(&format!("{FRAME}View v {{ Frame width=fill, height=fill }}"));
    assert!(matches!(unnamed.as_slice(), [one] if one.starts_with("G7028") && one.contains("has no name")), "{unnamed:#?}");
    let in_row: Vec<String> = messages(&format!("{FRAME}View v {{ Column {{ repeat rows {{ Row {{ Frame frame width=200, height=200 }} }} }} }}"));
    assert!(in_row.iter().any(|one| one.starts_with("G7028") && one.contains("repeat's row")), "{in_row:#?}");
    let strip: &str = "widget Strip { Tabs tabs width=fill, height=36 { layout Row { Tab a { Label text=\"a\" } } } }\n";
    for (line, part) in [("Strip width=fill", "has no name"), ("Column { repeat rows { Strip strip width=200 } }", "repeat's row")] {
        let found: Vec<String> = messages(&format!("{strip}View v {{ {line} }}"));
        assert!(matches!(found.as_slice(), [one] if one.starts_with("G9020") && one.contains(part)), "{found:#?}");
    }
}

/// Two enums that would have one name stop the build with what to rename.
#[test]
fn two_enums_of_one_name_are_refused() {
    let dock = |name: &str| -> String { format!("Dock {name} width=fill, height=100 {{ template Tab {{ Label text=\"x\" }} layout Row {{ Pane in_{name} {{ }} }} }}") };
    let c: Compiled = compiled(&format!("widget Frame {{ Column width=fill {{ {}\n {} }} }}\nView v {{ Frame frame width=fill }}", dock("panes"), dock("pane")));
    let why: String = emit_widget_names(&[("m", &c.page)], &[]).unwrap_err();
    assert!(why.contains("both make the enum `FramePane`"), "{why}");
}

/// A widget with code in a tab of the page hears its own handlers as they
/// are: the tab around it is the page's.
#[test]
fn a_widget_in_a_tab_knows_nothing_of_the_tab() {
    let c: Compiled = compiled("widget Flag {
    code crate::Flag
    Button flip text=\"f\", on:activate=Flip
}
View v { Tabs tabs width=fill, height=36 { layout Row { Tab one { Row { Flag flag } } } } }
");
    let shape: String = emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(shape.contains("pub enum FlagHandler {\n    Flip,\n}"), "{shape}");
}

/// The rows of a `repeat` have their names written, in a widget's copy with
/// no name too; the boxes a Dock makes for itself have none.
#[test]
fn a_dock_writes_no_row_names_of_its_own() {
    let c: Compiled = compiled("widget Dot { Panel dot width=4, height=4 }
widget Dots { Column { repeat dots { Dot one } } }
View v { Column width=fill { Dots
    Dock work width=fill, height=100 { template Tab { Label text=\"x\" } layout Row { Pane a { } Pane b { } } } } }
");
    let names: String = emit_widget_names(&[("m", &c.page)], &[]).unwrap();
    assert!(names.contains("pub struct DotNames {"), "{names}");
    let page: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(!page.contains("One row of `repeat work"), "{page}");
}
