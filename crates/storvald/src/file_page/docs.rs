//! The docs under a `.gogo` file's page: what the word at the text's caret
//! does (`gogo_docs`), for a name of the project the lines that write it, on an
//! empty line every word there is. They follow the caret once it rests, but
//! while a page is pinned: by "Pin", or by a link in them that was followed,
//! until "Back". "Docs" in the page's toolbar and F1 turn them on
//! (docs/todo-gogo-tools.md/GT18, GT84).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use turbodot::gogo::own_widgets::{is_own_file, own_file_text};
use turbodot::gogo::prop::Sizing;
use turbodot::gogo::{GogoWord, LinkId, SourceByte};
use turbodot::prelude::*;

use super::names::own_page_transition_at;
use super::{FilePage, NAMES, PlaceToShow};
use crate::AppState;
use crate::docs_search::{self, Found};
use crate::gogo_docs::{DocsPage, sort_in_words};
use crate::gogo_names::{LeadsTo, NamePlace};
use crate::preview_page::PreviewPage;
use crate::settings::PreviewLook;

/// How long the caret rests before the docs follow it: a person who types or
/// goes through a line with the arrows sees no page flash by.
const REST_SECS: f32 = 0.3;

/// The most lines shown of what writes a name.
const MOST_LINES: usize = 14;

/// What the docs show.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DocsOf {
    Page(DocsPage),
    /// A name of the project, and where it is written.
    Name(NamePlace),
    /// The pages that say these words (`docs_search`).
    Found(String),
    /// A word that was clicked and that gogo has no docs of, as the file
    /// says it: `widht`.
    NotFound(String),
}

/// The docs under the page of one file.
#[derive(Debug, Default)]
pub(super) struct Docs {
    is_shown: bool,
    /// How high they are, as `PreviewLook::docs_height` had it last.
    height: Option<u32>,
    /// Where the caret was when they looked last.
    caret: Option<SourceByte>,
    /// Until they look where it is now.
    looks_in_secs: Option<f32>,
    shown: Option<DocsOf>,
    /// "Pin" was pressed: the page that shows stays while the caret moves.
    is_pinned: bool,
    /// The pages that were left by a link, and the place at the top of each.
    /// While there is one, the page that shows is pinned too.
    left: Vec<(DocsOf, SourceByte)>,
    /// The place at the top of the next page that shows.
    top: SourceByte,
    /// The Markdown of the page that shows, and its examples as "Copy" copies
    /// them.
    page: String,
    examples: Vec<String>,
    /// The file that writes the name that shows is read, on a thread.
    reading: Option<Receiver<Option<String>>>,
}

impl Docs {
    /// A later frame has something to do.
    pub(super) fn is_due(&self) -> bool {
        self.is_shown && (self.looks_in_secs.is_some() || self.reading.is_some())
    }

    /// What the caret is at may read differently now: the names of the file were
    /// just found, or its lines changed.
    pub(super) fn look_again(&mut self) {
        if self.is_shown && !self.holds() {
            self.looks_in_secs.get_or_insert(REST_SECS);
        }
    }

    /// Whether the page that shows stays while the caret moves.
    fn holds(&self) -> bool {
        self.is_pinned || !self.left.is_empty()
    }
}

