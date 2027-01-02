//! The tree of a project: a page of its own in the pane "Project" of its
//! project's page (`ui/project_tree_page.gogo`).
//!
//! It keeps no list. The project's page (`ProjectPage`) has every row and
//! rule and writes them here; what the person does here is noted
//! (`AppState::tree_notes`) and comes to the project's page at the start of
//! the next frame (`hand_on_tree_notes`), before anything is laid out.
//!
//! Needed that way round because a page whose function runs is not reached
//! by a page it called (`Host::with_page`): heard here and handled there at
//! once, the project's page could not write the rows back.

use turbodot::ChildPageBoxId;
use turbodot::gogo::{ImageKey, Key, Mods};
use turbodot::prelude::*;

use crate::AppState;
use crate::find_key::FindKey;
use crate::project_page::ProjectPage;
use crate::side_rows::RowKey;
use crate::ui::project_tree_page::{Handler, NAMES, PAGE, Theme};
use crate::zoom_parts;

/// The line under the name of a row that is dragged.
const HOW_TO_CANCEL_DRAG: &str = "Esc or drag over window title to cancel";

/// What the tree shows from its start, before its project's page reaches it.
pub(crate) struct TreeStart {
    pub name: String,
    pub path: String,
    /// The rows that are open, as the tree was left.
    pub open: Vec<ItemKey>,
}

/// Something the tree's page tells its project's page.
pub(crate) struct TreeNote {
    /// The box of the project's page that the tree was made in: says which
    /// project the note is for, wherever the tree's page shows.
    pub home: ChildPageBoxId,
    pub what: TreeNoted,
}

/// What a tree's page notes for its project's page.
pub(crate) enum TreeNoted {
    /// The tree's page is made: what the project's page wrote before is to
    /// be written again.
    Made,
    /// What the person did, as the page's file names it.
    Heard(Handler, EventKind),
    /// A key asked for the box that finds in all files.
    FindAsked,
    /// Esc in that box with nothing in it.
    FindLeft,
}

/// The field of a name that takes the keyboard after the layout that shows
/// its row.
struct NameFocus {
    row: ItemKey,
    /// How many letters from the start are selected: the name without its
    /// ending.
    letters: usize,
}

/// The question before a delete, while it shows.
struct Question {
    row: ItemKey,
    is_focus_due: bool,
}

/// The page of a project's tree, in the pane "Project".
///
/// Needed as a page of its own so the pane's content moves as a file's page
/// does, to a window or to another project's panes
/// (docs/todo-windows.md/WN22).
///
/// It holds only what must wait for its own layout: which row or field takes
/// the keyboard next, and where the question before a delete lies.
pub struct ProjectTreePage {
    /// The box of its project's page it was made in.
    home: ChildPageBoxId,
    /// What it shows from its start, until `loaded` wrote it.
    start: Option<TreeStart>,
    zoom: PageZoom,
    /// The row that takes the keyboard after the next layout.
    row_focus_due: Option<ItemKey>,
    /// The field of a name that waits for the layout that shows its row.
    name_focus_due: Option<NameFocus>,
    /// The question before a delete, while it shows.
    question: Option<Question>,
    /// The box that finds in all files takes the keyboard after the first layout.
    is_find_focus_due: bool,
}

/// The place of the left top corner of a box over the page, such as the
/// question before a delete, as large as `size`, in a page as large as `page`: right under `row`, the row
/// that was pressed, or right over it where the page ends too soon.
///
/// Needed so the person finds the box where they look, with the row's words
/// still in view. A page too small for either has all of the box in view, and
/// the row may be under it.
fn beside_row(row: RectEpx, zoom: f32, size: SizeEpx, page: SizeEpx) -> PointEpx {
    /// The box starts under the words of the row, which lie further in as the
    /// tree is zoomed.
    const INDENT: Epx = Epx(27.0);
    /// Between the row and the box.
    const GAP: Epx = Epx(4.0);
    /// Between the box and the page's edges.
    const EDGE: Epx = Epx(8.0);
    let under: Epx = row.bottom() + GAP;
    let y: Epx = if under + size.h + EDGE <= page.h { under } else { row.y - GAP - size.h };
    let inside = |at: Epx, size: Epx, page: Epx| at.min(page - size - EDGE).max(EDGE);
    PointEpx { x: inside(row.x + INDENT * zoom, size.w, page.w), y: inside(y, size.h, page.h) }
}

