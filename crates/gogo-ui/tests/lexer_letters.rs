//! How the lexer reads letters of more than one byte: a no-break space
//! between words, a word joiner, and letters such as `é` or `日本` in
//! strings, comments and where no rule reads them (`gogo-spec.md`
//! "Values").
//!
//! Needed because the lexer counts bytes: a letter of more than one byte
//! must be stepped over whole, never read from inside.

use gogo_ui::diag::Diagnostic;
use gogo_ui::lexer::{Tok, Token, lex};

/// The tokens of `source` and its diagnostics.
fn tokens(source: &str) -> (Vec<Tok>, Vec<Diagnostic>) {
    let mut diags: Vec<Diagnostic> = Vec::new();
    let tokens: Vec<Token> = lex(source, &mut diags);
    (tokens.into_iter().map(|token| token.tok).collect(), diags)
}

/// A word token, as a test writes it.
fn word(word: &str) -> Tok {
    Tok::Ident { word: word.to_string(), opacity: None, pos: None }
}

/// A plain string token, as a test writes it.
fn text(text: &str) -> Tok {
    Tok::Str { text: text.to_string(), key: None }
}

/// A no-break space (U+00A0) is a space between words.
///
/// Red when the lexer steps over it by one byte: the second byte reads
/// as an unexpected letter.
#[test]
fn a_no_break_space_is_a_space() {
    let (toks, diags) = tokens("Label\u{00A0}title\u{00A0}text=\"Hi\"");
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(toks, vec![word("Label"), word("title"), word("text"), Tok::Eq, text("Hi"), Tok::Eof]);
}

/// A word joiner (U+2060) is dropped wherever it is, inside a word
/// included.
///
/// Red when it is kept: the word splits in two, around an unexpected
/// letter.
#[test]
fn a_word_joiner_is_dropped() {
    let (toks, diags) = tokens("La\u{2060}bel text=\"a\u{2060}b\"");
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(toks, vec![word("Label"), word("text"), Tok::Eq, text("ab"), Tok::Eof]);
}

/// A string keeps its letters of more than one byte, next to escapes and
/// next to its closing quote, in strings of one quote and of three.
///
/// Red when a letter is cut where a run of plain letters ends.
#[test]
fn a_string_keeps_its_letters() {
    let (toks, diags) = tokens("a=\"é\\\"日本\" b=\"\"\"ü \"hi\" ü\"\"\" c=\"ß\"");
    assert!(diags.is_empty(), "{diags:#?}");
    let strings: Vec<Tok> = toks.into_iter().filter(|tok| matches!(tok, Tok::Str { .. })).collect();
    assert_eq!(strings, vec![text("é\"日本"), text("ü \"hi\" ü"), text("ß")]);
}

/// A letter of more than one byte after `\` is one unknown escape, named
/// whole.
///
/// Red when the escape takes one byte of it.
#[test]
fn an_escaped_letter_is_named_whole() {
    let (toks, diags) = tokens("a=\"x\\éy\"");
    let codes: Vec<&str> = diags.iter().map(|diag| diag.code.as_str()).collect();
    assert_eq!(codes, vec!["G0004"]);
    assert!(diags[0].message.contains("`\\é`"), "{}", diags[0].message);
    assert!(toks.contains(&text("xéy")), "{toks:?}");
}

/// A comment's letters are skipped to its line's end, and the next line
/// reads.
///
/// Red when the comment ends before its line does.
#[test]
fn a_comment_skips_its_letters() {
    let (toks, diags) = tokens("// é 日本 ü\nLabel");
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(toks, vec![Tok::Newline, word("Label"), Tok::Eof]);
}

/// A letter no rule reads is one error, named whole, and the line goes
/// on.
///
/// Red when the lexer steps over it by one byte: each of its bytes is an
/// error of its own.
#[test]
fn a_stray_letter_is_one_error() {
    let (toks, diags) = tokens("Label 日 text");
    let codes: Vec<&str> = diags.iter().map(|diag| diag.code.as_str()).collect();
    assert_eq!(codes, vec!["G0001"]);
    assert!(diags[0].message.contains("`日`"), "{}", diags[0].message);
    assert_eq!(toks, vec![word("Label"), word("text"), Tok::Eof]);
}
