//! The page a `.gogo` file makes, in the preview pane of a project's page.
//! gogo draws it as the program it is written for would: the mouse, a
//! press and an animation work in it. What that program's code would do is
//! missing: a list is empty, and a button does nothing. Picture:
//! `ui/preview_page.gogo`.
//!
//! The file is compiled on a thread when the pane first shows it, and again
//! when it, or a file it `uses`, is saved. A save with a mistake leaves the
//! last good page up, with the mistake and its line over it.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use turbodot::FileOnlyPage;
use turbodot::gogo;
use turbodot::gogo::reload::compile_for_build;
use turbodot::gogo::{Compiled, Diagnostic, Severity};
use turbodot::prelude::*;

use crate::AppState;
use crate::project_files::{folder_of, is_in};
use crate::ui::preview_page::{Handler, NAMES, PAGE};

/// How long the page waits for its file's first compile when it is made:
/// a page file of a few hundred lines compiles in a few milliseconds, and
/// the pane opens with its page in it. A compile after a save is not
/// waited for: the page before it stays until it comes.
const WAIT_FOR_PAGE: Duration = Duration::from_millis(30);

/// Whether the file at `path` is a `.gogo` file: one that has a preview.
pub fn is_gogo(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("gogo"))
}

/// What a compile of a file brought.
struct Preview {
    /// The file it compiled, from the project's folder.
    path: String,
    /// The page, when the file has no mistake.
    page: Option<gogo::Page>,
    /// The first mistake in words, with its line; beside a page, the first
    /// line whose picture or words do not show.
    problem: Option<String>,
    /// The files the compile read through `uses`, from the project's
    /// folder; one it did not find, as the file's own folder would hold it.
    uses: Vec<String>,
    /// What the file and those files said, as one number: the same
    /// texts give the same page.
    stamp: u64,
}

/// `diag`, an error of a compile, in words with its line: "Line 12: …", or
/// "look.gogo, line 3: …" for a line of a file the page `uses`.
///
/// The two errors the page shows anyway are said for a person who did not
/// build Storvald: the compiler's words ask for a rebuild.
fn in_words(diag: &Diagnostic) -> String {
    let what: &str = match diag.code.as_str() {
        "G2021" => "a picture Storvald was not built with shows nothing here.",
        "G8004" => "a translation key Storvald does not have shows its English here.",
        _ => &diag.message,
    };
    match (diag.file.as_str(), diag.line) {
        ("", 0) => what.to_string(),
        ("", line) => format!("Line {line}: {what}"),
        (file, line) => format!("{file}, line {line}: {what}"),
    }
}

/// Whether `diag` is an error that leaves the page whole: a picture the
/// program was not built with shows nothing (G2021), a translation key it
/// does not have shows its English (G8004).
fn is_shown_anyway(diag: &Diagnostic) -> bool {
    matches!(diag.code.as_str(), "G2021" | "G8004")
}

/// Compiles the `.gogo` file at `path` of the project in `folder` for this
/// program's build, so its pictures and words are the program's.
///
/// A file it `uses` is looked for in the file's own folder, then in each
/// folder above it up to the project's: a project's pages name those files
/// from their `ui` folder, and a page may lie in a folder of it.
///
/// WARNING: reads the disk and compiles: call it on a thread.
fn compile_file(folder: &Path, path: &str) -> Preview {
    let text: String = match std::fs::read_to_string(folder.join(path)) {
        Ok(text) => text,
        Err(why) => return Preview { path: path.to_string(), page: None, problem: Some(format!("Cannot be read: {why}")), uses: Vec::new(), stamp: 0 },
    };
    let stamp: RefCell<DefaultHasher> = RefCell::new(DefaultHasher::new());
    text.hash(&mut *stamp.borrow_mut());
    let mut places: Vec<&str> = vec![folder_of(path)];
    while let Some(&place) = places.last().filter(|place| !place.is_empty()) {
        places.push(folder_of(place));
    }
    let uses: RefCell<Vec<String>> = RefCell::new(Vec::new());
    let loader = |name: &str| -> Option<String> {
        let at = |place: &str| if place.is_empty() { name.to_string() } else { format!("{place}/{name}") };
        let found: Option<(String, String)> = places.iter().map(|place| at(place)).find_map(|used| Some((std::fs::read_to_string(folder.join(&used)).ok()?, used)));
        uses.borrow_mut().push(found.as_ref().map_or_else(|| at(places[0]), |(_, used)| used.clone()));
        found.as_ref().map(|(text, _)| text).hash(&mut *stamp.borrow_mut());
        found.map(|(text, _)| text)
    };
    let name: &str = path.rsplit('/').next().unwrap_or(path);
    let compiled: Compiled = compile_for_build(&text, name, &loader, crate::ui::BUILT.tables);
    let errors = || compiled.diags.iter().filter(|diag| diag.severity == Severity::Error);
    let mistake: Option<String> = errors().find(|diag| !is_shown_anyway(diag)).map(in_words);
    let note: Option<String> = errors().find(|diag| is_shown_anyway(diag)).map(in_words);
    let (page, problem): (Option<gogo::Page>, Option<String>) = match mistake {
        Some(mistake) => (None, Some(mistake)),
        None if compiled.page.nodes.is_empty() => (None, Some("This file has no View, so it makes no page.".to_string())),
        None => (Some(compiled.page), note),
    };
    Preview { path: path.to_string(), page, problem, uses: uses.into_inner(), stamp: stamp.into_inner().finish() }
}