impl ProjectTreePage {
    /// The tree of the project whose page has the box `home` for it.
    /// Whether `home` is the box of its project's page it was made in.
    ///
    /// Needed by that page to find its tree where the tree is a guest, in
    /// another project's page.
    pub(crate) fn is_of(&self, home: ChildPageBoxId) -> bool {
        self.home == home
    }

    pub(crate) fn new(home: ChildPageBoxId, start: TreeStart) -> ProjectTreePage {
        ProjectTreePage { home, start: Some(start), zoom: PageZoom::new(zoom_parts::PROJECT_TREE), row_focus_due: None, name_focus_due: None, question: None, is_find_focus_due: false }
    }

    /// The row with the key `row` takes the keyboard after the next layout;
    /// `None`: no row does.
    pub(crate) fn focus_row_after_layout(&mut self, row: Option<ItemKey>) {
        self.row_focus_due = row;
    }

    /// The field in the row with the key `row` takes the keyboard after the
    /// layout that shows it, with its first `letters` letters selected: a
    /// name is typed over but for its ending.
    pub(crate) fn focus_name_after_layout(&mut self, row: ItemKey, letters: usize) {
        self.name_focus_due = Some(NameFocus { row, letters });
    }

    /// The box of its project's page it was made in: says which project the
    /// tree is of (`ProjectPage::is_home_of_tree`).
    pub(crate) fn home(&self) -> ChildPageBoxId {
        self.home
    }

    /// The person drags the row `key` out of the tree: its icon and its name
    /// follow the mouse, and the panes show where its tab opens
    /// (`ProjectPage::take_row_from_outside`). Nothing for a folder.
    fn drag_row(&self, host: &mut Host<AppState>, key: ItemKey) {
        let mut dragged: Option<(String, Option<ImageKey>)> = None;
        host.with_every_page(|project: &mut ProjectPage, host| {
            if project.is_home_of_tree(host, self.home) {
                dragged = RowKey::of(&key).and_then(|row| project.words_and_icon_of_dragged(&row));
            }
        });
        if let Some((name, icon)) = dragged {
            host.drag_as_pane(key, DragLabel { name: &name, icon, hint: HOW_TO_CANCEL_DRAG });
        }
    }

    /// The box that finds in all files takes the keyboard, with `words` in it,
    /// selected; with "", those it has.
    ///
    /// Gotcha: in a tree that never showed it does so after its first layout: a
    /// box with no place takes no keyboard.
    pub(crate) fn start_finding(&mut self, host: &mut Host<AppState>, words: &str) {
        if !words.is_empty() {
            host.ui.set_text(NAMES.find_words, words);
        }
        self.is_find_focus_due = !ProjectTreePage::focus_words_to_find(host);
    }

    /// Gives the keyboard to the box that finds in all files, its words selected.
    ///
    /// Returns false when it has no place yet.
    fn focus_words_to_find(host: &mut Host<AppState>) -> bool {
        host.focus(NAMES.find_words);
        host.ui.input.focused() == Some(NAMES.find_words) && {
            host.ui.select_all();
            true
        }
    }

    /// The words in the box that finds in all files. What lies at the box's
    /// right end follows them: the keys that lead there, or the cross.
    pub(crate) fn show_words_to_find(host: &mut Host<AppState>) -> String {
        let words: String = host.ui.text_of(NAMES.find_words).unwrap_or_default().to_string();
        host.ui.set_visible(NAMES.find_keys, words.is_empty());
        host.ui.set_visible(NAMES.find_clear, !words.is_empty());
        words
    }

