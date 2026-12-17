//! What the build makes of widgets (`gogo_ui::widget`): a widget's `code`
//! and `signal` lines, the wiring the line that places a widget writes
//! (`on:<signal>=`), and the mistakes it refuses. A widget with no code is
//! wired while the page is built; for a widget with code the build writes
//! its enums, its `WidgetShape` and the page's `Widgets` with the routing.
//! The written code itself is compiled and run by the example
//! `examples/widgets`.

use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code, handler_names};
use gogo_ui::page::{Action, HandlerValue};
use gogo_ui::input::{Event, EventKind};
use gogo_ui::page::{Kind, Value};
use gogo_ui::{Compiled, Diagnostic, Page, Severity, compile, has_errors};

/// `source` compiled with no `uses` files, checked free of errors.
fn compiled(source: &str) -> Compiled {
    let c: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c
}

/// The errors of `source`, compiled with `files` as its `uses` files.
fn errors_with(source: &str, files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let loader = |rel: &str| files.iter().find(|(name, _)| *name == rel).map(|(_, text)| text.to_string());
    gogo_ui::compile_with(source, &loader, gogo_ui::CompileOptions::default()).diags.into_iter().filter(|d| d.severity == Severity::Error).collect()
}

/// The one error of `source`: (code, line, message).
fn one_error(source: &str) -> (String, u32, String) {
    let errors: Vec<Diagnostic> = errors_with(source, &[]);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    (errors[0].code.clone(), errors[0].line, errors[0].message.clone())
}

/// The handlers on the node `name`, as `event=Name` or
/// `event=emit(signal)`, with the value the variant carries when it
/// carries one.
fn handlers_on(page: &Page, name: &str) -> Vec<String> {
    let node = &page.nodes[page.find(name).unwrap_or_else(|| panic!("no node `{name}`")).index()];
    page.handlers[node.handlers.0 as usize..(node.handlers.0 + node.handlers.1) as usize]
        .iter()
        .map(|h| {
            let action: String = match h.action {
                Action::Named(id) => page.str(id).to_string(),
                Action::Emit(id) => format!("emit({})", page.str(id)),
                other => format!("{other:?}"),
            };
            let value: String = if h.value == HandlerValue::NoValue { String::new() } else { format!(" {:?}", h.value) };
            format!("{}={action}{value}", page.str(h.event))
        })
        .collect()
}

/// The page's code as the build writes it.
fn page_code(c: &Compiled) -> String {
    emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap()
}

/// The code of every widget with code, as the build writes it.
fn widget_code(c: &Compiled) -> String {
    emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap()
}

// ----- a widget's lines -----------------------------------------------------

/// A widget's lines as a build reads them: the struct its `code` line
/// names, and its signals with the types of their values.
#[test]
fn a_compile_hands_out_each_widget_s_code_and_signals() {
    let c = compiled("widget Stepper {
    code crate::ui::Stepper
    signal changed, value_changed(f64), picked(crate::model::Pick)
    Button plus text=\"+\", on:activate=StepUp
}
widget Labeled {
    signal tapped
    Button face text=\"t\", on:activate=emit(tapped)
}
View page {
    Column {
        Stepper count
        Labeled plain
    }
}
");
    let names: Vec<&str> = c.widgets.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["Labeled", "Stepper"], "every widget the file declares, by name");
    assert_eq!(c.widgets[0].code, None, "a widget with no `code` line has none");
    assert_eq!(c.widgets[1].code.as_deref(), Some("crate::ui::Stepper"));
    let signals: Vec<(&str, Option<&str>)> = c.widgets[1].signals.iter().map(|s| (s.name.as_str(), s.ty.as_deref())).collect();
    assert_eq!(signals, [("changed", None), ("value_changed", Some("f64")), ("picked", Some("crate::model::Pick"))]);
}