/// The preview pane's page: the page made by the `.gogo` file it follows.
pub struct PreviewPage {
    /// The project's folder.
    folder: PathBuf,
    /// The file it follows, from the project's folder.
    path: String,
    /// The files that file `uses`, as its last compile read them.
    uses: Vec<String>,
    /// The file whose page shows; `None` while none does.
    shown: Option<String>,
    /// The `Preview::stamp` of the page that shows.
    shown_stamp: u64,
    /// The file is to be compiled (again): it never was, it changed, or
    /// another file is followed.
    is_compile_due: bool,
    /// The compile that runs.
    compiling: Option<Receiver<Preview>>,
}

impl PreviewPage {
    /// The preview of the `.gogo` file at `path` of the project in
    /// `folder`.
    pub fn new(folder: PathBuf, path: String) -> PreviewPage {
        PreviewPage { folder, path, uses: Vec::new(), shown: None, shown_stamp: 0, is_compile_due: true, compiling: None }
    }

    /// Follows the `.gogo` file at `path`, from the project's folder: the
    /// project's page calls it when that file's tab is picked, or its
    /// Preview button pressed.
    pub fn follow(&mut self, host: &mut Host<AppState>, path: &str) {
        if self.path == path {
            return;
        }
        self.path = path.to_string();
        self.uses.clear();
        self.is_compile_due = true;
        host.ui.set_text(NAMES.file_path, path);
    }

    /// The file it follows, from the project's folder.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// `key`, a file or a folder of the project, changed on the disk ("":
    /// anything may have): the page is compiled again when that is the
    /// file or one it `uses`. The project's page calls it, which hears of
    /// the changes.
    ///
    /// Gotcha: a pane behind a tab has no frames, so its file is compiled
    /// once when it shows, however often it was saved meanwhile.
    pub fn file_changed(&mut self, key: &str) {
        if is_in(&self.path, key) || self.uses.iter().any(|used| is_in(used, key)) {
            self.is_compile_due = true;
        }
    }

    /// Whether what shows may not be the page the file makes now.
    pub fn is_compiling(&self) -> bool {
        self.is_compile_due || self.compiling.is_some()
    }

    fn start_compile(&mut self) {
        let (to_page, of_thread) = mpsc::channel();
        let (folder, path): (PathBuf, String) = (self.folder.clone(), self.path.clone());
        // An error: the OS has no thread to give. The page then hears that
        // the compile ended with nothing.
        let _ = std::thread::Builder::new().name("storvald-preview".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(compile_file(&folder, &path));
        });
        self.compiling = Some(of_thread);
    }

    /// Starts a compile that is due and shows what a compile brought,
    /// waiting for it no longer than `wait`.
    fn follow_file(&mut self, host: &mut Host<AppState>, wait: Duration) {
        // One at a time: a file saved while it compiles is compiled again
        // after.
        if self.is_compile_due && self.compiling.is_none() {
            self.is_compile_due = false;
            self.start_compile();
        }
        let Some(compiling) = &self.compiling else { return };
        let preview: Preview = match compiling.recv_timeout(wait) {
            Ok(preview) => preview,
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => Preview { path: self.path.clone(), page: None, problem: Some("This file cannot be compiled now.".to_string()), uses: Vec::new(), stamp: 0 },
        };
        self.compiling = None;
        // Another file was followed while it ran: that one is compiled
        // next.
        if preview.path == self.path {
            self.show(host, preview);
        }
    }

    /// Shows the page `preview` brought, and its problem over it. With a
    /// mistake, the page the same file made before stays; another file's
    /// goes. A page of the same texts as the one that shows is dropped.
    ///
    /// Needed for a change that changed nothing: the watch of the
    /// project's folder says "anything may have changed" when it begins,
    /// a moment after a start, and a new page would play its animations
    /// again and lose what the mouse did in it.
    fn show(&mut self, host: &mut Host<AppState>, preview: Preview) {
        self.uses = preview.uses;
        let mut problem: String = preview.problem.unwrap_or_default();
        let is_shown: bool = self.shown.as_ref() == Some(&preview.path);
        match preview.page {
            Some(_) if is_shown && self.shown_stamp == preview.stamp => {}
            Some(page) => {
                host.nav.set_child_page(NAMES.page, FileOnlyPage::compiled(page));
                self.shown = Some(preview.path);
                self.shown_stamp = preview.stamp;
            }
            None if is_shown => problem.push_str(" The page below is from before it."),
            None => {
                host.nav.remove_child_page(NAMES.page);
                self.shown = None;
            }
        }
        host.ui.set_visible(NAMES.problem, !problem.is_empty());
        host.ui.set_text(NAMES.problem, &problem);
    }
}

impl Page<AppState> for PreviewPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Compiles the file, so the pane's first frame has its page in it.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.file_path, &self.path);
        self.follow_file(host, WAIT_FOR_PAGE);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.follow_file(host, Duration::ZERO);
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.is_compiling()
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gogo_file_is_told_by_its_ending() {
        assert!(is_gogo("ui/menu.gogo") && is_gogo("MENU.GOGO"));
        assert!(!is_gogo("gogo") && !is_gogo("notes.md") && !is_gogo("ui.gogo/readme"));
    }
}