    /// Shows the lines found in the place of the tree, or the tree again.
    pub(crate) fn show_found(host: &mut Host<AppState>, shows: bool) {
        host.ui.set_visible(NAMES.found_side, shows);
        host.ui.set_visible(NAMES.lists, !shows);
    }

    /// Empties the box that finds in all files, which has the keyboard then: the
    /// tree shows again.
    fn clear_words_to_find(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.find_words, "");
        host.focus(NAMES.find_words);
        self.note(host, TreeNoted::Heard(Handler::FindTyped, EventKind::Activate));
    }

    /// Tells the project's page `what`, at the start of the next frame.
    fn note(&self, host: &mut Host<AppState>, what: TreeNoted) {
        host.app.tree_notes.push(TreeNote { home: self.home, what });
    }

    /// Whether a field for a name still waits for the layout that shows it.
    pub(crate) fn is_name_focus_due(&self) -> bool {
        self.name_focus_due.is_some()
    }

    /// No field waits for the keyboard any more: the name is taken or
    /// dropped.
    pub(crate) fn drop_name_focus(&mut self) {
        self.name_focus_due = None;
    }

    /// The field a name is typed in, in the row with the key `row`. `None`:
    /// the row has not shown yet, or has no field.
    pub(crate) fn name_field(host: &Host<AppState>, row: &ItemKey) -> Option<NodeId> {
        let row: NodeId = host.ui.row_for_key(NAMES.lists, row)?;
        host.ui.page.descendants(row).find(|node| host.ui.page.nodes[node.index()].kind == turbodot::gogo::Kind::Input)
    }

    /// Shows the question before a delete, with `words`, beside the row with
    /// the key `row`. "Delete" takes the keyboard after the next layout:
    /// Enter deletes.
    pub(crate) fn show_question(&mut self, host: &mut Host<AppState>, words: &str, row: ItemKey) {
        host.ui.set_text(NAMES.delete_what, words);
        host.ui.set_visible(NAMES.delete_question, true);
        self.question = Some(Question { row, is_focus_due: true });
    }

    /// Hides the question before a delete.
    pub(crate) fn hide_question(&mut self, host: &mut Host<AppState>) {
        self.question = None;
        host.ui.set_visible(NAMES.delete_question, false);
    }

    /// Whether the person pressed elsewhere since the question showed:
    /// neither of its answers has the keyboard, and it does not wait for
    /// it.
    pub(crate) fn has_question_lost_keyboard(&self, host: &Host<AppState>) -> bool {
        let answers: [Option<NodeId>; 2] = [Some(NAMES.delete_yes), Some(NAMES.delete_no)];
        self.question.as_ref().is_some_and(|question| !question.is_focus_due) && !answers.contains(&host.ui.input.focused())
    }

    /// Puts the question beside its row, after each layout: the pane may
    /// have got smaller, or the tree scrolled. A row scrolled out of view
    /// leaves the question where it is.
    fn place_question(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        let Some(question) = &mut self.question else { return };
        let is_focus_due: bool = std::mem::take(&mut question.is_focus_due);
        if let Some(row) = host.ui.row_for_key(NAMES.lists, &question.row) {
            let (page, size, row): (RectEpx, RectEpx, RectEpx) = (layout.rect(NAMES.project_tree), layout.rect(NAMES.delete_question), layout.rect(row));
            let zoom: f32 = host.ui.runtime.resolved().zoom_of(NAMES.lists);
            let at: PointEpx = beside_row(RectEpx { x: row.x - page.x, y: row.y - page.y, ..row }, zoom, size.size(), page.size());
            host.ui.runtime.set_prop(NAMES.delete_question, prop::MARGIN_LEFT, at.x);
            host.ui.runtime.set_prop(NAMES.delete_question, prop::MARGIN_TOP, at.y);
        }
        if is_focus_due {
            host.focus(NAMES.delete_yes);
        }
    }

    /// Gives the keyboard to the row that waits for it, and to the field of
    /// a name whose row just showed.
    fn focus_due(&mut self, host: &mut Host<AppState>) {
        if std::mem::take(&mut self.is_find_focus_due) {
            ProjectTreePage::focus_words_to_find(host);
        }
        if let Some(row) = self.row_focus_due.take().and_then(|key| host.ui.row_for_key(NAMES.lists, &key)) {
            host.focus(row);
        }
        let Some(field) = self.name_focus_due.as_ref().and_then(|name| ProjectTreePage::name_field(host, &name.row)) else { return };
        let Some(name) = self.name_focus_due.take() else { return };
        host.focus(field);
        host.ui.select_letters(0..name.letters);
    }
}

