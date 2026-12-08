//! `ChildPage`: the empty box a page's code sets another page into, and
//! what the two pages' files say of each other.
//!
//! The parent's line names the child page's file (`page="answer.gogo"`)
//! and wires that page's signals (`on:picked=AnswerPicked`). The child
//! page's file declares them in its `page` block (`signal picked(i32)`).
//! The build writes the child page's `Signal` enum, types the box's name
//! by the file, and writes what turns a signal into the parent's handler.
use gogo_ui::compile::SignalDecl;
use gogo_ui::emit::{WidgetCode, emit_rust_among};
use gogo_ui::{Compiled, Kind, PropKey, Runtime, Visibility, compile, has_errors};
use gogo_ui::Epx;

/// The child page of these tests: two signals, one with a value.
const ANSWER: &str = "page {
    signal picked(i32), closed
    View answerRoot {
        Button yes text=\"Yes\"
        Button close text=\"Close\"
    }
}
";

/// A file with no root and no `page` block: a widget library.
const LIBRARY: &str = "widget Chip {
    Label text=\"chip\"
}
";

/// Reads the files beside the page under test.
fn files(path: &str) -> Option<String> {
    match path {
        "answer.gogo" => Some(ANSWER.to_string()),
        "library.gogo" => Some(LIBRARY.to_string()),
        _ => None,
    }
}

fn compiled(src: &str) -> Compiled {
    compile(src, &files)
}

/// A page that must compile with no error.
fn page(src: &str) -> Compiled {
    let c: Compiled = compiled(src);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c
}

/// Code and message of the one error `src` gets.
fn one_error(src: &str) -> (String, String) {
    let c: Compiled = compiled(src);
    let errors: Vec<&gogo_ui::Diagnostic> = c.diags.iter().filter(|d| d.severity == gogo_ui::Severity::Error).collect();
    assert_eq!(errors.len(), 1, "one error expected: {:#?}", c.diags);
    (errors[0].code.clone(), errors[0].message.clone())
}

fn decl(name: &str, ty: Option<&str>) -> SignalDecl {
    SignalDecl { name: name.to_string(), ty: ty.map(str::to_string) }
}

/// The Rust a build writes for `src` as module `asking`, beside the
/// child page's module `answer`.
fn built(src: &str) -> String {
    let asking: Compiled = page(src);
    let answer: Compiled = page(ANSWER);
    let pages: Vec<(String, Vec<SignalDecl>)> = vec![("answer".to_string(), answer.page_signals.clone()), ("asking".to_string(), asking.page_signals.clone())];
    emit_rust_among(&asking.page, "asking", &WidgetCode { widgets: &asking.widgets }, &pages).unwrap()
}

const ASKING: &str = "View asking {
    Label heard text=\"\"
    ChildPage answer page=\"answer.gogo\", width=fill, height=120, on:picked=AnswerPicked, on:closed=AnswerClosed
    Button over text=\"Over\"
}
";

#[test]
fn a_child_page_box_is_an_empty_box_of_the_size_its_line_says() {
    let c: Compiled = page(ASKING);
    let node = c.page.find("answer").expect("the box is a node of the page");
    assert_eq!(c.page.nodes[node].kind, Kind::ChildPage);
    assert!(c.page.prop(node, PropKey::PageFile).is_some(), "the box keeps its page's file for the build");
    let mut rt: Runtime = Runtime::new(&c.page);
    let frame = gogo_ui::layout(&c.page, &gogo_ui::resolve(&c.page, &mut rt), gogo_ui::RectEpx::new(0.0, 0.0, 300.0, 400.0), &gogo_ui::FixedAdvance);
    let rect: gogo_ui::RectEpx = frame[node.index()];
    assert_eq!((rect.w, rect.h), (Epx(300.0), Epx(120.0)), "`width=fill, height=120` on the line");
}

#[test]
fn a_page_s_signal_lines_are_what_its_build_gets() {
    assert_eq!(page(ANSWER).page_signals, vec![decl("picked", Some("i32")), decl("closed", None)]);
    assert!(page(ASKING).page_signals.is_empty(), "a bare root declares none");
    // A file brought in with `uses` adds none: they are its own page's.
    let user: Compiled = page("uses \"answer.gogo\"\nView v {\n    Label t text=\"x\"\n}\n");
    assert!(user.page_signals.is_empty());
}

