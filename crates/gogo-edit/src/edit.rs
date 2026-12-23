//! `TextEdit`: the text, its carets, and the one way every change takes.

use crate::caret::{Caret, Carets};
use crate::changes::{Changes, SourceByte};
use crate::indent::Indent;
use crate::language::Language;
use crate::letters;
use crate::matches::SameWords;
use crate::moves::{Drag, SelectBy};
use crate::typing::Composed;
use std::ops::Range;

/// A text a person edits: its letters, its carets, and what to undo.
///
/// Used by whoever shows text to type in. It knows no window, no key and no
/// font: the one who shows it turns a key into an `EditCommand`, hands typed
/// letters to `type_text`, answers where letters stand (`TextRows`), and
/// after that reads what changed (`take_changes`) and where the carets are.
///
/// The text is kept as it was given, its line ends too, as one string: a
/// place in it is a byte, and reading it copies nothing. A letter typed into
/// a megabyte moves the bytes after it, about 10 µs.
///
/// ```
/// use gogo_edit::{EditCommand, MonospaceRows, TextEdit};
///
/// let mut edit = TextEdit::new("let a = 1;\n".to_string());
/// edit.type_text("pub");
/// assert_eq!(edit.text(), "publet a = 1;\n");
/// edit.run(EditCommand::Undo, &mut MonospaceRows::default());
/// // A word typed is one step.
/// assert_eq!(edit.text(), "let a = 1;\n");
/// ```
#[derive(Debug)]
pub struct TextEdit {
    pub(crate) text: String,
    pub(crate) carets: Carets,
    pub(crate) language: &'static Language,
    pub(crate) indent: Indent,
    pub(crate) line_break: &'static str,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// What the last edit was, when the next one of its kind joins its undo
    /// step. `None` after a caret moved, or after a step that stands alone.
    run: Option<EditKind>,
    /// A number each state of the text has for itself; undo brings the old
    /// one back.
    version: u64,
    last_version: u64,
    saved_version: u64,
    /// What changed since `take_changes`.
    since: Changes,
    /// The closing marks that came by themselves and can still be typed
    /// over.
    pub(crate) closed: Vec<ClosedPair>,
    /// The lines that hold nothing but the spaces Enter put there. The next
    /// edit takes those spaces out again, unless it is in that line.
    spaced_lines: Vec<usize>,
    /// What "the next same word" compares while carets are added for it.
    pub(crate) same_words: Option<SameWords>,
    /// Where the carets were before each time they moved, for `UndoCaret`.
    carets_before: Vec<Carets>,
    /// The letters being composed (`compose`).
    pub(crate) composed: Option<Composed>,
    /// What the last press selected by: a drag after it goes on so.
    pub(crate) pressed_by: SelectBy,
    /// What a drag goes on from.
    pub(crate) drag: Drag,
}

/// How many moves of the carets `UndoCaret` can take back.
const CARETS_KEPT: usize = 50;

/// A pair of marks whose second one came by itself when the first was typed.
#[derive(Clone, Debug)]
pub(crate) struct ClosedPair {
    /// The letters between the marks.
    pub inner: Range<usize>,
    pub close: &'static str,
}

/// One step of undo.
#[derive(Debug)]
struct Step {
    changes: Changes,
    carets_before: Carets,
    carets_after: Carets,
    version_before: u64,
    version_after: u64,
}

/// What an edit is, so that a run of the same kind is undone in one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditKind {
    /// A letter that is no space.
    Letter,
    /// The first space after a word: what is typed after it joins it, so a
    /// step of undo is a space and the word after it.
    Space,
    /// A second space in a row, and those after it.
    Spaces,
    Backspace,
    Delete,
    /// A step for itself: a paste, a command.
    Alone,
}

impl EditKind {
    /// Whether an edit of this kind joins the step of a run of `run`.
    fn joins(self, run: Option<EditKind>) -> bool {
        match (run, self) {
            (None, _) | (_, EditKind::Alone) => false,
            (Some(EditKind::Space), EditKind::Letter | EditKind::Spaces) => true,
            (Some(EditKind::Space | EditKind::Spaces), EditKind::Space | EditKind::Spaces) => true,
            (Some(run), kind) => run == kind,
        }
    }
}

