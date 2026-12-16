//! `Page::handler_name`: which handler an event is for.
//!
//! Needed here, beside the walk: every host calls this one function, so
//! its rules are checked where they are written.
use gogo_ui::page::{StrId, Value};
use gogo_ui::{Compiled, Event, EventKind, NodeId, Page, compile, has_errors};

const FILE: &str = "widget Prompt {
    signal kept
    Column {
        Button keep text=\"Keep\", on:activate=emit(kept)
        Button plain text=\"Plain\"
    }
}
arrangement wide
View root {
    Column tools {
        Button save text=\"Save\"
        Button quit text=\"Quit\", on:activate=QuitPressed
        Button widen text=\"Widen\", on:activate=go(wide)
        Row {
            Label text=\"No name\"
        }
        Prompt ask on:kept=KeepChanges
        Prompt silent
    }
}
";

fn page() -> Page {
    let compiled: Compiled = compile(FILE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    compiled.page
}

/// `Activate` on the node `name`, with the action its `on:` line gives.
fn activate(page: &Page, name: &str) -> Event {
    Event::on(page, page.find(name).unwrap_or_else(|| panic!("no node `{name}`")), EventKind::Activate)
}

#[test]
fn an_on_line_names_the_handler_and_a_node_with_none_names_itself() {
    let page: Page = page();
    assert_eq!(page.handler_name(&activate(&page, "quit")), Some("QuitPressed"));
    assert_eq!(page.handler_name(&activate(&page, "save")), Some("save"));
}

#[test]
fn a_node_with_no_name_is_heard_as_the_nearest_named_node_above() {
    let page: Page = page();
    let tools: NodeId = page.find("tools").expect("the column");
    let row: NodeId = page.children(tools).nth(3).expect("the Row with no name");
    let label: NodeId = page.children(row).next().expect("the Label with no name");
    assert_eq!(page.handler_name(&Event::on(&page, label, EventKind::Activate)), Some("tools"));
}

#[test]
fn an_action_gogo_carries_out_names_no_handler() {
    let page: Page = page();
    assert_eq!(page.handler_name(&activate(&page, "widen")), None);
}

#[test]
fn a_widget_is_heard_only_through_the_signals_its_line_wires() {
    let page: Page = page();
    assert_eq!(page.handler_name(&activate(&page, "ask/keep")), Some("KeepChanges"));
    assert_eq!(page.handler_name(&activate(&page, "ask/plain")), None, "a node inside a widget names nothing");
    assert_eq!(page.handler_name(&activate(&page, "ask")), None, "the placement's name is no handler");
    assert_eq!(page.handler_name(&activate(&page, "silent/keep")), None, "a signal nobody wired");
}

#[test]
fn the_id_forms_give_the_same_name() {
    let page: Page = page();
    for name in ["quit", "save", "widen", "ask/keep", "ask/plain"] {
        let event: Event = activate(&page, name);
        let by_text: Option<&str> = page.handler_name(&event);
        assert_eq!(page.handler_name_id(&event).map(|id| page.str(id)), by_text, "`{name}`");
        let inside: Vec<bool> = (0..page.strings.len()).map(|i| page.strings[i].contains('/')).collect();
        let by_table: Option<StrId> = page.handler_name_id_with(&event, |id| inside[id.index()]);
        assert_eq!(by_table.map(|id| page.str(id)), by_text, "`{name}`");
    }
}

/// A page of controls a tap changes, none with an `on:` line.
const CHANGING: &str = "View root {
    Column {
        Button pin text=\"Pin\", toggle=true
        Check agree text=\"Agree\"
        Toggle mute
        Slider volume min=0, max=10
        Button wired text=\"Wired\", toggle=true, on:change=WiredChanged
        choice {
            Radio small text=\"Small\"
            Radio large text=\"Large\"
        }
    }
}
";

/// A Button's name is the handler of its press: the change
/// the same tap raises names no handler. A Check's, a Toggle's and a
/// Slider's name hears its change. A Radio is named for its pick, which
/// its `choice` reports, and a Button that writes `on:change=` reports its
/// new side there: their names hear nothing.
///
/// Red when every event with no `on:` line names the node: one tap on
/// `Button pin toggle=true` calls `Handler::Pin` twice; or when a Radio
/// makes a handler that only repeats its choice's pick.
#[test]
fn a_buttons_and_a_radios_change_names_no_handler() {
    let compiled: Compiled = compile(CHANGING, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let on = |name: &str, kind: EventKind| -> Event { Event::on(&page, page.find(name).unwrap_or_else(|| panic!("no node `{name}`")), kind) };
    let small_place: u16 = page.nodes[page.find("small").expect("the Radio")].choice_place;
    assert_eq!(page.handler_name(&on("pin", EventKind::Change(Value::VBool(true)))), None, "a toggle Button's new side");
    assert_eq!(page.handler_name(&on("pin", EventKind::Activate)), Some("pin"), "its press");
    assert_eq!(page.handler_name(&on("small", EventKind::Change(Value::VPick(small_place)))), None, "a Radio's pick, its choice with no handler");
    assert_eq!(page.handler_name(&on("small", EventKind::Activate)), None, "named for its pick: its choice reports it");
    assert_eq!(page.handler_name(&on("wired", EventKind::Activate)), None, "its new side goes to `on:change=`");
    assert_eq!(page.handler_name(&on("agree", EventKind::Change(Value::VBool(true)))), Some("agree"));
    assert_eq!(page.handler_name(&on("mute", EventKind::Change(Value::VBool(true)))), Some("mute"));
    assert_eq!(page.handler_name(&on("volume", EventKind::Change(Value::VNum(3.0)))), Some("volume"));
}
