//! The names in an open `.gogo` file: with Ctrl held, the one under the mouse
//! is a link to where it is written, and F12 goes there from the caret; a
//! handler's leads to the Rust code that hears it. A word that nothing of the
//! project writes, such as `Column` or `padding`, is a link to its docs. Under
//! each color, a bar of it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use turbodot::gogo::own_page_transitions::{OWN_PAGE_TRANSITIONS, OwnPageTransitionFile};
use turbodot::gogo::own_widgets::is_own_file;
use turbodot::gogo::{ColorNames, FileSort, GogoWord, LinkId, Mods, SourceByte, WordAt};
use turbodot::prelude::*;

use super::{FilePage, NAMES};
use crate::AppState;
use crate::cannot::cannot;
use crate::gogo_names::{GogoNames, LeadsTo, NamePlace};
use crate::preview_page::PreviewPage;
use crate::project_page::ProjectPage;
use crate::rust_handlers;

/// The link the name under the mouse is. There is one at a time.
const NAME_LINK: LinkId = LinkId(0);

/// What an open `.gogo` file's page knows of the names in it.
#[derive(Debug, Default)]
pub(super) struct Names {
    /// As the last compile found them; `None` before the first.
    found: Option<Arc<GogoNames>>,
    /// The colors the text shows.
    colors: Arc<ColorNames>,
    /// While Ctrl is held: the letter under the mouse, and where the name it
    /// is of leads.
    under_mouse: Option<(SourceByte, Option<LeadsTo>)>,
    /// The Rust code of a handler, looked for on a thread.
    handler: Option<HandlerLooked>,
}

/// A handler whose Rust code was looked for (`rust_handlers::find`).
#[derive(Debug)]
struct HandlerLooked {
    name: String,
    /// `Err`: the thread still looks. `Ok(None)`: no Rust code says it.
    found: Result<Option<NamePlace>, Receiver<Option<NamePlace>>>,
    /// F12 or the link was pressed before it was found.
    is_gone_to: bool,
}

impl FilePage {
    /// Shows a bar under each color of the text. Before the first compile only
    /// those written out (`#5B8CFF`) have one: what a name stands for is not
    /// known yet.
    ///
    /// Needed each time the text is shown for the first time: a Document with
    /// no text keeps no colors (`Runtime::show_colors`).
    pub(super) fn show_colors(&self, host: &mut Host<AppState>) {
        let colors: Arc<ColorNames> = self.names.colors.clone();
        host.ui.show_colors(NAMES.code, Some(colors));
    }

