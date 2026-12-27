//! Tokens for the gogo grammar (`gogo-spec.md` "Values" + "Grammar").
//! Value suffixes (`/key` after a string, `@pos` after a color) are
//! attached here so the parser sees one token per value.

use std::borrow::Cow;

use crate::diag::Diagnostic;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// A bare word, possibly dotted (`screen.wide`, `a.b.c`) or with `:`
    /// (`on:activate`). `pos` is the `@` suffix a palette name may carry.
    /// `opacity` is None from the lexer: the parser writes it for the
    /// color of an `alpha(…)`.
    Ident { word: String, opacity: Option<f32>, pos: Option<f32> },
    /// `animals[12]` — a word with a whole number in brackets attached
    /// (no space): one cell of a grid atlas.
    Index { word: String, index: u32 },
    /// `.Style` (a dot after whitespace).
    Style(String),
    /// `$name` with an optional attached path (`$task.id`). `opacity`: as
    /// `Ident`'s.
    Ref { name: String, opacity: Option<f32>, pos: Option<f32> },
    Str { text: String, key: Option<String> },
    /// `rich"…"`: a sentence read for its marks (`crate::sentence`). Its
    /// letters are kept as written, escapes included: the sentence's
    /// reader turns them into letters, so `\*` is a star and `*` a mark.
    Rich { text: String, key: Option<String> },
    /// A number with its unit (`""`, `epx`, `px`, `%`).
    Num { value: f32, unit: String },
    Size { w: Option<f32>, h: Option<f32> },
    /// `#RRGGBB[AA]` as bytes, plus suffixes.
    Color { rgba: [u8; 4], opacity: Option<f32>, pos: Option<f32> },
    Arrow,
    /// `..` — a range (`$min..$max`).
    DotDot,
    /// `+`, `-`, `*` and `/` between the two values of a calculation
    /// (`150 * $item.index`). A `-` that touches a digit is part of the
    /// number (`-4`), and `//` starts a comment.
    Plus,
    Minus,
    Star,
    Slash,
    /// `@0.24` after the `)` of an `alpha(…)`: a gradient stop's place.
    At(f32),
    Comma,
    Eq,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

struct Lexer<'a> {
    /// The source, read in place, by byte.
    ///
    /// Needed so a word, or a run of a string's letters, is copied as one
    /// slice: every mark of the grammar is one ASCII byte.
    text: &'a str,
    /// A byte offset into `text`. It steps over a letter of more than one
    /// byte by the letter's length, so a letter is never read from inside.
    pos: usize,
    line: u32,
    tokens: Vec<Token>,
    diags: &'a mut Vec<Diagnostic>,
}

pub fn lex(source: &str, diags: &mut Vec<Diagnostic>) -> Vec<Token> {
    // WORD JOINERs are stripped before lexing; NBSP is whitespace (spec).
    let text: Cow<str> = if source.contains('\u{2060}') { Cow::Owned(source.replace('\u{2060}', "")) } else { Cow::Borrowed(source) };
    let mut lx = Lexer { text: &text, pos: 0, line: 1, tokens: Vec::new(), diags };
    lx.run();
    lx.tokens
}

/// A rich string (`rich"""…"""`) of three or more quotes that goes over
/// several lines, as Markdown reads it: its lines kept, the indent its
/// lines share taken off, a line's deeper indent kept.
///
/// Needed because Markdown's blocks are lines: a heading or an item of a
/// list starts a line, and an item one list deeper is indented more. The
/// build makes one line of a text that has no block (`Compiler::sentence`),
/// as `fold_lines` does.
///
/// A line end right after the opening quotes is dropped, and so is the
/// last one, with its indent, before the closing quotes. Spaces at the
/// end of a line are dropped. A string on one line is as written.
fn keep_lines(raw: String) -> String {
    if !raw.contains('\n') {
        return raw;
    }
    let mut lines: Vec<&str> = raw.split('\n').collect();
    let has_opening_line_end: bool = lines[0].trim().is_empty();
    if has_opening_line_end {
        lines.remove(0);
    }
    let has_closing_line_end: bool = lines.len() > 1 && lines[lines.len() - 1].trim().is_empty();
    if has_closing_line_end {
        lines.pop();
    }
    // The words on the opening line keep what follows the quotes; the
    // lines under it share an indent, which is no part of the text.
    let first_indented: usize = if has_opening_line_end { 0 } else { 1 };
    let indent: usize = lines.iter().skip(first_indented).filter(|line| !line.trim().is_empty()).map(|line| line.len() - line.trim_start().len()).min().unwrap_or(0);
    let mut text: String = String::with_capacity(raw.len());
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        let line: &str = if index < first_indented || line.trim().is_empty() { line } else { line.get(indent..).unwrap_or_else(|| line.trim_start()) };
        text.push_str(line.trim_end());
    }
    text
}

