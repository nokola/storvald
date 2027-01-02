//! The text that a file gives a Document on its own line (`text=`): Markdown in
//! `rich"""…"""`, plain text in quotes (docs/todo-gogo-tools.md, GT121).
#![cfg(feature = "markdown")]

use std::sync::Arc;

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, KeptFrame, KeyId, Locale, Page, StrId, ThemeName, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A page value by its name, as a build's own code has it.
#[derive(Clone, Copy)]
struct PageValue(StrId);

impl ThemeName for PageValue {
    fn id(self) -> StrId {
        self.0
    }
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    /// A page whose Document `help` has `words` on its line.
    fn new(words: &str) -> Fx {
        let c = compile(&format!("$body = \"One *star*\"\nView v {{\n    Document help width=fill, height=fill, {words}\n}}\n"), &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() }
    }

    /// What each block shows in the next frame.
    fn shown(&mut self) -> Vec<String> {
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        self.draws.iter().filter_map(|draw| if let Draw::RichText { rich, .. } = draw { Some(self.page.rich(*rich).text().to_string()) } else { None }).collect()
    }

    fn help(&self) -> gogo_ui::NodeId {
        self.page.find("help").expect("the Document")
    }
}

const HELP: &str = "text=rich\"\"\"\n        # Changes\n        Words, **bold** ones.\n\n        ```rust\n        fn main() { }\n        ```\n        \"\"\"";

/// A Document shows the Markdown of its line in its first frame, a brace in code
/// as it is written, and plain text with its stars.
///
/// Red when a help page is empty until code writes its text, or when the text has
/// the file's indent, which makes it all one block of code.
#[test]
fn a_document_shows_the_text_of_its_line() {
    let mut markdown: Fx = Fx::new(HELP);
    assert_eq!(markdown.rt.source_of(markdown.help()).map(|text| text.starts_with("# Changes\nWords")), Some(true), "before the first frame");
    assert_eq!(markdown.shown(), ["Changes", "Words, bold ones.", "fn main() { }"]);
    assert_eq!(Fx::new("text=rich\"2 * 3 is [six], {in all\"").shown(), ["2 * 3 is [six], {in all"], "as a `.md` file shows it");
    assert_eq!(Fx::new("text=\"One *star*\"").shown(), ["One *star*"]);
    assert_eq!(Fx::new("text=$body").shown(), ["One *star*"]);
}

/// Code adds to the text of the line, or writes another in its place, which then
/// stays in any language.
///
/// Red when the file's text comes back over a file that the person opened.
#[test]
fn a_text_that_code_writes_takes_its_place() {
    let mut fx: Fx = Fx::new("text=rich\"One\"");
    let help = fx.help();
    fx.rt.append_markdown(&mut fx.page, help, "\n\nTwo");
    assert_eq!(fx.shown(), ["One", "Two"]);
    fx.rt.set_markdown(&mut fx.page, help, "Code's");
    fx.rt.set_locale(None);
    assert_eq!(fx.shown(), ["Code's"]);
    fx.rt.set_markdown(&mut fx.page, help, "");
    fx.rt.set_locale(None);
    assert_eq!(fx.shown(), [""; 0], "an empty text is code's too");
}

/// The text follows the language, and a page value that code writes.
#[test]
fn the_text_of_the_line_follows_the_language() {
    let mut fx: Fx = Fx::new("text=rich\"# Help\"/help");
    assert_eq!(fx.shown(), ["Help"]);
    static KEYS: &[(&str, &str)] = &[("help", "# Help")];
    fx.rt.set_locale(Some(Arc::new(Locale::build(KEYS, &[(KeyId::new(0), "# Hilfe\n\nMehr")]))));
    assert_eq!(fx.shown(), ["Hilfe", "Mehr"]);
    fx.rt.set_locale(None);
    assert_eq!(fx.shown(), ["Help"]);
    let mut of_value: Fx = Fx::new("text=$body");
    let body: PageValue = PageValue(of_value.page.intern_lookup("body"));
    of_value.rt.set_theme_text(&mut of_value.page, body, "Another");
    assert_eq!(of_value.shown(), ["Another"]);
}

/// What a Document's line cannot have says what to do.
#[test]
fn a_text_that_a_document_cannot_take_is_refused() {
    let codes = |source: &str| -> Vec<(String, String)> { compile(source, &|_| None).diags.iter().map(|diag| (diag.code.clone(), diag.message.clone())).collect() };
    for (source, code, says) in [
        ("View v { Document d height=90, text=rich\"See {save}\" }", "G2041", "`{save}`"),
        ("View v { Document d height=90, text=rich\"See {$save}\" }", "G2041", "`{$save}`"),
        ("View v { Document d height=90, text=rich\"See [this](save)\" }", "G2041", "`[…](save)`"),
        ("View v { Document d height=90, text=rich\"2 * 3\\nis six\" }", "G2026", "three quotes"),
        ("View v { Document d height=90, text=rich\"![lake](https://example.com/lake.jpg)\" }", "G2026", "https://example.com/lake.jpg"),
        ("View v { Document d height=90, text=\"a\" { when hovered text=\"b\" } }", "G2041", "in a `when`"),
        ("View v { Column { repeat rows by $item.id { Document d height=90, text=\"a\" } } }", "G2041", "row of a `repeat`"),
        ("View v { Document d height=90, text=$nothing }", "G6001", "$nothing"),
        ("View v { Button b text=rich\"a\" }", "G2025", "a Label or a Document"),
    ] {
        let said = codes(source);
        assert!(said.iter().any(|(had, message)| had == code && message.contains(says)), "{source}: {said:#?}");
    }
}
