//! What the blocks of gogo code in a text draw, each beside its code or under it
//! (`ui/code_preview.gogo`): in gogo's docs and in a Markdown file at once, in a
//! chat once the person presses "Preview".

mod example;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use turbodot::FileOnlyPage;
use turbodot::gogo::example::ExampleFile;
use turbodot::gogo::{CodeBlock, Kind, NodeId, NodeName, Page as GogoPage};
use turbodot::prelude::*;

use crate::AppState;
use crate::typed_gogo::Texts;
use crate::ui::CodePreviewNames;
use example::{Drawn, ProjectPages};

/// What the button of a block of code says that shows what it draws, and that
/// takes it away.
const PREVIEW: &str = "Preview";
const HIDE: &str = "Hide";

/// How tall a page shows at the least, and at the most: it scrolls nowhere, and
/// one that fills a window takes no more.
const LEAST_HEIGHT: Epx = Epx(56.0);
const MOST_HEIGHT: Epx = Epx(360.0);

/// How tall one shows that holds a list, or another box that is as tall as its
/// room: what it holds says nothing.
const HEIGHT_TO_SCROLL_IN: Epx = Epx(200.0);

/// How long what was read of a project's pages serves the next blocks: a file that
/// was saved since is read again for a block that comes later.
const PAGES_KEPT: Duration = Duration::from_secs(5);

/// Where the files are that a block of code names.
pub(crate) enum CodeOf {
    /// gogo's docs: the files their examples share, which the program carries.
    Docs,
    /// The project in `folder`, from the folder `near` in it up: `ui`.
    Project { folder: PathBuf, near: String },
}

/// What the blocks of gogo code in one Document draw.
///
/// The page calls `after_layout`, and for a project's code `follow` in each of its
/// frames.
pub(crate) struct CodePreviews {
    document: NodeId,
    of: CodeOf,
    shown: Vec<Shown>,
    /// The project's pages, and when they were asked for.
    ///
    /// Needed so the blocks a person scrolls by walk the project's folders once,
    /// not each again.
    project_pages: Option<(Arc<ProjectPages>, Instant)>,
    /// What the person asked to see took its room in the text in this frame.
    has_grown: bool,
}

/// What one block of code draws.
struct Shown {
    boxes: CodePreviewNames,
    /// The boxes of its block, which hold `boxes`.
    row: NodeId,
    /// The code it is of.
    code: String,
    /// On a thread: it reads the project's files.
    reading: Option<Receiver<Drawn>>,
    /// The person asked to see it: what was pressed stays where it is as it comes,
    /// and code that draws nothing says so.
    is_asked_for: bool,
    /// The page, or the mistake, of this code came already; of the same code as
    /// it was a few words ago, too.
    was_filled: bool,
    /// Its page was not laid out yet.
    is_new: bool,
    /// Its page has a box that scrolls.
    scrolls: bool,
    /// The least height of its page; `None` before it had one.
    height: Option<Epx>,
}

impl CodePreviews {
    pub(crate) fn new(document: impl NodeName, of: CodeOf) -> CodePreviews {
        CodePreviews { document: document.node(), of, shown: Vec::new(), project_pages: None, has_grown: false }
    }

    /// Something of them comes in a later frame.
    pub(crate) fn is_due(&self) -> bool {
        self.shown.iter().any(|shown| shown.reading.is_some())
    }

    /// Shows in `boxes` what `code` draws, with no press; nothing for code that its
    /// text marks as a part of a page (```` ```gogo partial ````).
    pub(crate) fn show(&mut self, host: &mut Host<AppState>, boxes: CodePreviewNames, code: &CodeBlock) {
        if code.info.starts_with(PARTIAL) {
            let at: usize = self.place_of(boxes, code);
            self.fill(host, at, Drawn::default());
        } else {
            self.draw(host, boxes, code);
        }
    }

    /// "Preview" or "Hide" was pressed in `button`, beside `code`.
    pub(crate) fn pressed(&mut self, host: &mut Host<AppState>, button: NodeId, boxes: CodePreviewNames, code: &CodeBlock) {
        host.ui.runtime.keep_view_still(self.document);
        if self.shown.iter().any(|shown| shown.boxes.root == boxes.root) {
            self.hide(host, button, boxes);
        } else {
            host.ui.set_text(button, HIDE);
            let at: usize = self.place_of(boxes, code);
            self.shown[at].is_asked_for = true;
            self.draw(host, boxes, code);
        }
    }

    /// The block that `boxes` are of says `code` now: what it draws follows while
    /// it shows. The boxes may be another block's from now on, which was not asked
    /// to show.
    pub(crate) fn code_changed(&mut self, host: &mut Host<AppState>, button: NodeId, boxes: CodePreviewNames, code: &CodeBlock) {
        let Some(shown) = self.shown.iter().find(|shown| shown.boxes.root == boxes.root) else { return };
        if shown.code.lines().next() == code.text.lines().next() {
            self.draw(host, boxes, code);
        } else {
            self.hide(host, button, boxes);
        }
    }