    /// Takes the names a compile of the file just found.
    ///
    /// With a mistake in the file, a name that has no color now keeps the one it
    /// had: half a line typed may hide the rest of the file from the compiler,
    /// and every bar would go away and come back with the next letter.
    pub(super) fn take_names(&mut self, host: &mut Host<AppState>) {
        let mut found: Option<Arc<GogoNames>> = None;
        host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, _| found = preview.names());
        let Some(found) = found else { return };
        let colors: Arc<ColorNames> = if found.has_mistake() { Arc::new(found.colors().filled_from(&self.names.colors)) } else { found.colors().clone() };
        if self.names.colors != colors {
            self.names.colors = colors;
            self.show_colors(host);
        }
        self.take_completion_names(&found);
        self.names.found = Some(found);
        self.forget_link(host);
        self.docs.look_again();
    }

    /// The name under the mouse is looked for again: the text or the names
    /// changed.
    pub(super) fn forget_link(&mut self, host: &mut Host<AppState>) {
        if self.names.under_mouse.take().is_some() {
            host.ui.link_place(NAMES.code, None);
        }
    }

    /// With Ctrl held, and no other key with it, makes the name under the mouse
    /// a link.
    ///
    /// Needed in each frame: Ctrl alone is no event, and it may go down with
    /// the mouse at rest. A letter that was looked at is not looked at again.
    pub(super) fn follow_ctrl(&mut self, host: &mut Host<AppState>) {
        let is_held: bool = host.device.mods() == Mods { ctrl: true, ..Mods::NONE };
        // The code may change before Ctrl is held again.
        if !is_held && self.names.handler.as_ref().is_some_and(|looked| !looked.is_gone_to) {
            self.names.handler = None;
        }
        let letter: Option<SourceByte> = host.device.mouse_at().filter(|_| is_held && self.shows_text && self.names.found.is_some()).and_then(|at| host.letter_at(NAMES.code, at));
        if letter == self.names.under_mouse.as_ref().map(|(letter, _)| *letter) {
            return;
        }
        let mut name = letter.and_then(|letter| self.name_at(host, letter).or_else(|| self.word_at(host, letter)));
        // A handler is a link once its code is found: with none, there is
        // nowhere to go.
        if let Some((_, LeadsTo::Handler(handler))) = &name {
            match self.look_for_handler(host, handler.clone()) {
                Ok(Some(_)) => {}
                Ok(None) => name = None,
                // Looked at again in the next frame.
                Err(()) => return,
            }
        }
        let (letters, place) = name.map_or((None, None), |(letters, place)| (Some((letters, NAME_LINK)), Some(place)));
        self.names.under_mouse = letter.map(|letter| (letter, place));
        host.ui.link_place(NAMES.code, letters);
    }

    /// The Rust code that hears `name`, as `HandlerLooked::found`. The first
    /// ask starts the look.
    fn look_for_handler(&mut self, host: &Host<AppState>, name: String) -> Result<Option<&NamePlace>, ()> {
        if self.names.handler.as_ref().is_none_or(|looked| looked.name != name) {
            let (to_page, found) = mpsc::channel();
            let (project, page, handler, waker): (PathBuf, String, String, _) = (self.folder.clone(), self.path.clone(), name.clone(), host.waker());
            // An error: the OS has no thread to give, and nothing is found.
            let _ = std::thread::Builder::new().name("storvald-handler".to_string()).spawn(move || {
                let _ = to_page.send(rust_handlers::find(&project, &page, &handler));
                waker.wake();
            });
            self.names.handler = Some(HandlerLooked { name, found: Err(found), is_gone_to: false });
        }
        let looked: &mut HandlerLooked = self.names.handler.as_mut().expect("just made");
        if let Err(of_thread) = &looked.found {
            match of_thread.try_recv() {
                Ok(found) => looked.found = Ok(found),
                Err(TryRecvError::Disconnected) => looked.found = Ok(None),
                Err(TryRecvError::Empty) => {}
            }
        }
        looked.found.as_ref().map(Option::as_ref).map_err(|_| ())
    }

    /// A handler's code is looked for.
    pub(super) fn is_handler_due(&self) -> bool {
        self.names.handler.as_ref().is_some_and(|looked| looked.found.is_err() || looked.is_gone_to)
    }

    /// Goes to the code of a handler that was asked for before it was found.
    pub(super) fn follow_handler(&mut self, host: &mut Host<AppState>) {
        let Some(looked) = self.names.handler.as_ref().filter(|looked| looked.is_gone_to) else { return };
        let Ok(found) = self.look_for_handler(host, looked.name.clone()) else { return };
        let found: Option<NamePlace> = found.cloned();
        self.names.handler = None;
        if let Some(place) = found {
            self.go_to_name(host, place);
        }
    }

    /// Goes to what a name leads to, at once or once it is found.
    fn go_to(&mut self, host: &mut Host<AppState>, leads_to: LeadsTo) {
        match leads_to {
            LeadsTo::Place(place) => self.go_to_name(host, place),
            LeadsTo::Handler(name) => {
                let _ = self.look_for_handler(host, name);
                if let Some(looked) = &mut self.names.handler {
                    looked.is_gone_to = true;
                }
                self.follow_handler(host);
            }
            LeadsTo::Docs { word, written } => {
                self.forget_link(host);
                self.show_word_in_docs(host, word, written);
            }
        }
    }

    /// The word `at` is in that no name of the project is: its letters, and
    /// its docs. `None` where no word is: in a number, a text, a comment.
    fn word_at(&self, host: &Host<AppState>, at: SourceByte) -> Option<(std::ops::Range<SourceByte>, LeadsTo)> {
        let text: &str = host.ui.source_of(NAMES.code)?;
        let WordAt { bytes, word } = GogoWord::word_at(text, at.0)?;
        let written: String = text[bytes.clone()].to_string();
        Some((SourceByte(bytes.start)..SourceByte(bytes.end), LeadsTo::Docs { word, written }))
    }

    /// The name `at` is in: its letters, and what it leads to.
    pub(super) fn name_at(&self, host: &Host<AppState>, at: SourceByte) -> Option<(std::ops::Range<SourceByte>, LeadsTo)> {
        self.names.found.as_ref()?.at(host.ui.source_of(NAMES.code)?, at)
    }

    /// What the name the caret is at leads to. A caret right after a name is at
    /// it too.
    pub(super) fn name_at_caret(&self, host: &Host<AppState>) -> Option<LeadsTo> {
        let caret: SourceByte = host.ui.runtime.selection_start(NAMES.code)?;
        let name = self.name_at(host, caret).or_else(|| self.name_at(host, SourceByte(caret.0.checked_sub(1)?)));
        name.map(|(_, place)| place)
    }

    /// The docs of the word the caret is at, or right after: where F12 leads
    /// from a word that is no name of the project.
    fn word_at_caret(&self, host: &Host<AppState>) -> Option<LeadsTo> {
        let caret: SourceByte = host.ui.runtime.selection_start(NAMES.code)?;
        let word = self.word_at(host, caret).or_else(|| self.word_at(host, SourceByte(caret.0.checked_sub(1)?)));
        word.map(|(_, docs)| docs)
    }

    /// The link was pressed: goes to where the name is written.
    pub(super) fn go_to_name_under_mouse(&mut self, host: &mut Host<AppState>) {
        if let Some((_, Some(leads_to))) = self.names.under_mouse.clone() {
            self.go_to(host, leads_to);
        }
    }

    /// Has the text's menu offer "Go to definition" on a name alone: what the
    /// project writes nowhere has none.
    pub(super) fn show_definition_item(&self, host: &mut Host<AppState>) {
        let has_definition: bool = self.name_at_caret(host).is_some();
        host.ui.runtime.set_prop(NAMES.go_to_definition, prop::DISABLED, !has_definition);
    }

    /// F12: goes to where the name at the caret is written, or to the docs
    /// of a word that is no name of the project.
    ///
    /// Returns whether the file has names at all: F12 is another's in a file
    /// with none.
    pub(super) fn go_to_name_at_caret(&mut self, host: &mut Host<AppState>) -> bool {
        if self.names.found.is_none() {
            // A page's file just opened: its first compile still runs.
            return self.has_preview;
        }
        if let Some(leads_to) = self.name_at_caret(host).or_else(|| self.word_at_caret(host)) {
            self.go_to(host, leads_to);
        }
        true
    }

    /// The files of the project of `sort` that a line of `text`, the file's,
    /// can name, as it writes them. None until the project was looked through.
    pub(super) fn files_to_name(&self, host: &mut Host<AppState>, sort: FileSort, text: &str) -> Vec<String> {
        let mut named: Vec<String> = Vec::new();
        ProjectPage::with_project_page(host, &self.folder, |project, _| {
            if let Some((found, files)) = self.names.found.as_ref().zip(project.every_file()) {
                named = found.files_to_name(sort, text, files);
            }
        });
        named
    }

    /// "Copy into my project" under one of gogo's own page transitions: writes
    /// gogo's block into `page_transitions/<name>.gogo` of the project's pages
    /// folder, adds the `uses` line for it to this file, and opens the copy,
    /// ready to type in. A file that is there already is not written again.
    ///
    /// Needed so a person changes a page transition with no file to look
    /// for: a block of the project is used in place of gogo's of the same
    /// name.
    ///
    /// Returns why the copy is not there, in words for the person.
    pub(super) fn copy_own_into_project(&mut self, host: &mut Host<AppState>, own: &OwnPageTransitionFile) -> Result<(), String> {
        let Some(found) = self.names.found.clone() else { return Ok(()) };
        let named: String = format!("page_transitions/{}.gogo", own.name);
        let pages: String = found.pages_folder();
        let path: String = if pages.is_empty() { named.clone() } else { format!("{pages}/{named}") };
        let on_disk: PathBuf = self.folder.join(&path);
        if !on_disk.is_file() {
            let folder_made = on_disk.parent().map_or(Ok(()), std::fs::create_dir_all);
            folder_made.and_then(|()| std::fs::write(&on_disk, own.text)).map_err(|why| cannot(format!("write file `{path}`"), why))?;
        }
        let text: &str = host.ui.source_of(NAMES.code).unwrap_or_default();
        if let Some((at, line)) = uses_line_to_add(text, &named).filter(|_| self.can_type()) {
            host.ui.edit_text(NAMES.code, [(SourceByte(at)..SourceByte(at), line.as_str())]).expect("a place of the text as it is");
            self.text_changed(host);
        }
        self.save(host);
        host.with_parent_page(|project: &mut ProjectPage, host| {
            project.keep_file(host, &project.path_here(&self.folder, &self.path));
            project.open_new_file(host, &self.folder, &path);
        });
        Ok(())
    }

    /// Selects the name on the line that writes it, or opens the file it names,
    /// ready to type in. This file stays open: it is what the person goes back
    /// to.
    pub(super) fn go_to_name(&mut self, host: &mut Host<AppState>, place: NamePlace) {
        // One of gogo's own is in no file to open: the docs show its lines.
        if place.file.as_deref().is_some_and(is_own_file) {
            self.forget_link(host);
            return self.show_own_in_docs(host, place);
        }
        self.forget_link(host);
        self.note_jump(host, self.caret(host));
        match place {
            NamePlace { file: None, line, .. } => {
                if let Some(line) = line {
                    self.show_at(host, line);
                }
                host.focus(NAMES.code);
            }
            NamePlace { file: Some(path), line, .. } => {
                // The project's page saves the others as it opens one, and
                // does not reach this one now.
                self.save(host);
                host.with_parent_page(|project: &mut ProjectPage, host| {
                    project.keep_file(host, &project.path_here(&self.folder, &self.path));
                    project.go_to(host, project.path_here(&self.folder, &path), line);
                });
            }
        }
    }
}