impl FilePage {
    /// Keeps the docs with the settings and with the caret. Asked in each frame:
    /// "Docs" pressed in one file is on in every open one.
    pub(super) fn follow_docs(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        // They are under the file's page, and hidden with it ("Preview").
        if !self.has_preview || !self.shows_preview {
            return;
        }
        let PreviewLook { shows_docs, docs_height, .. } = host.app.settings.preview;
        if self.docs.is_shown != shows_docs {
            self.docs.is_shown = shows_docs;
            // At the start of Storvald the page shows first, its docs after it.
            self.docs.looks_in_secs = shows_docs.then_some(REST_SECS);
            host.ui.set_visible(NAMES.docs_pane, shows_docs);
            if !shows_docs {
                self.close_find(host, true);
            }
            host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, host| preview.show_docs_picked(host, shows_docs));
        }
        if !shows_docs {
            return;
        }
        if self.docs.height != docs_height {
            self.docs.height = docs_height;
            if let Some(height) = docs_height {
                host.ui.runtime.set_prop(NAMES.docs_pane, prop::HEIGHT, Sizing::Exact(Epx(height as f32)));
            }
        }
        if let Some(reading) = &self.docs.reading {
            match reading.try_recv() {
                Ok(text) => {
                    self.docs.reading = None;
                    self.show_name(host, text.as_deref());
                }
                Err(TryRecvError::Disconnected) => self.docs.reading = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let caret: Option<SourceByte> = host.ui.runtime.selection_start(NAMES.code);
        if caret != self.docs.caret && !self.docs.holds() {
            self.docs.caret = caret;
            self.docs.looks_in_secs = Some(REST_SECS);
        }
        if let Some(left) = &mut self.docs.looks_in_secs {
            *left -= dt_sec;
            if *left <= 0.0 {
                self.docs.looks_in_secs = None;
                self.show_docs_at_caret(host);
            }
        }
    }

    /// F1: shows the docs of the word at the caret, turned on when they are
    /// not, whatever a link led to.
    pub(super) fn ask_for_docs(&mut self, host: &mut Host<AppState>) {
        if !host.app.settings.preview.shows_docs {
            let look: PreviewLook = PreviewLook { shows_docs: true, ..host.app.settings.preview.clone() };
            // An error: the settings cannot be written; on for this run.
            let _ = host.app.set_preview_look(look);
            self.follow_docs(host, 0.0);
        }
        self.unpin_docs(host);
    }

    /// "Pin": the page that shows stays, or they follow the caret again.
    pub(super) fn pin_docs(&mut self, host: &mut Host<AppState>, is_pinned: bool) {
        if is_pinned {
            self.docs.is_pinned = true;
        } else {
            self.unpin_docs(host);
        }
    }

    /// Whether `node` is in the docs' pane, and whether the keyboard is.
    pub(super) fn is_docs(host: &Host<AppState>, node: NodeId) -> bool {
        host.ui.page.is_under(node, NAMES.docs_pane)
    }

    pub(super) fn is_in_docs(host: &Host<AppState>) -> bool {
        host.ui.input.focused().is_some_and(|node| FilePage::is_docs(host, node))
    }

    /// Shows on the head over the page whether it is pinned, and whether there
    /// is a page to go back to.
    fn show_pinned(&self, host: &mut Host<AppState>) {
        host.ui.set_checked(NAMES.docs_pin, self.docs.holds());
        host.ui.set_visible(NAMES.docs_back, !self.docs.left.is_empty());
    }

    /// The docs follow the caret again, from now on.
    fn unpin_docs(&mut self, host: &mut Host<AppState>) {
        self.docs.is_pinned = false;
        self.docs.left.clear();
        self.show_pinned(host);
        self.docs.caret = host.ui.runtime.selection_start(NAMES.code);
        self.docs.looks_in_secs = None;
        self.show_docs_at_caret(host);
    }

    /// Shows what the caret is at. Where that is nothing, what shows stays.
    fn show_docs_at_caret(&mut self, host: &mut Host<AppState>) {
        match self.docs_at_caret(host) {
            Some(of) => self.show_docs(host, of),
            None if self.docs.shown.is_none() => self.show_docs(host, DocsOf::Page(DocsPage::Home)),
            None => {}
        }
    }

    /// The name the caret is at, else the word of gogo's it is at, else the
    /// widget of its line. Every word on an empty line: what can stand there.
    fn docs_at_caret(&self, host: &Host<AppState>) -> Option<DocsOf> {
        let caret: SourceByte = host.ui.runtime.selection_start(NAMES.code)?;
        let text: &str = host.ui.source_of(NAMES.code)?;
        // A file has no line that writes it: `uses` says more.
        // A handler's Rust is no docs: `on:activate=` says more.
        let written = |leads_to: LeadsTo| if let LeadsTo::Place(place) = leads_to { place.line.is_some().then_some(DocsOf::Name(place)) } else { None };
        let start: usize = text.get(..caret.0)?.rfind('\n').map_or(0, |end| end + 1);
        if text[start..].lines().next().is_none_or(|line| line.trim().is_empty()) {
            return Some(DocsOf::Page(DocsPage::Home));
        }
        let first: usize = start + text[start..].find(|letter: char| !matches!(letter, ' ' | '\t')).unwrap_or(0);
        let widget = || self.name_at(host, SourceByte(first)).and_then(|(_, place)| written(place));
        self.name_at_caret(host).and_then(written).or_else(|| GogoWord::at(text, caret.0).map(|word| DocsOf::Page(DocsPage::Word(word)))).or_else(widget)
    }

    fn show_docs(&mut self, host: &mut Host<AppState>, of: DocsOf) {
        self.docs.reading = None;
        let is_shown: bool = self.docs.shown.as_ref() == Some(&of);
        self.docs.shown = Some(of.clone());
        match of {
            DocsOf::Page(_) if is_shown => {}
            DocsOf::Page(page) => {
                let about: &str = if let DocsPage::Word(word) = page { sort_in_words(word.sort) } else { "" };
                if let Some(text) = page.text() {
                    self.show_page(host, &page.title(), about, text);
                }
            }
            DocsOf::NotFound(written) => self.show_page(host, &written, "", not_found(&written)),
            DocsOf::Found(words) => {
                let found: Vec<Found> = docs_search::find(&words, None);
                let title: String = if found.len() == 1 { "1 page".to_string() } else { format!("{} pages", found.len()) };
                self.show_page(host, &title, &format!("with \u{201C}{words}\u{201D}"), docs_search::list_of(&found));
            }
            // gogo's own: it carries the text.
            DocsOf::Name(NamePlace { file: Some(file), .. }) if is_own_file(&file) => self.show_name(host, own_file_text(&file)),
            // Another file is read on a thread: a drive may sleep.
            DocsOf::Name(NamePlace { file: Some(file), .. }) => {
                let path: PathBuf = self.folder.join(file);
                if let Some(text) = host.app.typed_gogo.text_of(&path) {
                    return self.show_name(host, Some(&text));
                }
                let (found, reading) = mpsc::channel();
                let waker = host.waker();
                let is_started: bool = std::thread::Builder::new().name("storvald-docs".to_string()).spawn(move || {
                    let _ = found.send(std::fs::read_to_string(path).ok());
                    waker.wake();
                }).is_ok();
                self.docs.reading = is_started.then_some(reading);
            }
            DocsOf::Name(NamePlace { file: None, .. }) => {
                let text: Option<Arc<str>> = host.ui.source_of(NAMES.code).map(Arc::from);
                self.show_name(host, text.as_deref());
            }
        }
    }

    /// Shows the lines that write the name the docs are of, from `text`, what
    /// its file says. `None`: the file cannot be read, and what shows stays.
    fn show_name(&mut self, host: &mut Host<AppState>, text: Option<&str>) {
        let Some(DocsOf::Name(NamePlace { file, line: Some(PlaceToShow::Name { line, name }), sort })) = self.docs.shown.clone() else { return };
        let own: Option<&str> = file.as_deref().filter(|file| is_own_file(file));
        // All of one of gogo's own: no file shows the rest.
        let most_lines: usize = if own.is_some() { usize::MAX } else { MOST_LINES };
        let Some((comment, lines)) = text.and_then(|text| written_at(text, line as usize, most_lines)) else { return };
        let file: &str = file.as_deref().unwrap_or(&self.path);
        let mut page: String = if comment.is_empty() { String::new() } else { format!("{comment}\n\n") };
        page.push_str(&format!("```gogo\n{lines}\n```\n\n"));
        page.push_str(&match own {
            Some(file) if own_page_transition_at(file).is_some() => OWN_PAGE_TRANSITION_NOTE.to_string(),
            Some(_) => OWN_WIDGET_NOTE.to_string(),
            None => format!("[{file}, line {line}](place:)"),
        });
        self.show_page(host, &name, &sort, page);
    }

    /// Ctrl+click or F12 on one of gogo's own: shows its lines in the docs.
    pub(super) fn show_own_in_docs(&mut self, host: &mut Host<AppState>, place: NamePlace) {
        self.go_to_docs_from_text(host, DocsOf::Name(place));
    }

    /// Ctrl+click or F12 on a word that is no name of the project: shows the
    /// docs of `word`. With no word of gogo's for it, or none with a page,
    /// says that there are none for `written`, what the file says there.
    pub(super) fn show_word_in_docs(&mut self, host: &mut Host<AppState>, word: Option<GogoWord>, written: String) {
        let page: Option<DocsPage> = word.map(DocsPage::Word).filter(|page| page.text().is_some());
        self.go_to_docs_from_text(host, page.map_or(DocsOf::NotFound(written), DocsOf::Page));
    }

    /// Shows `of` in the docs, turned on when they are not, as a link in them
    /// would: "Back" goes to what showed.
    fn go_to_docs_from_text(&mut self, host: &mut Host<AppState>, of: DocsOf) {
        if !host.app.settings.preview.shows_docs {
            let look: PreviewLook = PreviewLook { shows_docs: true, ..host.app.settings.preview.clone() };
            // An error: the settings cannot be written; on for this run.
            let _ = host.app.set_preview_look(look);
            self.follow_docs(host, 0.0);
        }
        // "Back" needs a page to go back to.
        if self.docs.shown.is_none() {
            self.show_docs(host, DocsOf::Page(DocsPage::Home));
        }
        self.go_to_docs(host, of);
        // The docs just turned on would look at the caret in a moment.
        self.docs.looks_in_secs = None;
    }

    /// Shows `text` under `name` and `about`, what that is ("Pill", "widget"),
    /// with "Copy" under each of its examples.
    fn show_page(&mut self, host: &mut Host<AppState>, name: &str, about: &str, text: String) {
        let top: SourceByte = std::mem::take(&mut self.docs.top);
        // As it shows already: what was scrolled to and copied stays.
        if self.docs.page == text {
            return;
        }
        let (page, examples) = with_copy(&text, None);
        self.docs.page = text;
        self.docs.examples = examples;
        host.ui.set_text(NAMES.docs_word, name);
        host.ui.set_text(NAMES.docs_sort, about);
        host.ui.set_visible(NAMES.docs_head, true);
        host.ui.set_markdown(NAMES.docs, &page);
        // A place, no distance: a page's parts have their height once they were
        // in view, and a distance shows others until then.
        host.ui.runtime.set_place_at_top(NAMES.docs, top);
        self.docs_find.text_changed();
        self.count_docs_elsewhere(host);
    }

    /// Says in the find bar how many other pages have its words: "12 other
    /// pages", a button that lists them.
    pub(super) fn count_docs_elsewhere(&mut self, host: &mut Host<AppState>) {
        let words: &str = self.docs_find.words();
        let shown: Option<DocsPage> = match &self.docs.shown {
            Some(DocsOf::Found(listed)) if listed == words => return self.docs_find.say_more(host, ""),
            Some(DocsOf::Page(page)) => Some(*page),
            _ => None,
        };
        let count: usize = docs_search::find(words, shown).len();
        let is_list: bool = matches!(self.docs.shown, Some(DocsOf::Found(_)));
        let says: String = match (count, is_list) {
            (0, _) => String::new(),
            (1, false) => "1 other page".to_string(),
            (_, false) => format!("{count} other pages"),
            (1, true) => "1 page".to_string(),
            (_, true) => format!("{count} pages"),
        };
        self.docs_find.say_more(host, &says);
    }

    /// "12 other pages": lists them all, this one too. "Back" on one of them
    /// goes to the list. A list of other words gives way to it.
    pub(super) fn list_docs_found(&mut self, host: &mut Host<AppState>) {
        let list: DocsOf = DocsOf::Found(self.docs_find.words().to_string());
        if matches!(self.docs.shown, Some(DocsOf::Found(_))) {
            self.show_docs(host, list);
        } else {
            self.go_to_docs(host, list);
        }
    }

    /// Shows `page` in place of the one that shows, which "Back" goes back to.
    /// The docs take the keyboard.
    ///
    /// One of the pages with the words looked for opens at the first of them.
    fn go_to_docs(&mut self, host: &mut Host<AppState>, page: DocsOf) {
        if let Some(shown) = self.docs.shown.clone().filter(|shown| *shown != page) {
            let is_found: bool = matches!(shown, DocsOf::Found(_));
            self.docs.left.push((shown, host.ui.place_at_top(NAMES.docs).unwrap_or_default()));
            self.show_pinned(host);
            self.show_docs(host, page);
            if is_found {
                self.docs_find.look_in(host, NAMES.docs);
            }
            host.focus(NAMES.docs);
        }
    }

    /// "Home": every word there is.
    pub(super) fn docs_home(&mut self, host: &mut Host<AppState>) {
        self.go_to_docs(host, DocsOf::Page(DocsPage::Home));
    }

    /// A link in the docs: a word's page, "Copy", or the line that writes a
    /// name. A web page's opens in the browser by itself.
    pub(super) fn docs_link_pressed(&mut self, host: &mut Host<AppState>, link: LinkId) {
        let Some(address) = host.ui.link_url(NAMES.docs, link).map(str::to_string) else { return };
        if let Some(at) = address.strip_prefix("copy:").and_then(|at| at.parse::<usize>().ok()).filter(|at| *at < self.docs.examples.len()) {
            host.platform.copy_text(&self.docs.examples[at]);
            host.ui.set_markdown(NAMES.docs, &with_copy(&self.docs.page, Some(at)).0);
            self.docs_find.text_changed();
        } else if let Some(page) = DocsPage::at(&address) {
            self.go_to_docs(host, DocsOf::Page(page));
        } else if address == "place:"
            && let Some(DocsOf::Name(place)) = self.docs.shown.clone()
        {
            self.go_to_name(host, place);
        } else if address == OWN_COPY_LINK
            && let Some(DocsOf::Name(NamePlace { file: Some(file), .. })) = self.docs.shown.clone()
            && let Some(own) = own_page_transition_at(&file)
            && let Err(why) = self.copy_own_into_project(host, own)
        {
            // Under the block, where the link was pressed.
            let page: String = format!("{}\n\n{why}", self.docs.page);
            let (shown, examples) = with_copy(&page, None);
            self.docs.page = page;
            self.docs.examples = examples;
            host.ui.set_markdown(NAMES.docs, &shown);
        }
    }

    /// "Back": to the page the link was in, where it was read. From the first
    /// one on they follow the caret again, unless it is pinned.
    pub(super) fn docs_back(&mut self, host: &mut Host<AppState>) {
        let Some((page, top)) = self.docs.left.pop() else { return };
        self.docs.top = top;
        self.show_docs(host, page);
        self.show_pinned(host);
        // The caret may have moved since: the docs look once it moves again.
        self.docs.caret = host.ui.runtime.selection_start(NAMES.code);
        // The button may be gone now: the arrows, Page Down and Ctrl+F are the
        // docs'.
        host.focus(NAMES.docs);
    }

    /// The bar over the docs was let go: their height, for every file and the
    /// next runs.
    pub(super) fn docs_sized(&mut self, host: &mut Host<AppState>, height: f32) {
        let height: Option<u32> = Some(height.round().max(0.0) as u32);
        self.docs.height = height;
        let look: PreviewLook = PreviewLook { docs_height: height, ..host.app.settings.preview.clone() };
        let _ = host.app.set_preview_look(look);
    }
}

/// The address of the link under one of gogo's own page transitions that
/// copies it into the project (`FilePage::copy_own_into_project`).
const OWN_COPY_LINK: &str = "own:";

/// Under one of gogo's own page transitions.
const OWN_PAGE_TRANSITION_NOTE: &str = "[Copy into my project](own:)\n\nThis page transition is made available by gogo. A copy in your project is used in its place, and is yours to change.";

/// Under one of gogo's own widgets.
const OWN_WIDGET_NOTE: &str = "This widget is made available by gogo. It is not in your project's files.";

/// What the docs say of `written`, a word that was clicked and has none.
fn not_found(written: &str) -> String {
    format!("Docs not found. Is there a misspelling in `{written}`?\n\n[Look in the cookbook](docs:questions)")
}

/// What writes a name on line `line` of `text`, from 1: the comment over it,
/// with no `//`, and its lines to the end of its block, `most_lines` of them
/// at most.
fn written_at(text: &str, line: usize, most_lines: usize) -> Option<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let first: usize = line.checked_sub(1).filter(|first| *first < lines.len())?;
    let comment_starts: usize = (0..first).rev().take_while(|at| lines[*at].trim_start().starts_with("//")).last().unwrap_or(first);
    let comment: Vec<&str> = lines[comment_starts..first].iter().map(|line| line.trim_start().trim_start_matches('/').trim()).collect();
    let indent: usize = lines[first].len() - lines[first].trim_start().len();
    let mut depth: i32 = 0;
    let mut own: Vec<&str> = Vec::new();
    for line in &lines[first..] {
        own.push(line.get(indent..).unwrap_or(line.trim_start()));
        depth += line.matches(['{', '[']).count() as i32 - line.matches(['}', ']']).count() as i32;
        if depth <= 0 && !line.trim_end().ends_with(',') {
            break;
        }
        if own.len() == most_lines {
            own.push("…");
            break;
        }
    }
    Some((comment.join(" "), own.join("\n")))
}

