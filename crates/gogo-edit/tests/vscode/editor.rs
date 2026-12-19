//! The editor VS Code's cases run on: a `TextEdit` with places given as VS
//! Code gives them, a line and a column from 1, in UTF-16 units.

use gogo_edit::{Caret, Copied, EditCommand, Indent, Language, MonospaceRows, Pair, Quote, RowPlace, SelectBy, SourceByte, TextEdit};
use std::ops::Range;

/// A caret or a selection: from line and column to line and column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(pub usize, pub usize, pub usize, pub usize);

pub const fn at(line: usize, column: usize) -> Place {
    Place(line, column, line, column)
}

pub const fn sel(anchor_line: usize, anchor_column: usize, head_line: usize, head_column: usize) -> Place {
    Place(anchor_line, anchor_column, head_line, head_column)
}

/// A column after every line's end: the end is meant.
pub const MAX: usize = usize::MAX;

const QUOTES: &[Quote] = &[Quote { open: "\"", close: "\"", escape: Some('\\') }, Quote { open: "'", close: "'", escape: Some('\\') }, Quote { open: "`", close: "`", escape: Some('\\') }];

/// VS Code's `autoClosingLanguage`.
pub static AUTO_CLOSING: Language = Language {
    name: "autoClosingLanguage",
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: QUOTES,
    closing_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("'", "'"), Pair::in_code("\"", "\""), Pair::in_code("`", "`"), Pair::new("/**", " */"), Pair::new("begin", "end")],
    surrounding_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::new("'", "'"), Pair::new("\"", "\""), Pair::new("`", "`")],
    ..Language::PLAIN
};

/// Its `surroundingLanguage`.
pub static SURROUNDING: Language = Language { name: "surroundingLanguage", closing_pairs: &[Pair::new("(", ")")], surrounding_pairs: &[Pair::new("(", ")")], ..Language::PLAIN };

/// Its `electricCharLanguage`.
pub static ELECTRIC_CHAR: Language = Language { name: "electricCharLanguage", ..Language::PLAIN };

/// Its `indentRulesLanguage`, as far as brackets say it.
pub static INDENT_RULES: Language = Language { name: "indentRulesLanguage", line_comments: &["//"], block_comment: Some(("/*", "*/")), quotes: QUOTES, ..Language::PLAIN };

/// Its `emptyClosingSurroundLanguage`.
pub static EMPTY_CLOSING_SURROUND: Language = Language { name: "emptyClosingSurroundLanguage", surrounding_pairs: &[Pair::new("<", "")], ..Language::PLAIN };

/// A language whose `%` goes around a selection.
pub static PERCENT: Language = Language { name: "percent", surrounding_pairs: &[Pair::new("%", "%")], ..Language::PLAIN };

/// A language whose lines go deeper after a `:`.
pub static COLON: Language = Language { name: "colon", deeper_after: ":", ..Language::PLAIN };

pub struct Editor {
    pub edit: TextEdit,
    pub rows: MonospaceRows,
    /// The letters an input method has not decided on.
    composing: Option<String>,
}

impl Editor {
    /// `text` with four spaces a level, VS Code's default.
    pub fn new(text: &str) -> Editor {
        let mut edit = TextEdit::new(text.to_string());
        edit.set_indent(Indent::DEFAULT);
        Editor { edit, rows: MonospaceRows::default(), composing: None }
    }

    pub fn indent(mut self, width: usize, is_tabs: bool) -> Editor {
        self.edit.set_indent(Indent { width, is_tabs });
        self.rows.tab_width = width;
        self
    }

    pub fn language(mut self, language: &'static Language) -> Editor {
        self.edit.set_language(language);
        self
    }

    /// Lines fold after `columns`.
    pub fn folding(mut self, columns: usize) -> Editor {
        self.rows.columns = Some(columns);
        self
    }

    pub fn text(&self) -> &str {
        self.edit.text()
    }

    /// Another text, its caret at the start.
    pub fn set_text(&mut self, text: &str) {
        let (language, indent) = (self.edit.language(), self.edit.indent());
        self.edit = TextEdit::new(text.to_string());
        self.edit.set_language(language);
        self.edit.set_indent(indent);
    }

