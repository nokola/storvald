//! A page's file that gets other nodes, a picture and a text while its page is
//! open, with the code made with it: two builds of one page, the second as
//! Rinko has it made for the program that runs with the first
//! (`tests/live_page`).

use gogo_ui::runtime::{Item, ItemValue};
use gogo_ui::{ItemKey, Key, Mods, NodeId, NodeName, Rows, WholeSizePx, Widget, WidgetCx, WidgetEvent, WidgetSet};

use rinko_player::FileText;

use super::*;
use crate::Built;

/// The page's code, once for each of the two builds: they differ in the types
/// each build writes.
macro_rules! code_of {
    ($pages:literal) => {
        // Written by the build, so what no test names is no mistake.
        #[allow(dead_code, unused_imports, clippy::all)]
        mod built {
            include!($pages);
        }
        pub(super) use built::live_page::{CardWidgets, Handler, NAMES, PAGE, Widgets};
        pub(super) use built::BUILT;
        use built::{StepperHandler, StepperNames, StepperSignal};

        use super::*;

        /// A widget that keeps a number, and starts at 0 when it is loaded.
        pub struct Stepper {
            pub(super) names: StepperNames,
            pub(super) count: i32,
        }

        impl Stepper {
            fn show(&self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {
                rt.set_text(page, self.names.count, &self.count.to_string());
            }
        }

        impl Widget for Stepper {
            fn new(names: &StepperNames) -> Stepper {
                Stepper { names: *names, count: -1 }
            }

            fn loaded(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {
                self.count = 0;
                self.show(page, rt);
            }

            fn handle(&mut self, cx: &mut WidgetCx<'_, StepperSignal>, _event: WidgetEvent<StepperHandler>) {
                self.count += 1;
                self.show(cx.page, cx.rt);
                cx.emit(StepperSignal::Changed(self.count));
            }
        }

        pub(super) struct GamePage {
            pub(super) widgets: Widgets,
            /// What the page heard, a line each.
            pub(super) heard: Vec<String>,
        }

        impl Page<AppState> for GamePage {
            const PAGE: &'static BuiltPage = &PAGE;
            type Handler = Handler;

            fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
                Some(&mut self.widgets)
            }

            fn loaded(&mut self, host: &mut Host<'_, AppState>) {
                self.heard.push("loaded".to_string());
                host.nav.set_child_page(NAMES.side, SidePage { left: host.app.drops.clone() });
                open_below(host);
                host.ui.set_picture(NAMES.drawn, WholeSizePx::new(2, 3), vec![255; 4 * 6]);
                let cards: Vec<Item> = ["ace", "king"].map(|key| Item::Record(vec![("key".to_string(), ItemValue::Str(key.to_string()))])).to_vec();
                host.ui.set_items(NAMES.card, &cards).expect("two cards");
            }

            fn handle(&mut self, _host: &mut Host<'_, AppState>, event: PageEvent<'_, Handler>) {
                match event.handler {
                    Handler::Stepped(count) => self.heard.push(format!("stepped {count}")),
                    Handler::LivesChanged(ItemKey::Str(card), count) => self.heard.push(format!("{card} {count}")),
                    _ => {}
                }
            }
        }
    };
}

mod first {
    code_of!("../../../tests/live_page/first.rs");

    fn open_below(host: &mut Host<'_, AppState>) {
        host.nav.set_child_page(NAMES.below, SidePage { left: host.app.drops.clone() });
    }
}

mod second {
    code_of!("../../../tests/live_page/second.rs");

    /// The box is gone from the file, and the line from the code.
    fn open_below(_host: &mut Host<'_, AppState>) {}
}

/// A page in a box of another one, which counts how often one like it left.
struct SidePage {
    left: Rc<Cell<u32>>,
}

impl Page<AppState> for SidePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Pressed;

    fn handle(&mut self, _host: &mut Host<'_, AppState>, _event: PageEvent<'_, Pressed>) {}
    fn left(&mut self, _host: &mut Host<'_, AppState>) {
        self.left.set(self.left.get() + 100);
    }
}

/// What Rinko writes for the page's struct: each field as it was, and the
/// widget the file gained as the build makes it.
fn second_page(old: first::GamePage) -> second::GamePage {
    let mut widgets = second::Widgets::new();
    widgets.steps = second_stepper(old.widgets.steps);
    // SAFETY: a list of one struct, written the same way by two builds.
    widgets.card = unsafe { same_bytes::<Rows<first::CardWidgets>, Rows<second::CardWidgets>>(old.widgets.card) };
    second::GamePage { widgets, heard: old.heard }
}

fn second_stepper(old: first::Stepper) -> second::Stepper {
    // SAFETY: as above.
    second::Stepper { names: unsafe { same_bytes(old.names) }, count: old.count }
}

/// A program with the first build in memory that can be written over, as a
/// `static` of the project's can.
fn started_with_first_build() -> (Program<LiveApp>, *mut Built, Rc<Cell<u32>>) {
    let drops: Rc<Cell<u32>> = Rc::default();
    let built: *mut Built = Box::into_raw(Box::new(first::BUILT));
    let page = first::GamePage { widgets: first::Widgets::new(), heard: Vec::new() };
    // SAFETY: the box is there for good.
    let program: Program<AppState> = Program::new(unsafe { &*built }, AppState { presses: 0, drops: drops.clone() }, page).expect("the page can be shown");
    set_functions(Some(AppFunctions::of::<AppState>()));
    let_code_run();
    let mut program: Program<LiveApp> = live_program(program);
    frame(&mut program);
    frame(&mut program);
    (program, built, drops)
}

/// The second build goes in, with its code.
fn put_second_build_in(program: &mut Program<LiveApp>, built: *mut Built) {
    take_change(program, || {
        // SAFETY: the program reads it between two changes alone.
        unsafe { built.write_volatile(second::BUILT) };
        write_code_over::<first::GamePage, second::GamePage>();
        // SAFETY: the type of that name.
        assert!(unsafe { convert(type_name::<first::GamePage>(), second_page) });
        NEW_CODE
    });
    frame(program);
}

fn heard(program: &mut Program<LiveApp>) -> Vec<String> {
    let top: PageId = program.top();
    let page: &mut dyn std::any::Any = program.objects[top.index()].as_mut().expect("the page").page_mut();
    match page.downcast_mut::<first::GamePage>() {
        Some(page) => std::mem::take(&mut page.heard),
        None => std::mem::take(&mut page.downcast_mut::<second::GamePage>().expect("the second build's page").heard),
    }
}

/// The `at`-th card of the page.
fn card(program: &Program<LiveApp>, at: usize) -> NodeId {
    program.ui().runtime.items(&program.ui().page, second::NAMES.card)[at]
}

fn text_of(program: &Program<LiveApp>, node: impl NodeName) -> String {
    program.ui().text_of(node.node()).unwrap_or_default().to_string()
}

/// The file gains boxes above all others and loses one, and the person goes on
/// where they were: what they typed, with the keyboard in the same field, the
/// rows, and each widget with what its code keeps. The page's `loaded` is not
/// called again, and the new widget's is.
#[test]
fn a_page_whose_file_gets_other_boxes_goes_on_as_it_was() {
    let (mut program, built, drops) = started_with_first_build();
    assert_eq!(heard(&mut program), ["loaded"]);
    program.tap(first::NAMES.steps.plus, 1.0);
    program.tap(first::NAMES.steps.plus, 2.0);
    let king: NodeId = card(&program, 1);
    program.tap(first::NAMES.card.at(king).lives.plus, 3.0);
    program.tap(first::NAMES.name_field, 4.0);
    program.key(Key::Char('x'), Mods::NONE);
    frame(&mut program);
    assert_eq!(heard(&mut program), ["stepped 1", "stepped 2", "king 1"]);
    let side: PageId = program.child_at(program.top(), first::NAMES.side.node()).expect("a page in its box");
    let pages: usize = program.live_page_count();

    put_second_build_in(&mut program, built);
    assert_eq!(heard(&mut program), Vec::<String>::new(), "`loaded` ran once");
    program.key(Key::Char('y'), Mods::NONE);
    assert_eq!(text_of(&program, second::NAMES.name_field), "xy");
    assert_eq!(program.ui().runtime.caret, Some((second::NAMES.name_field, 2)));
    let names = second::NAMES;
    assert_eq!([names.steps.count, names.bonus.count, names.card.at(card(&program, 0)).lives.count, names.card.at(card(&program, 1)).lives.count].map(|node| text_of(&program, node)), ["2", "0", "0", "1"]);
    assert_eq!(card(&program, 1), king, "a row keeps its number");
    program.tap(names.steps.plus, 5.0);
    program.tap(names.bonus.plus, 6.0);
    program.tap(names.card.at(king).lives.plus, 7.0);
    assert_eq!(heard(&mut program), ["stepped 3", "stepped 1", "king 2"]);
    assert_eq!([names.steps.count, names.bonus.count, names.card.at(king).lives.count].map(|node| text_of(&program, node)), ["3", "1", "2"]);

    assert_eq!(program.child_at(program.top(), names.side.node()), Some(side));
    assert_eq!((drops.get(), program.live_page_count()), (100, pages - 1), "the page whose box is gone left");
}

/// A picture and a text the pages did not name before show with no new start,
/// and those they did name keep their numbers, which the project's values hold.
#[test]
fn a_new_picture_and_a_new_text_show() {
    let (mut program, built, _) = started_with_first_build();
    let size_of = |program: &Program<LiveApp>, node: NodeId| program.ui().layout().expect("laid out").rect(node);
    let star = program.assets.images.get("res://tests/live_page/star.png").expect("the picture");
    let drawn = program.ui().code_pictures[0].key.expect("the picture code made");

    put_second_build_in(&mut program, built);
    let night = size_of(&program, second::NAMES.night);
    assert_eq!((night.w, night.h), (Epx(10.0), Epx(2.0)));
    assert_eq!(text_of(&program, second::NAMES.title), "Title");
    let images = &program.assets.images;
    let moon = images.get("res://tests/live_page/moon.png").expect("the new picture");
    assert!(images.pending_bytes(moon).is_some_and(|bytes| bytes == include_bytes!("../../../tests/live_page/moon.png")));
    assert_eq!(images.get("res://tests/live_page/star.png"), Some(star));
    assert!(star < moon && moon < drawn, "{star:?} {moon:?} {drawn:?}");
    let sky = size_of(&program, second::NAMES.sky);
    assert_eq!((sky.w, sky.h), (Epx(6.0), Epx(4.0)));
    assert_eq!(program.assets.images.size(program.ui().code_pictures[0].key.expect("shown again")), Some(WholeSizePx::new(2, 3)));
}

/// A picture whose file is another one, for the page that shows it.
#[test]
fn a_picture_drawn_anew_shows() {
    let (mut program, built, _) = started_with_first_build();
    let [(star, _), ..] = first::BUILT.tables.images else { panic!("the page names a picture") };
    let moon: &'static [u8] = include_bytes!("../../../tests/live_page/moon.png");
    let images: &'static [(&str, Option<&[u8]>)] = Box::leak(Box::new([(*star, Some(moon))]));
    let tables: &'static _ = Box::leak(Box::new(gogo_ui::reload::BuildTables { images, ..*first::BUILT.tables }));
    take_change(&mut program, || {
        // SAFETY: the program reads it between two changes alone.
        unsafe { built.write_volatile(Built { tables, ..first::BUILT }) };
        NEW_CODE
    });
    frame(&mut program);
    let sky = program.ui().layout().expect("laid out").rect(first::NAMES.sky);
    assert_eq!((sky.w, sky.h), (Epx(10.0), Epx(2.0)));
}

/// The page changes as its file is typed, before a save. A text that is no page
/// for a moment, or that needs new code too, leaves it as it was. The save's
/// build numbers the new boxes its own way, and its code finds them.
#[test]
fn a_page_changes_as_it_is_typed() {
    const FIRST_TEXT: &str = include_str!("../../../tests/live_page/first/live_page.gogo");
    let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_typed_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let file: std::path::PathBuf = folder.join("live_page.gogo");
    std::fs::write(&file, FIRST_TEXT).expect("the file can be written");
    let (mut program, built, _) = started_with_first_build();
    as_the_projects(&mut program).follow_page_files_in(&folder);
    program.tap(first::NAMES.name_field, 1.0);
    program.key(Key::Char('x'), Mods::NONE);
    let king: NodeId = card(&program, 1);
    let type_in = |program: &mut Program<LiveApp>, text: Option<&str>| {
        program.take_texts(vec![FileText { path: file.display().to_string(), text: text.map(str::to_string) }]);
        frame(program);
    };
    let shown = |program: &Program<LiveApp>, name: &str| program.ui().page.find(name).map(|node| text_of(program, node));

    let field: &str = "        Input name_field";
    let typed: String = FIRST_TEXT.replace(field, &format!("        Label title text=\"New\"/_\n{field}"));
    type_in(&mut program, Some(&typed));
    assert_eq!((shown(&program, "title").as_deref(), shown(&program, "name_field").as_deref()), (Some("New"), Some("x")));
    type_in(&mut program, Some(&typed.replace("text=\"New\"", "text=\"New")));
    assert_eq!(shown(&program, "title").as_deref(), Some("New"), "half a line is no page");
    type_in(&mut program, Some(&typed.replace("text=\"New\"", "text=\"Newer\"")));
    assert_eq!(shown(&program, "title").as_deref(), Some("Newer"));

    std::fs::write(&file, include_str!("../../../tests/live_page/second/live_page.gogo")).expect("the file can be written");
    type_in(&mut program, None);
    assert_eq!(shown(&program, "title").as_deref(), Some("Newer"), "the rest comes with the build");
    put_second_build_in(&mut program, built);
    let names = second::NAMES;
    assert_eq!([names.title.node(), names.name_field.node(), names.bonus.count.node()].map(|node| text_of(&program, node)), ["Title", "x", "0"]);
    assert_eq!(card(&program, 1), king);
    program.key(Key::Char('y'), Mods::NONE);
    assert_eq!(text_of(&program, names.name_field), "xy", "the field still has the keyboard");
    std::fs::remove_dir_all(&folder).expect("the folder is this test's");
}
