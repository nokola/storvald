//! How a string is read: opened with one quote, or with three or more
//! and ended at as many; a string of three or more over several lines
//! read as one text (`gogo-spec.md` "Values").

use gogo_ui::diag::Diagnostic;
use gogo_ui::lexer::{Tok, Token, lex};
use gogo_ui::{NodeId, Page, Runtime};

/// The tokens of `source` and its diagnostics.
fn tokens(source: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut diags: Vec<Diagnostic> = Vec::new();
    let tokens: Vec<Token> = lex(source, &mut diags);
    (tokens, diags)
}

/// The text and key of the one string in `source`, which reads with no
/// diagnostic.
fn string(source: &str) -> (String, Option<String>) {
    let (tokens, diags) = tokens(source);
    assert!(diags.is_empty(), "{source}: {diags:#?}");
    let strings: Vec<(String, Option<String>)> = tokens
        .into_iter()
        .filter_map(|token| match token.tok {
            Tok::Str { text, key } => Some((text, key)),
            _ => None,
        })
        .collect();
    assert_eq!(strings.len(), 1, "{source}: one string");
    strings.into_iter().next().expect("one string")
}

/// The codes of the diagnostics of `source`.
fn codes(source: &str) -> Vec<String> {
    tokens(source).1.into_iter().map(|diag| diag.code.to_string()).collect()
}

/// A string of one quote reads as before, its escapes included, and `""`
/// is the empty string.
///
/// Red when a string of one quote is read by the rule of three.
#[test]
fn a_string_of_one_quote_reads_as_before() {
    assert_eq!(string(r#"text="Paint""#), ("Paint".to_string(), None));
    assert_eq!(string(r#"text="new stroke"/newStroke"#), ("new stroke".to_string(), Some("newStroke".to_string())));
    assert_eq!(string(r#"text="say \"hi\"\n\tback\\""#).0, "say \"hi\"\n\tback\\");
    assert_eq!(string(r#"text="""#), (String::new(), None));
    assert_eq!(string(r#"text=""/_"#), (String::new(), Some("_".to_string())));
}

/// Three quotes or more: quotes fewer than opened are text, so a quote
/// needs no escape.
///
/// Red when a quote inside a string of three ends it.
#[test]
fn a_string_of_three_quotes_or_more_holds_fewer_quotes_as_text() {
    assert_eq!(string(r#"text="""Say "hi" now"""/sayHi"#), ("Say \"hi\" now".to_string(), Some("sayHi".to_string())));
    assert_eq!(string("text=\"\"\"\"a \"\"\" b\"\"\"\"").0, "a \"\"\" b");
    assert_eq!(string(r#"text="""ends with "x" """"#).0, "ends with \"x\" ");
}

/// A string of three quotes over several lines reads as one text: a line
/// end with the next line's indent is one space, an empty line is a line
/// break, and the line ends after the opening quotes and before the
/// closing ones are dropped, with the closing line's indent. The key
/// after it is read, and the lines after it keep their numbers.
///
/// Red when a line end or an indent stays in the text, an empty line is
/// a space, or the line count skips the string's lines.
#[test]
fn a_string_of_three_quotes_goes_over_several_lines() {
    let source: &str = "Label terms text=\"\"\"\n    By continuing you accept   \n    the terms.\n\n    Saved to notes.\n\"\"\"/acceptTerms\nLabel next\n";
    let (tokens, diags) = tokens(source);
    assert!(diags.is_empty(), "{diags:#?}");
    let (text, key, line): (String, Option<String>, u32) = tokens
        .iter()
        .find_map(|token| match &token.tok {
            Tok::Str { text, key } => Some((text.clone(), key.clone(), token.line)),
            _ => None,
        })
        .expect("one string");
    assert_eq!(text, "By continuing you accept the terms.\nSaved to notes.");
    assert_eq!(key.as_deref(), Some("acceptTerms"));
    assert_eq!(line, 1, "the string's token carries the line it starts on");
    let next: u32 = tokens.iter().find(|token| token.tok == Tok::Ident { word: "next".to_string(), opacity: None, pos: None }).expect("the next label").line;
    assert_eq!(next, 7);
}

/// The words on the opening line keep what follows the quotes, and the
/// words on the closing line keep what comes before them.
///
/// Red when the opening line's words are taken for an indent, or the
/// closing line's last space is dropped.
#[test]
fn words_on_the_opening_and_closing_lines_are_kept() {
    assert_eq!(string("text=\"\"\"Saved to\n      notes. \"\"\"").0, "Saved to notes. ");
    assert_eq!(string("text=\"\"\" Saved\n  to\"\"\"").0, " Saved to");
    assert_eq!(string("text=\"\"\"\n\n  after an empty line\n\"\"\"").0, "\nafter an empty line");
}

/// `\{`, `\}`, `\*`, `\[` and `\]` are their own letters in every
/// string.
///
/// Red when one of them is an unknown escape.
#[test]
fn the_marks_of_a_rich_string_escape_in_every_string() {
    assert_eq!(string(r#"text="\{a\} \*b\* \[c\]""#).0, "{a} *b* [c]");
    assert_eq!(string(r#"text="""\{a\} "q" \*b\*""""#).0, "{a} \"q\" *b*");
}

/// A string of one quote ends on its line (G0003), more quotes in a row
/// than opened a string are an error (G0089), and an unknown escape is
/// one (G0004).
///
/// Red when a string of one quote runs on to the next line, or four
/// quotes close a string of three with a quote left over as text.
#[test]
fn a_string_that_does_not_end_is_an_error() {
    assert_eq!(codes("text=\"no end\nLabel next"), ["G0003"]);
    assert_eq!(codes("text=\"\"\"no end"), ["G0003"]);
    assert_eq!(codes(r#"text="""a"""""#), ["G0089"]);
    assert_eq!(codes(r#"text="\q""#), ["G0004"]);
}

/// A Label whose text is written over several lines shows it as one
/// text, and the file around it builds.
///
/// Red when the page's text keeps the source's line ends.
#[test]
fn a_label_shows_a_text_written_over_several_lines() {
    let source: &str = "View v {\n    Label words text=\"\"\"\n        Saved to your\n        documents.\n    \"\"\"\n    Label after text=\"x\"\n}\n";
    let compiled = gogo_ui::compile(source, &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let page: Page = compiled.page;
    let rt: Runtime = Runtime::new(&page);
    let words: NodeId = page.find("words").expect("words");
    assert_eq!(rt.text_of(&page, words), Some("Saved to your documents."));
    let after: NodeId = page.find("after").expect("after");
    assert_eq!(rt.text_of(&page, after), Some("x"));
}