#[test]
fn a_page_s_signal_line_is_held_to_a_widget_s_rules() {
    let with = |line: &str| format!("page {{\n    {line}\n    View v {{\n        Label t text=\"x\"\n    }}\n}}\n");
    assert_eq!(one_error(&with("signal picked, picked")), ("G0077".to_string(), "`signal picked` is listed twice — each signal is named once".to_string()));
    assert_eq!(one_error(&with("signal activate")).0, "G0077");
    assert!(one_error(&with("signal activate")).1.contains("in the page's words"), "the message speaks of a page");
    assert_eq!(one_error(&with("signal picked(Pick)")), ("G5012".to_string(), "`signal picked(Pick)`: a type that is not Rust's own is written by its full path — `picked(crate::model::Pick)`".to_string()));
    // Written under the root, the line would read as a second root.
    assert_eq!(one_error("page {\n    View v {\n        Label t text=\"x\"\n    }\n    signal late\n}\n"), ("G7021".to_string(), "a page's `signal` line is written above its root — `page { signal start_pressed  View root { … } }`".to_string()));
}

#[test]
fn the_build_writes_the_child_page_s_signal_enum() {
    let answer: Compiled = page(ANSWER);
    let pages: Vec<(String, Vec<SignalDecl>)> = vec![("answer".to_string(), answer.page_signals.clone())];
    let rust: String = emit_rust_among(&answer.page, "answer", &WidgetCode { widgets: &answer.widgets }, &pages).unwrap();
    assert!(rust.contains("    pub enum Signal {\n        Picked(i32),\n        Closed,\n    }\n"), "{rust}");
    // A page with no `signal` line gets no enum.
    let plain: String = built(ASKING);
    assert!(!plain.contains("pub enum Signal"), "{plain}");
}

#[test]
fn the_build_types_the_box_by_its_page_and_wires_its_signals() {
    let rust: String = built(ASKING);
    assert!(rust.contains("pub answer: gogo_ui::ChildPageBox<super::answer::Handler>,"), "the box's name carries the file: {rust}");
    assert!(rust.contains("answer: gogo_ui::ChildPageBox::from_build(gogo_ui::NodeId::new("), "{rust}");
    // Each wired signal is a variant of the parent's `Handler`, with the
    // value the child page's file gives it.
    assert!(rust.contains("        AnswerPicked(i32),\n"), "{rust}");
    assert!(rust.contains("        AnswerClosed,\n"), "{rust}");
    assert!(rust.contains("const HEARS_CHILD_PAGES: bool = true;"), "{rust}");
    assert!(rust.contains("super::answer::Signal::Picked(value) => Some(Handler::AnswerPicked(value.clone())),"), "{rust}");
    assert!(rust.contains("super::answer::Signal::Closed => Some(Handler::AnswerClosed),"), "{rust}");
}

#[test]
fn a_box_with_no_page_takes_any_page_and_has_a_plain_name() {
    let rust: String = built("View asking {\n    ChildPage anything width=fill, height=fill\n}\n");
    assert!(rust.contains("pub anything: NodeId,"), "{rust}");
    assert!(!rust.contains("HEARS_CHILD_PAGES"), "no signal is wired: {rust}");
}

#[test]
fn a_child_page_line_out_of_shape_does_not_build() {
    let with = |line: &str| format!("View asking {{\n    {line}\n}}\n");
    for (line, says) in [
        ("ChildPage answer page=answer", "`page=` names the child page's file in the pages' folder, in quotes"),
        ("ChildPage answer page=\"parts/answer.gogo\"", "`page=` names the child page's file in the pages' folder, in quotes"),
        ("ChildPage answer page=\"answer\"", "`page=` names the child page's file in the pages' folder, in quotes"),
        ("ChildPage answer page=\"missing.gogo\"", "no such file in the pages' folder"),
        ("ChildPage answer page=\"library.gogo\"", "that file is no page"),
        ("ChildPage page=\"answer.gogo\"", "a `ChildPage` that names its page needs a name"),
        ("ChildPage answer page=\"answer.gogo\" {\n        Label inside text=\"x\"\n    }", "a `ChildPage` holds no nodes"),
    ] {
        let (code, message): (String, String) = one_error(&with(line));
        assert_eq!(code, "G7023", "{line}: {message}");
        assert!(message.contains(says), "{line}: {message}");
    }
    // Inside a widget the box takes any page: a widget is on many pages.
    let in_widget: &str = "widget Shell {\n    Layers {\n        ChildPage inner page=\"answer.gogo\"\n    }\n}\nView asking {\n    Shell shell\n}\n";
    let (code, message): (String, String) = one_error(in_widget);
    assert_eq!(code, "G7023");
    assert!(message.contains("inside a widget"), "{message}");
    page("widget Shell {\n    Layers {\n        ChildPage inner\n    }\n}\nView asking {\n    Shell shell\n}\n");
}