/// Each widget says the kind of box its body is and the control it must be
/// the body of, through a body that is another widget.
///
/// Red when a widget made to be a List's row through another widget is
/// not told apart, a `for=` widget's control is not told, or a widget
/// whose body is a `for=` widget does not say that widget's control.
#[test]
fn a_widget_says_the_kind_of_its_body() {
    let c: Compiled = compiled("widget FileRow {
    ListItem height=24 { Label text=\"a\" }
}
widget NamedRow {
    FileRow inner
}
widget Dot for=Radio {
    Panel plate width=10, height=10
}
widget Card {
    Panel plate width=10, height=10
}
widget BigDot {
    Dot inner
}
View page { Label text=\"x\" }
");
    let roots: Vec<(&str, Option<Kind>, Option<Kind>)> = c.widgets.iter().map(|w| (w.name.as_str(), w.root, w.host)).collect();
    assert_eq!(
        roots,
        [
            ("BigDot", Some(Kind::Panel), Some(Kind::Radio)),
            ("Card", Some(Kind::Panel), None),
            ("Dot", Some(Kind::Panel), Some(Kind::Radio)),
            ("FileRow", Some(Kind::ListItem), None),
            ("NamedRow", Some(Kind::ListItem), None)
        ]
    );
}

#[test]
fn a_signal_line_s_mistakes_are_refused_at_their_line() {
    let widget = |lines: &str| format!("widget Stepper {{\n    code crate::Stepper\n{lines}    Panel box width=10, height=10\n}}\nView page {{ Stepper s }}\n");
    for (lines, code, message) in [
        ("    signal changed, changed\n", "G0077", "`signal changed` is listed twice — each signal is named once"),
        ("    signal activate\n", "G0077", "`signal activate`: `activate` is an event word, so `on:activate` on a placement could not say which it means — name what happened in the widget's words: `undo_pressed`, `value_changed`"),
        ("    signal picked(Pick)\n", "G5012", "`signal picked(Pick)`: a type that is not Rust's own is written by its full path, as the `code` line names the struct — `picked(crate::model::Pick)`"),
        ("    signal moved(f64, f32)\n", "G5012", "`signal moved(…)` names one type — `moved(f64)`, or `moved(crate::model::Pick)`"),
    ] {
        assert_eq!(one_error(&widget(lines)), (code.to_string(), 3, message.to_string()), "{lines}");
    }
    assert!(has_errors(&compile(&widget("    signal\n"), &|_| None).diags), "`signal` with no name");
    // Rust's own types need no path.
    compiled(&widget("    signal a(f64), b(f32), c(bool), d(u32), e(String)\n"));
}

/// A widget with no code raises a signal from an event only with a value
/// the event carries, a number or an on/off (G5007); a signal of another
/// type passes on a signal of code inside it, and the page's handler
/// carries the code's value.
#[test]
fn a_widget_with_no_code_raises_only_a_value_an_event_carries() {
    let (code, line, message) = one_error("widget Swatch {\n    signal picked(crate::model::Pick)\n    Check pick on:change=emit(picked)\n}\nView page { Swatch s }\n");
    assert_eq!((code.as_str(), line), ("G5007", 3));
    assert!(message.starts_with("`on:change=emit(picked)`: `picked` carries `crate::model::Pick`, and `change` on a Check carries an on/off (`bool`)"), "{message}");
    let c = compiled("widget Chooser {\n    code crate::Chooser\n    signal chose(crate::model::Pick)\n    Button pick text=\"p\", on:activate=Pick\n}\nwidget Swatch {\n    signal picked(crate::model::Pick)\n    Row {\n        Chooser chooser on:chose=emit(picked)\n    }\n}\nView page { Swatch s on:picked=Picked }\n");
    assert_eq!(handlers_on(&c.page, "s/chooser"), ["activate=Pick", "chose=Picked OfSignal"], "the root is the Chooser's button: its own line, then the wiring");
    let rust: String = page_code(&c);
    assert!(rust.contains("    pub enum Handler {\n        Picked(crate::model::Pick),\n    }"), "{rust}");
    assert!(rust.contains("super::ChooserSignal::Chose(value) => heard(Handler::Picked(value)),"), "{rust}");
}

#[test]
fn a_code_line_s_mistakes_are_refused_at_their_line() {
    let widget = |lines: &str| format!("widget Lamp {{\n{lines}    Panel face width=10, height=10\n}}\nView page {{ Lamp l }}\n");
    for (lines, line, message) in [
        ("    code Lamp\n", 2, "`code Lamp`: the struct is named by its full path, as the crate reaches it — `code crate::ui::code::Lamp`"),
        ("    code crate::Lamp\n    code crate::Other\n", 3, "one `code` line per widget — a widget has one struct"),
        ("    code crate::Lamp width=10\n", 2, "`code crate::Lamp` takes the path alone"),
    ] {
        assert_eq!(one_error(&widget(lines)), ("G5011".to_string(), line, message.to_string()), "{lines}");
    }
    assert!(has_errors(&compile(&widget("    code\n"), &|_| None).diags), "`code` with no path");
}

/// `control`, the `signals` word and `report` are no words of the
/// language: a widget says what it does by its own lines.
#[test]
fn control_signals_and_report_are_refused() {
    let (code, line, message) = one_error("control Knob {\n    keys enter\n    Panel face width=10, height=10\n}\nView page { Knob k }\n");
    assert_eq!((code.as_str(), line), ("G5006", 1));
    assert_eq!(message, "`control` is gone — write `widget Knob`; a widget takes input by its own lines (`behavior`, `state`, `state_builtin`, `keys`)");
    let (code, line, _) = one_error("widget Stepper {\n    signal changed\n    Button plus signals, text=\"+\", on:activate=emit(changed)\n}\nView page { Stepper s }\n");
    assert_eq!((code.as_str(), line), ("G5010", 3));
    assert!(has_errors(&compile("widget Stepper {\n    report changed\n    Panel box width=10, height=10\n}\nView page { Stepper s }\n", &|_| None).diags), "`report`");
}

/// A widget that declares `$value` holds a live value, with no input line
/// and no code: the page's code sets it, and its `automatic=` slots and
/// the properties that read it follow. A widget with neither a value nor
/// states drives no `automatic=` slot (G5107).
#[test]
fn a_widget_that_declares_value_holds_a_live_value() {
    let gauge: &str = "widget Gauge $value=0, $min=0, $max=1 {
    Layers width=100, height=8 {
        slot fill automatic=length by $value in $min..$max { Rectangle width=fill, height=fill }
        Label shown text=$value
    }
}
";
    let c = compiled(&format!("{gauge}View page {{ Gauge battery }}\n"));
    let shown = c.page.find("battery/shown").unwrap();
    assert_eq!(c.page.value_follows.iter().filter(|f| f.node == shown).count(), 1, "the label follows the value");
    let mut page: Page = c.page;
    let root = page.find("battery").unwrap();
    let mut rt = gogo_ui::Runtime::new(&page);
    rt.set_value(&mut page, root, 1.0);
    let text = match gogo_ui::resolve(&page, &rt).prop(&page, shown, gogo_ui::PropKey::Text) {
        Some(gogo_ui::Value::VText { text, .. }) => page.str(text).to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(text, "1", "set by the page's code, shown by the widget");
    let no_value: String = gauge.replace("$value=0, $min=0, $max=1", "$n=0, $min=0, $max=1").replace("by $value", "by $n").replace("Label shown text=$value", "Label shown text=$n");
    let (code, line, message) = one_error(&format!("{no_value}View page {{ Gauge battery }}\n"));
    assert_eq!((code.as_str(), line), ("G5107", 3));
    assert!(message.starts_with("`automatic=` is automatic geometry — it needs the widget's value or its states to drive it"), "{message}");
}

// ----- a widget with no code: wired while the page is built --------------

/// A Stepper with no code whose two buttons raise `changed` (7 lines).
const STEPPER: &str = "widget Stepper {
    signal changed
    Row {
        Button minus text=\"-\", on:activate=emit(changed)
        Button plus text=\"+\", on:activate=emit(changed)
    }
}
";

/// With no code, `emit(<signal>)` becomes what the line that places the
/// widget wires: each instance's buttons carry their own page's handler,
/// and nothing routes while the page runs. An unwired signal goes nowhere.
#[test]
fn emit_in_a_widget_with_no_code_becomes_the_handler_its_placement_names() {
    let c = compiled(&format!("{STEPPER}View page {{\n    Column {{\n        Stepper count on:changed=CountChanged\n        Stepper size on:changed=SizeChanged\n        Stepper idle\n    }}\n}}\n"));
    assert_eq!(handlers_on(&c.page, "count/minus"), ["activate=CountChanged"]);
    assert_eq!(handlers_on(&c.page, "count/plus"), ["activate=CountChanged"]);
    assert_eq!(handlers_on(&c.page, "size/plus"), ["activate=SizeChanged"]);
    assert_eq!(handlers_on(&c.page, "idle/plus"), [""; 0], "an unwired signal goes nowhere");
    assert_eq!(handlers_on(&c.page, "count"), [""; 0], "the instance's root keeps no wiring");
    let mut names: Vec<String> = handler_names(&c.page);
    names.sort();
    assert_eq!(names, ["CountChanged", "SizeChanged"], "an instance's name is no handler");
    let rust: String = page_code(&c);
    assert!(rust.contains("    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    pub enum Handler {\n        CountChanged,\n        SizeChanged,\n    }"), "{rust}");
    assert!(!rust.contains("pub struct Widgets") && !rust.contains("HAS_WIDGET_CODE"), "nothing routes: {rust}");
}

/// A Fader with no code whose behavior's events raise its signals, the
/// value with the event's number.
const FADER: &str = "widget Fader $value=0, $min=0, $max=100 {
    behavior slider by $value in $min..$max
    signal value_changed(f64), drag_started, drag_ended
    Layers on:change=emit(value_changed), on:press=emit(drag_started), on:release=emit(drag_ended) {
        slot track width=fill, height=24 {
            slot thumb automatic=position by $value in $min..$max { Circle 12x12 }
        }
    }
}
";

