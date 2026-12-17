//! A diagnostic names the file its line is in: a line of a `uses` file
//! is reported with that file (`Diagnostic::file`), a line of the page
//! with none.
//!
//! Needed because a page's compile reads its widgets' and its theme's
//! files too, and a diagnostic held a line number alone: the build
//! printed an error in a widget's file as that line of the page.
use gogo_ui::{CompileOptions, Diagnostic, compile, compile_with};

/// The files of one test: the page, and what its `uses` lines name.
fn diags(page: &str, files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let files: Vec<(String, String)> = files.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect();
    compile(page, &move |path: &str| files.iter().find(|(name, _)| name == path).map(|(_, text)| text.clone())).diags
}

/// The one diagnostic with `code`, as (file, line).
fn place_of(diags: &[Diagnostic], code: &str) -> (String, u32) {
    let found: Vec<&Diagnostic> = diags.iter().filter(|d| d.code == code).collect();
    assert_eq!(found.len(), 1, "one {code} expected: {diags:#?}");
    (found[0].file.clone(), found[0].line)
}

const PAGE: &str = "uses \"widgets/card.gogo\"

View page {
    Card first
}
";

/// A box names the file its line is in, as a diagnostic does: a box a
/// widget of a `uses` file brings, that file; a box of the page, none.
///
/// Red when a tool that goes from a box to its line opens the page's file
/// for a box of a widget's.
#[test]
fn a_box_names_the_file_its_line_is_in() {
    let card = "widget Card {\n    Panel plate {\n        Label caption text=\"Card\"\n    }\n}\n";
    let files: Vec<(String, String)> = vec![("widgets/card.gogo".to_string(), card.to_string())];
    let compiled = compile("uses \"widgets/card.gogo\"\n\nView page {\n    Label own text=\"Own\"\n    Card first\n}\n", &move |path: &str| files.iter().find(|(name, _)| name == path).map(|(_, text)| text.clone()));
    let page = &compiled.page;
    let at = |name: &str| page.find(name).unwrap_or_else(|| panic!("the page has `{name}`"));
    assert_eq!((compiled.file_of(at("own")), page.nodes[at("own").index()].line), (None, 4));
    let caption = at("first/caption");
    assert_eq!((compiled.file_of(caption), page.nodes[caption.index()].line), (Some("widgets/card.gogo"), 3));
}

#[test]
fn a_line_of_the_page_names_no_file() {
    let found = diags("View page {\n    Label title colour=red\n}\n", &[]);
    assert_eq!(place_of(&found, "G2001"), (String::new(), 2));
}

#[test]
fn a_wrong_word_in_a_widgets_body_names_the_widgets_file() {
    let card = "widget Card {\n    Panel plate {\n        Label caption colour=red\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2001"), ("widgets/card.gogo".to_string(), 3));
}

#[test]
fn a_wrong_word_on_the_widgets_root_line_names_the_widgets_file() {
    let card = "widget Card {\n    Panel plate colour=red {\n        Label caption text=\"x\"\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2001"), ("widgets/card.gogo".to_string(), 2));
}

#[test]
fn a_wrong_word_on_the_line_that_uses_a_widget_names_the_page() {
    let card = "widget Card {\n    Panel plate {\n        Label caption text=\"x\"\n    }\n}\n";
    let page = "uses \"widgets/card.gogo\"\n\nView page {\n    Card first colour=red\n}\n";
    let found = diags(page, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2001"), (String::new(), 4));
}

#[test]
fn what_the_page_puts_into_a_widgets_slot_names_the_page() {
    // The slot sits under a node of the widget's file, two lines deep.
    let card = "widget Card {\n    Panel plate {\n        Column inner {\n            slot\n        }\n    }\n}\n";
    let page = "uses \"widgets/card.gogo\"\n\nView page {\n    Card first {\n        Label inside colour=red\n    }\n}\n";
    let found = diags(page, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2001"), (String::new(), 5));
}

/// The case that was met: a widget moves an item into a seat that is
/// not there, in its own `when screen.…` block.
#[test]
fn a_widgets_own_screen_block_names_the_widgets_file() {
    let card = "widget Card {\n    when screen.landscape {\n        caption.seat = nowhere\n    }\n    Panel plate {\n        Label caption text=\"x\"\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G1016"), ("widgets/card.gogo".to_string(), 3));
}