    /// Line `line` without its line end.
    pub fn line(&self, line: usize) -> &str {
        self.text().split('\n').nth(line - 1).unwrap_or_else(|| panic!("no line {line} in {:?}", self.text())).trim_end_matches('\r')
    }

    pub fn line_count(&self) -> usize {
        self.text().split('\n').count()
    }

    fn byte(&self, line: usize, column: usize) -> SourceByte {
        let start: usize = self.text().split('\n').take(line - 1).map(|line| line.len() + 1).sum();
        let line: &str = self.line(line);
        let mut units: usize = 1;
        for (byte, letter) in line.char_indices() {
            if units >= column {
                return SourceByte(start + byte);
            }
            units += letter.len_utf16();
        }
        SourceByte(start + line.len())
    }

    fn place(&self, caret: &Caret) -> Place {
        let of = |at: SourceByte| {
            let before: &str = &self.text()[..at.0];
            let start: usize = before.rfind('\n').map_or(0, |end| end + 1);
            (before.matches('\n').count() + 1, before[start..].encode_utf16().count() + 1)
        };
        let ((a, b), (c, d)) = (of(caret.anchor()), of(caret.head()));
        Place(a, b, c, d)
    }

    fn caret(&self, place: Place) -> Caret {
        Caret::selecting(self.byte(place.0, place.1), self.byte(place.2, place.3))
    }

    pub fn select(&mut self, places: &[Place]) {
        let carets: Vec<Caret> = places.iter().map(|place| self.caret(*place)).collect();
        self.edit.set_carets(carets);
    }

    pub fn run(&mut self, command: EditCommand) {
        self.edit.run(command, &mut self.rows);
    }

    pub fn type_text(&mut self, typed: &str) {
        if self.composing.is_some() {
            return self.compose(typed, 0);
        }
        self.edit.type_text(typed);
    }

    pub fn start_compose(&mut self) {
        self.composing = Some(String::new());
    }

    /// `text` in place of the last `replaced` letters composed.
    pub fn compose(&mut self, text: &str, replaced: usize) {
        let composing: &mut String = self.composing.get_or_insert_default();
        for _ in 0..replaced {
            composing.pop();
        }
        composing.push_str(text);
        self.edit.compose(composing);
    }

    pub fn end_compose(&mut self) {
        let decided: String = self.composing.take().unwrap_or_default();
        self.edit.end_compose(&decided);
    }

    pub fn double_click(&mut self, line: usize, column: usize) {
        self.press(line, column, SelectBy::Word);
    }

    pub fn double_drag(&mut self, line: usize, column: usize) {
        self.drag(line, column);
    }

    pub fn move_to(&mut self, line: usize, column: usize) {
        self.press(line, column, SelectBy::Letter);
    }

    pub fn select_to(&mut self, line: usize, column: usize) {
        self.drag(line, column);
    }

    pub fn press(&mut self, line: usize, column: usize, by: SelectBy) {
        self.edit.press(RowPlace::new(self.byte(line, column)), by, false);
    }

    pub fn drag(&mut self, line: usize, column: usize) {
        self.edit.drag_to(RowPlace::new(self.byte(line, column)));
    }

    /// A box from the caret to `(line, x)`: the column may be past the line.
    pub fn box_to(&mut self, line: usize, x: usize) {
        let from: Caret = self.edit.main_caret();
        let from_x: usize = self.edit.column_of(from.anchor());
        let to: SourceByte = self.byte(line, x);
        self.edit.select_box(RowPlace::new(from.anchor()), from_x as f32, RowPlace::new(to), (x - 1) as f32, &mut self.rows);
    }

    /// Ctrl+V with what another program copied, or with `is_line` what this
    /// one copied with nothing selected; `parts` is what each caret copied.
    pub fn paste(&mut self, pasted: &str, is_line: bool, parts: &[&str]) {
        let copied: Option<Copied> = (is_line || !parts.is_empty()).then(|| copied(pasted, is_line, parts));
        self.edit.paste(pasted, copied.as_ref());
    }

    pub fn cut(&mut self) -> Copied {
        self.edit.cut()
    }

