//! Whole lines: in and out, up and down, twice, gone, commented.

use crate::brackets::Pairs;
use crate::caret::{Caret, Carets};
use crate::changes::SourceByte;
use crate::edit::{EditKind, Editing, Replace, TextEdit};
use crate::indent::Indent;
use crate::language::{BRACKETS, Scan};
use crate::letters;
use crate::typing::AroundCarets;
use std::ops::Range;

/// The line end after a line that ends at `end`; nothing after the last one.
fn line_break_at(text: &str, end: usize) -> &str {
    &text[end..letters::next_line(text, end).unwrap_or(end)]
}

/// Other spaces before a line.
struct Shift {
    /// Where the line starts, and where its spaces end.
    line: usize,
    end: usize,
    new: String,
}

impl Shift {
    fn grows(&self) -> isize {
        self.new.len() as isize - (self.end - self.line) as isize
    }

    /// How far a caret at `at`, in this line or after it, goes with its
    /// letter. One at the line's start stays there.
    fn at(&self, at: usize) -> isize {
        if at == self.line { 0 } else { self.grows().max(self.line as isize - at as isize) }
    }
}

/// The run of `runs`, in the order of the text, that starts last at `at` or
/// before.
fn run_at(runs: &[Range<usize>], at: usize) -> Option<usize> {
    runs.partition_point(|run| run.start <= at).checked_sub(1)
}

impl TextEdit {
    /// The lines the carets touch, as runs: from the start of a run's first
    /// line to the end of its last, without that line end. Lines next to each
    /// other are one run, whichever caret touches them.
    fn line_runs(&self) -> Vec<Range<usize>> {
        let text: &str = &self.text;
        let mut runs: Vec<Range<usize>> = Vec::new();
        for caret in self.carets() {
            let lines: Vec<usize> = letters::lines_of(text, &caret.bytes());
            let run: Range<usize> = lines[0]..letters::line_end(text, lines[lines.len() - 1]);
            match runs.last_mut().filter(|last| letters::next_line(text, last.end).is_none_or(|next| next >= run.start)) {
                Some(last) => last.end = last.end.max(run.end),
                None => runs.push(run),
            }
        }
        runs
    }

    /// The start of each line the carets touch, once each.
    fn touched_lines(&self) -> Vec<usize> {
        let mut lines: Vec<usize> = self.carets().iter().flat_map(|caret| letters::lines_of(&self.text, &caret.bytes())).collect();
        lines.dedup();
        lines
    }

    /// Tab: spaces to the next stop in place of what is selected; lines
    /// selected from one to another, or one whole line, go a level deeper.
    pub(crate) fn tab(&mut self) {
        let text: &str = &self.text;
        let is_lines: bool = self.carets().iter().any(|caret| {
            let range: Range<usize> = caret.bytes();
            let (start, end) = (letters::line_start(text, range.start), letters::line_end(text, range.start));
            range.end > end || (!caret.is_empty() && range == (start..end))
        });
        if is_lines {
            self.shift_lines(true);
            return;
        }
        let indent: Indent = self.indent;
        let list: Vec<Replace> = self
            .carets()
            .iter()
            .map(|caret| {
                let at: Range<usize> = caret.bytes();
                if let Some(spaces) = self.spaces_for(at.start).filter(|_| caret.is_empty()) {
                    return spaces;
                }
                let column: usize = letters::column_at(text, letters::line_start(text, at.start), at.start, indent.width);
                Replace::with(at, if indent.is_tabs { "\t".to_string() } else { " ".repeat(indent.width - column % indent.width) })
            })
            .collect();
        self.replace_each(EditKind::Alone, list);
        self.note_new_lines();
    }