#[test]
fn a_style_from_another_file_names_that_file() {
    let theme = "style Loud {\n    when held colour=red\n}\n";
    let page = "uses \"styles/theme.gogo\"\n\nView page {\n    Button go .Loud text=\"go\"\n}\n";
    let found = diags(page, &[("styles/theme.gogo", theme)]);
    assert_eq!(place_of(&found, "G2001"), ("styles/theme.gogo".to_string(), 2));
}

/// A state word no control raises, in a style's `when`: the `when`
/// block refuses it as it is read, and a second check refuses it once
/// the tree stands. Both name the style's file.
#[test]
fn a_wrong_state_word_in_a_style_names_the_styles_file_both_times() {
    let theme = "style Loud {\n    when nosuchstate background=#FF0000FF\n}\n";
    let page = "uses \"styles/theme.gogo\"\n\nView page {\n    Button go .Loud text=\"go\"\n}\n";
    let found = diags(page, &[("styles/theme.gogo", theme)]);
    let refused: Vec<&Diagnostic> = found.iter().filter(|d| d.code == "G0036").collect();
    assert_eq!(refused.len(), 2, "{found:#?}");
    assert!(refused.iter().all(|d| d.file == "styles/theme.gogo" && d.line == 2), "{found:#?}");
}

/// A style written for one kind of control (`for=Button`) has its state
/// words checked once the tree stands, with no wearer in sight.
#[test]
fn a_wrong_state_word_in_a_style_for_one_kind_names_the_styles_file() {
    let theme = "style Loud for=Button {\n    when nosuchstate background=#FF0000FF\n}\n";
    let page = "uses \"styles/theme.gogo\"\n\nView page {\n    Label title text=\"x\"\n}\n";
    let found = diags(page, &[("styles/theme.gogo", theme)]);
    let refused: Vec<&Diagnostic> = found.iter().filter(|d| d.code == "G0036").collect();
    assert!(!refused.is_empty() && refused.iter().all(|d| d.file == "styles/theme.gogo" && d.line == 2), "{found:#?}");
}

#[test]
fn a_line_that_does_not_parse_names_its_file() {
    let card = "widget Card {\n    Panel plate {\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    let unclosed: Vec<&Diagnostic> = found.iter().filter(|d| d.code == "G0002").collect();
    assert!(!unclosed.is_empty() && unclosed.iter().all(|d| d.file == "widgets/card.gogo"), "{found:#?}");
    assert!(!found.iter().any(|d| d.message.starts_with("widgets/card.gogo:")), "the file is said once, not in the words too: {found:#?}");
}

#[test]
fn a_file_used_by_a_used_file_names_itself() {
    let card = "uses \"inner.gogo\"\nwidget Card {\n    Panel plate {\n        Inner part\n    }\n}\n";
    let inner = "widget Inner {\n    Label word colour=red\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card), ("widgets/inner.gogo", inner)]);
    assert_eq!(place_of(&found, "G2001"), ("widgets/inner.gogo".to_string(), 2));
}

/// A check that runs once the whole tree stands (a margin on a child of
/// a Column) names the file the child was written in.
#[test]
fn a_check_of_the_built_tree_names_the_file_the_node_is_in() {
    let card = "widget Card {\n    Column plate {\n        Label caption text=\"x\", margin_left=4\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G1014"), ("widgets/card.gogo".to_string(), 3));
}

