//! Letters typed, deleted, composed and pasted.

use crate::brackets::{self, LoneCloses, Openings};
use crate::caret::{Caret, Carets};
use crate::changes::SourceByte;
use crate::edit::{ClosedPair, EditKind, Replace, TextEdit};
use crate::indent::Indent;
use crate::language::{BRACKETS, Inside, Language, LineScan, Pair};
use crate::letters::{self, LetterKind};
use crate::moves::Move;
use std::ops::Range;

/// What stands after the caret where an opening mark still gets its closing
/// one, besides a space, a line's end and the end of a string.
const CLOSES_BEFORE: &str = ";:.,=}])>";

/// What Ctrl+C and Ctrl+X put on the clipboard, and how it was selected.
///
/// Needed because the clipboard keeps the text alone, and a paste goes by
/// more: a line copied with nothing selected comes back as a line, and what
/// many carets copied goes back to as many, each its own part. Whoever shows
/// the text keeps the last one, and hands it to `TextEdit::paste` when the
/// clipboard still holds `text`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// What goes on the clipboard.
    pub text: String,
    /// Each caret's part.
    parts: Vec<String>,
    /// Nothing was selected: each part is a whole line.
    is_whole_lines: bool,
}

/// Letters being composed.
#[derive(Debug)]
pub(crate) struct Composed {
    /// Where they are now, one place a caret.
    places: Vec<Range<usize>>,
    /// What each caret had selected before, and whether the caret stood
    /// before it.
    covered: Vec<(String, bool)>,
}

/// What the new lines of one edit ask of the text around their carets, which
/// come in the text's order: a line and its brackets are read once, however
/// many carets are in it.
pub(crate) struct AroundCarets<'t> {
    scan: LineScan<'t>,
    openings: Openings<'t>,
}

fn is_quote(letter: &str) -> bool {
    matches!(letter, "\"" | "'" | "`")
}

impl TextEdit {
    /// Types `typed` at each caret, over what is selected.
    ///
    /// As a person typing it would see it: Enter keeps the indentation, an
    /// opening bracket gets its closing one, a closing one that came by
    /// itself is typed over, and a bracket or a quote goes around what is
    /// selected. Letters typed in a row are undone a word at a time.
    pub fn type_text(&mut self, typed: &str) {
        let mut at: usize = 0;
        while at < typed.len() {
            let next: usize = letters::next_letter(typed, at);
            let letter: &str = &typed[at..next];
            at = next;
            if matches!(letter, "\n" | "\r" | "\r\n") {
                self.new_line();
            } else if !(self.type_over(letter) || self.surround(letter) || self.type_and_close(letter) || self.close_line(letter)) {
                let kind: EditKind = if letter == " " { self.space_kind() } else { EditKind::Letter };
                let list: Vec<Replace> = self.carets().iter().map(|caret| Replace::with(caret.bytes(), letter)).collect();
                self.replace_each(kind, list);
            }
        }
    }

    /// A closing mark typed where it came by itself: the caret goes over it.
    fn type_over(&mut self, letter: &str) -> bool {
        let closed: Vec<usize> = self.closed_at(|pair| pair.close == letter);
        let text: &str = &self.text;
        let is_over: bool = self.carets().iter().all(|caret| {
            let at: usize = caret.head().0;
            // After a backslash a quote is a letter of the string.
            let is_escaped: bool = is_quote(letter) && text[..at].ends_with('\\');
            caret.is_empty() && !is_escaped && closed.binary_search(&at).is_ok()
        });
        if !is_over {
            return false;
        }
        let list: Vec<Caret> = self.carets().iter().map(|caret| Caret::at(SourceByte(caret.head().0 + letter.len()))).collect();
        let carets: Carets = self.carets.each(|index, _| list[index]);
        // Not a move of the person's: the run of typing goes on.
        self.step_carets(carets);
        true
    }