/// The handler a signal with a value is wired to carries the event's
/// value: `Handler::OpacityChanged(f64)`, made from the slider's change.
#[test]
fn a_signal_with_a_value_carries_the_event_s_value_to_the_page_s_handler() {
    let c = compiled(&format!("{FADER}View page {{\n    Column {{\n        Fader opacity on:value_changed=OpacityChanged, on:drag_started=OpacityGrabbed\n    }}\n}}\n"));
    assert_eq!(handlers_on(&c.page, "opacity"), ["change=OpacityChanged ValueF64", "press=OpacityGrabbed"], "`drag_ended` is not wired: the release goes nowhere");
    let rust: String = page_code(&c);
    assert!(rust.contains("    #[derive(Clone, Debug, PartialEq)]\n    pub enum Handler {\n        OpacityChanged(f64),\n        OpacityGrabbed,\n    }"), "{rust}");
    assert!(rust.contains("\"OpacityChanged\" => match kind {\n                    gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v)) => Some(Handler::OpacityChanged(*v as f64)),"), "{rust}");
    assert!(rust.contains("        const TAKES_VALUE: &'static [&'static str] = &[\"OpacityChanged\"];"), "{rust}");
    assert!(rust.contains("\"OpacityGrabbed\" => Some(Handler::OpacityGrabbed),"), "a variant with no value is made from its name alone: {rust}");
}

/// A signal passes out through widgets with no code: `emit(<outer>)` on
/// the placement inside a widget raises that widget's signal, and the
/// page's line names the handler.
#[test]
fn a_signal_passes_out_through_widgets_with_no_code() {
    let c = compiled(&format!("{STEPPER}widget Labeled $label=\"\" {{\n    signal stepped\n    Row {{\n        Label text=$label\n        Stepper inner on:changed=emit(stepped)\n    }}\n}}\nView page {{\n    Column {{\n        Labeled zoom label=\"Zoom\", on:stepped=ZoomStepped\n        Labeled quiet label=\"Quiet\"\n    }}\n}}\n"));
    assert_eq!(handlers_on(&c.page, "zoom/inner/plus"), ["activate=ZoomStepped"]);
    assert_eq!(handlers_on(&c.page, "quiet/inner/plus"), [""; 0], "the outer placement wires nothing");
    // A value passes out with its type, or is dropped by a signal with none.
    let level = |outer: &str| format!("{FADER}widget Strip {{\n    signal {outer}\n    Row {{\n        Fader fader on:value_changed=emit(level)\n    }}\n}}\nView page {{ Strip strip on:level=LevelChanged }}\n");
    assert_eq!(handlers_on(&compiled(&level("level(f64)")).page, "strip/fader"), ["change=LevelChanged ValueF64"]);
    assert_eq!(handlers_on(&compiled(&level("level")).page, "strip/fader"), ["change=LevelChanged"]);
}

/// A widget with no code names no handler of the page (G5008): the line
/// that places it does. Each word is refused once, at its own line.
#[test]
fn a_widget_with_no_code_names_no_handler() {
    let (code, line, message) = one_error("widget Prompt {\n    signal kept\n    Button keep text=\"Keep\", on:activate=Keep\n}\nView page { Prompt ask }\n");
    assert_eq!((code.as_str(), line), ("G5008", 3));
    assert_eq!(message, "`on:activate=Keep` in widget `Prompt`, which has no `code` line: a widget's file names no handler of the page — raise one of its signals: `on:activate=emit(kept)`; the line that places the widget names the page's handler (`on:<signal>=Keep`)");
    // A placement inside it: refused once, though two buttons raise the signal.
    let (code, line, message) = one_error(&format!("{STEPPER}widget Labeled {{\n    signal stepped\n    Row {{\n        Stepper inner on:changed=InnerChanged\n    }}\n}}\nView page {{ Labeled zoom }}\n"));
    assert_eq!((code.as_str(), line), ("G5008", 11));
    assert_eq!(message, "`on:changed=InnerChanged` in widget `Labeled`, which has no `code` line: a widget's file names no handler of the page — raise one of its signals (`on:changed=emit(<signal>)`); the line that places `Labeled` names the page's handler");
}

/// `emit(<signal>)` names a signal of its widget (G5007), carrying the
/// value the event gives; a signal passed on keeps its value's type.
#[test]
fn emit_s_mistakes_are_refused_at_their_line() {
    let (code, line, message) = one_error("widget Prompt {\n    signal kept\n    Button keep text=\"Keep\", on:activate=emit(kep)\n}\nView page { Prompt ask }\n");
    assert_eq!((code.as_str(), line), ("G5007", 3));
    assert_eq!(message, "`emit(kep)`: widget `Prompt` has no signal `kep` — its signals: `kept`; a widget raises the signals its `signal` line declares");
    let (code, line, message) = one_error("widget Prompt {\n    signal kept(f64)\n    Button keep text=\"Keep\", on:activate=emit(kept)\n}\nView page { Prompt ask }\n");
    assert_eq!((code.as_str(), line), ("G5007", 3));
    assert!(message.starts_with("`on:activate=emit(kept)`: `kept` carries `f64`, and `activate` on a Button carries no value"), "{message}");
    // Passed on: the outer signal names one of the widget around it.
    let pass = |outer: &str, word: &str| format!("{STEPPER}widget Labeled {{\n    signal {outer}\n    Row {{\n        Stepper inner on:changed={word}\n    }}\n}}\nView page {{ Labeled zoom }}\n");
    let (code, line, message) = one_error(&pass("stepped", "emit(steped)"));
    assert_eq!((code.as_str(), line), ("G5007", 11));
    assert_eq!(message, "`emit(steped)`: widget `Labeled` has no signal `steped` — its signals: `stepped`; a widget raises the signals its `signal` line declares");
    let (code, line, message) = one_error(&pass("stepped(f64)", "emit(stepped)"));
    assert_eq!((code.as_str(), line), ("G5007", 11));
    assert_eq!(message, "`on:changed=emit(stepped)`: `stepped` carries `f64`, and `changed` carries no value — a signal passed on keeps its value's type");
}

/// A placement's `on:` words wire the widget's signals; any other word
/// would never run (G5005). A hook plays an anim of the placing file.
#[test]
fn a_placement_wires_its_widget_s_signals_alone() {
    let page = |words: &str| format!("{STEPPER}View page {{\n    Stepper count {words}\n}}\nanim pop {{ count.opacity from=0, to=1, duration=0.1 }}\n");
    let (code, line, message) = one_error(&page("on:activate=Tapped"));
    assert_eq!((code.as_str(), line), ("G5005", 9));
    assert_eq!(message, "`on:activate` on `count`: widget `Stepper` has no signal `activate` — its signals: `changed`; `activate` is an event of a node inside it; the widget's file raises a signal from it (`on:activate=emit(<signal>)` there), and this line wires that signal");
    let (_, _, message) = one_error(&page("on:chnged=Tapped"));
    assert!(message.ends_with("its signals: `changed`; did you mean `on:changed`?"), "{message}");
    compiled(&page("on:changed=Changed, on:show=play(pop)"));
}

