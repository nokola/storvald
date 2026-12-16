//! A handler a control's own `on:change=` or `on:edit=` names carries the
//! value the event gives: a Toggle's, a Check's or a toggle Button's new
//! side as a `bool`, a Slider's or a slider behavior's number as an
//! `f32`, on a page and in the body of a widget with code. A Check's and
//! a Toggle's own name, with no `on:change=` and no `on:activate=`, is
//! the handler of its change and carries its side too; with one of the
//! two lines its name is no handler. A Button's and a Slider's own name
//! keeps a variant with no value.

use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code};
use gogo_ui::{Compiled, compile, has_errors};

/// `source` compiled with no `uses` files, checked free of errors.
fn compiled(source: &str) -> Compiled {
    let c: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c
}

/// A page with a control of each kind that changes, each with its own
/// `on:change=`, and named ones with none.
const CONTROLS: &str = "View page {
    Column {
        Toggle dark on:change=DarkChanged
        Check bold text=\"b\", on:change=BoldChanged
        Button pin text=\"p\", toggle=true, on:change=PinChanged
        Slider size min=0, max=10, on:edit=SizeMoved, on:change=SizeMoved
        Input name on:change=NameChanged
        Button close text=\"x\", on:activate=Close
        Slider volume min=0, max=10
        Toggle mute
        Check agree text=\"a\"
        Check terms text=\"t\", on:activate=TermsTapped
    }
}
";

/// Each change handler carries its control's value, made from the event
/// that holds it; a text box's change and a tap carry none, nor does a
/// control's own name. A toggle Button that writes `on:change=` has no
/// handler of its name: its press is heard with `on:activate=`.
///
/// Red when a page's `on:change=` handler is written with no value: code
/// unpacks the event by hand.
#[test]
fn a_controls_change_handler_carries_its_value() {
    let rust: String = emit_rust_with(&compiled(CONTROLS).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["DarkChanged(bool),", "BoldChanged(bool),", "PinChanged(bool),", "SizeMoved(f32),", "NameChanged,", "Close,", "Volume,", "TermsTapped,"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
    assert!(!rust.contains("        Pin,\n"), "a press heard as its new side: {rust}");
    assert!(rust.contains("\"DarkChanged\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VBool(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VBool(v)) => Some(Handler::DarkChanged(*v)),"), "{rust}");
    assert!(rust.contains("\"SizeMoved\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v)) => Some(Handler::SizeMoved(*v)),"), "a drag's samples and its end: {rust}");
    assert!(rust.contains("const TAKES_VALUE: &'static [&'static str] = &[\"DarkChanged\", \"BoldChanged\", \"PinChanged\", \"SizeMoved\", \"mute\", \"agree\"];"), "{rust}");
}

/// A Check's and a Toggle's own name carries its new side, made from its
/// change alone, so a tap calls it once. One with an `on:change=` or an
/// `on:activate=` line of its own gives its name no variant: the page
/// writes no arm for it.
///
/// Red when the name's variant carries no value: it is made from the
/// change and from the press, twice a tap, and `Toggle dark
/// on:change=DarkChanged` adds a `Dark` the page must match and ignore.
#[test]
fn a_checks_and_a_toggles_name_carries_its_side() {
    let rust: String = emit_rust_with(&compiled(CONTROLS).page, "m", &WidgetCode { widgets: &[] }).unwrap();
    for variant in ["Mute(bool),", "Agree(bool),"] {
        assert!(rust.contains(&format!("        {variant}\n")), "`{variant}`: {rust}");
    }
    assert!(rust.contains("\"mute\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VBool(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VBool(v)) => Some(Handler::Mute(*v)),\n                    _ => None,"), "a press makes none: {rust}");
    for name in ["Dark", "Bold", "Terms"] {
        assert!(!rust.contains(&format!("        {name},\n")) && !rust.contains(&format!("        {name}(bool),\n")), "`{name}` has a line of its own: {rust}");
    }
}

/// Inside a widget with code, a Check's `on:change=` and a slider
/// behavior's carry their values to the widget's code too.
#[test]
fn a_change_handler_in_a_widget_with_code_carries_its_value() {
    let c: Compiled = compiled("widget Fader $value=0, $min=0, $max=100 {
    code crate::Fader
    behavior slider by $value in $min..$max
    Layers width=240, height=40, on:edit=Moved, on:change=Moved {
        Check lock text=\"l\", on:change=Locked
        slot track height=8 {
            Rectangle width=fill, height=fill
        }
    }
}
View page {
    Fader fader
}
");
    let rust: String = emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(rust.contains("pub enum FaderHandler {\n    Moved(f32),\n    Locked(bool),\n}"), "{rust}");
}