    fn hide(&mut self, host: &mut Host<AppState>, button: NodeId, boxes: CodePreviewNames) {
        self.shown.retain(|shown| shown.boxes.root != boxes.root);
        host.ui.set_text(button, PREVIEW);
        host.ui.set_visible(boxes.root, false);
        host.nav.remove_child_page(boxes.page);
    }

    /// Finds what `code` draws: an example of the docs at once, in less than a
    /// millisecond, a project's code on a thread, which reads the disk.
    fn draw(&mut self, host: &mut Host<AppState>, boxes: CodePreviewNames, code: &CodeBlock) {
        let at: usize = self.place_of(boxes, code);
        let CodeOf::Project { folder, near } = &self.of else { return self.fill(host, at, example::of_docs(&code.text, &code.info)) };
        if !self.shown[at].is_asked_for && !self.shown[at].was_filled {
            keep_place(host, boxes, code);
        }
        let (folder, near, text, typed): (PathBuf, String, String, Texts) = (folder.clone(), near.clone(), code.text.clone(), host.app.typed_gogo.texts());
        let (pages, since): (Arc<ProjectPages>, Instant) = self.project_pages.take().filter(|(_, since)| since.elapsed() < PAGES_KEPT).unwrap_or_else(|| (Arc::default(), Instant::now()));
        self.project_pages = Some((pages.clone(), since));
        let (to_page, of_thread) = mpsc::channel();
        let waker = host.waker();
        // An error: the OS has no thread to give, and the channel says so.
        let _ = std::thread::Builder::new().name("storvald-code".to_string()).spawn(move || {
            let _ = to_page.send(example::of_project(&text, &folder, &near, typed, &pages));
            waker.wake();
        });
        self.shown[at].reading = Some(of_thread);
    }

    /// Shows what the threads found.
    pub(crate) fn follow(&mut self, host: &mut Host<AppState>) {
        for at in 0..self.shown.len() {
            let Some(reading) = &self.shown[at].reading else { continue };
            let drawn: Drawn = match reading.try_recv() {
                Ok(drawn) => drawn,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => Drawn { page: None, says: "Cannot draw this code. Try again.".to_string() },
            };
            self.shown[at].reading = None;
            self.fill(host, at, drawn);
        }
    }

    /// The place in `shown` of what `boxes` show, which is of `code` from now on.
    fn place_of(&mut self, boxes: CodePreviewNames, code: &CodeBlock) -> usize {
        let at: usize = self.shown.iter().position(|shown| shown.boxes.root == boxes.root).unwrap_or_else(|| {
            self.shown.push(Shown { boxes, row: code.row, code: String::new(), reading: None, is_asked_for: false, was_filled: false, is_new: false, scrolls: false, height: None });
            self.shown.len() - 1
        });
        let shown: &mut Shown = &mut self.shown[at];
        // The same boxes show another page of the docs, or another block of a file
        // that was saved again.
        let is_same_code: bool = matches!(self.of, CodeOf::Project { .. }) && shown.code.lines().next() == code.text.lines().next();
        shown.was_filled &= is_same_code;
        shown.code = code.text.clone();
        at
    }

    /// Puts `drawn` into the boxes at `at`.
    fn fill(&mut self, host: &mut Host<AppState>, at: usize, drawn: Drawn) {
        let Drawn { page, mut says } = drawn;
        let shown: &mut Shown = &mut self.shown[at];
        let boxes: CodePreviewNames = shown.boxes;
        // More of the same code was written.
        let is_same_code: bool = std::mem::replace(&mut shown.was_filled, true);
        if shown.is_asked_for && !is_same_code {
            host.ui.runtime.keep_view_still(self.document);
            self.has_grown = true;
        }
        if page.is_none() && says.is_empty() && shown.is_asked_for {
            says = NOTHING_TO_SEE.to_string();
        }
        host.ui.set_visible(boxes.root, page.is_some() || !says.is_empty());
        host.ui.set_visible(boxes.page, page.is_some());
        host.ui.set_visible(boxes.problem_room, !says.is_empty());
        host.ui.set_markdown(boxes.problem, &says);
        let Some(page) = page else { return host.nav.remove_child_page(boxes.page) };
        shown.scrolls = has_box_that_scrolls(page.page());
        shown.is_new = true;
        let mut page: FileOnlyPage = example::shown(page).explaining(ROOT);
        // The docs' examples follow the accent picked in Settings. In a project's
        // code `accent` is its app's.
        if matches!(self.of, CodeOf::Project { .. }) {
            page = page.with_accent(None);
        }
        // No entrance again at each word.
        if is_same_code {
            page = page.keeping_state().without_entrances();
        }
        host.nav.set_child_page(boxes.page, page);
    }