    /// What Tab puts on a blank line that is less deep than the lines before
    /// it say: their depth at once, not one level.
    fn spaces_for(&self, at: usize) -> Option<Replace> {
        let text: &str = &self.text;
        let start: usize = letters::line_start(text, at);
        if !letters::is_blank_line(text, start) {
            return None;
        }
        let mut above: usize = letters::line_before(text, start)?;
        while letters::is_blank_line(text, above) {
            above = letters::line_before(text, above)?;
        }
        let end: usize = letters::line_end(text, above);
        // What Enter would put after that line.
        let enter: Replace = self.line_after(end..end, &mut self.around_carets());
        let spaces: &str = &enter.new[self.line_break.len()..enter.head];
        let line: Range<usize> = start..letters::line_end(text, start);
        (!text[line.clone()].starts_with(spaces)).then(|| Replace::with(line, spaces))
    }

    /// Each line the carets touch goes a level deeper, or with `is_deeper`
    /// false a level back, to the next whole level.
    pub(crate) fn shift_lines(&mut self, is_deeper: bool) {
        let text: &str = &self.text;
        let indent: Indent = self.indent;
        let lines: Vec<usize> = self.touched_lines();
        let is_many: bool = lines.len() > 1;
        let mut edits: Vec<(Range<usize>, String)> = Vec::with_capacity(lines.len());
        for start in lines {
            let end: usize = letters::indent_end(text, start);
            // An empty line among others stays empty.
            if is_many && end == start && letters::line_end(text, start) == start {
                continue;
            }
            let columns: usize = letters::column_at(text, start, end, indent.width);
            let wanted: usize = if is_deeper { (columns / indent.width + 1) * indent.width } else { columns.saturating_sub(1) / indent.width * indent.width };
            let (old, new) = (&text[start..end], indent.written(wanted));
            // The letters that stay are left alone, so a caret among them
            // stays too.
            let same: usize = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
            edits.push((start + same..end, new[same..].to_string()));
        }
        self.change_places(
            EditKind::Alone,
            |editing| {
                for (at, new) in &edits {
                    editing.put(at.clone(), new);
                }
            },
            |changes, caret| {
                let map = |at: usize, is_after: bool| changes.map(SourceByte(at), is_after);
                if caret.is_empty() {
                    return Caret::at(map(caret.head().0, true));
                }
                // A selection from the line's start on takes the new spaces in;
                // one that ends right before them does not.
                let range: Range<usize> = caret.bytes();
                let (start, end) = (map(range.start, false), map(range.end, false));
                if caret.head().0 == range.start { Caret::selecting(end, start) } else { Caret::selecting(start, end) }
            },
        );
    }

    /// How much deeper each of `runs` gets, in columns, once it stands on the
    /// other side of its line in `lines`: into a pair of brackets a level, out
    /// of one a level back. Lines that stand deeper or less deep than their
    /// brackets say stay so.
    ///
    /// Empty when no line has a bracket: nothing changes its depth, and the
    /// text is not read for it.
    fn depth_changes(&self, runs: &[Range<usize>], lines: &[Range<usize>], is_down: bool) -> Vec<isize> {
        let text: &str = &self.text;
        let is_code: bool = !matches!(self.language.scan, Scan::Markdown) && !self.language.closing_pairs.is_empty();
        let has_bracket = |line: &Range<usize>| text[line.clone()].contains(|letter: char| BRACKETS.iter().any(|(open, close)| letter == *open || letter == *close));
        if !is_code || !lines.iter().any(has_bracket) {
            return Vec::new();
        }
        let width: usize = self.indent.width;
        let pairs: Pairs = Pairs::of(text, self.language);
        let depth_in = |around: Option<usize>| -> isize {
            let Some(around) = around else { return 0 };
            let start: usize = letters::line_start(text, around);
            (letters::column_at(text, start, letters::indent_end(text, start), width) + width) as isize
        };
        runs.iter()
            .zip(lines)
            .map(|(run, line)| {
                let then: Option<usize> = if is_down { pairs.around_after(run.start, line) } else { pairs.around(line.start) };
                depth_in(then) - depth_in(pairs.around(run.start))
            })
            .collect()
    }