/// The letters of a string of three or more quotes that goes over
/// several lines, as one text: a line end with the next line's indent is
/// one space, and an empty line is a line break (`\n`).
///
/// Needed so a long sentence can be written over several lines and read
/// as it would be said, its indent no part of it.
///
/// A line end right after the opening quotes is dropped, and so is the
/// last one, with its indent, before the closing quotes. Spaces at the
/// end of a line are dropped. A string on one line is as written.
fn fold_lines(raw: String) -> String {
    if !raw.contains('\n') {
        return raw;
    }
    let mut lines: Vec<&str> = raw.split('\n').collect();
    let has_opening_line_end: bool = lines[0].trim().is_empty();
    if has_opening_line_end {
        lines.remove(0);
    }
    let has_closing_line_end: bool = lines.len() > 1 && lines[lines.len() - 1].trim().is_empty();
    if has_closing_line_end {
        lines.pop();
    }
    let last: usize = lines.len() - 1;
    let mut text: String = String::with_capacity(raw.len());
    // At the text's start, and after a line break: no space before the
    // next line's words.
    let mut is_after_break: bool = true;
    for (index, line) in lines.iter().enumerate() {
        // The words on the opening line keep what follows the quotes; a
        // line under it starts after its indent.
        let line: &str = if index == 0 && !has_opening_line_end { line } else { line.trim_start() };
        let line: &str = if index < last || has_closing_line_end { line.trim_end() } else { line };
        if line.is_empty() {
            text.push('\n');
            is_after_break = true;
            continue;
        }
        if !is_after_break {
            text.push(' ');
        }
        text.push_str(line);
        is_after_break = false;
    }
    text
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `c` is read as a letter of a part's `id` written without
/// quotes, to say that the id wants them (`Lexer::unquoted_part_id`):
/// what SVG editors write in an id and gogo does not take in a word.
fn is_in_unquoted_id(c: char) -> bool {
    is_ident_char(c) || c == '-' || !c.is_ascii() && c.is_alphanumeric()
}

/// How many bytes the word at the end of `text` is long.
fn word_len_after(text: &str) -> usize {
    text.bytes().rev().take_while(|b| IS_WORD_BYTE[*b as usize]).count()
}

/// `is_ident_char` for each byte, so a word's end is found with one read
/// a byte. Needed because the test on its own costs a chain of compares
/// a byte, and words are most of a `.gogo` file.
const IS_WORD_BYTE: [bool; 256] = {
    let mut table: [bool; 256] = [false; 256];
    let mut byte: usize = 0;
    while byte < 256 {
        table[byte] = (byte as u8).is_ascii_alphanumeric() || byte == b'_' as usize;
        byte += 1;
    }
    table
};

impl<'a> Lexer<'a> {
    fn peek(&self) -> char {
        self.char_at(self.pos)
    }

    /// The letter `offset` bytes past the cursor.
    ///
    /// `offset` counts bytes: use it only past ASCII letters, as the
    /// grammar's marks are.
    fn peek_at(&self, offset: usize) -> char {
        self.char_at(self.pos + offset)
    }

    /// The letter starting at byte `at`.
    ///
    /// Needed so the rules read letters while the cursor counts bytes.
    ///
    /// Returns `'\0'` past the end, and U+FFFD inside a letter of more
    /// than one byte, which no rule of the grammar matches.
    fn char_at(&self, at: usize) -> char {
        match self.text.as_bytes().get(at) {
            None => '\0',
            Some(&b) if b < 0x80 => b as char,
            Some(_) => self.text.get(at..).and_then(|rest| rest.chars().next()).unwrap_or('\u{FFFD}'),
        }
    }

    fn push(&mut self, tok: Tok) {
        self.tokens.push(Token { tok, line: self.line });
    }

    fn error(&mut self, code: &str, message: String) {
        self.diags.push(Diagnostic::error(code, self.line, message));
    }

    fn run(&mut self) {
        while self.pos < self.text.len() {
            let c = self.peek();
            match c {
                '\n' => {
                    self.push(Tok::Newline);
                    self.line += 1;
                    self.pos += 1;
                }
                ' ' | '\t' | '\r' | '\u{00A0}' => self.pos += c.len_utf8(),
                '/' if self.peek_at(1) == '/' => {
                    self.pos = self.text[self.pos..].find('\n').map_or(self.text.len(), |at| self.pos + at);
                }
                ';' => {
                    self.push(Tok::Newline);
                    self.pos += 1;
                }
                ',' => {
                    self.push(Tok::Comma);
                    self.pos += 1;
                }
                '=' => {
                    self.push(Tok::Eq);
                    self.pos += 1;
                }
                '{' => {
                    self.push(Tok::LBrace);
                    self.pos += 1;
                }
                '}' => {
                    self.push(Tok::RBrace);
                    self.pos += 1;
                }
                '[' => {
                    self.push(Tok::LBracket);
                    self.pos += 1;
                }
                ']' => {
                    self.push(Tok::RBracket);
                    self.pos += 1;
                }
                '(' => {
                    self.push(Tok::LParen);
                    self.pos += 1;
                }
                ')' => {
                    self.push(Tok::RParen);
                    self.pos += 1;
                }
                '-' if self.peek_at(1) == '>' => {
                    self.push(Tok::Arrow);
                    self.pos += 2;
                }
                '-' if self.peek_at(1).is_ascii_digit() || self.peek_at(1) == '.' => self.number(),
                // `min-width`: a name's parts are joined by `_`. No
                // calculation has a word on both sides of a minus.
                '-' if self.prev_is_ident() && is_ident_start(self.peek_at(1)) => {
                    self.error("G0001", "unexpected character `-` — a name is written with `_` (`min_width`)".to_string());
                    self.pos += 1;
                }
                '-' => {
                    self.push(Tok::Minus);
                    self.pos += 1;
                }
                '+' => {
                    self.push(Tok::Plus);
                    self.pos += 1;
                }
                '*' => {
                    self.push(Tok::Star);
                    self.pos += 1;
                }
                '/' => {
                    self.push(Tok::Slash);
                    self.pos += 1;
                }
                '@' if self.peek_at(1).is_ascii_digit() || self.peek_at(1) == '.' => {
                    self.pos += 1;
                    if let Some(place) = self.unit_suffix("a stop position", "`white@0.24`") {
                        self.push(Tok::At(place));
                    }
                }
                '"' => self.string(false),
                '#' => self.color(),
                '$' => self.reference(),
                '.' if self.peek_at(1) == '.' => {
                    self.push(Tok::DotDot);
                    self.pos += 2;
                }
                '.' if is_ident_start(self.peek_at(1)) => {
                    self.pos += 1;
                    let word = self.word();
                    self.push(Tok::Style(word));
                }
                _ if c.is_ascii_digit() || (c == '.' && self.peek_at(1).is_ascii_digit()) => self.number(),
                'x' if self.peek_at(1).is_ascii_digit() && !self.prev_is_ident() => {
                    // `x110` — a size with only a height.
                    self.pos += 1;
                    let h = self.digits().unwrap_or(0.0);
                    self.push(Tok::Size { w: None, h: Some(h) });
                }
                _ if is_ident_start(c) => self.ident(),
                _ => {
                    self.error("G0001", format!("unexpected character `{c}`"));
                    self.pos += c.len_utf8();
                }
            }
        }
        self.push(Tok::Eof);
    }

    fn prev_is_ident(&self) -> bool {
        self.pos > 0 && is_ident_char(self.text.as_bytes()[self.pos - 1] as char)
    }

    fn word(&mut self) -> String {
        let start = self.pos;
        let rest: &[u8] = &self.text.as_bytes()[start..];
        self.pos += rest.iter().position(|&b| !IS_WORD_BYTE[b as usize]).unwrap_or(rest.len());
        self.text[start..self.pos].to_string()
    }

    /// `[12]` right after `word`, up to and including the `]`.
    fn index(&mut self, word: String) {
        self.pos += 1;
        let start = self.pos;
        while self.peek().is_ascii_digit() {
            self.pos += 1;
        }
        let text: &'a str = self.text;
        let digits: &str = &text[start..self.pos];
        if digits.is_empty() || self.peek() != ']' {
            self.error("G2016", format!("`{word}[` — an atlas cell is a whole number in brackets right after the atlas name: `{word}[12]`"));
            // Skip to the `]` on this line so the rest of the line still parses.
            while !matches!(self.peek(), ']' | '\n' | '\0') {
                self.pos += 1;
            }
            if self.peek() == ']' {
                self.pos += 1;
            }
            self.push(Tok::Ident { word, opacity: None, pos: None });
            return;
        }
        self.pos += 1;
        match digits.parse::<u32>() {
            Ok(index) => self.push(Tok::Index { word, index }),
            Err(_) => {
                self.error("G2016", format!("`{word}[{digits}]` — the cell number is too large"));
                self.push(Tok::Ident { word, opacity: None, pos: None });
            }
        }
    }

    /// A word with attached `.path` segments, `:` (prop keys like
    /// `on:activate`) and `::` (a Rust path: `code crate::ui::Lamp`,
    /// `signal picked(crate::model::Pick)`), and a closing `.{a, b}`
    /// group — the property list of a `transition` target
    /// (`commandBar.{margin, opacity}`), kept in the word as
    /// `commandBar.{margin,opacity}` for the compiler to split.
    ///
    /// After `part` comes the `id` of an element of an SVG
    /// (`part.rays.rotate`), which need not be a word of gogo: one that
    /// is not goes in quotes (`part."left-eye".rotate`), and is kept in
    /// the word without them (`part.left-eye.rotate`).
    fn dotted_word(&mut self) -> String {
        let mut word = self.word();
        loop {
            let c = self.peek();
            let is_part_id_next: bool = c == '.' && (word == "part" || word.ends_with(".part"));
            if c == ':' && self.peek_at(1) == ':' && is_ident_start(self.peek_at(2)) {
                self.pos += 2;
                word.push_str("::");
                word.push_str(&self.word());
            } else if is_part_id_next && self.peek_at(1) == '"' {
                self.pos += 2;
                self.quoted_part_id(&mut word);
            } else if is_part_id_next && is_in_unquoted_id(self.peek_at(1)) && !is_ident_start(self.peek_at(1)) {
                // `part.1st`: an id that starts as no word does.
                self.pos += 1;
                self.unquoted_part_id(word.len(), &mut word);
            } else if (c == '.' || c == ':') && is_ident_start(self.peek_at(1)) {
                self.pos += 1;
                let dot_at: usize = word.len();
                word.push(c);
                word.push_str(&self.word());
                // `part.left-eye`: an id that goes on as no word does.
                if is_part_id_next && (!self.peek().is_ascii() && self.peek().is_alphanumeric() || self.peek() == '-' && is_in_unquoted_id(self.peek_at(1))) {
                    word.truncate(dot_at);
                    self.pos -= word_len_after(&self.text[..self.pos]);
                    self.unquoted_part_id(dot_at, &mut word);
                }
            } else if c == '.' && self.peek_at(1) == '{' {
                self.pos += 2;
                word.push_str(".{");
                self.property_group(&mut word);
                break;
            } else {
                break;
            }
        }
        word
    }

    /// The `id` of a part in quotes, from after the opening `"` up to
    /// and including the closing one: put after `word` as `.<id>`.
    ///
    /// The quotes hold the id as the SVG writes it, with no escapes, and
    /// end on their line.
    fn quoted_part_id(&mut self, word: &mut String) {
        let start: usize = self.pos;
        let rest: &str = &self.text[start..];
        let line_ends: usize = rest.find('\n').unwrap_or(rest.len());
        match rest[..line_ends].find('"') {
            // No id: the word is `part.<word>`, which the compiler
            // refuses with what a part's word is made of.
            Some(0) => self.pos += 1,
            Some(length) => {
                word.push('.');
                word.push_str(&rest[..length]);
                self.pos += length + 1;
            }
            None => {
                self.pos += line_ends;
                self.error("G4007", "the quotes around a part's `id` close on its line: `part.\"left-eye\".opacity`".to_string());
            }
        }
    }

    /// An `id` of a part that is no word of gogo and has no quotes, from
    /// its first letter on: an error that shows it in quotes, and the
    /// id put after `word` as `.<id>`, so the line gives this one error.
    fn unquoted_part_id(&mut self, word_ends: usize, word: &mut String) {
        debug_assert_eq!(word_ends, word.len());
        let start: usize = self.pos;
        let rest: &str = &self.text[start..];
        let length: usize = rest.char_indices().find(|(_, c)| !is_in_unquoted_id(*c)).map_or(rest.len(), |(at, _)| at);
        let id: &str = &rest[..length];
        word.push('.');
        word.push_str(id);
        self.pos += length;
        self.error("G4007", format!("`part.{id}`: an `id` that is no plain word goes in quotes — write `part.\"{id}\"`"));
    }

    /// The inside of a `.{a, b}` group, up to and including its `}`: the
    /// names comma-joined without spaces. The group stays on one line —
    /// a `{` that never closes there would swallow the next line's block.
    fn property_group(&mut self, word: &mut String) {
        let mut names: usize = 0;
        loop {
            while self.peek() == ' ' || self.peek() == '\t' {
                self.pos += 1;
            }
            let c = self.peek();
            if is_ident_start(c) {
                if names > 0 && !word.ends_with(',') {
                    self.error("G0001", "missing `,` between the names in `.{…}`".to_string());
                    word.push(',');
                }
                word.push_str(&self.word());
                names += 1;
            } else if c == ',' {
                self.pos += 1;
                word.push(',');
            } else if c == '}' {
                self.pos += 1;
                if names == 0 {
                    self.error("G0001", "`.{}` names no property — write `node.{opacity, margin}`".to_string());
                }
                word.push('}');
                return;
            } else {
                self.error("G0001", "a `.{…}` property group closes with `}` on its own line — `node.{margin, opacity}`".to_string());
                word.push('}');
                return;
            }
        }
    }

    /// The number at the cursor: digits with at most one `.`, a digit
    /// first. `1.2.3` and `.5` are errors (G0009), never a silent 0 — a
    /// length that reads as zero is invisible on screen. `0..1` stops
    /// before the range dots.
    fn digits(&mut self) -> Option<f32> {
        let start = self.pos;
        while self.peek().is_ascii_digit() || (self.peek() == '.' && self.peek_at(1) != '.') {
            self.pos += 1;
        }
        let source: &'a str = self.text;
        let text: &str = &source[start..self.pos];
        let shape_ok = text.starts_with(|c: char| c.is_ascii_digit()) && text.matches('.').count() <= 1;
        match text.parse::<f32>() {
            Ok(v) if shape_ok => Some(v),
            _ => {
                let hint = if text.starts_with('.') { format!(" — write `0{text}`") } else { String::new() };
                self.error("G0009", format!("bad number `{text}`{hint}"));
                None
            }
        }
    }

    /// An `@` suffix's number, which must sit in 0..1: `white@2` used to
    /// read as a stop past the end, silently. `None` = refused (already
    /// reported).
    fn unit_suffix(&mut self, what: &str, example: &str) -> Option<f32> {
        let start = self.pos;
        let v = self.digits()?;
        if (0.0..=1.0).contains(&v) {
            return Some(v);
        }
        let source: &'a str = self.text;
        let text: &str = &source[start..self.pos];
        self.error("G0008", format!("`@{text}` — {what} is 0..1 after `@` ({example})"));
        None
    }

    /// `@0.24` after a color.
    fn pos_suffix(&mut self) -> Option<f32> {
        if self.peek() == '@' && (self.peek_at(1).is_ascii_digit() || self.peek_at(1) == '.') {
            self.pos += 1;
            return self.unit_suffix("a stop position", "`white@0.24`");
        }
        None
    }

    fn ident(&mut self) {
        let word = self.dotted_word();
        // `rich"…"`: the word touching a quote marks the string as a
        // sentence with marks, as Rust's `b"…"` marks bytes.
        if word == "rich" && self.peek() == '"' {
            self.string(true);
            return;
        }
        // `animals[12]`: the bracket touching the word makes it an index,
        // never a list (a list always follows `=`, `,` or a space).
        if self.peek() == '[' {
            self.index(word);
            return;
        }
        let pos = self.pos_suffix();
        self.push(Tok::Ident { word, opacity: None, pos });
    }

    fn number(&mut self) {
        let negative = self.peek() == '-';
        if negative {
            self.pos += 1;
        }
        let value = self.digits().unwrap_or(0.0) * if negative { -1.0 } else { 1.0 };
        if self.peek() == 'x' && !negative {
            // `220x110` / `220x`.
            self.pos += 1;
            let h = if self.peek().is_ascii_digit() { Some(self.digits().unwrap_or(0.0)) } else { None };
            self.push(Tok::Size { w: Some(value), h });
            return;
        }
        let mut unit = String::new();
        if self.peek() == '%' {
            unit.push('%');
            self.pos += 1;
        } else if is_ident_start(self.peek()) {
            let save = self.pos;
            let w = self.word();
            if w == "epx" || w == "px" {
                unit = w;
            } else {
                self.pos = save;
                self.error("G0079", format!("unknown unit `{w}` on a number (epx, px or % only)"));
            }
        }
        self.push(Tok::Num { value, unit });
    }

    /// A string: opened with one quote, or with three or more, and ended
    /// at as many. `""` is the empty string. Fewer quotes in a row than
    /// opened it are text, so `"""Say "hi" now"""` needs no escape.
    ///
    /// Needed for every string, so a string's ends have one rule
    /// wherever it is written.
    ///
    /// A string of three or more quotes may go over several lines
    /// (`fold_lines`). Its token carries the line it starts on.
    fn string(&mut self, is_rich: bool) {
        let line: u32 = self.line;
        let mut quotes: usize = 0;
        while self.peek_at(quotes) == '"' {
            quotes += 1;
        }
        // `""`: the empty string, and never the start of one.
        let (raw, is_escaped): (String, bool) = if quotes == 2 {
            self.pos += 2;
            (String::new(), false)
        } else {
            self.pos += quotes;
            let (raw, is_escaped): (String, bool) = self.string_body(quotes);
            let text: String = match (quotes >= 3, is_rich) {
                (true, true) => keep_lines(raw),
                (true, false) => fold_lines(raw),
                (false, _) => raw,
            };
            (text, is_escaped)
        };
        // A rich string's escapes are its reader's: `\*` must stay told
        // apart from `*`.
        let text: String = if is_rich || !is_escaped { raw } else { self.unescape(raw) };
        // `/key` — a translation term id; may start with a digit.
        let key = if self.peek() == '/' && is_ident_char(self.peek_at(1)) {
            self.pos += 1;
            Some(self.word())
        } else {
            None
        };
        let tok: Tok = if is_rich { Tok::Rich { text, key } } else { Tok::Str { text, key } };
        self.tokens.push(Token { tok, line });
    }

    /// The letters of a string up to its closing quotes, `quotes` of
    /// them, which it steps over, and whether they hold an escape.
    /// Escapes are kept as written (`unescape`), so an escaped quote ends
    /// nothing.
    fn string_body(&mut self, quotes: usize) -> (String, bool) {
        let text: &'a str = self.text;
        let mut raw: String = String::new();
        let mut is_escaped: bool = false;
        loop {
            // Letters no rule reads are copied as one slice.
            let plain: usize = text.as_bytes()[self.pos..]
                .iter()
                .position(|b| matches!(b, b'"' | b'\\' | b'\n' | b'\r' | b'\0'))
                .unwrap_or(text.len() - self.pos);
            raw.push_str(&text[self.pos..self.pos + plain]);
            self.pos += plain;
            match self.peek() {
                '\0' => {
                    self.error("G0003", "unterminated string".to_string());
                    return (raw, is_escaped);
                }
                '\r' if self.peek_at(1) == '\n' => self.pos += 1,
                // A string of one quote stays on its line: the line end
                // is left for the line it ends.
                '\n' if quotes == 1 => {
                    self.error("G0003", "unterminated string — a string of one quote ends on its line; one of three quotes (`\"\"\"`) may go over several".to_string());
                    return (raw, is_escaped);
                }
                '\n' => {
                    raw.push('\n');
                    self.line += 1;
                    self.pos += 1;
                }
                // `unescape` reads every `\`, and reports one at a line's
                // end, which escapes nothing.
                '\\' => {
                    raw.push('\\');
                    self.pos += 1;
                    is_escaped = true;
                    let escaped: char = self.peek();
                    if !matches!(escaped, '\0' | '\n' | '\r') {
                        raw.push(escaped);
                        self.pos += escaped.len_utf8();
                    }
                }
                '"' if quotes == 1 => {
                    self.pos += 1;
                    return (raw, is_escaped);
                }
                '"' => {
                    let mut run: usize = 0;
                    while self.peek_at(run) == '"' {
                        run += 1;
                    }
                    self.pos += run;
                    if run == quotes {
                        return (raw, is_escaped);
                    }
                    if run > quotes {
                        self.error("G0089", format!("{run} quotes in a row inside a string opened with {quotes} — write a quote next to the end as `\\\"`, or open and close the string with {} quotes", run + 1));
                        return (raw, is_escaped);
                    }
                    raw.push_str(&text[self.pos - run..self.pos]);
                }
                // A `\r` with no line end after it is a letter.
                c => {
                    raw.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    /// A string's letters with its escapes turned into the letters they
    /// stand for: `\n`, `\t`, `\"`, `\\`, and the marks of a rich
    /// string, `\{`, `\}`, `\*`, `\[`, `\]`, which are their own
    /// letters in every string.
    ///
    /// Returns `raw` itself when it holds no escape: no letter is copied.
    fn unescape(&mut self, raw: String) -> String {
        if !raw.contains('\\') {
            return raw;
        }
        let mut text: String = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                text.push(c);
                continue;
            }
            let Some(e) = chars.next() else {
                self.error("G0004", "a `\\` at the end of a string escapes nothing — write `\\\\` for a backslash".to_string());
                break;
            };
            text.push(match e {
                'n' => '\n',
                't' => '\t',
                '"' | '\\' | '{' | '}' | '*' | '[' | ']' => e,
                other => {
                    self.error("G0004", format!("unknown escape `\\{other}`"));
                    other
                }
            });
        }
        text
    }

    fn color(&mut self) {
        self.pos += 1;
        let start = self.pos;
        while self.peek().is_ascii_hexdigit() {
            self.pos += 1;
        }
        let source: &'a str = self.text;
        let hex: &str = &source[start..self.pos];
        let rgba = match hex.len() {
            6 | 8 => {
                let v = u32::from_str_radix(hex, 16).unwrap_or(0);
                if hex.len() == 6 {
                    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 0xFF]
                } else {
                    [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8]
                }
            }
            // One hex form (decided 2026-08-31, E4): `#F00` is refused so a
            // color has one spelling to grep for; the message writes it out.
            3 => {
                let full: String = hex.chars().flat_map(|c| [c, c]).collect();
                self.error("G0005", format!("`#{hex}` — one hex form: `#RRGGBB` or `#RRGGBBAA` (alpha last); write `#{full}`"));
                [0, 0, 0, 0xFF]
            }
            _ => {
                self.error("G0005", format!("bad color `#{hex}` (want #RRGGBB or #RRGGBBAA, alpha last)"));
                [0, 0, 0, 0xFF]
            }
        };
        let pos = self.pos_suffix();
        self.push(Tok::Color { rgba, opacity: None, pos });
    }

    fn reference(&mut self) {
        self.pos += 1;
        if !is_ident_start(self.peek()) {
            self.error("G0006", "`$` must be followed by a name".to_string());
            return;
        }
        let name = self.dotted_word();
        // `$edge@0.24` — a theme color as a gradient stop (GPAR86).
        let pos = self.pos_suffix();
        self.push(Tok::Ref { name, opacity: None, pos });
    }
}