impl Page<AppState> for ProjectTreePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Writes the project's name and its folder's path, and opens the rows
    /// that were open.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_theme_text(Theme::ShowInFolder, &crate::show_in_folder::words());
        if let Some(start) = self.start.take() {
            host.ui.set_text(NAMES.project_name, &start.name);
            host.ui.set_text(NAMES.project_path, &start.path);
            host.ui.set_opened_keys(NAMES.lists, &start.open);
        }
        self.note(host, TreeNoted::Made);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.side]);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.side]);
    }

    /// Puts the question before a delete beside its row, and gives a row or
    /// a field that just showed the keyboard, once it is laid out.
    fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        self.place_question(host, layout);
        self.focus_due(host);
    }

    /// Ctrl+Shift+F, and Ctrl+F in the box that finds in all files: the box has
    /// the keyboard, its words selected. From a row of the tree the project's
    /// page takes Ctrl+F (`ProjectPage::find_in_pane`).
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        let is_asked: bool = match FindKey::of(key, mods) {
            Some(FindKey::Here) => host.ui.input.focused() == Some(NAMES.find_words),
            Some(FindKey::InAllFiles) => true,
            None => false,
        };
        if is_asked {
            self.note(host, TreeNoted::FindAsked);
        }
        is_asked
    }

    /// Back (Esc) empties the box that finds in all files, and the tree is as it
    /// was. In the empty box it leads back to where the keys to it were pressed.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if !host.ui.text_of(NAMES.find_words).unwrap_or_default().is_empty() {
            self.clear_words_to_find(host);
        } else if host.ui.input.focused() == Some(NAMES.find_words) {
            self.note(host, TreeNoted::FindLeft);
        } else {
            return Back::Leave;
        }
        Back::Stay
    }

    /// Notes what the person did for the project's page. The zoom is the
    /// tree's own, and a row's drag starts now, while the mouse is down.
    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::TreeZoomed => host.app.take_zoom(zoom_parts::PROJECT_TREE, event.kind),
            Handler::RowDraggedOut(key, _) => self.drag_row(host, key),
            Handler::FindCleared => self.clear_words_to_find(host),
            heard => self.note(host, TreeNoted::Heard(heard, event.kind)),
        }
    }
}

/// Hands each note of a tree's page to the page of its project
/// (`ProjectPage::take_tree_note`). Called at the start of a frame, before
/// any page's own `frame`.
///
/// A note whose project's page is gone is dropped with it.
pub(crate) fn hand_on_tree_notes(host: &mut turbodot::AppHost<'_, AppState>) {
    if host.app.tree_notes.is_empty() {
        return;
    }
    for note in std::mem::take(&mut host.app.tree_notes) {
        let mut what: Option<TreeNoted> = Some(note.what);
        host.with_every_page(|project: &mut ProjectPage, host| {
            if project.is_home_of_tree(host, note.home)
                && let Some(what) = what.take()
            {
                project.take_tree_note(host, what);
            }
        });
    }
}