    /// An opening mark typed over a selection goes around it.
    fn surround(&mut self, letter: &str) -> bool {
        let Some(pair) = self.language.surrounding_pairs.iter().find(|pair| pair.open == letter) else { return false };
        let text: &str = &self.text;
        let is_surrounding: bool = self.carets().iter().all(|caret| {
            let selected: &str = &text[caret.bytes()];
            // One quote typed over another one replaces it.
            !selected.trim_matches([' ', '\t', '\r', '\n']).is_empty() && !(is_quote(letter) && is_quote(selected))
        });
        if !is_surrounding {
            return false;
        }
        let ranges: Vec<Range<usize>> = self.carets().iter().map(Caret::bytes).collect();
        self.change_places(
            EditKind::Alone,
            |editing| {
                for range in &ranges {
                    editing.put(range.start..range.start, pair.open);
                    editing.put(range.end..range.end, pair.close);
                }
            },
            |changes, caret| caret.mapped(changes),
        );
        true
    }

    /// An opening mark typed gets its closing one after the caret, where
    /// every caret allows it.
    fn type_and_close(&mut self, letter: &str) -> bool {
        let Some(pair) = self.closing_for(letter) else { return false };
        let close: &str = pair.close;
        if pair.open.len() > letter.len() {
            // The last letter of `/**`: undone first, the closing mark goes
            // alone.
            let list: Vec<Replace> = self.carets().iter().map(|caret| Replace::with(caret.bytes(), letter)).collect();
            self.replace_each(EditKind::Letter, list);
        }
        let typed: &str = if pair.open.len() > letter.len() { "" } else { letter };
        let list: Vec<Replace> = self.carets().iter().map(|caret| Replace { at: caret.bytes(), new: [typed, close].concat(), head: typed.len(), stays_at: None }).collect();
        self.end_run();
        self.replace_each(EditKind::Letter, list);
        let pairs: Vec<ClosedPair> = self.carets().iter().map(|caret| ClosedPair { inner: caret.head().0..caret.head().0, close }).collect();
        self.closed.extend(pairs);
        true
    }