/// A button inside a widget with no `on:` line sends nothing: a warning
/// (G5009), since a tap on it would be lost. A page's own named button
/// still reports under its name.
#[test]
fn a_button_that_sends_nothing_is_a_warning() {
    let c = compile("widget Prompt {\n    signal kept\n    Row {\n        Button keep text=\"Keep\", on:activate=emit(kept)\n        Button drop text=\"Drop\"\n    }\n}\nView page {\n    Column {\n        Prompt ask on:kept=Kept\n        Button save text=\"Save\"\n    }\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let warnings: Vec<(&str, u32, &str)> = c.diags.iter().filter(|d| d.severity == Severity::Warning).map(|d| (d.code.as_str(), d.line, d.message.as_str())).collect();
    assert_eq!(warnings, [("G5009", 5, "`Button drop` in widget `Prompt` sends nothing: it has no `on:` line — raise a signal of the widget (`on:activate=emit(<signal>)`), or in a widget with code name its handler (`on:activate=<Name>`)")]);
    let mut names: Vec<String> = handler_names(&c.page);
    names.sort();
    assert_eq!(names, ["Kept", "save"]);
}

/// `emit` on a page is refused at its own line (G5014): on a node, on a
/// placement's wiring and on a `choice`. It raises a signal of the
/// widget a node is in, and a page has none, so it would be a second
/// spelling of the handler's name; the name itself builds.
#[test]
fn emit_on_a_page_is_refused() {
    let source = "widget EditBar {\n    signal saved\n    Button save text=\"Save\", on:activate=emit(saved)\n}\nView page {\n    Column {\n        Button ok text=\"OK\", on:activate=emit(Confirmed)\n        EditBar tools on:saved=emit(Saved)\n        choice mode on:change=emit(ModePicked) {\n            Radio a text=\"A\"\n            Radio b text=\"B\"\n        }\n    }\n}\n";
    let mut errors: Vec<(String, u32, String)> = errors_with(source, &[]).into_iter().map(|d| (d.code, d.line, d.message)).collect();
    errors.sort_by_key(|e| e.1);
    let refused = |line: u32, word: &str, name: &str| ("G5014".to_string(), line, format!("`on:{word}=emit({name})` on a page: `emit` raises a signal of the widget a node is in, and a page has none — write the handler's name: `on:{word}={name}`"));
    assert_eq!(errors, [refused(7, "activate", "Confirmed"), refused(8, "saved", "Saved"), refused(9, "change", "ModePicked")]);
    let fixed: Compiled = compiled(&source.replace("emit(Confirmed)", "Confirmed").replace("emit(Saved)", "Saved").replace("emit(ModePicked)", "ModePicked"));
    let mut names: Vec<String> = handler_names(&fixed.page);
    names.sort();
    assert_eq!(names, ["Confirmed", "ModePicked", "Saved"], "the Radios of a choice are named for its picks: no handler of their own");
}

/// An event made in code (`Event::on`) carries the action the input
/// would give it: a page node's own line, a choice's line on its Radio's
/// change, the page's handler on a node inside a widget with no code
/// (its placement's wiring), and a handler of a widget's code.
///
/// Needed because a widget's routing reads the action off the event: a
/// test or a host that made an event with no action lost the widget's
/// signals.
#[test]
fn an_event_made_in_code_carries_the_action_the_input_gives() {
    let c: Compiled = compiled(&format!("{CODE_STEPPER}widget EditBar {{\n    signal saved\n    Button save text=\"Save\", on:activate=emit(saved)\n}}\nView page {{\n    Column {{\n        Button ok text=\"OK\", on:activate=Confirmed\n        Button plain text=\"P\"\n        EditBar tools on:saved=Saved\n        Stepper count on:changed=CountChanged\n        choice mode on:change=ModePicked {{\n            Radio a text=\"A\"\n            Radio b text=\"B\"\n        }}\n    }}\n}}\n"));
    let page: &Page = &c.page;
    let action = |name: &str, kind: EventKind| -> Option<String> {
        Event::on(page, page.find(name).unwrap_or_else(|| panic!("no node `{name}`")), kind).action.map(|a| match a {
            Action::Named(id) => page.str(id).to_string(),
            Action::Emit(id) => format!("emit({})", page.str(id)),
            other => format!("{other:?}"),
        })
    };
    assert_eq!(action("ok", EventKind::Activate).as_deref(), Some("Confirmed"));
    assert_eq!(action("ok", EventKind::Press), None, "the node writes no `on:press`");
    assert_eq!(action("plain", EventKind::Activate), None, "a named node with no line: its name is the handler");
    assert_eq!(action("tools", EventKind::Activate).as_deref(), Some("Saved"), "the page's handler, put on the button (the body's root) by the placement");
    assert_eq!(action("count/plus", EventKind::Activate).as_deref(), Some("StepUp"), "a handler of the widget's code");
    let b: gogo_ui::NodeId = page.find("b").unwrap();
    assert_eq!(action("b", EventKind::Change(Value::VIdent(page.nodes[b.index()].name))).as_deref(), Some("ModePicked"), "a Radio's change: its choice's line");
}

/// A `choice` inside a widget is heard through its own `on:change=`
/// line, as a node there is: in a widget with no code it raises a signal
/// (`emit`) its placement wires to the page's handler; in a widget with
/// code it names a handler of that code, and the page gets none; with no
/// line the pick goes nowhere and the build warns (G5009).
///
/// Needed because a choice has no node of its own: its line was read as
/// a page's, so a choice inside a widget named a page handler after the
/// choice, and one in a widget with code never reached its code.
#[test]
fn a_choice_inside_a_widget_is_heard_through_its_own_line() {
    let modes = |lines: &str, choice_line: &str| format!("widget Modes {{\n{lines}    Column {{\n        choice mode{choice_line} {{\n            Radio a text=\"A\"\n            Radio b text=\"B\"\n        }}\n    }}\n}}\nView page {{ Modes modes on:mode_picked=ModePicked }}\n");
    let plain: Compiled = compiled(&modes("    signal mode_picked\n", " on:change=emit(mode_picked)"));
    assert_eq!(handler_names(&plain.page), ["ModePicked"]);

    let coded: Compiled = compiled(&modes("    code crate::Modes\n    signal mode_picked\n", " on:change=Pick"));
    let code: String = widget_code(&coded);
    let at: usize = code.find("pub enum ModesHandler").unwrap_or_else(|| panic!("{code}"));
    let body: &str = &code[at..at + code[at..].find('}').unwrap()];
    assert!(body.contains("Pick"), "the pick is a handler of the widget's code: {code}");
    let page: String = page_code(&coded);
    assert!(page.contains("    pub enum Handler {\n        ModePicked,\n    }"), "the page gets the widget's signal alone: {page}");

    let silent: Compiled = compile("widget Modes {\n    Column {\n        choice mode {\n            Radio a text=\"A\"\n            Radio b text=\"B\"\n        }\n    }\n}\nView page { Modes modes }\n", &|_| None);
    assert!(!has_errors(&silent.diags), "{:#?}", silent.diags);
    let warnings: Vec<(&str, u32, &str)> = silent.diags.iter().filter(|d| d.severity == Severity::Warning).map(|d| (d.code.as_str(), d.line, d.message.as_str())).collect();
    assert_eq!(warnings, [("G5009", 3, "`choice mode` in widget `Modes` sends nothing: it has no `on:change=` line — raise a signal of the widget (`on:change=emit(<signal>)`), or in a widget with code name its handler (`on:change=<Name>`)")]);
    assert!(handler_names(&silent.page).is_empty(), "the choice's name is no handler of the page: {:?}", handler_names(&silent.page));
}

// ----- a widget with code ------------------------------------------------

/// A Stepper with code: its buttons name its code's handlers, and its
/// code raises two signals, one with a value (8 lines).
const CODE_STEPPER: &str = "widget Stepper {
    code crate::Stepper
    signal changed, value_changed(f64)
    Row {
        Button minus text=\"-\", on:activate=StepDown
        Button plus text=\"+\", on:activate=StepUp
    }
}
";