/// `text`, a page, with "Copy" under each block of gogo code, "Copied" under
/// the one that was. Returns the blocks too, in their order.
fn with_copy(text: &str, copied: Option<usize>) -> (String, Vec<String>) {
    let mut out: String = String::with_capacity(text.len() + 64);
    let mut examples: Vec<String> = Vec::new();
    let mut open: Option<String> = None;
    for line in text.split_inclusive('\n') {
        out.push_str(line);
        match &mut open {
            None if line.starts_with("```gogo") => open = Some(String::new()),
            Some(example) if line.starts_with("```") => {
                if !line.ends_with('\n') {
                    out.push('\n');
                }
                let word: &str = if copied == Some(examples.len()) { "Copied" } else { "Copy" };
                out.push_str(&format!("\n[{word}](copy:{})\n", examples.len()));
                examples.push(std::mem::take(example));
                open = None;
            }
            Some(example) => example.push_str(line),
            None => {}
        }
    }
    (out, examples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_name_are_its_block_and_the_comment_over_it() {
        let text: &str = "$back = #17181C\n// A tab under the mouse:\n// lighter.\n$hover = #1B1D22\n\nstyle Card for=Panel, padding=8,\n    corner_radius=6 {\n    when hovered background=$hover\n}\nwidget Pill $label=\"\" { Label text=$label }";
        assert_eq!(written_at(text, 4, MOST_LINES), Some(("A tab under the mouse: lighter.".to_string(), "$hover = #1B1D22".to_string())));
        assert_eq!(written_at(text, 1, MOST_LINES), Some((String::new(), "$back = #17181C".to_string())));
        assert_eq!(written_at(text, 6, MOST_LINES).unwrap().1, "style Card for=Panel, padding=8,\n    corner_radius=6 {\n    when hovered background=$hover\n}");
        assert_eq!(written_at(text, 10, MOST_LINES).unwrap().1, "widget Pill $label=\"\" { Label text=$label }");
        assert_eq!(written_at(text, 11, MOST_LINES), None, "the file is shorter now");
        let long: String = format!("Column {{\n{}}}", "    Label text=\"a\"\n".repeat(40));
        assert_eq!(written_at(&long, 1, MOST_LINES).unwrap().1.lines().count(), MOST_LINES + 1);
    }

    #[test]
    fn each_example_can_be_copied() {
        let text: &str = "Words.\n\n```gogo\nLabel a\n```\n\n```text\nno\n```\n\n```gogo\nLabel b\n    c\n```";
        let (page, examples) = with_copy(text, None);
        assert_eq!(examples, ["Label a\n", "Label b\n    c\n"]);
        assert_eq!(page, "Words.\n\n```gogo\nLabel a\n```\n\n[Copy](copy:0)\n\n```text\nno\n```\n\n```gogo\nLabel b\n    c\n```\n\n[Copy](copy:1)\n");
        assert_eq!(with_copy(text, Some(1)).0, page.replace("[Copy](copy:1)", "[Copied](copy:1)"));
    }
}