/// A diagnostic in words is one line with its place first, as a person
/// and a tool read it: `file:line: error Gxxxx: <message>`, the page by
/// the name it is given.
///
/// Red when the file or the line goes elsewhere in the line, or a line of
/// the page is shown with no file.
#[test]
fn the_words_of_a_diagnostic_say_the_file_and_the_line_first() {
    let card = "widget Card {\n    Panel plate {\n        Label caption colour=red\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    let shown: String = found.iter().find(|d| d.code == "G2001").map(|d| d.to_text("page.gogo")).unwrap_or_default();
    assert!(shown.starts_with("widgets/card.gogo:3: error G2001: "), "{shown}");
    let own: Vec<Diagnostic> = diags("View page {\n    Label title colour=red\n}\n", &[]);
    assert!(own[0].to_text("page.gogo").starts_with("page.gogo:2: error G2001: "), "{own:?}");
    let no_line: Diagnostic = Diagnostic::warning("G1021", 0, "why");
    assert_eq!(no_line.to_text("page.gogo"), "page.gogo: warning G1021: why");
}

/// A widget's top box is a line of the widget's file, as each of its
/// boxes is: an error on it, and a pick of it, lead to that line.
///
/// Red when the top box names the file that places the widget with a
/// line of the widget's own file.
#[test]
fn a_widgets_top_box_names_the_widgets_file() {
    let card = "widget Card {\n    Run part\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2028"), ("widgets/card.gogo".to_string(), 2));
    let card = "widget Card {\n    Panel plate {\n        Label caption text=\"Card\"\n    }\n}\n";
    let files: Vec<(String, String)> = vec![("widgets/card.gogo".to_string(), card.to_string())];
    let compiled = compile(PAGE, &move |path: &str| files.iter().find(|(name, _)| name == path).map(|(_, text)| text.clone()));
    let first = compiled.page.find("first").expect("the page has the widget's top box");
    assert_eq!((compiled.file_of(first), compiled.page.nodes[first.index()].line), (Some("widgets/card.gogo"), 2));
}

/// A word that the line placing a widget writes onto its top box names
/// that line's file, the page, though the box is the widget's.
///
/// Red when it names the widget's file with the page's line.
#[test]
fn a_cell_word_on_the_line_that_places_a_widget_names_the_page() {
    let card = "widget Card {\n    Panel plate {\n        Label caption text=\"x\"\n    }\n}\n";
    let page = "uses \"widgets/card.gogo\"\n\nView page {\n    Card first col_span=2\n}\n";
    let found = diags(page, &[("widgets/card.gogo", card)]);
    assert_eq!(place_of(&found, "G2002"), (String::new(), 4));
}

/// A message that points at a second line names it as `file:line` too,
/// in the file that line is in; a line of the page by the name the
/// compile gives the page.
///
/// Red when a second line is named by its number alone.
#[test]
fn a_second_line_in_a_message_names_its_file() {
    let card = "widget Card {\n    Column inner {\n        slot\n        slot\n    }\n}\n";
    let found = diags(PAGE, &[("widgets/card.gogo", card)]);
    let twice: &Diagnostic = found.iter().find(|d| d.code == "G5004").expect("a second default slot is refused");
    assert_eq!((twice.file.as_str(), twice.line), ("widgets/card.gogo", 4));
    assert!(twice.message.contains("the default slot at widgets/card.gogo:3;"), "{}", twice.message);
    let page = "View page {\n    Button go text=\"x\" {\n        when held font_size=12\n        when held font_size=14\n    }\n}\n";
    let found: Vec<Diagnostic> = compile_with(page, &|_| None, CompileOptions { source_name: "page.gogo", ..CompileOptions::default() }).diags;
    let both: &Diagnostic = found.iter().find(|d| d.code == "G0054").unwrap_or_else(|| panic!("two blocks setting one word are refused: {found:#?}"));
    assert!(both.message.contains("(at page.gogo:3 and page.gogo:4)"), "{}", both.message);
    let page = "View page {\n    Label t text=\"x\"\n}\ntransition t.opacity duration=0.2\ntransition t.opacity duration=0.3\n";
    let found: Vec<Diagnostic> = compile_with(page, &|_| None, CompileOptions { source_name: "page.gogo", ..CompileOptions::default() }).diags;
    let again: &Diagnostic = found.iter().find(|d| d.code == "G3008").unwrap_or_else(|| panic!("a second timing is refused: {found:#?}"));
    assert_eq!(again.line, 5);
    assert!(again.message.contains("already timed by the transition at page.gogo:4 "), "{}", again.message);
}