/// The placement of a widget with code wires its signals to the page's
/// handlers: the page's `Handler` gets the variants, and its `Widgets`
/// the routing from each signal to one. A node inside the instance is its
/// code's, never the page's.
#[test]
fn a_placement_wires_a_widget_with_code_s_signals_to_the_page_s_handlers() {
    let c = compiled(&format!("{CODE_STEPPER}View page {{\n    Column {{\n        Stepper count on:changed=CountChanged, on:value_changed=CountValue\n        Stepper quiet\n        Button reset text=\"Reset\"\n    }}\n}}\n"));
    assert_eq!(handlers_on(&c.page, "count"), ["changed=CountChanged", "value_changed=CountValue OfSignal"], "the wiring stays on the instance's root, under each signal's name");
    assert_eq!(handlers_on(&c.page, "count/plus"), ["activate=StepUp"]);
    let rust: String = page_code(&c);
    assert!(rust.contains("    #[derive(Clone, Debug, PartialEq)]\n    pub enum Handler {\n        Reset,\n        CountChanged,\n        CountValue(f64),\n    }"), "the code's handlers are no handlers of the page: {rust}");
    assert!(!rust.contains("\"CountValue\" =>"), "a value only the code raises is made by the routing, never from an event: {rust}");
    assert!(rust.contains("        const HAS_WIDGET_CODE: bool = true;"), "{rust}");
    assert!(rust.contains("    pub struct Widgets {\n        pub count: crate::Stepper,\n        pub quiet: crate::Stepper,\n    }"), "{rust}");
    assert!(rust.contains("gogo_ui::Widget::route(&mut self.count, page, rt, event, &mut |signal| match signal {\n                        super::StepperSignal::Changed => heard(Handler::CountChanged),\n                        super::StepperSignal::ValueChanged(value) => heard(Handler::CountValue(value)),\n                    });"), "{rust}");
    assert!(rust.contains("gogo_ui::Widget::route(&mut self.quiet, page, rt, event, &mut |signal| match signal {\n                        _ => {}\n                    });"), "an unwired signal goes nowhere: {rust}");
    assert!(rust.contains("        pub fn sync_rows(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime) {\n        }"), "no repeat, no row to make: {rust}");
}

/// Each widget with code gets its signal enum, its handler enum and its
/// `WidgetShape`: the code matches its handlers, the routing hands it
/// them, and `emit(<signal>)` on its own node raises the signal straight
/// out, with the event's value.
#[test]
fn a_widget_with_code_gets_its_enums_and_its_shape() {
    let c = compiled("widget Dial $value=0, $min=0, $max=10 {
    code crate::Dial
    behavior slider by $value in $min..$max
    signal turned(f64), grabbed, picked(crate::model::Pick)
    Layers on:change=emit(turned), on:press=emit(grabbed), on:release=Released {
        slot track width=fill, height=10 {
            Button reset text=\"0\", on:activate=Reset
        }
    }
}
View page { Dial dial on:turned=Turned }
");
    let rust: String = widget_code(&c);
    assert!(rust.contains("pub enum DialSignal {\n    Turned(f64),\n    Grabbed,\n    Picked(crate::model::Pick),\n}"), "{rust}");
    assert!(rust.contains("pub enum DialHandler {\n    Released,\n    Reset,\n}"), "{rust}");
    assert!(rust.contains("fn dial_signal_of(name: &str, kind: &gogo_ui::EventKind) -> Option<DialSignal> {\n    match name {\n        \"turned\" => match kind {\n            gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v)) => Some(DialSignal::Turned(*v as f64)),\n            _ => None,\n        },\n        \"grabbed\" => Some(DialSignal::Grabbed),\n        _ => None,\n    }\n}"), "a value of the code's own type comes from `cx.emit` alone: {rust}");
    assert!(rust.contains("impl gogo_ui::WidgetShape for crate::Dial {\n    type Names = DialNames;\n    type Signal = DialSignal;\n    type Handler = DialHandler;\n"), "{rust}");
    assert!(rust.contains("Some(gogo_ui::page::Action::Named(id)) => DialHandler::from_event(page.str(id), &event.kind),"), "{rust}");
    assert!(rust.contains("Some(gogo_ui::page::Action::Emit(id)) => dial_signal_of(page.str(id), &event.kind),"), "{rust}");
    assert!(rust.contains("    fn route_inside(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime, _event: &gogo_ui::Event, _handlers: &mut dyn FnMut(Self::Handler), _signals: &mut dyn FnMut(Self::Signal)) -> bool {\n        false\n    }"), "nothing inside: {rust}");
}