/// One caret's part of an edit: the letters `at` become `new`, and the caret
/// stands `head` bytes into it.
pub(crate) struct Replace {
    pub at: Range<usize>,
    pub new: String,
    pub head: usize,
    /// The caret stays at this place of the old text instead.
    pub stays_at: Option<usize>,
}

impl Replace {
    /// `at` becomes `new` and the caret stands after it.
    pub fn with(at: Range<usize>, new: impl Into<String>) -> Replace {
        let new: String = new.into();
        Replace { at, head: new.len(), new, stays_at: None }
    }
}

/// The places of one edit, put in the order of the text.
///
/// Needed so what is typed, deleted or pasted takes the spaces out of the
/// lines Enter left blank (`TextEdit::spaced_lines`), and so two carets that
/// would take the same letters do not.
pub(crate) struct Editing<'t> {
    text: &'t str,
    changes: Changes,
    /// The spaces to take out, in the order of the text.
    spaces: std::iter::Peekable<std::vec::IntoIter<Range<usize>>>,
    /// Where the last place put ends.
    end: usize,
}

impl<'t> Editing<'t> {
    pub fn new(text: &'t str, spaces: Vec<Range<usize>>) -> Editing<'t> {
        Editing { text, changes: Changes::default(), spaces: spaces.into_iter().peekable(), end: 0 }
    }

    /// The letters `at` become `new`. Returns where `new` starts in the text
    /// after. Letters that a place before took already are left out.
    pub fn put(&mut self, at: Range<usize>, new: &str) -> usize {
        let at: Range<usize> = at.start.max(self.end)..at.end.max(self.end);
        // A line put before it leaves the spaces as they were.
        let is_line_before = |spaces: &Range<usize>| at == (spaces.start..spaces.start) && new.ends_with('\n');
        while let Some(spaces) = self.spaces.next_if(|spaces| spaces.start <= at.end && !is_line_before(spaces)) {
            // Outside the line, or a new line right after it.
            let is_after: bool = spaces.end < at.start || (at == (spaces.end..spaces.end) && new.starts_with(['\r', '\n']));
            if is_after && spaces.start >= self.end {
                self.changes.add(self.text, spaces, "");
            }
        }
        self.end = at.end;
        self.changes.add(self.text, at, new)
    }

    pub fn finish(mut self) -> Changes {
        for spaces in self.spaces.by_ref().filter(|spaces| spaces.start >= self.end) {
            self.changes.add(self.text, spaces, "");
        }
        self.changes
    }
}

/// Why `TextEdit::edit` changed nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// Two places take the same letters.
    Overlap(Range<SourceByte>),
    /// A place ends after the text does, or cuts a letter in two.
    NoSuchPlace(Range<SourceByte>),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Overlap(place) => write!(f, "the edit at bytes {}..{} starts inside the one before it: two edits cannot change the same letters", place.start.0, place.end.0),
            EditError::NoSuchPlace(place) => write!(f, "there is no place {}..{}: it ends after the text, or cuts a letter in two", place.start.0, place.end.0),
        }
    }
}

impl std::error::Error for EditError {}

