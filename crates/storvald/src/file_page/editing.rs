//! What the person types into an open file, and how it comes to the disk.
//!
//! The text is the Document `code`'s from the moment it shows there. It is
//! saved at Ctrl+S, and by itself each time the person leaves it: for
//! another file, another page or another program. What another program
//! writes into the file meanwhile comes in as one step of undo; lines that
//! both changed wait for an answer, and until then nothing is saved.
//!
//! What is not saved is kept for the next start of Storvald (`kept_typing`), a
//! second after it was typed: a file that comes back then has it as one step
//! of undo, over what the disk holds by now.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use turbodot::gogo::SourceByte;
use turbodot::prelude::*;

use super::{FilePage, MAX_TEXT_BYTES, NAMES};
use crate::cannot::{cannot, name_at};
use crate::kept_typing::Kept;
use crate::merge::{Clash, Keep, Merged, merge};
use crate::preview_page::is_gogo;
use crate::text_file::{Encoding, Stamp, TextFile, write_text};
use crate::{AppState, UnsavedFile};

/// How many places that both changed the bar shows, and how many lines of
/// each side of one.
const MOST_CLASHES: usize = 4;
const MOST_LINES: usize = 12;

/// How long after a letter the text is kept for the next start of Storvald.
/// Each time writes all of the text, so it is not done at each letter.
const KEEP_AFTER_SECS: f32 = 1.0;

/// What a file that shows as text holds on the disk, as far as its page
/// knows.
#[derive(Clone, Debug)]
pub struct OnDisk {
    /// Its text when it was read or written last. What was typed since is
    /// merged with what another program writes over it.
    pub text: Arc<str>,
    pub encoding: Encoding,
    /// When that was. `None`: the OS does not say.
    pub stamp: Option<Stamp>,
    /// A save gives its own bytes back (`TextFile::is_exact`): only then is
    /// it typed in.
    pub is_exact: bool,
}

impl OnDisk {
    /// What `file`, read when the disk said `stamp`, holds.
    pub fn of(file: &TextFile, stamp: Option<Stamp>) -> OnDisk {
        OnDisk { text: Arc::from(file.text.as_str()), encoding: file.encoding, stamp, is_exact: file.is_exact }
    }

    /// Reads the text file at `path`. `None`: there is none, or it holds
    /// something else now.
    ///
    /// The stamp is taken before the bytes are read: a program that writes in
    /// between gives the file another one, and it is read again.
    pub(super) fn read(path: &Path) -> Option<OnDisk> {
        let stamp: Option<Stamp> = Stamp::of(path);
        if std::fs::metadata(path).ok()?.len() > MAX_TEXT_BYTES {
            return None;
        }
        Some(OnDisk::of(&TextFile::of(std::fs::read(path).ok()?)?, stamp))
    }
}

/// Why what was typed is not on the disk, and cannot come there by itself.
#[derive(Debug)]
pub(super) enum Trouble {
    /// The file could not be written: why, in the OS's words.
    NotWritten(String),
    /// Another program wrote this, in the same lines as the person.
    Clash(OnDisk),
    /// There is no text file any more to bring it together with: why.
    Gone(&'static str),
}

/// What the bar says over a file that shows and cannot be typed in.
const READ_ONLY_NOTE: &str = "This file is not written in UTF-8, so you can only read it here: a save would spoil its letters.";

/// The changes of `merged`, as a Document takes them.
fn edits_of(merged: &Merged) -> impl Iterator<Item = (std::ops::Range<SourceByte>, &str)> {
    merged.edits.iter().map(|(range, new)| (SourceByte(range.start)..SourceByte(range.end), new.as_str()))
}

/// The places that both changed, as Markdown: each with the two sides.
fn clash_text(clashes: &[Clash]) -> String {
    let places: String = if clashes.len() == 1 { "the same lines".to_string() } else { format!("the same lines in {} places", clashes.len()) };
    let mut text: String = format!("Another program changed {places} as you. Nothing is saved until you choose.");
    for clash in clashes.iter().take(MOST_CLASHES) {
        for (whose, lines) in [(format!("Line {}, yours", clash.line), &clash.mine), ("Theirs".to_string(), &clash.theirs)] {
            if lines.is_empty() {
                text.push_str(&format!("\n\n{whose}: deleted."));
                continue;
            }
            // Longer than any in the lines, so none of them ends the block.
            let longest: usize = lines.split(|letter| letter != '`').map(str::len).max().unwrap_or_default();
            let fence: String = "`".repeat(longest.max(2) + 1);
            let shown: String = lines.lines().take(MOST_LINES).collect::<Vec<_>>().join("\n");
            let more: &str = if lines.lines().count() > MOST_LINES { "\n…" } else { "" };
            text.push_str(&format!("\n\n{whose}:\n\n{fence}\n{shown}{more}\n{fence}"));
        }
    }
    if let Some(more) = clashes.len().checked_sub(MOST_CLASHES).filter(|more| *more > 0) {
        text.push_str(&format!("\n\nAnd {more} more."));
    }
    text
}

impl FilePage {
    /// Where the file lies.
    pub(super) fn file(&self) -> PathBuf {
        self.folder.join(&self.path)
    }