/// A widget with code inside another: its signals go to the outer
/// widget's code as handlers it names, or out as the outer widget's own
/// signals (`emit(<signal>)`).
#[test]
fn a_widget_with_code_inside_another_hands_its_signals_to_the_outer_code_or_out() {
    let c = compiled(&format!("{CODE_STEPPER}widget Picker {{\n    code crate::Picker\n    signal size_changed(f64)\n    Column {{\n        Stepper across on:changed=AcrossChanged\n        Stepper down on:value_changed=emit(size_changed)\n    }}\n}}\nView page {{ Picker size on:size_changed=SizeChanged }}\n"));
    let rust: String = widget_code(&c);
    assert!(rust.contains("pub enum PickerHandler {\n    AcrossChanged,\n}"), "{rust}");
    assert!(rust.contains("pub struct PickerWidgets {\n    names: PickerNames,\n    pub across: crate::Stepper,\n    pub down: crate::Stepper,\n}"), "{rust}");
    assert!(rust.contains("gogo_ui::Widget::route(&mut self.across, page, rt, event, &mut |signal| match signal {\n                    StepperSignal::Changed => handlers(PickerHandler::AcrossChanged),\n                    _ => {}\n                });"), "{rust}");
    assert!(rust.contains("gogo_ui::Widget::route(&mut self.down, page, rt, event, &mut |signal| match signal {\n                    StepperSignal::ValueChanged(value) => signals(PickerSignal::SizeChanged(value)),\n                    _ => {}\n                });"), "{rust}");
    assert!(rust.contains("            if at == self.names.root {\n                break;\n            }"), "the walk stops at the widget's own root: {rust}");
    let page: String = page_code(&c);
    assert!(page.contains("    pub enum Handler {\n        SizeChanged(f64),\n    }"), "the page names the outer widget's signal alone: {page}");
    assert!(page.contains("    pub struct Widgets {\n        pub size: crate::Picker,\n    }"), "{page}");
}

/// A widget with code inside one with no code: the page reaches it
/// through the outer instance's names, and its signal passes out through
/// the outer widget's signal to the page's handler, with its value.
#[test]
fn a_signal_of_code_passes_out_through_a_widget_with_no_code() {
    let c = compiled(&format!("{CODE_STEPPER}widget Labeled $label=\"\" {{\n    signal stepped(f64)\n    Row {{\n        Label text=$label\n        Stepper stepper on:value_changed=emit(stepped)\n    }}\n}}\nView page {{ Labeled zoom label=\"Zoom\", on:stepped=ZoomStepped }}\n"));
    let rust: String = page_code(&c);
    assert!(rust.contains("    pub enum Handler {\n        ZoomStepped(f64),\n    }"), "{rust}");
    assert!(rust.contains("    pub struct Widgets {\n        pub zoom_stepper: crate::Stepper,\n    }"), "{rust}");
    assert!(rust.contains("zoom_stepper: <crate::Stepper as gogo_ui::Widget>::new(&NAMES.zoom.stepper),"), "{rust}");
    assert!(rust.contains("super::StepperSignal::ValueChanged(value) => heard(Handler::ZoomStepped(value)),"), "{rust}");
}

/// A signal of a widget with code wired to `go`, `toggle` or `play`, as a
/// widget with no code may be: the wiring keeps the action on the
/// instance's root, the routing keeps the signal while the code runs and
/// carries the action out on that root once the code returns, and the
/// page's `Handler` gets nothing from it.
///
/// Needed so a page writer need not know whether a widget has code to
/// know what its placement may say.
#[test]
fn a_signal_of_code_wired_to_an_action_is_carried_out_by_the_routing() {
    let c = compiled(&format!("{CODE_STEPPER}arrangement wide\nanim flash {{ count.opacity to=0.5, duration=0.1 }}\nView page {{\n    Column {{\n        Stepper count on:changed=go(wide), on:value_changed=play(flash)\n        Button reset text=\"Reset\"\n    }}\n}}\n"));
    let wiring: Vec<String> = handlers_on(&c.page, "count");
    assert_eq!(wiring[0], "changed=Go(ArrangementId::new(0))", "{wiring:?}");
    assert!(wiring[1].starts_with("value_changed=Play("), "{wiring:?}");
    let rust: String = page_code(&c);
    assert!(rust.contains("    pub enum Handler {\n        Reset,\n    }"), "an action is no handler of the page: {rust}");
    assert!(rust.contains("let mut signals_with_actions: gogo_ui::Signals<&'static str> = gogo_ui::Signals::new();"), "{rust}");
    assert!(rust.contains("super::StepperSignal::Changed => signals_with_actions.push(\"changed\"),"), "{rust}");
    assert!(rust.contains("super::StepperSignal::ValueChanged(_) => signals_with_actions.push(\"value_changed\"),"), "{rust}");
    let routed: usize = rust.find("gogo_ui::Widget::route(&mut self.count,").expect("the routing to `count`");
    let carried: usize = rust.find("rt.carry_out_signal_action(page, NAMES.count.root, signal);").expect("the actions, on the instance's root");
    assert!(routed < carried && rust[routed..carried].contains("for signal in signals_with_actions.drain() {"), "after the code returns: {rust}");
    // What the written routing calls, on the compiled page.
    let page: &Page = &c.page;
    let count = page.find("count").unwrap();
    let mut rt = gogo_ui::Runtime::new(page);
    rt.carry_out_signal_action(page, count, "changed");
    assert_eq!(rt.arrangement, gogo_ui::ArrangementId::new(0), "`go(wide)`");
    let flash = page.intern_lookup("flash");
    assert!(!rt.is_playing_id(flash));
    rt.carry_out_signal_action(page, count, "value_changed");
    assert!(rt.is_playing_id(flash), "`play(flash)`");
    rt.carry_out_signal_action(page, count, "no_such_signal");
    assert_eq!(rt.arrangement, gogo_ui::ArrangementId::new(0), "a signal the placement does not wire does nothing");
}

/// The action is compiled at the line that writes it: past a widget with
/// no code, `go(wide)` on the page's line is the page's arrangement, and
/// `go(open)` in the body of a widget that declares `open` is that
/// instance's own. A wrong action is refused once, at its own line.
#[test]
fn a_signal_of_code_reaches_the_action_of_the_line_that_writes_it() {
    let c = compiled(&format!("{CODE_STEPPER}widget Labeled {{\n    arrangement open\n    signal stepped\n    Column {{\n        Stepper inner on:changed=go(open)\n        Stepper outer on:changed=emit(stepped)\n    }}\n}}\narrangement wide\nView page {{\n    Column {{\n        Labeled first on:stepped=go(wide)\n        Labeled second on:stepped=toggle(wide)\n    }}\n}}\n"));
    assert_eq!(handlers_on(&c.page, "first/outer"), ["changed=Go(ArrangementId::new(0))"], "the page's `wide`");
    assert_eq!(handlers_on(&c.page, "second/outer"), ["changed=ToggleArrangement(ArrangementId::new(0))"]);
    assert!(handlers_on(&c.page, "first/inner")[0].starts_with("changed=GoInWidget("), "the widget's own `open`: {:?}", handlers_on(&c.page, "first/inner"));
    let page: &Page = &c.page;
    let (first, second) = (page.find("first").unwrap(), page.find("second").unwrap());
    let mut rt = gogo_ui::Runtime::new(page);
    rt.carry_out_signal_action(page, page.find("second/inner").unwrap(), "changed");
    assert_eq!((rt.arrangement_in_id(first), rt.arrangement_in_id(second)), (gogo_ui::BASE, gogo_ui::ArrangementId::new(0)), "the instance the signal came from, and no other");
    assert_eq!(rt.arrangement, gogo_ui::BASE, "the page stays");
    rt.carry_out_signal_action(page, page.find("second/outer").unwrap(), "changed");
    assert_eq!(rt.arrangement, gogo_ui::ArrangementId::new(0), "`toggle(wide)` from base");
    let (code, line, message) = one_error(&format!("{CODE_STEPPER}widget Labeled {{\n    signal stepped\n    Column {{\n        Stepper a on:changed=emit(stepped)\n        Stepper b on:changed=emit(stepped)\n    }}\n}}\nView page {{\n    Labeled zoom on:stepped=go(nowhere)\n}}\n"));
    assert_eq!((code.as_str(), line), ("G0051", 17), "once, at the line that writes it, though two Steppers raise it");
    assert_eq!(message, "`go(nowhere)`: unknown arrangement");
    let (code, line, _) = one_error("widget Bar {\n    signal tapped\n    Row {\n        Button a text=\"a\", on:activate=emit(tapped)\n        Button b text=\"b\", on:activate=emit(tapped)\n    }\n}\nView page {\n    Bar bar on:tapped=go(nowhere)\n}\n");
    assert_eq!((code.as_str(), line), ("G0051", 9), "with no code too, though two Buttons raise it");
}

