//! Prints tokens with the spaces rustc puts between them: `stringify!(a+b ,c)`
//! is "a+b, c".
//!
//! Follows `pprust/state.rs` of rustc_ast_pretty (MIT or Apache-2.0), without
//! its line breaks in a long text.

use hir_expand::tt::{Delimiter, DelimiterKind, Ident, IdentKind, Leaf, Punct, Spacing, TokenTreesView, TtElement};
use span::{Edition, Span};
use syntax::SyntaxKind;

/// The operators of more than one letter.
const LONG_OPERATORS: [&str; 25] = [
    "<<=", ">>=", "...", "..=", "::", "->", "<-", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=",
    "^=", "&=", "|=", "<<", ">>", "..",
];

/// A token as rustc counts them, or a group with everything in it.
struct Printed {
    text: String,
    kind: Kind,
    first: Span,
    last: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Name { is_reserved: bool },
    Operator,
    Literal,
    Group(DelimiterKind),
}

pub fn print_tokens(tokens: TokenTreesView<'_>) -> String {
    let tokens: Vec<Printed> = read(tokens);
    let mut text = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if let Some(before) = index.checked_sub(1).map(|index| &tokens[index])
            && needs_space(before, token)
        {
            text.push(' ');
        }
        text.push_str(&token.text);
    }
    text
}

fn read(tokens: TokenTreesView<'_>) -> Vec<Printed> {
    let mut read: Vec<Printed> = Vec::with_capacity(tokens.len());
    let mut puncts: Vec<Punct> = Vec::new();
    for token in tokens.iter() {
        if !matches!(token, TtElement::Leaf(Leaf::Punct(_))) {
            add_operators(&mut read, &mut puncts);
        }
        match token {
            TtElement::Leaf(Leaf::Punct(punct)) => {
                let goes_on: bool = punct.spacing == Spacing::Joint;
                puncts.push(punct);
                if !goes_on {
                    add_operators(&mut read, &mut puncts);
                }
            }
            TtElement::Leaf(Leaf::Ident(name)) => add_name(&mut read, &name),
            TtElement::Leaf(Leaf::Literal(literal)) => {
                read.push(Printed { text: literal.to_string(), kind: Kind::Literal, first: literal.span, last: literal.span });
            }
            TtElement::Subtree(group, inside) => read.push(group_of(group.delimiter, inside.remaining())),
        }
    }
    add_operators(&mut read, &mut puncts);
    read
}

/// Puts signs that stand together into operators: `&&&` is `&&` and `&`.
fn add_operators(read: &mut Vec<Printed>, puncts: &mut Vec<Punct>) {
    let signs: String = puncts.iter().map(|punct| punct.char).collect();
    let mut at: usize = 0;
    while at < puncts.len() {
        // Every sign is one byte long.
        let long: Option<&&str> = LONG_OPERATORS.iter().find(|operator| signs[at..].starts_with(**operator));
        let length: usize = long.map_or(1, |operator| operator.len());
        let (first, last) = (puncts[at].span, puncts[at + length - 1].span);
        read.push(Printed { text: signs[at..at + length].to_owned(), kind: Kind::Operator, first, last });
        at += length;
    }
    puncts.clear();
}

fn add_name(read: &mut Vec<Printed>, name: &Ident) {
    // A lifetime comes as `'` and its name.
    if let Some(quote) = read.last_mut()
        && quote.kind == Kind::Operator
        && quote.text == "'"
    {
        quote.text.push_str(name.sym.as_str());
        quote.kind = Kind::Literal;
        quote.last = name.span;
        return;
    }
    let is_word: bool = matches!(name.kind, IdentKind::Raw) || SyntaxKind::from_keyword(name.sym.as_str(), Edition::LATEST).is_none();
    read.push(Printed { text: name.to_string(), kind: Kind::Name { is_reserved: !is_word }, first: name.span, last: name.span });
}

fn group_of(delimiter: Delimiter, inside: TokenTreesView<'_>) -> Printed {
    let (first, last) = (delimiter.open, delimiter.close);
    // Around an expression that a macro was given, rust-analyzer puts `(` and
    // `)` that nobody wrote. Both are at the same place.
    let is_written: bool = first != last;
    let text: String = print_tokens(inside);
    let text: String = match delimiter.kind {
        DelimiterKind::Parenthesis if is_written => format!("({text})"),
        DelimiterKind::Parenthesis | DelimiterKind::Invisible => text,
        DelimiterKind::Bracket => format!("[{text}]"),
        DelimiterKind::Brace => match inside.first_span() {
            Some(next) if !is_side_by_side(first, next) => format!("{{ {text} }}"),
            _ => format!("{{{text}}}"),
        },
    };
    let kind: DelimiterKind = if is_written { delimiter.kind } else { DelimiterKind::Invisible };
    Printed { text, kind: Kind::Group(kind), first, last }
}

/// Whether nothing is between two tokens in the source. What a macro's own
/// text puts together does not count.
fn is_side_by_side(left: Span, right: Span) -> bool {
    let is_written: bool = left.ctx.is_root() && right.ctx.is_root();
    is_written && left.anchor == right.anchor && left.range.end() == right.range.start()
}

fn needs_space(left: &Printed, right: &Printed) -> bool {
    let is_name = |token: &Printed| matches!(token.kind, Kind::Name { .. });
    if is_side_by_side(left.last, right.first) {
        return is_name(left) && is_name(right);
    }
    match (left.kind, right.kind) {
        // `x.y`
        (Kind::Operator, kind) if left.text == "." && kind != Kind::Operator => false,
        // `$e`
        (Kind::Operator, Kind::Name { .. }) if left.text == "$" => false,
        // `x,` `x;` `x.y`
        (kind, Kind::Operator) if kind != Kind::Operator && [",", ";", "."].contains(&right.text.as_str()) => false,
        // `println!`, but `if !x`
        (Kind::Name { is_reserved: false }, Kind::Operator) if right.text == "!" => false,
        // `f(3)`, but `let (a, b)`
        (Kind::Name { is_reserved }, Kind::Group(DelimiterKind::Parenthesis)) => {
            is_reserved && !["fn", "Self", "pub"].contains(&left.text.as_str())
        }
        // `#[derive]`
        (Kind::Operator, Kind::Group(DelimiterKind::Bracket)) if left.text == "#" => false,
        _ => true,
    }
}
