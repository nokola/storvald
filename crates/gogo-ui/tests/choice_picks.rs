//! A `choice`'s pick as code reads and writes it: the change carries the
//! picked Radio's place (`Value::VPick`), the build writes an enum per
//! named choice (`<Widget><Choice>` in a widget, the choice's name on a
//! page) with its `PickName` impl, the choice's entry in the names
//! (`gogo_ui::Choice<P, N>`), and the handler the change reaches carries
//! the enum; `Runtime::pick` writes a pick. The written code is compiled
//! and run by the example `examples/widgets` (`ShapePicker`, the counter
//! page's `speed`).

use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code, emit_widget_names};
use gogo_ui::input::{EventKind, Input, Key, Mods, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::reload::{ShapeChange, same_shape};
use gogo_ui::runtime::{FOCUSED, Runtime, SELECTED, resolve};
use gogo_ui::{Choice, Compiled, KeptFrame, NodeId, Page, PickName, Severity, Value, compile, has_errors};
use gogo_ui::PointEpx;

/// `source` compiled with no `uses` files, checked free of errors.
fn compiled(source: &str) -> Compiled {
    let c: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c
}

/// The errors of `source`: (code, message).
fn errors(source: &str) -> Vec<(String, String)> {
    compile(source, &|_| None).diags.into_iter().filter(|d| d.severity == Severity::Error).map(|d| (d.code, d.message)).collect()
}

/// The page's code as the build writes it, or why it cannot.
fn page_code(c: &Compiled) -> Result<String, String> {
    emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets })
}

/// The build-wide names of every widget the page places.
fn widget_names(c: &Compiled) -> Result<String, String> {
    emit_widget_names(&[("m", &c.page)], &[])
}

