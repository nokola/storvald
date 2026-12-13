//! A handler written in a repeat's row carries the row first: a Button's,
//! a Slider's, a choice's and one a widget with no code raises, on a page
//! and in the body of a widget with code (`Handler::CellPicked(row)`).
//! The build writes `from_row_event` and `TAKES_ROW`, and an engine makes
//! the variant at each event with `Runtime::row_of`.

use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code};
use gogo_ui::{Compiled, NodeId, Page, Runtime, compile, has_errors};

/// `source` compiled with no `uses` files, checked free of errors.
fn compiled(source: &str) -> Compiled {
    let c: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c
}

/// The page's code as the build writes it.
fn page_code(c: &Compiled) -> String {
    emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap()
}

/// A page with a Button, a Slider and two widgets with no code in each
/// row (one signal with no value, one with an on/off), and a Button
/// outside the rows.
const ROWS_PAGE: &str = "widget Tag {
    signal tapped
    Button chip text=\"t\", on:activate=emit(tapped)
}
widget Dim {
    signal dimmed(bool)
    Check box on:change=emit(dimmed)
}
View page {
    Column {
        Button close text=\"x\", on:activate=Close
        repeat cells {
            Row cell {
                Button pick text=\"p\", on:activate=CellPicked
                Slider amount min=0, max=10, on:change=AmountMoved
                Tag tag on:tapped=TagTapped
                Dim dim on:dimmed=Dimmed
            }
        }
    }
}
";

/// Each handler written in a row gets the row first; the one outside
/// keeps its shape. `from_name` and `from_event` make none of the row
/// ones, `from_row_event` makes each, with the value its event carries.
#[test]
fn a_handler_written_in_a_row_carries_the_row_first() {
    let rust: String = page_code(&compiled(ROWS_PAGE));
    for variant in ["        Close,\n", "        CellPicked(usize),\n", "        AmountMoved(usize, f32),\n", "        TagTapped(usize),\n", "        Dimmed(usize, bool),\n"] {
        assert!(rust.contains(variant), "`{}`: {rust}", variant.trim());
    }
    let from_name: &str = &rust[rust.find("pub fn from_name").unwrap()..rust.find("pub fn from_event").unwrap()];
    assert!(from_name.contains("\"Close\" => Some(Handler::Close),") && !from_name.contains("CellPicked"), "{from_name}");
    assert!(rust.contains("\"CellPicked\" => Some(Handler::CellPicked(row)),"), "{rust}");
    assert!(rust.contains("\"AmountMoved\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v)) => Some(Handler::AmountMoved(row, *v)),"), "a page's Slider: its number, after the row: {rust}");
    assert!(rust.contains("\"TagTapped\" => Some(Handler::TagTapped(row)),"), "a signal of a widget with no code, wired in a row: {rust}");
    assert!(rust.contains("\"Dimmed\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VBool(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VBool(v)) => Some(Handler::Dimmed(row, *v)),"), "a signal with a value, raised in a row: {rust}");
    assert!(rust.contains("        const TAKES_ROW: &'static [&'static str] = &[\"CellPicked\", \"AmountMoved\", \"TagTapped\", \"Dimmed\"];"), "{rust}");
    assert!(rust.contains("        fn from_row_event(name: &str, kind: &gogo_ui::EventKind, row: usize) -> Option<Handler> {\n            Handler::from_row_event(name, kind, row)\n        }"), "{rust}");
}

/// A page with no handler in a row writes no `from_row_event`.
#[test]
fn a_page_with_no_handler_in_a_row_writes_no_row_code() {
    let rust: String = page_code(&compiled("View page {\n    Column {\n        Button close text=\"x\", on:activate=Close\n        repeat cells {\n            Label text=\"a row\"\n        }\n    }\n}\n"));
    assert!(!rust.contains("from_row_event") && !rust.contains("TAKES_ROW"), "{rust}");
}

/// One name, one variant: a handler written in a row and outside is
/// refused, naming both shapes.
#[test]
fn a_handler_name_in_a_row_and_outside_is_refused() {
    let c: Compiled = compiled("View page {\n    Column {\n        Button close text=\"x\", on:activate=Pick\n        repeat cells {\n            Button pick text=\"p\", on:activate=Pick\n        }\n    }\n}\n");
    let why: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap_err();
    assert!(why.contains("handler `Pick` carries no value in one place and no value with a row in another"), "{why}");
}

/// In the body of a widget with code, a handler written in a row of the
/// widget's own repeat carries the row; the widget's `handler_of` finds it
/// with `Runtime::row_of`.
#[test]
fn a_widget_with_code_hears_its_own_rows_with_the_row() {
    let c: Compiled = compiled("widget Picker {\n    code crate::Picker\n    signal picked(usize)\n    Column {\n        Button more text=\"+\", on:activate=More\n        repeat options {\n            Button option text=\"o\", on:activate=OptionPicked\n        }\n    }\n}\nView page {\n    Picker picker on:picked=Picked\n}\n");
    let rust: String = emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(rust.contains("pub enum PickerHandler {\n    More,\n    OptionPicked(usize),\n}"), "{rust}");
    assert!(rust.contains("\"OptionPicked\" => Some(PickerHandler::OptionPicked(row)),"), "{rust}");
    assert!(rust.contains("Some(gogo_ui::page::Action::Named(id)) => PickerHandler::from_event(page.str(id), &event.kind).or_else(|| rt.row_of(page, event.node).and_then(|row| PickerHandler::from_row_event(page.str(id), &event.kind, row))),"), "{rust}");
}

/// `row_of` names the row a node is in, by the place the rows were made
/// in, for the row's root and for a node inside it; a node outside every
/// row has none.
#[test]
fn row_of_names_the_row_an_event_s_node_is_in() {
    let c: Compiled = compiled(ROWS_PAGE);
    let mut page: Page = c.page;
    let cells: NodeId = page.find("cells").unwrap();
    let mut rt: Runtime = Runtime::new(&page);
    rt.set_count(&mut page, cells, 3);
    let rows: Vec<NodeId> = rt.row_slots(cells).to_vec();
    assert_eq!(rows.len(), 3);
    for (place, row) in rows.iter().enumerate() {
        assert_eq!(rt.row_of(&page, *row), Some(place), "the row's root");
        let inside: NodeId = page.children(*row).next().expect("the row's Button");
        assert_eq!(rt.row_of(&page, inside), Some(place), "a node inside row {place}");
    }
    assert_eq!(rt.row_of(&page, page.find("close").unwrap()), None, "outside every row");
    // Fewer rows, then more: a row keeps its place.
    rt.set_count(&mut page, cells, 1);
    rt.set_count(&mut page, cells, 3);
    assert_eq!(rt.row_slots(cells), &rows[..], "the rows are reused");
    assert_eq!(rt.row_of(&page, rows[2]), Some(2));
}