    /// Changes places from code.
    pub fn edit(&mut self, edits: &[(Place, &str)]) {
        let edits: Vec<(Range<SourceByte>, &str)> = edits.iter().map(|(place, new)| (self.byte(place.0, place.1)..self.byte(place.2, place.3), *new)).collect();
        self.edit.edit(edits).expect("the places are in order");
    }

    /// The carets are at `expected`, the first one the main one.
    #[track_caller]
    pub fn assert_carets(&self, expected: &[Place]) {
        let main: Place = self.place(&self.edit.main_caret());
        let mut all: Vec<Place> = self.edit.carets().iter().map(|caret| self.place(caret)).collect();
        let mut wanted: Vec<Place> = expected.to_vec();
        all.sort();
        wanted.sort();
        assert_eq!(all, wanted, "the carets of {:?}", self.text());
        assert_eq!(main, expected[0], "the main caret");
    }

    /// `typed` at line and column puts `expected` there; undone after.
    #[track_caller]
    pub fn assert_type(&mut self, line: usize, column: usize, typed: &str, expected: &str, what: &str) {
        let before: String = self.line(line).to_string();
        self.move_to(line, column);
        let at: usize = self.byte(1, 1).0 + self.byte(line, column).0 - self.byte(line, 1).0;
        self.type_text(typed);
        assert_eq!(self.line(line), [&before[..at], expected, &before[at..]].concat(), "{what}");
        self.run(EditCommand::Undo);
    }

    /// `typed` becomes `closed` at each `|` of `lines`, the text's own lines,
    /// and stays `typed` everywhere else.
    #[track_caller]
    pub fn assert_closing(&mut self, lines: &[&str], typed: &str, closed: &str) {
        for (index, line) in lines.iter().enumerate() {
            let mut column: usize = 1;
            let mut is_closing: bool = false;
            for letter in line.chars().chain(['\n']) {
                if letter == '|' {
                    is_closing = true;
                    continue;
                }
                self.assert_type(index + 1, column, typed, if is_closing { closed } else { typed }, &format!("line {}, column {column}", index + 1));
                is_closing = false;
                column += 1;
            }
        }
    }

    /// A double click at the line's start dragged to `column` selects up to
    /// the end of `before`.
    #[track_caller]
    pub fn assert_word_right(&mut self, column: usize, before: &str) {
        if column == 1 { self.double_click(1, 1) } else { self.drag(1, column) }
        self.assert_carets(&[sel(1, 1, 1, before.encode_utf16().count() + 1)]);
    }
}

/// What a `TextEdit` with those parts copied.
fn copied(text: &str, is_line: bool, parts: &[&str]) -> Copied {
    let parts: Vec<&str> = if parts.is_empty() { vec![text] } else { parts.to_vec() };
    let mut edit = TextEdit::new(String::new());
    if is_line {
        edit.paste(&parts.concat(), None);
        let mut carets: Vec<Caret> = Vec::new();
        let mut start: usize = 0;
        for part in &parts {
            carets.push(Caret::at(SourceByte(start)));
            start += part.len();
        }
        edit.set_carets(carets);
        return edit.copied();
    }
    // Parts with an empty place between them, so none touch.
    edit.paste(&parts.join("\n"), None);
    let mut carets: Vec<Caret> = Vec::new();
    let mut start: usize = 0;
    for part in &parts {
        carets.push(Caret::selecting(SourceByte(start), SourceByte(start + part.len())));
        start += part.len() + 1;
    }
    edit.set_carets(carets);
    edit.copied()
}

/// `command` run on the lines `before` with the carets `from` gives the lines
/// `after` with the carets `to`.
#[track_caller]
pub fn check_in(language: &'static Language, is_tabs: bool, command: EditCommand, before: &[&str], from: &[Place], after: &[&str], to: &[Place]) {
    let mut e = Editor::new(&before.join("\n")).indent(4, is_tabs).language(language);
    e.select(from);
    e.run(command);
    assert_eq!(e.text(), after.join("\n"));
    e.assert_carets(to);
    // And back.
    if after != before {
        e.run(EditCommand::Undo);
        assert_eq!(e.text(), before.join("\n"), "undone");
        e.assert_carets(from);
    }
}