impl TextEdit {
    /// `text` to edit, one caret at its start. The text is as saved
    /// (`is_changed`), its indentation is the one most of its lines have,
    /// and it has no language (`set_language`).
    pub fn new(text: String) -> TextEdit {
        TextEdit {
            indent: Indent::of(&text, Indent::DEFAULT),
            line_break: letters::line_break_of(&text),
            text,
            carets: Carets::one(Caret::at(SourceByte(0))),
            language: &Language::PLAIN,
            undo: Vec::new(),
            redo: Vec::new(),
            run: None,
            version: 0,
            last_version: 0,
            saved_version: 0,
            since: Changes::default(),
            closed: Vec::new(),
            spaced_lines: Vec::new(),
            same_words: None,
            carets_before: Vec::new(),
            composed: None,
            pressed_by: SelectBy::Letter,
            drag: Drag::None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn language(&self) -> &'static Language {
        self.language
    }

    pub fn set_language(&mut self, language: &'static Language) {
        self.language = language;
    }

    pub fn indent(&self) -> Indent {
        self.indent
    }

    pub fn set_indent(&mut self, indent: Indent) {
        self.indent = indent;
    }

    /// The carets in the order of the text; one at least.
    pub fn carets(&self) -> &[Caret] {
        self.carets.as_slice()
    }

    /// The caret that stays when the others go.
    pub fn main_caret(&self) -> Caret {
        *self.carets.main()
    }

    /// The caret added last, which the view keeps in sight.
    pub fn newest_caret(&self) -> Caret {
        *self.carets.newest()
    }

    /// Puts the carets at `carets`, the first one the main one. A place past
    /// the end goes to the end, one inside a letter to the letter's start.
    /// None given: nothing changes.
    pub fn set_carets(&mut self, carets: impl IntoIterator<Item = Caret>) {
        let snap = |at: SourceByte| SourceByte(letters::snap(&self.text, at.0));
        let list: Vec<Caret> = carets.into_iter().map(|caret| if caret.is_empty() { Caret::at(snap(caret.head())) } else { Caret::selecting(snap(caret.anchor()), snap(caret.head())) }).collect();
        if !list.is_empty() {
            let newest: usize = list.len() - 1;
            self.put_carets(Carets::new(list, 0, newest));
        }
    }

    /// Moves the carets. Ends a run of typing, so what is typed next is a
    /// step of undo of its own.
    pub(crate) fn put_carets(&mut self, carets: Carets) {
        if carets.is_same_place(&self.carets) {
            self.carets = carets;
            return;
        }
        self.run = None;
        self.same_words = None;
        self.composed = None;
        self.pressed_by = SelectBy::Letter;
        if self.carets_before.len() == CARETS_KEPT {
            self.carets_before.remove(0);
        }
        self.carets_before.push(std::mem::replace(&mut self.carets, carets));
        self.forget_left_pairs();
    }

    /// Moves the carets as a part of the typing: the run goes on, and redo
    /// comes back to these.
    pub(crate) fn step_carets(&mut self, carets: Carets) {
        self.carets = carets;
        if let Some(step) = self.undo.last_mut().filter(|step| self.run.is_some() && step.version_after == self.version) {
            step.carets_after = self.carets.clone();
        }
        self.forget_left_pairs();
    }

    /// Puts the carets where they were before they last moved.
    pub(crate) fn undo_carets(&mut self) {
        if let Some(carets) = self.carets_before.pop() {
            self.carets = carets;
            self.run = None;
            self.forget_left_pairs();
        }
    }

    /// Forgets each closing mark that came by itself and has no caret before
    /// it any more: from then on it is a mark like any other.
    fn forget_left_pairs(&mut self) {
        let (text, carets): (&str, &[Caret]) = (&self.text, self.carets.as_slice());
        self.closed.retain(|pair| {
            // The carets are in order: of those that start in the pair, or
            // after it, the first one ends first.
            let first: usize = carets.partition_point(|caret| caret.bytes().start < pair.inner.start);
            text[pair.inner.end..].starts_with(pair.close) && carets.get(first).is_some_and(|caret| caret.bytes().end <= pair.inner.end)
        });
    }

    /// Where the closing marks that came by themselves stand, those `is_it`
    /// says yes for, in order.
    ///
    /// Needed by what asks for each caret: of thousands, none looks through
    /// all the marks.
    pub(crate) fn closed_at(&self, is_it: impl Fn(&ClosedPair) -> bool) -> Vec<usize> {
        let mut places: Vec<usize> = self.closed.iter().filter(|pair| is_it(pair)).map(|pair| pair.inner.end).collect();
        places.sort_unstable();
        places
    }

    /// The spaces of the lines Enter left blank, for the next edit to take
    /// out.
    fn take_spaced_lines(&mut self) -> Vec<Range<usize>> {
        let text: &str = &self.text;
        std::mem::take(&mut self.spaced_lines).into_iter().filter(|start| letters::is_blank_line(text, *start)).map(|start| start..letters::line_end(text, start)).filter(|spaces| !spaces.is_empty()).collect()
    }

    /// Replaces each caret's letters by its own, in one step of `kind`.
    /// `list` has one entry a caret, in the order of the carets.
    pub(crate) fn replace_each(&mut self, kind: EditKind, list: Vec<Replace>) {
        let spaces: Vec<Range<usize>> = self.take_spaced_lines();
        let mut editing = Editing::new(&self.text, spaces);
        let starts: Vec<usize> = list.iter().map(|replace| editing.put(replace.at.clone(), &replace.new)).collect();
        let changes: Changes = editing.finish();
        let carets: Carets = self.carets.each(|index, _| {
            let replace: &Replace = &list[index];
            Caret::at(replace.stays_at.map_or(SourceByte(starts[index] + replace.head), |at| changes.map(SourceByte(at), true)))
        });
        self.change(changes, kind, carets);
    }

    /// Changes many places at once and moves the carets with the text:
    /// `put` puts them in the order of the text, `caret` says where each
    /// caret goes.
    pub(crate) fn change_places(&mut self, kind: EditKind, put: impl FnOnce(&mut Editing<'_>), mut caret: impl FnMut(&Changes, &Caret) -> Caret) {
        let mut editing = Editing::new(&self.text, Vec::new());
        put(&mut editing);
        let changes: Changes = editing.finish();
        let carets: Carets = self.carets.each(|_, old| caret(&changes, old));
        self.change(changes, kind, carets);
    }

    /// The one way the text changes: applies `changes`, puts the carets at
    /// `carets`, and keeps what brings both back.
    pub(crate) fn change(&mut self, changes: Changes, kind: EditKind, carets: Carets) {
        // Also when a letter is typed over the same one: it was typed.
        self.drag = Drag::None;
        if changes.is_empty() {
            self.put_carets(carets);
            return;
        }
        changes.apply(&mut self.text);
        for pair in &mut self.closed {
            pair.inner = changes.map(SourceByte(pair.inner.start), false).0..changes.map(SourceByte(pair.inner.end), true).0;
        }
        self.since = self.since.then(&changes);
        self.carets_before.clear();
        self.spaced_lines.clear();
        self.composed = None;
        self.last_version += 1;
        let version_before: u64 = std::mem::replace(&mut self.version, self.last_version);
        let carets_before: Carets = std::mem::replace(&mut self.carets, carets);
        self.redo.clear();
        self.run = match self.undo.last_mut().filter(|_| kind.joins(self.run)) {
            Some(step) => {
                step.changes = step.changes.then(&changes);
                step.carets_after = self.carets.clone();
                step.version_after = self.version;
                // Typed and taken back within the step: the text is the one
                // before it, and there is nothing to undo. What comes next must
                // not join the step before.
                if step.changes.is_empty() {
                    self.version = step.version_before;
                    self.undo.pop();
                    None
                } else {
                    Some(kind)
                }
            }
            None => {
                self.undo.push(Step { changes, carets_before, carets_after: self.carets.clone(), version_before, version_after: self.version });
                (kind != EditKind::Alone).then_some(kind)
            }
        };
        self.same_words = None;
        self.forget_left_pairs();
    }

    /// Ends a run of typing: the next edit is a step of undo of its own.
    pub(crate) fn end_run(&mut self) {
        self.run = None;
    }

    /// The kind a typed space has after what was typed before it.
    pub(crate) fn space_kind(&self) -> EditKind {
        if matches!(self.run, Some(EditKind::Space | EditKind::Spaces)) { EditKind::Spaces } else { EditKind::Space }
    }

    /// Remembers that Enter put the spaces at the start of each line of
    /// `lines`.
    pub(crate) fn note_spaced_lines(&mut self, lines: Vec<usize>) {
        self.spaced_lines = lines;
    }

    /// Takes the last step back, text and carets. `false` when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        let changes: Changes = step.changes.reversed();
        self.restore(&changes, step.carets_before.clone(), step.version_before);
        self.redo.push(step);
        true
    }

    /// Does again what `undo` took back. `false` when there is nothing: an
    /// edit after an undo ends it.
    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        self.restore(&step.changes, step.carets_after.clone(), step.version_after);
        self.undo.push(step);
        true
    }