    /// The lines the carets touch change places with the line above, or with
    /// `is_down` the one below, and take the depth of their new place.
    pub(crate) fn move_lines(&mut self, is_down: bool) {
        let text: &str = &self.text;
        // Each run that moves, and the line it changes places with.
        let (runs, lines): (Vec<Range<usize>>, Vec<Range<usize>>) = self
            .line_runs()
            .into_iter()
            .filter_map(|run| {
                let start: usize = if is_down { letters::next_line(text, run.end)? } else { letters::line_before(text, run.start)? };
                Some((run, start..letters::line_end(text, start)))
            })
            .unzip();
        // How far each run goes, for the carets in it: a selection may end
        // after the run's line end, at the start of the next line.
        let moved = |at: usize| -> usize {
            // At the start of a run right after another one, the first of the
            // two has it: its selection ends there.
            let is_in = |index: &usize| runs.get(*index).is_some_and(|run| run.start <= at && at <= run.end + line_break_at(text, run.end).len());
            let Some(index) = run_at(&runs, at).and_then(|index| index.checked_sub(1).filter(is_in).or(Some(index).filter(is_in))) else { return at };
            let (run, line): (&Range<usize>, &Range<usize>) = (&runs[index], &lines[index]);
            let (end, after) = if is_down {
                (run.end + line.len() + line_break_at(text, run.end).len(), line_break_at(text, line.end))
            } else {
                (run.end - (run.start - line.start), line_break_at(text, line.end))
            };
            if at > run.end { end + after.len() } else { end - (run.end - at) }
        };
        let deeper: Vec<isize> = self.depth_changes(&runs, &lines, is_down);
        let shifts: Vec<Vec<Shift>> = runs.iter().zip(&deeper).map(|(run, columns)| self.shifts_of(run, *columns)).collect();
        let before: Vec<isize> = shifts.iter().flatten().scan(0, |sum, shift| Some(std::mem::replace(sum, *sum + shift.grows()))).collect();
        let all: Vec<&Shift> = shifts.iter().flatten().collect();
        // Where a place goes, with the spaces that come and go before it.
        let place = |at: SourceByte| -> SourceByte {
            let shifted: isize = all.partition_point(|shift| shift.line <= at.0).checked_sub(1).map_or(0, |index| before[index] + all[index].at(at.0));
            SourceByte(moved(at.0).saturating_add_signed(shifted))
        };
        let carets: Carets = self.carets.each(|_, caret| if caret.is_empty() { Caret::at(place(caret.head())) } else { Caret::selecting(place(caret.anchor()), place(caret.head())) });
        let mut editing = Editing::new(text, Vec::new());
        for (index, (run, line)) in runs.iter().zip(&lines).enumerate() {
            let put_spaces = |editing: &mut Editing<'_>| {
                for shift in shifts.get(index).into_iter().flatten() {
                    editing.put(shift.line..shift.end, &shift.new);
                }
            };
            // The line and the line end between the two go to the other side
            // of the run.
            let moving: &str = &text[line.clone()];
            if is_down {
                editing.put(run.start..run.start, &[moving, line_break_at(text, run.end)].concat());
                put_spaces(&mut editing);
                editing.put(run.end..line.end, "");
            } else {
                editing.put(line.start..run.start, "");
                put_spaces(&mut editing);
                editing.put(run.end..run.end, &[line_break_at(text, line.end), moving].concat());
            }
        }
        let changes = editing.finish();
        if !changes.is_empty() {
            self.change(changes, EditKind::Alone, carets);
        }
    }

    /// The new spaces before each line of `run` that goes `columns` deeper, or
    /// back when they are less than 0. A blank line has none.
    fn shifts_of(&self, run: &Range<usize>, columns: isize) -> Vec<Shift> {
        let text: &str = &self.text;
        if columns == 0 {
            return Vec::new();
        }
        let lines = letters::lines_of(text, run).into_iter().filter(|line| !letters::is_blank_line(text, *line));
        lines
            .map(|line| {
                let end: usize = letters::indent_end(text, line);
                let is: usize = letters::column_at(text, line, end, self.indent.width);
                Shift { line, end, new: self.indent.written(is.saturating_add_signed(columns)) }
            })
            .collect()
    }

    /// The lines the carets touch are there twice; the carets stay in the
    /// upper ones, or with `is_down` go to the lower.
    pub(crate) fn copy_lines(&mut self, is_down: bool) {
        // Each run with the line end after it; the last line has none, and
        // gets the text's.
        let runs: Vec<(Range<usize>, String, String)> = self
            .line_runs()
            .into_iter()
            .map(|run| {
                let after: &str = line_break_at(&self.text, run.end);
                (run.clone(), self.text[run].to_string(), if after.is_empty() { self.line_break } else { after }.to_string())
            })
            .collect();
        self.change_places(
            EditKind::Alone,
            |editing| {
                for (run, lines, line_break) in &runs {
                    if is_down {
                        editing.put(run.start..run.start, &[lines.as_str(), line_break].concat());
                    } else {
                        editing.put(run.end..run.end, &[line_break.as_str(), lines].concat());
                    }
                }
            },
            |changes, caret| {
                // Each caret goes with its lines, the one after the last line
                // end too.
                let run: usize = runs[runs.partition_point(|(run, _, _)| run.start <= caret.bytes().start) - 1].0.start;
                let start: usize = changes.map(SourceByte(run), is_down).0;
                let map = |at: SourceByte| SourceByte(start + at.0 - run);
                if caret.is_empty() { Caret::at(map(caret.head())) } else { Caret::selecting(map(caret.anchor()), map(caret.head())) }
            },
        );
    }

    /// The lines the carets touch go; each caret keeps its column in the line
    /// that comes in their place.
    pub(crate) fn delete_lines(&mut self) {
        let text: &str = &self.text;
        let runs: Vec<Range<usize>> = self.line_runs();
        let width: usize = self.indent.width;
        let places: Vec<SourceByte> = self
            .carets()
            .iter()
            .map(|caret| {
                let at: usize = caret.head().0;
                let column: usize = letters::column_at(text, letters::line_start(text, at), at, width);
                let run: &Range<usize> = &runs[run_at(&runs, caret.bytes().start).expect("each caret is in a run")];
                let line: Option<usize> = letters::next_line(text, run.end).or_else(|| letters::line_before(text, run.start));
                SourceByte(line.map_or(run.start, |line| letters::place_at_column(text, line, column, width)))
            })
            .collect();
        let mut editing = Editing::new(text, Vec::new());
        for run in &runs {
            let range: Range<usize> = match letters::next_line(text, run.end) {
                Some(next) => run.start..next,
                // The last line takes the line end before it.
                None => letters::letter_before(text, run.start)..run.end,
            };
            editing.put(range, "");
        }
        let changes = editing.finish();
        let carets: Carets = self.carets.each(|index, _| Caret::at(changes.map(places[index], true)));
        self.change(changes, EditKind::Alone, carets);
    }

    /// A new line under each caret's line, or over it, and the caret in it.
    pub(crate) fn new_line_by(&mut self, is_under: bool) {
        let text: &str = &self.text;
        let mut around: AroundCarets<'_> = self.around_carets();
        let list: Vec<Replace> = self
            .carets()
            .iter()
            .map(|caret| {
                let at: usize = caret.head().0;
                if is_under {
                    let end: usize = letters::line_end(text, at);
                    return self.line_after(end..end, &mut around);
                }
                match letters::line_before(text, at) {
                    Some(above) => {
                        let end: usize = letters::line_end(text, above);
                        self.line_after(end..end, &mut around)
                    }
                    None => Replace { at: 0..0, new: self.line_break.to_string(), head: 0, stays_at: None },
                }
            })
            .collect();
        self.replace_each(EditKind::Alone, list);
        self.note_new_lines();
    }

    /// Each caret selects its whole lines, with the last one's line end; done
    /// again, a line more.
    pub(crate) fn select_lines(&mut self) {
        let text: &str = &self.text;
        let carets: Carets = self.carets.each(|_, caret| {
            let range: Range<usize> = caret.bytes();
            Caret::selecting(SourceByte(letters::line_start(text, range.start)), SourceByte(letters::next_line(text, range.end).unwrap_or(text.len())))
        });
        self.put_carets(carets);
    }

    /// The lines the carets touch become comments; when each of them is one,
    /// they become code again.
    pub(crate) fn toggle_comment(&mut self) {
        let edits: Vec<(Range<usize>, String)> = match (self.language.line_comments.first(), self.language.block_comment) {
            (Some(mark), _) => self.line_runs().into_iter().flat_map(|run| self.comment_lines(run, mark)).collect(),
            (None, Some((open, close))) => self.line_runs().into_iter().flat_map(|run| self.comment_block(run, open, close)).collect(),
            (None, None) => return,
        };
        self.change_places(
            EditKind::Alone,
            |editing| {
                for (at, new) in &edits {
                    editing.put(at.clone(), new);
                }
            },
            |changes, caret| caret.mapped(changes),
        );
    }

    /// What puts `mark` before each line of `run`, or takes it out of them.
    fn comment_lines(&self, run: Range<usize>, mark: &str) -> Vec<(Range<usize>, String)> {
        let text: &str = &self.text;
        let width: usize = self.indent.width;
        let all: Vec<usize> = letters::lines_of(text, &run);
        let is_blank = |start: &usize| letters::is_blank_line(text, *start);
        // Blank lines are left alone, unless there is nothing else.
        let lines: Vec<usize> = if all.iter().all(is_blank) { all } else { all.into_iter().filter(|start| !is_blank(start)).collect() };
        let starts: Vec<usize> = lines.iter().map(|start| letters::indent_end(text, *start)).collect();
        let has_mark = |start: usize| text.get(start..start + mark.len()).is_some_and(|here| here.eq_ignore_ascii_case(mark));
        if starts.iter().all(|start| has_mark(*start)) {
            return starts.iter().map(|start| (*start..start + mark.len() + usize::from(text[start + mark.len()..].starts_with(' ')), String::new())).collect();
        }
        // In one column, the one of the line least deep.
        let column: usize = lines.iter().zip(&starts).map(|(line, start)| letters::column_at(text, *line, *start, width)).min().unwrap_or(0);
        let new: String = [mark, " "].concat();
        lines
            .iter()
            .map(|line| {
                let at: usize = letters::place_at_column(text, *line, column, width);
                (at..at, new.clone())
            })
            .collect()
    }

    /// What puts a comment of many lines around `run`, or takes it away: for
    /// a language that has no other (HTML, CSS).
    fn comment_block(&self, run: Range<usize>, open: &str, close: &str) -> Vec<(Range<usize>, String)> {
        let text: &str = &self.text;
        let start: usize = letters::indent_end(text, run.start);
        let words: &str = text[start..run.end].trim_end_matches([' ', '\t']);
        let end: usize = start + words.len();
        if words.len() >= open.len() + close.len() && words.starts_with(open) && words.ends_with(close) {
            let (first, last) = (start + open.len(), end - close.len());
            let after: usize = usize::from(text[first..last].starts_with(' '));
            let before: usize = usize::from(last > first + after && text[first + after..last].ends_with(' '));
            return vec![(start..first + after, String::new()), (last - before..end, String::new())];
        }
        vec![(start..start, [open, " "].concat()), (run.end..run.end, [" ", close].concat())]
    }
}