    /// Makes each page in view as tall as what it holds, in the frame it was laid
    /// out in.
    ///
    /// Returns whether the text grew by what the person asked to see: a page that
    /// keeps the text's end in view stops there, for what was pressed would go up
    /// and away.
    pub(crate) fn after_layout(&mut self, host: &mut Host<AppState>) -> bool {
        for shown in &mut self.shown {
            if !host.ui.runtime.is_row_in_view(shown.row) {
                continue;
            }
            let mut holds: Option<Epx> = None;
            let mut has_nothing_to_see: bool = false;
            host.with_child_page(shown.boxes.page, |_: &mut FileOnlyPage, host| {
                holds = host.ui.size_story().map(|story| story.height.holds);
                if holds.is_some() && std::mem::take(&mut shown.is_new) {
                    has_nothing_to_see = !example::shows_something(host.ui);
                }
            });
            let Some(holds) = holds else { continue };
            // As the file writes sizes: the text's zoom is between the two.
            let holds: Epx = holds / host.ui.runtime.resolved().zoom_of(shown.boxes.page);
            let least: Epx = if shown.scrolls { HEIGHT_TO_SCROLL_IN } else { LEAST_HEIGHT };
            let height: Epx = holds.max(least).min(MOST_HEIGHT);
            if shown.height != Some(height) || has_nothing_to_see {
                if shown.is_asked_for && shown.height.is_none() {
                    host.ui.runtime.keep_view_still(self.document);
                }
                shown.height = Some(height);
                host.ui.runtime.set_prop(shown.boxes.page, prop::MIN_HEIGHT, height);
            }
            if has_nothing_to_see {
                host.ui.set_visible(shown.boxes.page, false);
                host.ui.set_visible(shown.boxes.root, shown.is_asked_for);
                host.ui.set_visible(shown.boxes.problem_room, true);
                host.ui.set_text(shown.boxes.problem, NOTHING_TO_SEE);
            }
        }
        std::mem::take(&mut self.has_grown)
    }
}

/// Shows the empty plate of `boxes` until what `code` draws is there; none for
/// code with no box, which mostly draws nothing.
///
/// Needed because a project's code is drawn a few frames later than its block
/// shows: its lines would fold anew as the plate comes beside them.
fn keep_place(host: &mut Host<AppState>, boxes: CodePreviewNames, code: &CodeBlock) {
    host.nav.remove_child_page(boxes.page);
    host.ui.runtime.set_prop(boxes.page, prop::MIN_HEIGHT, LEAST_HEIGHT);
    host.ui.set_visible(boxes.page, true);
    host.ui.set_visible(boxes.problem_room, false);
    host.ui.set_visible(boxes.root, ExampleFile::of(&code.text).has_boxes);
}

/// What shows of code that draws nothing, when the person asked to see it.
const NOTHING_TO_SEE: &str = "This code draws nothing by itself.";

/// The word after ```` ```gogo ```` of an example that is a part of a page, and
/// draws nothing by itself.
const PARTIAL: &str = "partial";

/// The box that holds all of a page.
const ROOT: NodeId = NodeId::new(0);

/// Whether `page` has a box that is as tall as the room it gets, and scrolls what
/// it holds, or a picture that code draws into its room.
fn has_box_that_scrolls(page: &GogoPage) -> bool {
    page.nodes.iter().any(|node| matches!(node.kind, Kind::Scroll | Kind::List | Kind::Tree | Kind::Document | Kind::Dock | Kind::Surface))
}

/// A "Copy" button that says "Copied" for a while once it was pressed.
///
/// Needed because nothing else on the screen changes with the clipboard: the
/// person would press again.
#[derive(Default)]
pub(crate) struct CopyButton {
    /// The one that says it, and for how many seconds more.
    pressed: Option<(NodeId, f32)>,
}

/// What a "Copy" button says, as in the pages' files.
const COPY: &str = "Copy";

/// How long it says "Copied".
const SAYS_COPIED_SECS: f32 = 1.5;

impl CopyButton {
    /// `button` was pressed: copies `text`.
    pub(crate) fn pressed(&mut self, host: &mut Host<AppState>, button: NodeId, text: &str) {
        host.platform.copy_text(text);
        if let Some((before, _)) = self.pressed.replace((button, SAYS_COPIED_SECS)) {
            host.ui.set_text(before, COPY);
        }
        host.ui.set_text(button, "Copied");
    }

    pub(crate) fn is_due(&self) -> bool {
        self.pressed.is_some()
    }

    /// Needed in each frame of the button's page.
    pub(crate) fn follow(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if let Some((_, secs)) = &mut self.pressed {
            *secs -= dt_sec;
            if *secs <= 0.0 {
                self.say_copy(host);
            }
        }
    }

    /// Has the button say "Copy" again: its text is another one.
    pub(crate) fn say_copy(&mut self, host: &mut Host<AppState>) {
        if let Some((button, _)) = self.pressed.take() {
            host.ui.set_text(button, COPY);
        }
    }
}