    fn restore(&mut self, changes: &Changes, carets: Carets, version: u64) {
        changes.apply(&mut self.text);
        self.drag = Drag::None;
        self.since = self.since.then(changes);
        self.carets = carets;
        self.version = version;
        self.run = None;
        self.same_words = None;
        self.composed = None;
        self.closed.clear();
        self.spaced_lines.clear();
        self.carets_before.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// A number this state of the text has for itself: an edit gives it
    /// another, and undone the text has the number it had.
    ///
    /// Used to know whether a call changed the text, and which state of it a
    /// file was written from while the typing went on.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether the text is another than at the last `mark_saved`, or than the
    /// one given. Undone back to that one, it is not.
    pub fn is_changed(&self) -> bool {
        self.version != self.saved_version
    }

    /// The text as it is now is saved. What is typed next is a step of undo
    /// of its own, so undo comes back to it.
    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
        self.run = None;
    }

    /// What changed since the last call, as one list.
    ///
    /// Used by whoever shows the text, once a frame, to read the changed
    /// lines alone.
    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.since)
    }

    /// Changes the text from code, in one step of undo: the letters of each
    /// place become its new ones, put as they are, line ends too. The places
    /// are of the text as it is now and come in any order; two at one place
    /// are put in the order given. The carets stay at the letters they were
    /// at.
    pub fn edit<'n>(&mut self, edits: impl IntoIterator<Item = (Range<SourceByte>, &'n str)>) -> Result<(), EditError> {
        let mut edits: Vec<(Range<SourceByte>, &str)> = edits.into_iter().collect();
        edits.sort_by_key(|(place, _)| (place.start, place.end));
        let mut changes: Changes = Changes::default();
        let mut end: usize = 0;
        for (place, new) in edits {
            let at: Range<usize> = place.start.0..place.end.0;
            if at.start > at.end || !self.text.is_char_boundary(at.start) || !self.text.is_char_boundary(at.end) {
                return Err(EditError::NoSuchPlace(place));
            }
            if at.start < end {
                return Err(EditError::Overlap(place));
            }
            end = at.end;
            changes.add(&self.text, at, new);
        }
        let carets: Carets = self.carets.each(|_, caret| caret.mapped(&changes));
        self.change(changes, EditKind::Alone, carets);
        Ok(())
    }

    /// The line of `at`, from 0. Counts the line ends before it.
    pub fn line_of(&self, at: SourceByte) -> usize {
        self.text.as_bytes()[..letters::snap(&self.text, at.0)].iter().filter(|byte| **byte == b'\n').count()
    }

    /// Where line `line` starts, from 0; the last line's start, when there
    /// are fewer.
    pub fn line_start(&self, line: usize) -> SourceByte {
        let start: Option<usize> = match line {
            0 => Some(0),
            _ => self.text.bytes().enumerate().filter(|(_, byte)| *byte == b'\n').nth(line - 1).map(|(end, _)| end + 1),
        };
        SourceByte(start.unwrap_or_else(|| letters::line_start(&self.text, self.text.len())))
    }

    /// The column of `at` in its line, from 0, with a tab as wide as the
    /// indentation is set to.
    pub fn column_of(&self, at: SourceByte) -> usize {
        let at: usize = letters::snap(&self.text, at.0);
        letters::column_at(&self.text, letters::line_start(&self.text, at), at, self.indent.width)
    }
}