    /// The pair `letter` opens when it is typed now, when it gets its closing
    /// mark.
    fn closing_for(&self, letter: &str) -> Option<&'static Pair> {
        let text: &str = &self.text;
        let is_quote: bool = is_quote(letter);
        // The longest opening mark that `letter` ends: `/**` before `*`.
        let opens_at = |pair: &&Pair| pair.open.strip_suffix(letter).is_some_and(|before| self.carets().iter().all(|caret| text[..caret.head().0].ends_with(before)));
        let pair: &'static Pair = self.language.closing_pairs.iter().filter(opens_at).max_by_key(|pair| pair.open.len())?;
        // The carets are in order: each line is read once for all of its.
        let mut scan: LineScan<'_> = LineScan::new(text, self.language);
        let is_closing: bool = self.carets().iter().all(|caret| {
            let at: usize = caret.head().0;
            let (before, after) = (&text[..at], &text[at..]);
            let inside: Inside = scan.inside(at);
            // A quote after the caret ends a string, or starts the next one:
            // before that one a bracket is meant to go around it.
            let is_allowed_after: bool = after.chars().next().is_none_or(|c| matches!(c, ' ' | '\t' | '\r' | '\n') || CLOSES_BEFORE.contains(c) || (inside == Inside::String && self.opens_here(after)));
            // A quote after a word ends one, or is an apostrophe.
            let is_after_word: bool = is_quote && letter != "`" && before.chars().next_back().is_some_and(|c| letters::kind_of(c) == LetterKind::Word);
            // In a string the quote typed ends it.
            let is_inside: bool = pair.is_code_only && inside != Inside::Code;
            caret.is_empty() && is_allowed_after && !is_after_word && !is_inside
        });
        if !is_closing {
            return None;
        }
        // Typed where a closing bracket after it lacks it: that one is its.
        if let Some((open, _)) = BRACKETS.iter().find(|(open, _)| pair.open.len() == 1 && pair.open.starts_with(*open)) {
            let carets: &[Caret] = self.carets();
            let (first, last): (usize, usize) = (carets[0].head().0, carets[carets.len() - 1].head().0);
            let lone: LoneCloses = LoneCloses::near(text, self.language, first, last, *open);
            if carets.iter().any(|caret| lone.has_one_after(caret.head().0)) {
                return None;
            }
        }
        Some(pair)
    }

    /// Whether `after` starts with a mark that opens a pair.
    fn opens_here(&self, after: &str) -> bool {
        self.language.closing_pairs.iter().any(|pair| after.starts_with(pair.open))
    }

    /// A closing bracket typed as the first letter of its line goes back to
    /// the indentation of the line its opening one is in.
    fn close_line(&mut self, letter: &str) -> bool {
        let [caret] = self.carets() else { return false };
        // A bracket in a text of no language is a letter: a smiley's, a
        // list's `1)`.
        if *self.language == Language::PLAIN {
            return false;
        }
        let Some((open, _)) = BRACKETS.iter().find(|(_, close)| letter.len() == 1 && letter.starts_with(*close)) else { return false };
        let at: usize = caret.head().0;
        let start: usize = letters::line_start(&self.text, at);
        let is_first: bool = caret.is_empty() && letters::indent_end(&self.text, start) >= at;
        if !is_first {
            return false;
        }
        let Some(opening) = brackets::open_before(&self.text, self.language, start, *open) else { return false };
        let line: usize = letters::line_start(&self.text, opening);
        let spaces: String = self.indent.rewritten(&self.text[line..letters::indent_end(&self.text, line)]);
        if spaces == self.text[start..at] {
            return false;
        }
        self.replace_each(EditKind::Letter, vec![Replace::with(start..at, spaces + letter)]);
        true
    }

    /// Enter: a new line as deep as the one before; a level deeper after an
    /// opening bracket, and between two brackets the closing one on a line
    /// of its own.
    pub(crate) fn new_line(&mut self) {
        let mut around: AroundCarets<'_> = self.around_carets();
        let list: Vec<Replace> = self.carets().iter().map(|caret| self.line_after(caret.bytes(), &mut around)).collect();
        // Where the new line of each caret starts, to take its spaces out
        // again if nothing is typed there.
        self.end_run();
        self.replace_each(EditKind::Letter, list);
        self.note_new_lines();
    }

    /// Remembers the carets' lines that hold nothing but spaces, after they
    /// were made.
    pub(crate) fn note_new_lines(&mut self) {
        let text: &str = &self.text;
        let mut lines: Vec<usize> = self.carets().iter().map(|caret| letters::line_start(text, caret.head().0)).filter(|start| letters::is_blank_line(text, *start)).collect();
        lines.dedup();
        self.note_spaced_lines(lines);
    }

    /// For `line_after`, asked for places of the text as it is now.
    pub(crate) fn around_carets(&self) -> AroundCarets<'_> {
        AroundCarets { scan: LineScan::new(&self.text, self.language), openings: Openings::new(&self.text, self.language, self.carets().len()) }
    }

    /// What Enter puts in place of the letters `at`. With many carets they come
    /// in the text's order.
    pub(crate) fn line_after(&self, at: Range<usize>, around: &mut AroundCarets<'_>) -> Replace {
        let text: &str = &self.text;
        let indent: Indent = self.indent;
        let code: &str = around.scan.code_before(at.start);
        let line: Range<usize> = around.scan.line(at.start);
        let before: &str = &text[line.start..at.start];
        // Inside the spaces that start a line, the letters after them keep
        // their depth, and the caret its column.
        let last_line: Range<usize> = if at.end <= line.end { line } else { letters::line_start(text, at.end)..letters::line_end(text, at.end) };
        let first_letter: usize = letters::indent_end(text, last_line.start);
        let spaces: &str = &before[..letters::indent_end(before, 0)];
        if at.end < first_letter && spaces.len() == before.len() {
            let columns: usize = letters::column_at(text, last_line.start, first_letter, indent.width);
            let new: String = [self.line_break, &indent.written(columns)].concat();
            let column: usize = letters::column_at(text, last_line.start, at.end, indent.width);
            let head: usize = letters::place_at_column(&new, self.line_break.len(), column, indent.width);
            return Replace { at: at.start..first_letter, new, head, stays_at: None };
        }
        // Spaces after the caret do not start the new line.
        let is_empty: bool = at.is_empty();
        let at: Range<usize> = at.start..letters::indent_end(text, at.end);
        let after: &str = &text[at.end..last_line.end];
        let columns: usize = letters::column_at(spaces, 0, spaces.len(), indent.width);
        let last: Option<char> = code.trim_end_matches([' ', '\t']).chars().next_back();
        let bracket: Option<char> = last.and_then(|last| BRACKETS.iter().find(|(open, _)| *open == last)).map(|(_, close)| *close);
        let is_deeper: bool = bracket.is_some() || last.is_some_and(|last| self.language.deeper_after.contains(last));
        // One that is a letter of a string closes nothing.
        let closing: Option<char> = BRACKETS.iter().find(|(_, close)| after.starts_with(*close) && around.scan.inside(at.end) == Inside::Code).map(|(open, _)| *open);
        let columns_here: usize = if is_deeper {
            (columns / indent.width + 1) * indent.width
        } else if let Some(opening) = closing.and_then(|open| if is_empty { around.openings.of(at.end) } else { brackets::open_before(text, self.language, at.start, open) }) {
            // A closing bracket goes under the line its opening one is in.
            let line: usize = letters::line_start(text, opening);
            letters::column_at(text, line, letters::indent_end(text, line), indent.width)
        } else {
            columns
        };
        let mut new: String = [self.line_break, &indent.written(columns_here)].concat();
        let head: usize = new.len();
        if bracket.is_some_and(|close| after.starts_with(close)) {
            new.push_str(self.line_break);
            new.push_str(&indent.written(columns));
        }
        Replace { at, new, head, stays_at: None }
    }

    /// Deletes what is selected, or from each caret to where `to` goes:
    /// Backspace is `Move::Left`, Ctrl+Delete `Move::WordRight`.
    pub(crate) fn delete(&mut self, to: Move) {
        let kind: EditKind = match to {
            Move::Left | Move::WordLeft => EditKind::Backspace,
            Move::Right | Move::WordRight => EditKind::Delete,
            _ => EditKind::Alone,
        };
        let is_pair: bool = matches!(to, Move::Left | Move::WordLeft) && self.is_between_pairs();
        let text: &str = &self.text;
        let ranges: Vec<Range<usize>> = self
            .carets()
            .iter()
            .map(|caret| {
                let at: usize = caret.head().0;
                if !caret.is_empty() {
                    let range: Range<usize> = caret.bytes();
                    return if to == Move::RowStart { letters::line_start(text, range.start)..range.end } else { range };
                }
                match to {
                    _ if is_pair => letters::letter_before(text, at)..letters::next_letter(text, at),
                    Move::Left => self.backspace_from(at)..at,
                    Move::Right => at..letters::next_letter(text, at),
                    Move::WordLeft => word_start_to_delete(text, at)..at,
                    Move::WordRight => at..word_end_to_delete(text, at),
                    Move::RowStart => {
                        let start: usize = letters::line_start(text, at);
                        (if start == at { letters::letter_before(text, at) } else { start })..at
                    }
                    Move::RowEnd => {
                        let end: usize = letters::line_end(text, at);
                        at..if end == at { letters::next_letter(text, at) } else { end }
                    }
                    Move::TextStart => 0..at,
                    Move::TextEnd => at..text.len(),
                    Move::Up | Move::Down | Move::PageUp | Move::PageDown => at..at,
                }
            })
            .collect();
        // A line end that goes is a step of undo of its own.
        if is_pair || ranges.iter().any(|range| text[range.clone()].contains('\n')) {
            self.end_run();
        }
        if ranges.iter().all(Range::is_empty) {
            return;
        }
        let list: Vec<Replace> = ranges.into_iter().map(|at| Replace::with(at, "")).collect();
        self.replace_each(kind, list);
    }

    /// Whether every caret stands between two marks the second of which came
    /// by itself: both go at once.
    fn is_between_pairs(&self) -> bool {
        let closed: Vec<usize> = self.closed_at(|pair| pair.inner.is_empty());
        self.carets().iter().all(|caret| caret.is_empty() && closed.binary_search(&caret.head().0).is_ok())
    }

    /// Where Backspace at `at` deletes from: in the spaces that start a line
    /// back to the level before, elsewhere one letter.
    fn backspace_from(&self, at: usize) -> usize {
        let text: &str = &self.text;
        let start: usize = text[..at].trim_end_matches([' ', '\t']).len();
        if at > start && letters::is_line_start(text, start) {
            let width: usize = self.indent.width;
            let column: usize = letters::column_at(text, start, at, width);
            return letters::place_at_column(text, start, (column - 1) / width * width, width).min(at);
        }
        letters::backspace_from(text, at)
    }

    /// Shows `composing` at each caret, over what was selected or composed
    /// before: the letters an input method has not decided on yet (Japanese,
    /// an accent typed before its letter). They are letters of the text until
    /// the next call; `end_compose` puts the decided ones.
    pub fn compose(&mut self, composing: &str) {
        let before: Composed = self.composed.take().unwrap_or_else(|| Composed {
            places: self.carets().iter().map(Caret::bytes).collect(),
            covered: self.carets().iter().map(|caret| (self.text[caret.bytes()].to_string(), caret.head() < caret.anchor())).collect(),
        });
        let list: Vec<Replace> = before.places.iter().map(|at| Replace::with(at.clone(), composing)).collect();
        self.replace_each(EditKind::Letter, list);
        let places: Vec<Range<usize>> = self.carets().iter().map(|caret| caret.head().0 - composing.len()..caret.head().0).collect();
        // Carets that met became one: what each had covered is known no more.
        self.composed = (places.len() == before.places.len()).then_some(Composed { places, ..before });
    }

    /// Types `decided` in place of the letters being composed; nothing, when
    /// the person gave up. Undone with the letters composed, as one.
    pub fn end_compose(&mut self, decided: &str) {
        if let Some(composed) = self.composed.take() {
            // As it was before, so `decided` goes the way of every typed
            // letter: around a selection, with its closing mark.
            let list: Vec<Replace> = composed.places.into_iter().zip(&composed.covered).map(|(at, (covered, _))| Replace::with(at, covered.as_str())).collect();
            self.replace_each(EditKind::Letter, list);
            let ends: Vec<usize> = self.carets().iter().map(|caret| caret.head().0).collect();
            if ends.len() == composed.covered.len() {
                let carets: Carets = self.carets.each(|index, _| {
                    let (end, (covered, is_head_first)) = (ends[index], &composed.covered[index]);
                    let start: usize = end - covered.len();
                    if *is_head_first { Caret::selecting(SourceByte(end), SourceByte(start)) } else { Caret::selecting(SourceByte(start), SourceByte(end)) }
                });
                self.step_carets(carets);
            }
        }
        self.type_text(decided);
    }

    /// The letters being composed at the newest caret, to draw a line under.
    pub fn composed(&self) -> Option<Range<SourceByte>> {
        let head: usize = self.newest_caret().head().0;
        self.composed.as_ref()?.places.iter().find(|range| range.end == head && !range.is_empty()).map(|range| SourceByte(range.start)..SourceByte(range.end))
    }

    /// What Ctrl+C puts on the clipboard: what is selected, a line for each
    /// caret; with nothing selected the carets' whole lines.
    pub fn copied(&self) -> Copied {
        let text: &str = &self.text;
        let is_whole_lines: bool = self.carets().iter().all(Caret::is_empty);
        let mut parts: Vec<String> = Vec::with_capacity(self.carets().len());
        let mut last_line: Option<usize> = None;
        for caret in self.carets() {
            if !caret.is_empty() {
                parts.push(text[caret.bytes()].to_string());
                continue;
            }
            let start: usize = letters::line_start(text, caret.head().0);
            if last_line != Some(start) {
                parts.push([&text[start..letters::line_end(text, start)], self.line_break].concat());
                last_line = Some(start);
            }
        }
        let joined: String = if is_whole_lines { parts.concat() } else { parts.iter().map(|part| part.strip_suffix(self.line_break).filter(|_| parts.len() > 1).unwrap_or(part)).collect::<Vec<_>>().join(self.line_break) };
        Copied { text: joined, parts, is_whole_lines }
    }

    /// Ctrl+X: `copied`, and the letters go.
    pub fn cut(&mut self) -> Copied {
        let copied: Copied = self.copied();
        let text: &str = &self.text;
        let mut end: usize = 0;
        let mut list: Vec<Replace> = Vec::with_capacity(self.carets().len());
        for caret in self.carets() {
            let range: Range<usize> = if caret.is_empty() {
                let start: usize = letters::line_start(text, caret.head().0);
                match letters::next_line(text, start) {
                    Some(next) => start..next,
                    // The last line takes the line end before it, unless the
                    // line above went too.
                    None if start > 0 && end != start => letters::letter_before(text, start)..text.len(),
                    None => start..text.len(),
                }
            } else {
                caret.bytes()
            };
            end = range.end;
            list.push(Replace::with(range, ""));
        }
        self.replace_each(EditKind::Alone, list);
        copied
    }

    /// Ctrl+V: puts `pasted` at each caret, over what is selected, with the
    /// text's own line ends. `copied` is what this program copied last, when
    /// the clipboard still holds it.
    ///
    /// As many parts, or lines, as there are carets: each gets its own. A
    /// line copied with nothing selected goes over the caret's line.
    pub fn paste(&mut self, pasted: &str, copied: Option<&Copied>) {
        let count: usize = self.carets().len();
        let copied: Option<&Copied> = copied.filter(|copied| copied.text == pasted);
        let is_line: bool = copied.is_some_and(|copied| copied.is_whole_lines);
        let parts: Vec<&str> = match copied {
            Some(copied) if copied.parts.len() == count => copied.parts.iter().map(String::as_str).collect(),
            _ => {
                let lines: Vec<&str> = pasted.lines().collect();
                if count > 1 && lines.len() == count { lines } else { vec![pasted; count] }
            }
        };
        let text: &str = &self.text;
        // Whether a part goes over the caret's line: the caret stays at its
        // letter, after the line put.
        let is_over = |caret: &Caret, part: &str| is_line && caret.is_empty() && part.find('\n') == Some(part.len() - 1);
        let mut list: Vec<Replace> = Vec::with_capacity(count);
        for (caret, part) in self.carets().iter().zip(parts) {
            let new: String = letters::with_line_breaks(part, self.line_break).into_owned();
            if is_over(caret, part) {
                let at: usize = caret.head().0;
                let start: usize = letters::line_start(text, at);
                list.push(Replace { at: start..start, new, head: 0, stays_at: Some(at) });
            } else {
                list.push(Replace::with(caret.bytes(), new));
            }
        }
        self.replace_each(EditKind::Alone, list);
    }
}

/// Where Ctrl+Backspace at `at` deletes from: many spaces in a row alone, or
/// the word with one space after it.
fn word_start_to_delete(text: &str, at: usize) -> usize {
    if letters::is_line_start(text, at) {
        return letters::letter_before(text, at);
    }
    let spaces: usize = text[..at].trim_end_matches([' ', '\t']).len();
    if at - spaces > 1 {
        return spaces;
    }
    letters::word_before(text, at).map_or_else(|| letters::line_start(text, at), |word| word.range.start)
}

/// Where Ctrl+Delete at `at` deletes to.
fn word_end_to_delete(text: &str, at: usize) -> usize {
    if letters::is_line_end(text, at) {
        // The line end, and the spaces that start the next line.
        let next: usize = letters::next_letter(text, at);
        return letters::indent_end(text, next);
    }
    let spaces: usize = letters::indent_end(text, at);
    if spaces > at {
        return spaces;
    }
    letters::word_after(text, at).map_or_else(|| letters::line_end(text, at), |word| word.range.end)
}