/// The events of a tap at the middle of `node`.
fn tap(page: &Page, rt: &mut Runtime, input: &mut Input, node: NodeId, t: f64) -> Vec<gogo_ui::Event> {
    let frame: KeptFrame = KeptFrame::fresh(page, resolve(page, rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let r: RectEpx = frame.rects()[node.index()];
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    input.touch(page, rt, frame.frame(), &FixedAdvance, Touch { phase: Phase::Down, at: PointEpx { x, y: y }, t, id: 1, ..Touch::PLAIN });
    input.touch(page, rt, frame.frame(), &FixedAdvance, Touch { phase: Phase::Up, at: PointEpx { x, y: y }, t: t + 0.1, id: 1, ..Touch::PLAIN }).into_iter().collect()
}

/// The `Change` a batch of events holds.
fn change(events: &[gogo_ui::Event]) -> Option<EventKind> {
    events.iter().find(|e| matches!(e.kind, EventKind::Change(_))).map(|e| e.kind)
}

/// A widget with code holding a choice, placed twice on a page with a
/// choice of its own.
const MODES: &str = "widget PaintModeRow {
    code crate::PaintModeRow
    Row {
        choice mode value=rainbow, on:change=Picked {
            Radio color text=\"color\"
            Column { Radio rainbow text=\"rainbow\" }
            Radio smear text=\"smear\"
        }
    }
}
View page {
    Column {
        PaintModeRow paint
        PaintModeRow fill
        choice size value=medium {
            Radio small text=\"S\"
            Radio medium text=\"M\"
            Radio large text=\"L\"
        }
    }
}
";

// ----- what a tap reports -------------------------------------------------

/// Each Radio's place is its order in the file, through the layout between
/// them, and a tap reports it on the picked Radio's own event; a re-tap of
/// the pick reports nothing.
///
/// Needed because the place is what the build's enum reads: a place out of
/// the file's order is another radio's variant.
#[test]
fn a_tap_reports_the_radio_s_place_in_the_file_s_order() {
    let c: Compiled = compiled(MODES);
    let page: &Page = &c.page;
    let places: Vec<(&str, u16)> = ["paint/color", "paint/rainbow", "paint/smear", "fill/smear", "small", "large"].iter().map(|name| (*name, page.nodes[page.find(name).unwrap()].choice_place)).collect();
    assert_eq!(places, [("paint/color", 0), ("paint/rainbow", 1), ("paint/smear", 2), ("fill/smear", 2), ("small", 0), ("large", 2)]);
    let mut rt: Runtime = Runtime::new(page);
    let mut input: Input = Input::new();
    let smear: NodeId = page.find("paint/smear").unwrap();
    let events = tap(page, &mut rt, &mut input, smear, 0.0);
    assert_eq!(change(&events), Some(EventKind::Change(Value::VPick(2))), "{events:?}");
    assert!(events.iter().any(|e| e.node == smear && matches!(e.kind, EventKind::Change(_))), "on the picked radio's event: {events:?}");
    assert_eq!(change(&tap(page, &mut rt, &mut input, smear, 1.0)), None, "a re-tap reports nothing");
}

/// Space on a focused Radio picks it as a tap does: the change carries
/// the Radio's place.
#[test]
fn space_on_a_focused_radio_reports_its_place() {
    let c: Compiled = compiled("View v { Column c halign=left, valign=top { choice size value=small { Radio small text=\"S\", width=80, height=30; Radio large text=\"L\", width=80, height=30 } } }");
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut input: Input = Input::new();
    let large: NodeId = page.find("large").unwrap();
    let mut key = |page: &mut Page, rt: &mut Runtime, k: Key| -> Vec<gogo_ui::Event> {
        let frame: KeptFrame = KeptFrame::fresh(page, resolve(page, rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        input.key(page, rt, frame.frame(), &FixedAdvance, k, Mods::NONE).into_iter().collect()
    };
    for _ in 0..4 {
        if rt.has(large, FOCUSED) {
            break;
        }
        key(&mut page, &mut rt, Key::Tab);
    }
    assert!(rt.has(large, FOCUSED), "Tab reaches the second radio");
    let events = key(&mut page, &mut rt, Key::Char(' '));
    assert_eq!(change(&events), Some(EventKind::Change(Value::VPick(1))), "{events:?}");
    assert!(rt.has(large, SELECTED));
}

/// `value=` in a widget's body names the Radio as the widget's file writes
/// it: each instance starts on its own `rainbow`.
///
/// Needed because inside a widget a Radio's node name is its full name
/// (`paint/rainbow`): the build compared the bare word with it and refused
/// the file (G0069), so no choice in a widget could say where it starts.
#[test]
fn value_in_a_widget_s_body_names_the_radio_as_the_file_writes_it() {
    let c: Compiled = compiled(MODES);
    let rt: Runtime = Runtime::new(&c.page);
    for instance in ["paint", "fill"] {
        let on: Vec<&str> = ["color", "rainbow", "smear"].into_iter().filter(|radio| rt.has(c.page.find(&format!("{instance}/{radio}")).unwrap(), SELECTED)).collect();
        assert_eq!(on, ["rainbow"], "{instance}");
    }
    // One error per instance the body is stamped into, at most.
    let wrong: Vec<(String, String)> = errors(&MODES.replace("value=rainbow", "value=rainbo"));
    assert!(!wrong.is_empty() && wrong.iter().all(|e| *e == ("G0069".to_string(), "`choice value=rainbo`: no Radio of that name in the group".to_string())), "{wrong:?}");
}

/// A choice whose change goes to a handler needs a name, on a page and in
/// a widget with code: the name names the enum its pick comes as. One with
/// no handler, or one that raises a widget's signal, may have none.
#[test]
fn an_unnamed_choice_that_reports_to_a_handler_is_refused() {
    let message: String = "a choice that reports to a handler needs a name: the name names the enum its pick comes as (`choice size on:change=SizePicked { … }` gives `Size`)".to_string();
    assert_eq!(errors("View v { Column { choice on:change=Picked { Radio a text=\"A\"; Radio b text=\"B\" } } }"), [("G0069".to_string(), message.clone())], "on a page");
    assert_eq!(errors("widget W {\n    code crate::W\n    Column { choice on:change=Picked { Radio a text=\"A\"; Radio b text=\"B\" } }\n}\nView v { W w }\n"), [("G0069".to_string(), message)], "in a widget with code");
    compiled("View v { Column { choice { Radio a text=\"A\"; Radio b text=\"B\" } } }");
    compiled("widget W {\n    signal picked\n    Column { choice on:change=emit(picked) { Radio a text=\"A\"; Radio b text=\"B\" } }\n}\nView v { W w on:picked=Picked }\n");
}

/// A named choice whose change raises a signal of a widget with no code
/// passes on what the signal line says: the page's handler carries
/// nothing. The widget's names still hold the choice, for code that
/// writes a pick.
#[test]
fn a_choice_that_raises_a_widget_s_signal_passes_on_the_signal_s_value() {
    let c: Compiled = compiled("widget Modes {\n    signal picked\n    Column { choice mode on:change=emit(picked) { Radio a text=\"A\"; Radio b text=\"B\" } }\n}\nView v { Modes modes on:picked=Picked }\n");
    let page: String = page_code(&c).unwrap();
    assert!(page.contains("    pub enum Handler {\n        Picked,\n    }"), "{page}");
    assert!(widget_names(&c).unwrap().contains("    pub mode: gogo_ui::Choice<ModesMode, 2>,\n"));
}

// ----- what the build writes ------------------------------------------------

/// A choice in a widget's body: one enum for the build, `<Widget><Choice>`,
/// a variant per Radio by place, its `PickName` impl; the widget's names
/// hold the choice's radios; the handler of its code carries the enum,
/// made from the place the change carries.
#[test]
fn a_choice_in_a_widget_gets_its_enum_its_names_and_its_handler() {
    let c: Compiled = compiled(MODES);
    let names: String = widget_names(&c).unwrap();
    assert!(names.contains("#[repr(u16)]\npub enum PaintModeRowMode {\n    Color = 0,\n    Rainbow = 1,\n    Smear = 2,\n}"), "{names}");
    assert!(names.contains("impl gogo_ui::PickName for PaintModeRowMode {\n    fn place(self) -> u16 {\n        self as u16\n    }\n\n    fn from_place(place: u16) -> Option<PaintModeRowMode> {\n        match place {\n            0 => Some(PaintModeRowMode::Color),\n            1 => Some(PaintModeRowMode::Rainbow),\n            2 => Some(PaintModeRowMode::Smear),\n            _ => None,\n        }\n    }\n}"), "{names}");
    assert_eq!(names.matches("pub enum PaintModeRowMode").count(), 1, "two instances, one enum: {names}");
    assert!(names.contains("    pub mode: gogo_ui::Choice<PaintModeRowMode, 3>,\n"), "{names}");
    assert!(names.contains("            mode: gogo_ui::Choice::bind(page, [format!(\"{instance}/color\").as_str(), format!(\"{instance}/rainbow\").as_str(), format!(\"{instance}/smear\").as_str()])?,\n"), "{names}");
    assert!(names.contains("            mode: self.mode.rebase(from, to),\n"), "{names}");
    let code: String = emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(code.contains("pub enum PaintModeRowHandler {\n    Picked(PaintModeRowMode),\n}"), "{code}");
    assert!(code.contains("            \"Picked\" => match kind {\n                gogo_ui::EventKind::Change(gogo_ui::page::Value::VPick(place)) => <PaintModeRowMode as gogo_ui::PickName>::from_place(*place).map(PaintModeRowHandler::Picked),\n                _ => None,\n            },\n"), "{code}");
    let page: String = page_code(&c).unwrap();
    let paint: NodeId = c.page.find("paint/color").unwrap();
    assert!(page.contains(&format!("            mode: gogo_ui::Choice::from_build([{paint:?}, ")), "each instance's own radios: {page}");
}

/// A page's own choice: its enum is the choice's name in the page's
/// module, beside the names; the handler of its name carries it, made from
/// the event's value (`TAKES_VALUE`); `NAMES` holds its radios. The page's
/// data sits in a module of its own, so the enum `Size` stands in for no
/// word the data writes bare (`PropKey::Size`).
#[test]
fn a_page_s_choice_gets_its_enum_its_names_and_its_handler() {
    let c: Compiled = compiled(MODES);
    let page: String = page_code(&c).unwrap();
    assert!(page.contains("    #[repr(u16)]\n    pub enum Size {\n        Small = 0,\n        Medium = 1,\n        Large = 2,\n    }"), "{page}");
    assert!(page.contains("    pub enum Handler {\n        Size(Size),\n"), "{page}");
    assert!(page.contains("                \"size\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VPick(place)) => <Size as gogo_ui::PickName>::from_place(*place).map(Handler::Size),\n"), "{page}");
    assert!(page.contains("        const TAKES_VALUE: &'static [&'static str] = &[\"size\"];"), "{page}");
    assert!(page.contains("        pub size: gogo_ui::Choice<Size, 3>,\n"), "{page}");
    assert!(page.contains("    mod built {\n        use super::gogo_ui;\n        use gogo_ui::page::*;\n        use gogo_ui::page::{Kind::*, "), "{page}");
    assert!(page.contains("    pub use built::PAGE;\n"), "{page}");
    let header: &str = &page[..page.find("mod built").unwrap()];
    assert!(!header.contains("PropKey::*"), "the page's module takes no bare word in: {header}");
}

/// A choice in a repeat's row: the handler carries the row first, then
/// the pick; the row's names hold the choice.
#[test]
fn a_choice_in_a_row_reports_its_row_and_its_pick() {
    let c: Compiled = compiled("View v {\n    Column {\n        repeat rows {\n            Row line {\n                choice level on:change=LevelPicked {\n                    Radio low text=\"low\"\n                    Radio high text=\"high\"\n                }\n            }\n        }\n    }\n}\n");
    let page: String = page_code(&c).unwrap();
    assert!(page.contains("        LevelPicked(usize, Level),\n"), "{page}");
    assert!(page.contains("                \"LevelPicked\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VPick(place)) => <Level as gogo_ui::PickName>::from_place(*place).map(|pick| Handler::LevelPicked(row, pick)),\n"), "{page}");
    assert!(page.contains("        pub level: gogo_ui::Choice<Level, 2>,\n"), "the row's names: {page}");
}

/// The build refuses a choice whose enum would be another type's name,
/// two choices that make one enum, and two radios that spell one variant.
#[test]
fn a_pick_enum_that_clashes_is_refused() {
    let page_err: String = page_code(&compiled("View v { Column { choice handler { Radio a text=\"A\" } } }")).unwrap_err();
    assert!(page_err.contains("its picks would be `Handler`, a name the page's module already gives another type"), "{page_err}");
    let twice: String = page_code(&compiled("View v {\n    Column {\n        choice size { Radio a text=\"A\" }\n        repeat rows { Row r { choice size on:change=Picked { Radio b text=\"B\" } } }\n    }\n}\n")).unwrap_err();
    assert!(twice.contains("two choices on the page make the enum `Size`"), "{twice}");
    let widget_err: String = widget_names(&compiled("widget W {\n    code crate::W\n    Column { choice handler on:change=Picked { Radio a text=\"A\" } }\n}\nView v { W w }\n")).unwrap_err();
    assert!(widget_err.contains("its `choice handler` would make the enum `WHandler`, the name of another type the build writes for the widget"), "{widget_err}");
    // A Radio inside a widget in the choice: its own name is the variant's.
    let variants: String = page_code(&compiled("widget Pair {\n    Row { Radio a text=\"A\" }\n}\nView v { Column { choice size { Radio a text=\"A\"; Pair p } } }\n")).unwrap_err();
    assert!(variants.contains("Radios `a` and `p/a` both become `Size::A`"), "{variants}");
}

// ----- a pick written by code -------------------------------------------------

/// The picks of a two-Radio choice, as a build writes them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Level {
    Low,
    High,
}

impl PickName for Level {
    fn place(self) -> u16 {
        self as u16
    }

    fn from_place(place: u16) -> Option<Level> {
        match place {
            0 => Some(Level::Low),
            1 => Some(Level::High),
            _ => None,
        }
    }
}

/// `Runtime::pick` turns the pick's Radio on and the choice's others off,
/// touching only its own radios: in a repeat's row, that row's. It
/// reports nothing.
///
/// Needed so code writes a pick by the choice's enum, and a row's pick
/// leaves the other rows as they are.
#[test]
fn a_pick_from_code_turns_on_its_radio_and_off_only_its_choice_s_others() {
    let c: Compiled = compiled("View v {\n    Column {\n        repeat rows {\n            Row line {\n                choice level value=low, on:change=LevelPicked {\n                    Radio low text=\"low\"\n                    Radio high text=\"high\"\n                }\n            }\n        }\n    }\n}\n");
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let rows_node: NodeId = page.find("rows").unwrap();
    rt.set_count(&mut page, rows_node, 2);
    let rows: Vec<NodeId> = rt.items(&page, rows_node);
    let template: Choice<Level, 2> = Choice::bind(&page, ["rows/item/low", "rows/item/high"]).expect("the template's radios");
    let template_root: NodeId = page.repeats.iter().find(|r| r.node == rows_node).expect("a repeat").template;
    let (first, second) = (template.rebase(template_root, rows[0]), template.rebase(template_root, rows[1]));
    assert_eq!(first.radios(), &[page.find("rows/0/low").unwrap(), page.find("rows/0/high").unwrap()]);
    assert!(rt.has(first.radio(Level::Low), SELECTED) && rt.has(second.radio(Level::Low), SELECTED), "each row starts on `low`");
    let changes: usize = rt.changes.len();
    rt.pick(second, Level::High);
    assert!(rt.has(second.radio(Level::High), SELECTED) && !rt.has(second.radio(Level::Low), SELECTED), "the row's pick moved");
    assert!(rt.has(first.radio(Level::Low), SELECTED), "the other row is as it was");
    assert_eq!(rt.changes.len(), changes + 2, "two radios flipped: {:?}", rt.changes);
    rt.pick(second, Level::High);
    assert_eq!(rt.changes.len(), changes + 2, "the same pick again flips nothing");
}

/// A repeat whose rows each hold a choice: `low` or `high`.
const LEVEL_ROWS: &str = "View v {\n    Column {\n        repeat rows {\n            Row line {\n                choice level value=low, on:change=LevelPicked {\n                    Radio low text=\"low\"\n                    Radio high text=\"high\"\n                }\n            }\n        }\n    }\n}\n";

/// Each row a repeat makes holds its own copy of a choice the row holds:
/// a tap in one row, or a code write with `set_state`, turns off no other
/// row's radio, and the tap reaches the choice's handler. A row made
/// later holds its own too.
///
/// Needed because a row kept its template's choice: a pick in one row
/// left every other row with nothing picked.
#[test]
fn each_row_s_choice_is_its_own() {
    let c: Compiled = compiled(LEVEL_ROWS);
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut input: Input = Input::new();
    let rows: NodeId = page.find("rows").unwrap();
    rt.set_count(&mut page, rows, 2);
    let id = |page: &Page, name: &str| page.find(name).unwrap_or_else(|| panic!("no {name}"));
    let (low0, low1, high1) = (id(&page, "rows/0/low"), id(&page, "rows/1/low"), id(&page, "rows/1/high"));
    let events = tap(&page, &mut rt, &mut input, high1, 0.0);
    assert!(rt.has(high1, SELECTED) && !rt.has(low1, SELECTED), "row 1 moved to high");
    assert!(rt.has(low0, SELECTED), "row 0 keeps its low");
    let action = events.iter().find(|e| matches!(e.kind, EventKind::Change(_))).and_then(|e| e.action);
    assert!(matches!(action, Some(gogo_ui::page::Action::Named(name)) if page.str(name) == "LevelPicked"), "{events:?}");
    rt.set_state(low1, SELECTED, true);
    assert!(rt.has(low0, SELECTED) && !rt.has(high1, SELECTED), "a code write in row 1 leaves row 0");
    rt.set_count(&mut page, rows, 3);
    let (high0, high2) = (id(&page, "rows/0/high"), id(&page, "rows/2/high"));
    tap(&page, &mut rt, &mut input, high2, 1.0);
    assert!(rt.has(high2, SELECTED) && rt.has(low0, SELECTED) && rt.has(low1, SELECTED) && !rt.has(high0, SELECTED), "a row made later holds its own");

    // A hot reload makes the rows again, each with its choice: it goes
    // through, the picks stay, and a row's pick still leaves the others.
    gogo_ui::reload::swap(&mut page, &mut rt, compiled(LEVEL_ROWS).page).expect("the same file reloads, rows and all");
    assert!(rt.has(high2, SELECTED) && rt.has(low0, SELECTED), "the picks carry over");
    tap(&page, &mut rt, &mut input, high0, 2.0);
    assert!(rt.has(high0, SELECTED) && rt.has(high2, SELECTED) && rt.has(low1, SELECTED), "after the reload too");
}

/// A choice around a repeat keeps every row's radios in one group: a tap
/// in one row turns off the radio picked in another.
#[test]
fn a_choice_around_a_repeat_is_one_group_across_its_rows() {
    let c: Compiled = compiled("View v {\n    Column {\n        choice size {\n            Column {\n                repeat options {\n                    Radio opt text=\"o\"\n                }\n            }\n        }\n    }\n}\n");
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut input: Input = Input::new();
    let options: NodeId = page.find("options").unwrap();
    rt.set_count(&mut page, options, 3);
    let (opt0, opt2) = (page.find("options/0/opt").unwrap(), page.find("options/2/opt").unwrap());
    tap(&page, &mut rt, &mut input, opt0, 0.0);
    tap(&page, &mut rt, &mut input, opt2, 1.0);
    assert!(rt.has(opt2, SELECTED) && !rt.has(opt0, SELECTED), "one group across the rows");
}

// ----- hot reload -----------------------------------------------------------

/// A hot reload refuses an edit that moves a Radio into another choice or
/// renames its choice, even when the node list stays the same; the same
/// file reloads.
///
/// Needed because the program's code reads a pick as the enum it was
/// built with: after such an edit a tap would come as another radio's
/// variant.
#[test]
fn a_reload_refuses_a_radio_moved_into_another_choice() {
    let built: Page = compiled("View v { Column { choice first { Radio a text=\"A\"; Radio b text=\"B\" }; choice second { Radio c text=\"C\" } } }").page;
    same_shape(&built, &compiled("View v { Column { choice first { Radio a text=\"A\"; Radio b text=\"B\" }; choice second { Radio c text=\"C\" } } }").page).expect("the same file");
    let moved: Page = compiled("View v { Column { choice first { Radio a text=\"A\" }; choice second { Radio b text=\"B\"; Radio c text=\"C\" } } }").page;
    let err: ShapeChange = same_shape(&built, &moved).unwrap_err();
    assert_eq!(err, ShapeChange::Choice { radio: "b".to_string() });
    assert!(err.to_string().contains("Radio `b` moved to another choice or place, or its choice was renamed"), "{err}");
    let renamed: Page = compiled("View v { Column { choice primary { Radio a text=\"A\"; Radio b text=\"B\" }; choice second { Radio c text=\"C\" } } }").page;
    assert_eq!(same_shape(&built, &renamed).unwrap_err(), ShapeChange::Choice { radio: "a".to_string() });
}