/// One name, one variant: a handler that carries a value in one place and
/// none in another is refused, naming both.
#[test]
fn a_handler_name_with_two_values_is_refused() {
    let c = compiled(&format!("{CODE_STEPPER}View page {{\n    Column {{\n        Stepper count on:value_changed=Count\n        Button again text=\"x\", on:activate=Count\n    }}\n}}\n"));
    let why: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap_err();
    assert!(why.contains("handler `Count` carries no value in one place and `f64` in another — one name, one variant: give one of them another name"), "{why}");
}

/// A repeat whose rows hold a widget with code: one struct per row, and
/// the row's place first in the handler (`Handler::Picked(row, value)`).
#[test]
fn rows_with_widgets_with_code_get_a_struct_each_and_their_place() {
    let c = compiled(&format!("{CODE_STEPPER}View page {{\n    Column list {{\n        repeat lines {{\n            Row line {{\n                Label text=\"Line\"\n                Stepper amount on:value_changed=AmountChanged\n            }}\n        }}\n    }}\n}}\n"));
    let rust: String = page_code(&c);
    assert!(rust.contains("    pub enum Handler {\n        AmountChanged(usize, f64),\n    }"), "{rust}");
    assert!(rust.contains("    pub struct LinesWidgets {\n        pub names: LinesSlot,\n        /// The row's place among the rows `repeat lines` made.\n        pub row: usize,\n        pub amount: crate::Stepper,\n    }"), "{rust}");
    assert!(rust.contains("        pub lines: gogo_ui::Rows<LinesWidgets>,"), "{rust}");
    assert!(rust.contains("self.lines.sync(page, rt, NAMES.lines, |row, root| LinesWidgets::new(row, &NAMES.lines.at(root)), |row, page, rt| gogo_ui::WidgetSet::load(row, page, rt));"), "{rust}");
    assert!(rust.contains("super::StepperSignal::ValueChanged(value) => heard(Handler::AmountChanged(row, value)),"), "{rust}");
    assert!(rust.contains("                if at == self.names.root {\n                    break;\n                }"), "a row's walk stops at its root: {rust}");
}

/// A Tree's row that holds a widget with code: the row's KEY first in
/// the handler (`Handler::AmountChanged(key, value)`), where another
/// repeat's row gives its place. The row's struct keeps the key, so a
/// signal copies it once.
#[test]
fn a_trees_rows_with_widgets_with_code_tell_the_rows_key() {
    let c = compiled(&format!("{CODE_STEPPER}View page {{\n    Tree files width=fill, height=fill {{\n        empty {{ }}\n        repeat lines by $item.path {{\n            TreeItem level=$item.level {{\n                Row line {{\n                    Label text=$item.path\n                    Stepper amount on:value_changed=AmountChanged\n                }}\n            }}\n        }}\n    }}\n}}\n"));
    let rust: String = page_code(&c);
    assert!(rust.contains("    pub enum Handler {\n        AmountChanged(gogo_ui::ItemKey, f64),\n    }"), "{rust}");
    assert!(rust.contains("        /// The key of the item the row showed at its last event.\n        pub key: gogo_ui::ItemKey,\n        pub amount: crate::Stepper,\n    }"), "{rust}");
    assert!(rust.contains("            match rt.item_key(page, self.names.root) {\n                Some(now) if *now != self.key => self.key = now.clone(),\n                Some(_) => {}\n                None => return false,\n            }\n            let key: &gogo_ui::ItemKey = &self.key;\n"), "{rust}");
    assert!(rust.contains("super::StepperSignal::ValueChanged(value) => heard(Handler::AmountChanged(key.clone(), value)),"), "{rust}");
    assert!(!rust.contains("TAKES_KEY: &'static [&'static str] = &[\"AmountChanged\"]"), "the row's own struct hands the key: the page's loop does not ask for it again: {rust}");
}

/// A Tree in the body of a widget with code: the handlers of the
/// widget's code carry the row's key, as a page's do, and the widget
/// makes them with the key of the row an event is on.
#[test]
fn a_tree_in_a_widget_with_code_hands_the_code_the_rows_key() {
    let c = compiled("widget Files {\n    code crate::Files\n    Tree files width=fill, height=fill, on:activate=RowPressed, on:open=RowOpened {\n        empty { }\n        repeat rows by $item.path {\n            TreeItem level=$item.level {\n                Row {\n                    Label text=$item.path\n                    Button more text=\"...\", on:activate=MorePressed\n                }\n            }\n        }\n        Button refresh text=\"Refresh\", on:activate=Refresh\n    }\n}\nView page { Files tree }\n");
    let shape: String = widget_code(&c);
    assert!(shape.contains("pub enum FilesHandler {\n    RowPressed(gogo_ui::ItemKey),\n    RowOpened(gogo_ui::ItemKey, bool),\n    Refresh,\n    MorePressed(gogo_ui::ItemKey),\n}"), "{shape}");
    assert!(shape.contains("    pub fn from_key_event(name: &str, kind: &gogo_ui::EventKind, key: gogo_ui::ItemKey) -> Option<FilesHandler> {"), "{shape}");
    assert!(shape.contains("            \"RowPressed\" => Some(FilesHandler::RowPressed(key)),"), "{shape}");
    assert!(shape.contains("Some(gogo_ui::page::Action::Named(id)) => FilesHandler::from_event(page.str(id), &event.kind).or_else(|| rt.item_key(page, event.node).cloned().and_then(|key| FilesHandler::from_key_event(page.str(id), &event.kind, key))),"), "{shape}");
    assert!(shape.contains("            \"Refresh\" => Some(FilesHandler::Refresh),") && !shape.contains("\"RowPressed\" => Some(FilesHandler::RowPressed),"), "a handler beside the rows is plain; a row's is made with its key only: {shape}");
}