    /// Whether the person may type in the file: one of their own, whose
    /// letters a save does not spoil.
    pub(super) fn can_type(&self) -> bool {
        self.disk.as_ref().is_some_and(|disk| disk.is_exact)
    }

    /// Whether the text has changes that are not on the disk.
    pub fn is_unsaved(&self, host: &Host<AppState>) -> bool {
        self.has_source && (self.must_save || host.ui.runtime.is_changed(NAMES.code))
    }

    /// The text as it is now, what was typed in it.
    fn text<'h>(&self, host: &'h Host<AppState>) -> &'h str {
        host.ui.source_of(NAMES.code).unwrap_or_default()
    }

    /// The text changed: what shows beside it follows, and the window knows
    /// whether it is saved.
    pub(super) fn text_changed(&mut self, host: &mut Host<AppState>) {
        self.is_formatted_stale = true;
        self.find.text_changed();
        self.forget_link(host);
        self.tell_unsaved(host);
        if self.is_listed_unsaved {
            self.keep_in_secs.get_or_insert(KEEP_AFTER_SECS);
        }
    }

    /// The file, as Storvald lists those that are not saved.
    pub(super) fn unsaved_file(&self) -> UnsavedFile {
        UnsavedFile { project: self.folder.clone(), path: self.path.clone() }
    }

    /// Tells the page that its pane lies in the page of the project in
    /// `folder` from now on, where its file is the one at `path`: a path in
    /// that project, or a full path for a file outside it. The file on the
    /// disk is the same one.
    ///
    /// Needed when the person drags the file's pane into another project's
    /// panes: what was typed and not saved is listed under the project that
    /// shows it, so the next start of Storvald brings it back there, and not
    /// in the project it left.
    pub(crate) fn move_to_project(&mut self, host: &mut Host<AppState>, folder: PathBuf, path: String) {
        let before: UnsavedFile = self.unsaved_file();
        if std::mem::take(&mut self.is_listed_unsaved) {
            host.app.unsaved_files.retain(|unsaved| *unsaved != before);
        }
        host.app.kept_typing.forget(&before);
        (self.folder, self.path) = (folder, path);
        self.tell_unsaved(host);
        // Kept under its new place at the next frame.
        if self.is_listed_unsaved {
            self.keep_in_secs = Some(0.0);
        }
    }

    /// Keeps the typing once its time has come (`KEEP_AFTER_SECS`).
    pub(super) fn keep_in_time(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if let Some(secs) = &mut self.keep_in_secs {
            *secs -= dt_sec;
            if *secs <= 0.0 {
                self.keep_typing(host);
            }
        }
    }

    /// Keeps what was typed for the next start of Storvald, when it changed
    /// since that was done last.
    fn keep_typing(&mut self, host: &mut Host<AppState>) {
        if self.keep_in_secs.take().is_none() || !self.is_unsaved(host) {
            return;
        }
        let Some(disk) = &self.disk else { return };
        let kept: Kept = Kept { project: self.folder.clone(), path: self.path.clone(), encoding: disk.encoding, on_disk: disk.text.to_string(), typed: self.text(host).to_string() };
        host.app.kept_typing.keep(kept);
    }

    /// Puts `typed`, what an earlier run of Storvald kept of this file, back
    /// into its text as one step of undo. Then comes what the disk holds `now`:
    /// another program may have written the file since, or deleted it.
    pub(super) fn bring_back(&mut self, host: &mut Host<AppState>, typed: &str, now: Option<OnDisk>) {
        // A Markdown file comes back as it is written: there it was typed in.
        let is_focus_due: bool = self.is_text_focus_due;
        self.show_source(host, true);
        self.is_text_focus_due = is_focus_due;
        let back: Merged = merge(self.text(host), self.text(host), typed, None);
        host.ui.edit_text(NAMES.code, edits_of(&back)).expect("whole lines of the text, none over another");
        self.text_changed(host);
        // It is kept as it is.
        self.keep_in_secs = None;
        self.take_again(host, now);
        if !self.is_unsaved(host) {
            host.app.kept_typing.forget(&self.unsaved_file());
        }
    }

    /// Lists the file among those that are not saved, or takes it out: its
    /// tab then shows a dot, and the window asks before it closes. A `.gogo`
    /// file's text goes to the pages made from it.
    fn tell_unsaved(&mut self, host: &mut Host<AppState>) {
        let is_unsaved: bool = self.is_unsaved(host);
        if is_gogo(&self.path) {
            let text: Option<&str> = is_unsaved.then(|| host.ui.source_of(NAMES.code).unwrap_or_default());
            host.app.note_typed_gogo(&self.file(), text);
        }
        if std::mem::replace(&mut self.is_listed_unsaved, is_unsaved) == is_unsaved {
            return;
        }
        let file: UnsavedFile = self.unsaved_file();
        if is_unsaved {
            host.app.unsaved_files.push(file);
        } else {
            self.keep_in_secs = None;
            host.app.kept_typing.forget(&file);
            host.app.unsaved_files.retain(|unsaved| *unsaved != file);
        }
    }

    /// Saves what was typed, with what another program wrote meanwhile.
    ///
    /// Returns whether all of it is on the disk now. When not, the bar over
    /// the text says why, and it is kept for the next start.
    pub fn save(&mut self, host: &mut Host<AppState>) -> bool {
        // The typing of an earlier run does not show yet.
        if self.waits_for_typing {
            return false;
        }
        let is_saved: bool = self.save_now(host);
        if !is_saved {
            self.keep_typing(host);
        }
        is_saved
    }

    fn save_now(&mut self, host: &mut Host<AppState>) -> bool {
        if !self.is_unsaved(host) {
            return true;
        }
        let path: PathBuf = self.file();
        // Written since, a moment ago at most: the OS has not told of it yet.
        if self.disk.as_ref().is_some_and(|disk| Stamp::of(&path) != disk.stamp) || matches!(self.trouble, Some(Trouble::Clash(_))) {
            self.take_again(host, OnDisk::read(&path));
        }
        if matches!(self.trouble, Some(Trouble::Clash(_) | Trouble::Gone(_))) || !self.is_unsaved(host) {
            return !self.is_unsaved(host);
        }
        self.write(host)
    }

    /// Writes the text into the file as it is.
    ///
    /// Returns whether it is there.
    fn write(&mut self, host: &mut Host<AppState>) -> bool {
        let text: Arc<str> = Arc::from(self.text(host));
        let Some(disk) = &mut self.disk else { return false };
        self.trouble = match write_text(&self.folder.join(&self.path), &text, disk.encoding) {
            Ok(stamp) => {
                (disk.text, disk.stamp) = (text, Some(stamp));
                self.must_save = false;
                host.ui.runtime.mark_saved(NAMES.code);
                None
            }
            Err(why) => Some(Trouble::NotWritten(why)),
        };
        self.show_trouble(host);
        self.tell_unsaved(host);
        if self.own.is_some() {
            self.show_offer_bar(host);
        }
        self.trouble.is_none()
    }

    /// Takes what the disk holds now, the file having changed there. `None`:
    /// there is no file of text any more.
    pub(super) fn take_again(&mut self, host: &mut Host<AppState>, now: Option<OnDisk>) {
        if !self.is_unsaved(host) && now.as_ref().is_none_or(|now| !now.is_exact) {
            // Nothing is lost: it shows as what it is now.
            self.drop_source(host);
            self.is_read_due = true;
            return;
        }
        match now {
            None => self.trouble = Some(Trouble::Gone(if self.file().exists() { "Another program wrote something else than text into this file." } else { "Another program deleted this file." })),
            Some(now) if !now.is_exact => self.trouble = Some(Trouble::Gone("Another program wrote this file anew, and not in UTF-8.")),
            Some(now) => self.bring_in(host, now),
        }
        self.show_trouble(host);
    }

    /// Brings `theirs`, what another program wrote into the file, into the
    /// text as one step of undo: what was typed stays, and Ctrl+Z takes what
    /// came out again. Lines that both changed stay as typed and wait for an
    /// answer.
    fn bring_in(&mut self, host: &mut Host<AppState>, theirs: OnDisk) {
        let Some(disk) = &self.disk else { return };
        if disk.text == theirs.text {
            // Written anew as it was, or never.
            self.disk = Some(theirs);
            self.trouble = None;
            return;
        }
        let merged: Merged = merge(&disk.text, self.text(host), &theirs.text, None);
        self.put(host, &merged, &theirs);
        if merged.clashes.is_empty() {
            self.disk = Some(theirs);
            self.trouble = None;
        } else {
            self.trouble = Some(Trouble::Clash(theirs));
        }
        if !merged.edits.is_empty() {
            self.text_changed(host);
        }
        if self.is_markdown && std::mem::take(&mut self.is_formatted_stale) {
            self.format(host);
        }
        self.tell_unsaved(host);
    }

    /// Changes the text as `merged` says. It is saved when it then says what
    /// `on_disk` does.
    fn put(&mut self, host: &mut Host<AppState>, merged: &Merged, on_disk: &OnDisk) {
        host.ui.edit_text(NAMES.code, edits_of(merged)).expect("whole lines of the text, none over another");
        self.must_save = *self.text(host) != *on_disk.text;
        if !self.must_save {
            host.ui.runtime.mark_saved(NAMES.code);
        }
    }

    /// The person's answer to lines that both changed.
    pub(super) fn answer(&mut self, host: &mut Host<AppState>, keep: Keep) {
        let (Some(Trouble::Clash(theirs)), Some(disk)) = (self.trouble.take(), &self.disk) else { return };
        let merged: Merged = merge(&disk.text, self.text(host), &theirs.text, Some(keep));
        self.put(host, &merged, &theirs);
        self.disk = Some(theirs);
        self.text_changed(host);
        self.save(host);
        self.show_trouble(host);
        host.focus(NAMES.code);
    }

    /// "Try again" over a file that could not be written, "Save it again" over
    /// one that is gone.
    pub(super) fn write_again(&mut self, host: &mut Host<AppState>) {
        self.trouble = None;
        self.must_save = true;
        self.write(host);
    }

    /// Takes what was typed and not saved out of the text: Ctrl+Z brings it
    /// back. A file that is gone then says so.
    pub(super) fn drop_changes(&mut self, host: &mut Host<AppState>) {
        let was_gone: bool = matches!(self.trouble.take(), Some(Trouble::Gone(_)));
        if let Some(disk) = self.disk.clone() {
            let back: Merged = merge(self.text(host), self.text(host), &disk.text, None);
            self.put(host, &back, &disk);
            self.text_changed(host);
        }
        self.show_trouble(host);
        // Another program may have written it since.
        self.is_read_due = true;
        if was_gone {
            self.drop_source(host);
        }
    }

    /// The text is the Document's no more: the file is read whole again.
    fn drop_source(&mut self, host: &mut Host<AppState>) {
        self.must_save = false;
        host.ui.runtime.mark_saved(NAMES.code);
        self.tell_unsaved(host);
        self.trouble = None;
        self.has_source = false;
        self.left_at = None;
    }

    /// Shows the bar that says what is wrong with the file, or hides it.
    pub(super) fn show_trouble(&self, host: &mut Host<AppState>) {
        let (words, again): (String, &str) = match &self.trouble {
            Some(Trouble::NotWritten(why)) => (format!("{} Your changes are only in this window.", cannot(format!("save file `{}`", name_at(Path::new(&self.path))), why)), "Try again"),
            Some(Trouble::Gone(why)) => (format!("{why} Your changes are only in this window."), "Save it again"),
            Some(Trouble::Clash(theirs)) => {
                let clashes: Vec<Clash> = self.disk.as_ref().map(|disk| merge(&disk.text, self.text(host), &theirs.text, None).clashes).unwrap_or_default();
                (clash_text(&clashes), "")
            }
            None if self.disk.as_ref().is_some_and(|disk| !disk.is_exact) => (READ_ONLY_NOTE.to_string(), ""),
            None => (String::new(), ""),
        };
        let is_clash: bool = matches!(self.trouble, Some(Trouble::Clash(_)));
        host.ui.set_visible(NAMES.save_bar, !words.is_empty());
        host.ui.set_markdown(NAMES.save_words, &words);
        host.ui.set_visible(NAMES.save_buttons, self.trouble.is_some());
        host.ui.set_text(NAMES.save_again, again);
        for (button, shows) in [(NAMES.keep_mine, is_clash), (NAMES.take_theirs, is_clash), (NAMES.save_again, !again.is_empty()), (NAMES.drop_changes, !again.is_empty())] {
            host.ui.set_visible(button, shows);
        }
    }

    /// Puts the file's text on the Document that is typed in, when it is not
    /// there yet: a Markdown file's, at its first "Edit".
    fn fill_source(&mut self, host: &mut Host<AppState>) {
        let Some(disk) = self.disk.as_ref().filter(|_| !self.has_source) else { return };
        let read: ReadText = host.ui.text_reader(NAMES.code).read_code(disk.text.to_string(), super::syntax_of(Path::new(&self.path)));
        host.ui.set_read_text(NAMES.code, read);
        host.ui.runtime.set_prop(NAMES.code, prop::EDITABLE, disk.is_exact);
        self.has_source = true;
    }

    /// Shows a Markdown file as it is written, ready to type in, or as it
    /// reads (`is_source` false), with the same part of it in view.
    ///
    /// The caret comes to the part in view, or to the words selected; one who
    /// only looked at the other side and comes back finds it where it was.
    pub(super) fn show_source(&mut self, host: &mut Host<AppState>, is_source: bool) {
        if !self.is_markdown_file || !self.shows_text || is_source != self.is_markdown || (is_source && !self.can_type()) {
            return;
        }
        if is_source {
            self.fill_source(host);
            let top: Option<SourceByte> = host.ui.place_at_top(NAMES.markdown);
            let selected = host.ui.runtime.selected_places(NAMES.markdown);
            if let Some(top) = top.filter(|top| selected.is_some() || self.left_at != Some(*top)) {
                host.ui.runtime.select_places(NAMES.code, selected.unwrap_or(top..top));
                host.ui.runtime.set_place_at_top(NAMES.code, top);
            }
        } else {
            self.save(host);
            if std::mem::take(&mut self.is_formatted_stale) {
                self.format(host);
            }
            let top: SourceByte = host.ui.place_at_top(NAMES.code).unwrap_or_default();
            host.ui.runtime.set_place_at_top(NAMES.markdown, top);
            self.is_left_at_due = true;
        }
        self.is_markdown = !is_source;
        host.ui.set_visible(NAMES.markdown, !is_source);
        host.ui.set_visible(NAMES.code, is_source);
        host.ui.set_text(NAMES.edit_toggle, if is_source { "Done" } else { "Edit" });
        self.is_text_focus_due = true;
        // The places found are the other text's.
        if self.find.is_open() {
            host.ui.runtime.highlight_places(if is_source { NAMES.markdown } else { NAMES.code }, &[]);
            self.find.look_in(host, self.searched());
        }
    }

    /// Reads the text typed into the Document that shows Markdown as it reads.
    fn format(&self, host: &mut Host<AppState>) {
        let text: String = self.text(host).to_string();
        let read: ReadText = host.ui.text_reader(NAMES.markdown).read_markdown(text);
        self.show_formatted(host, read);
    }

    /// Opens the file to type in: a Markdown file as it is written, with the
    /// keyboard. Once its text shows, when it does not yet.
    pub fn start_typing(&mut self, host: &mut Host<AppState>) {
        self.is_typing_due = !self.shows_text;
        if self.shows_text {
            self.show_source(host, true);
            self.is_text_focus_due = true;
        }
    }

    /// Leaves the keyboard where it is when the text shows: the person types
    /// something else by now.
    pub fn leave_keyboard(&mut self) {
        (self.is_typing_due, self.is_text_focus_due) = (false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when the bar leaves out a side, or a block of code in the lines
    /// ends the block they show in.
    #[test]
    fn the_bar_shows_both_sides_of_a_clash() {
        let clash = |line: usize, mine: &str, theirs: &str| Clash { line, mine: mine.to_string(), theirs: theirs.to_string() };
        assert_eq!(clash_text(&[clash(3, "a\nb\n", "")]), "Another program changed the same lines as you. Nothing is saved until you choose.\n\nLine 3, yours:\n\n```\na\nb\n```\n\nTheirs: deleted.");
        let text: String = clash_text(&[clash(1, "```rust\n", "x\n"), clash(9, "y\n", "z\n")]);
        assert!(text.starts_with("Another program changed the same lines in 2 places as you."), "{text}");
        assert!(text.contains("````\n```rust\n````") && text.contains("Line 9, yours"), "{text}");
        let many: String = clash_text(&vec![clash(1, &"long\n".repeat(40), "x\n"); 7]);
        assert_eq!((many.matches("long").count(), many.matches("…").count()), (MOST_CLASHES * MOST_LINES, MOST_CLASHES));
        assert!(many.ends_with("And 3 more."), "{many}");
    }
}