/// gogo's own page transition whose file is `file` (`<gogo>/page_transitions/…`).
pub(super) fn own_page_transition_at(file: &str) -> Option<&'static OwnPageTransitionFile> {
    OWN_PAGE_TRANSITIONS.iter().find(|own| own.file == file)
}

/// Where a `uses` line for the file `named` goes in `text`, and the line:
/// after the last `uses` line the text has, else before its first line that
/// is no comment. `None`: a line of the text names the file already.
fn uses_line_to_add(text: &str, named: &str) -> Option<(usize, String)> {
    let line_end: &str = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let quoted: String = format!("\"{named}\"");
    let mut after_uses: Option<usize> = None;
    let mut first_code: Option<usize> = None;
    let mut at: usize = 0;
    for line in text.split_inclusive('\n') {
        if let Some(path) = line.strip_prefix("uses ") {
            if path.trim() == quoted {
                return None;
            }
            after_uses = Some(at + line.len());
        } else if first_code.is_none() && !line.trim().is_empty() && !line.trim_start().starts_with("//") {
            first_code = Some(at);
        }
        at += line.len();
    }
    let place: usize = after_uses.or(first_code).unwrap_or(text.len());
    // The last line of a text may have no end.
    let start: &str = if place > 0 && !text[..place].ends_with('\n') { line_end } else { "" };
    Some((place, format!("{start}uses {quoted}{line_end}")))
}

#[cfg(test)]
mod tests {
    use super::uses_line_to_add;

    #[test]
    fn a_uses_line_goes_after_the_last_one_or_before_the_first_line_of_code() {
        let named: &str = "page_transitions/feather.gogo";
        let line: &str = "uses \"page_transitions/feather.gogo\"\n";
        assert_eq!(uses_line_to_add("// A page.\nuses \"look.gogo\"\n\nView v { }\n", named), Some((28, line.to_string())));
        assert_eq!(uses_line_to_add("// A page.\n\nView v { }\n", named), Some((12, line.to_string())));
        assert_eq!(uses_line_to_add("uses \"look.gogo\"", named), Some((16, format!("\n{line}"))), "a last line with no end");
        assert_eq!(uses_line_to_add("", named), Some((0, line.to_string())));
        assert_eq!(uses_line_to_add("uses \"look.gogo\"\r\nView v { }\r\n", named), Some((18, line.replace('\n', "\r\n"))), "the text's own line ends");
        assert_eq!(uses_line_to_add("uses \"page_transitions/feather.gogo\"\nView v { }\n", named), None, "named already");
    }
}