/// A List with `row_height=` uses a row again for another item, and
/// nothing tells a widget's code: such a row holds no widget with code.
#[test]
fn a_row_used_again_holds_no_widget_with_code() {
    let page = |height: &str| format!("{CODE_STEPPER}View page {{\n    List files {height}width=fill, height=fill {{\n        empty {{ }}\n        repeat lines by $item.path {{\n            ListItem {{\n                Stepper amount on:value_changed=AmountChanged\n            }}\n        }}\n    }}\n}}\n");
    let c = compiled(&page("row_height=40, "));
    let why: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap_err();
    assert!(why.contains("G9022") && why.contains("repeat `lines`") && why.contains("`row_height=`"), "{why}");
    let c = compiled(&page(""));
    emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).expect("every row made: each keeps its own code");
}

/// A widget with code in a repeat's row with no node around it: a row's
/// names start below its root, so no routing reaches it.
#[test]
fn an_instance_with_code_no_routing_reaches_is_refused() {
    let c = compiled(&format!("{CODE_STEPPER}View page {{\n    Column list {{\n        repeat items {{\n            Stepper step\n        }}\n    }}\n}}\n"));
    let why: String = emit_rust_with(&c.page, "m", &WidgetCode { widgets: &c.widgets }).unwrap_err();
    assert!(why.contains("of widget `Stepper` has code, and no routing reaches it"), "{why}");
}

/// A widget with code that raises no signal: routed, and its signals, of
/// which there are none, go nowhere.
#[test]
fn a_widget_with_code_and_no_signal_is_routed() {
    let c = compiled("widget Badge {\n    code crate::Badge\n    Button face text=\"!\", on:activate=Tapped\n}\nView page { Badge badge }\n");
    let rust: String = page_code(&c);
    assert!(rust.contains("    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    pub enum Handler {\n    }"), "{rust}");
    assert!(rust.contains("pub badge: crate::Badge,") && rust.contains("match signal {}"), "{rust}");
    assert!(rust.contains("event: &gogo_ui::Event, _heard: &mut dyn FnMut(Handler)) -> bool {"), "no signal reaches the page, so `heard` says it is unused: {rust}");
    let shape: String = widget_code(&c);
    assert!(shape.contains("pub enum BadgeSignal {\n}"), "{shape}");
    // The same in a repeat's rows: no `heard`, and no row's place to hand.
    let c = compiled("widget Badge {\n    code crate::Badge\n    Button face text=\"!\", on:activate=Tapped\n}\nView page {\n    Column list {\n        repeat lines {\n            Row line {\n                Badge badge\n            }\n        }\n    }\n}\n");
    let rust: String = page_code(&c);
    assert!(rust.contains("    impl gogo_ui::WidgetSet<Handler> for LinesWidgets {\n        fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, _heard: &mut dyn FnMut(Handler)) -> bool {\n            let mut at"), "{rust}");
}

/// The signals one event raises come out in the order they were made, past
/// the ones kept on the stack too, and leave the buffer empty.
#[test]
fn signals_come_out_in_order_past_the_stack_too() {
    let mut signals: gogo_ui::Signals<u32> = gogo_ui::Signals::new();
    for at in 0..3 {
        signals.push(at);
    }
    assert_eq!(signals.drain().collect::<Vec<u32>>(), [0, 1, 2]);
    assert!(signals.is_empty());
    let past: u32 = gogo_ui::widget::SIGNALS_ON_STACK as u32 + 4;
    for at in 0..past {
        signals.push(at);
    }
    assert_eq!(signals.len(), past as usize);
    assert_eq!(signals.drain().collect::<Vec<u32>>(), (0..past).collect::<Vec<u32>>());
    assert!(signals.is_empty() && signals.drain().next().is_none());
}

// ----- `uses` files and the build ------------------------------------------

/// A line in a `uses` file is named with that file.
#[test]
fn a_wrong_word_in_a_uses_file_is_named_with_its_file() {
    let parts: &str = "widget Stepper {
    code crate::Stepper
    signal changed
    Button plus text=\"+\", on:activate=emit(changed)
}
widget Picker {
    code crate::Picker
    signal size_changed
    Column {
        Stepper across on:press=Grab
    }
}
";
    let errors: Vec<Diagnostic> = errors_with("uses \"parts.gogo\"\nView page {\n    Picker size\n}\n", &[("parts.gogo", parts)]);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!((errors[0].code.as_str(), errors[0].line, errors[0].file.as_str()), ("G5005", 10, "parts.gogo"), "{}", errors[0]);
    // A widget whose root is itself a placement: the line is still the
    // widget's file's, though the root is built as a line of the page.
    let wrap: String = format!("{parts}widget Wrap {{\n    Stepper inner on:activate=Tap\n}}\n").replace("on:press=Grab", "on:changed=Grabbed");
    let errors: Vec<Diagnostic> = errors_with("uses \"parts.gogo\"\nView page {\n    Wrap wrapped\n}\n", &[("parts.gogo", &wrap)]);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!((errors[0].code.as_str(), errors[0].line, errors[0].file.as_str()), ("G5005", 14, "parts.gogo"), "{}", errors[0]);
}

/// `build_pages` reads the widgets' code from their files: a wrong word
/// stops the build at its file and line, two files declaring one widget
/// two ways stop it too, and `BUILD` carries the widgets with code for a
/// hot reload.
#[test]
fn a_build_reads_the_widgets_code_from_their_files() {
    let dir = std::env::temp_dir().join(format!("gogo_widget_code_build_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ui = dir.join("ui");
    std::fs::create_dir_all(&ui).unwrap();
    let out = dir.join("pages.rs");
    let page: String = format!("{CODE_STEPPER}View page {{\n    Stepper count on:changed=Counted\n}}\n");
    std::fs::write(ui.join("page.gogo"), page.replace("on:changed=", "on:activate=")).unwrap();
    let why: String = gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir)).unwrap_err();
    assert!(why.contains("page.gogo:10: error G5005: `on:activate` on `count`"), "{why}");
    std::fs::write(ui.join("page.gogo"), &page).unwrap();
    std::fs::write(ui.join("other.gogo"), format!("{CODE_STEPPER}View other {{\n    Stepper count\n}}\n").replace("crate::Stepper", "crate::Counter")).unwrap();
    let why: String = gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir)).unwrap_err();
    assert!(why.contains("widget `Stepper` is declared here unlike another file's `Stepper` (its `code` or `signal` line) — one name, one widget: rename one"), "{why}");
    std::fs::remove_file(ui.join("other.gogo")).unwrap();
    gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir)).unwrap();
    let source: String = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(source.contains("    widgets_with_code: &[(\"Stepper\", \"crate::Stepper\")],\n"), "{source}");
    assert!(source.contains("pub enum StepperSignal {"), "{source}");
}