#[test]
fn an_on_word_of_a_child_page_line_wires_a_signal_of_its_page() {
    let with = |line: &str| format!("View asking {{\n    {line}\n}}\n");
    for (line, says) in [
        ("ChildPage answer page=\"answer.gogo\", on:saved=Saved", "the page this box takes has no signal `saved` — `answer.gogo` declares `picked`, `closed`"),
        ("ChildPage answer on:picked=AnswerPicked", "this line names none"),
        ("ChildPage answer page=\"answer.gogo\", on:closed=play(flash)", "a child page's signal goes to a handler of this page — write its name: `on:closed=Closed`"),
        ("ChildPage answer page=\"answer.gogo\", on:closed=emit(closed)", "a child page's signal goes to a handler of this page"),
    ] {
        let (code, message): (String, String) = one_error(&with(line));
        assert_eq!(code, "G7024", "{line}: {message}");
        assert!(message.contains(says), "{line}: {message}");
    }
}

#[test]
fn a_box_that_names_its_page_in_a_repeat_s_row_does_not_build() {
    let src: &str = "View asking {\n    Column list {\n        repeat rows {\n            ChildPage part page=\"answer.gogo\", height=40\n        }\n    }\n}\n";
    let c: Compiled = page(src);
    let why: String = emit_rust_among(&c.page, "asking", &WidgetCode { widgets: &c.widgets }, &[("answer".to_string(), Vec::new())]).unwrap_err();
    assert!(why.contains("in a row of a `repeat`"), "{why}");
}

#[test]
fn code_writes_each_visibility_word() {
    let c: Compiled = page("View v {\n    Column col {\n        Label first text=\"first\", height=20\n        Label second text=\"second\", height=20\n    }\n}\n");
    let mut page: gogo_ui::Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let first = page.find("first").unwrap();
    let second = page.find("second").unwrap();
    let top_of_second = |page: &gogo_ui::Page, rt: &mut Runtime| -> Epx {
        let frame = gogo_ui::layout(page, &gogo_ui::resolve(page, rt), gogo_ui::RectEpx::new(0.0, 0.0, 200.0, 200.0), &gogo_ui::FixedAdvance);
        frame[second.index()].y
    };
    assert_eq!(top_of_second(&page, &mut rt), Epx(20.0));
    rt.set_visibility(&mut page, first, Visibility::SpaceOnly);
    assert_eq!(top_of_second(&page, &mut rt), Epx(20.0), "`space_only` keeps the room");
    assert_eq!(page.prop(first, PropKey::Visibility), None, "the file's line is untouched: code's write is the runtime's");
    rt.set_visibility(&mut page, first, Visibility::Gone);
    assert_eq!(top_of_second(&page, &mut rt), Epx(0.0), "`gone` gives the room back");
    rt.set_visibility(&mut page, first, Visibility::Visible);
    assert_eq!(top_of_second(&page, &mut rt), Epx(20.0));
    assert_eq!([Visibility::Visible.word(), Visibility::SpaceOnly.word(), Visibility::Gone.word()], ["visible", "space_only", "gone"]);
}

/// A build that asks a translation key of every shown text asks none of
/// `page=`: it is a file's name, and no user reads it.
#[test]
fn a_page_file_s_name_needs_no_translation_key() {
    let options = gogo_ui::CompileOptions { require_keys: true, ..gogo_ui::CompileOptions::default() };
    let c: Compiled = gogo_ui::compile_with("View asking {
    ChildPage answer page=\"answer.gogo\"
}
", &files, options);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
}
