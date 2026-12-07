//! `Page::handler_name`: which handler an event is for.
//!
//! Needed here, beside the walk: every host calls this one function, so
//! its rules are checked where they are written.
use gogo_ui::page::StrId;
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
