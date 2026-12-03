//! `backdrop page="<file>", on:<signal>=<Handler>`: a page hears the
//! signals of the program's backdrop page.
//!
//! The program's code picks the backdrop page, so the `backdrop` line
//! names that page's file: the build checks each `on:` word against the
//! `signal` lines of that file, and writes what turns a signal into this
//! page's handler. The signal comes on the page's root. Which page gets
//! it is the engine's: the page on top of the backdrop.
use gogo_ui::compile::SignalDecl;
use gogo_ui::emit::{WidgetCode, emit_rust_among};
use gogo_ui::page::NO_STR;
use gogo_ui::reload::{ShapeChange, same_shape};
use gogo_ui::{Compiled, NodeId, compile, has_errors};

/// The backdrop page of these tests: two signals, one with a value.
const BOARD: &str = "page {
    signal tapped, moved(f32)
    View boardRoot {
        Button mark text=\"Mark\"
    }
}
";

/// A second page with the same signals, under another file's name.
const SHEET: &str = BOARD;

/// A file with no root and no `page` block: a widget library.
const LIBRARY: &str = "widget Chip {
    Label text=\"chip\"
}
";

/// Reads the files beside the page under test.
fn files(path: &str) -> Option<String> {
    match path {
        "board_page.gogo" => Some(BOARD.to_string()),
        "sheet_page.gogo" => Some(SHEET.to_string()),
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

/// A page whose `backdrop` line is `line`.
fn with_line(line: &str) -> String {
    format!("page {{\n    {line}\n    View home {{\n        Button pen text=\"Pen\", on:press=PenPressed\n        Layers boardBox width=fill, height=fill\n    }}\n}}\n")
}

/// The Rust a build writes for `src` as module `home_page`, beside the
/// backdrop page's module `board_page`.
fn built(src: &str) -> String {
    let home: Compiled = page(src);
    let board: Compiled = page(BOARD);
    let pages: Vec<(String, Vec<SignalDecl>)> = vec![("board_page".to_string(), board.page_signals.clone()), ("home_page".to_string(), home.page_signals.clone())];
    emit_rust_among(&home.page, "home_page", &WidgetCode { widgets: &home.widgets }, &pages).unwrap()
}

const HOME: &str = "page {
    backdrop page=\"board_page.gogo\", on:tapped=BoardTapped, on:moved=BoardMoved
    View home {
        Button pen text=\"Pen\", on:press=PenPressed
    }
}
";

#[test]
fn the_build_wires_the_backdrop_pages_signals_to_this_pages_handlers() {
    let rust: String = built(HOME);
    // Each wired signal is a variant of this page's `Handler`, with the
    // value the backdrop page's file gives it.
    assert!(rust.contains("        BoardTapped,\n"), "{rust}");
    assert!(rust.contains("        BoardMoved(f32),\n"), "{rust}");
    assert!(rust.contains("        PenPressed,\n"), "the root's own handlers stay: {rust}");
    assert!(rust.contains("const HEARS_BACKDROP: bool = true;"), "{rust}");
    assert!(rust.contains("match signal.downcast_ref::<super::board_page::Signal>()? {"), "{rust}");
    assert!(rust.contains("super::board_page::Signal::Tapped => Some(Handler::BoardTapped),"), "{rust}");
    assert!(rust.contains("super::board_page::Signal::Moved(value) => Some(Handler::BoardMoved(value.clone())),"), "{rust}");
    assert!(!rust.contains("HEARS_CHILD_PAGES"), "no child page: {rust}");
}

#[test]
fn the_page_notes_the_file_and_its_root_carries_the_handlers() {
    let c: Compiled = page(HOME);
    assert!(c.page.has_backdrop);
    assert_eq!(c.page.str(c.page.backdrop_page), "board_page.gogo");
    let root: &gogo_ui::page::Node = &c.page.nodes[NodeId::new(0).index()];
    let events: Vec<&str> = c.page.handlers[root.handlers.0 as usize..(root.handlers.0 + root.handlers.1) as usize].iter().map(|h| c.page.str(h.event)).collect();
    assert_eq!(events, ["tapped", "moved"], "a backdrop page's signal comes on the root");
}

#[test]
fn a_backdrop_line_with_a_box_wires_signals_too() {
    let c: Compiled = page(&with_line("backdrop in=boardBox, page=\"board_page.gogo\", on:tapped=BoardTapped"));
    assert_eq!(c.page.backdrop_in, c.page.find("boardBox"));
    assert!(built(&with_line("backdrop in=boardBox, page=\"board_page.gogo\", on:tapped=BoardTapped")).contains("const HEARS_BACKDROP: bool = true;"));
}

#[test]
fn a_bare_backdrop_line_hears_nothing() {
    let rust: String = built(&with_line("backdrop"));
    assert!(!rust.contains("HEARS_BACKDROP"), "{rust}");
    assert_eq!(page(&with_line("backdrop")).page.backdrop_page, NO_STR);
}

/// The program's code picks the backdrop page: with no file named, the
/// build could not check the signal.
#[test]
fn an_on_word_needs_the_backdrop_pages_file() {
    let (code, message) = one_error(&with_line("backdrop on:tapped=BoardTapped"));
    assert_eq!(code, "G7024");
    assert!(message.contains("this line names no page") && message.contains("backdrop page=\"board_page.gogo\", on:tapped=…"), "{message}");
}

/// With no `on:` word, `page=` would say something nothing reads.
#[test]
fn a_file_with_no_on_word_does_not_build() {
    let (code, message) = one_error(&with_line("backdrop page=\"board_page.gogo\""));
    assert_eq!(code, "G7021");
    assert!(message.contains("this line wires none"), "{message}");
}

#[test]
fn a_signal_the_file_does_not_declare_does_not_build() {
    let (code, message) = one_error(&with_line("backdrop page=\"board_page.gogo\", on:taped=BoardTapped"));
    assert_eq!(code, "G7024");
    assert_eq!(message, "`on:taped`: the backdrop page has no signal `taped` — `board_page.gogo` declares `tapped`, `moved`");
}

#[test]
fn page_names_a_pages_file_in_the_pages_folder() {
    let (code, message) = one_error(&with_line("backdrop page=board_page, on:tapped=BoardTapped"));
    assert_eq!(code, "G7021");
    assert!(message.contains("in quotes"), "{message}");
    let (code, message) = one_error(&with_line("backdrop page=\"missing.gogo\", on:tapped=BoardTapped"));
    assert_eq!(code, "G7021");
    assert!(message.contains("no such file"), "{message}");
    let (code, message) = one_error(&with_line("backdrop page=\"library.gogo\", on:tapped=BoardTapped"));
    assert_eq!(code, "G7021");
    assert!(message.contains("that file is no page"), "{message}");
}

#[test]
fn a_signal_goes_to_a_handler_name() {
    let (code, message) = one_error(&with_line("backdrop page=\"board_page.gogo\", on:tapped=\"x\""));
    assert_eq!(code, "G7024");
    assert!(message.contains("write its name: `on:tapped=Tapped`"), "{message}");
}

/// The program's code was built to hear the named page's signals: a
/// saved file that names another page, or gains or loses `page=`, needs
/// a rebuild.
#[test]
fn a_reload_refuses_another_backdrop_page() {
    let board: Compiled = page(HOME);
    let sheet: Compiled = page(&HOME.replace("board_page.gogo", "sheet_page.gogo"));
    assert_eq!(same_shape(&board.page, &sheet.page).unwrap_err(), ShapeChange::BackdropPage);
    let bare: Compiled = page("page {\n    backdrop\n    View home {\n        Button pen text=\"Pen\", on:press=PenPressed\n    }\n}\n");
    assert_eq!(same_shape(&board.page, &bare.page).unwrap_err(), ShapeChange::BackdropPage);
    assert!(same_shape(&board.page, &sheet.page).unwrap_err().to_string().contains("needs a rebuild"));
    same_shape(&board.page, &page(HOME).page).expect("the same file");
}
