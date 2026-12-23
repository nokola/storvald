//! The list under the caret of an open `.gogo` file while it is typed in: the
//! words that fit there (`WrittenNames::completions`). It opens by itself
//! after two letters, at once where one of a few comes next, and with
//! Ctrl+Space anywhere.
//!
//! The text has the keyboard all the while. The list hears Up, Down, Tab and
//! Enter before it (`PageUi::hear_first`), and Esc closes it.

use std::ops::Range;
use std::sync::Arc;

use turbodot::gogo::prop::{Sizing, Valign};
use turbodot::gogo::{Completion, CompletionSort, Completions, Key, SourceByte, WrittenNames};
use turbodot::prelude::*;

use super::{FilePage, NAMES};
use crate::AppState;
use crate::gogo_names::GogoNames;
use crate::preview_page::is_gogo;

/// The keys the open list hears before the text does.
const KEYS: [Key; 6] = [Key::Up, Key::Down, Key::PageUp, Key::PageDown, Key::Tab, Key::Enter];

/// How many rows show at once, the rest by scrolling.
const ROWS_SHOWN: usize = 10;

/// How many rows Page Up and Page Down go: one of those that showed stays to
/// go by.
const ROWS_A_PAGE: usize = ROWS_SHOWN - 1;

/// How high a row is, in `file_page.gogo`.
const ROW_HEIGHT: Epx = Epx(24.0);

/// Between the box of the list and its rows, the box's `padding=` in
/// `file_page.gogo`.
const BOX_PADDING: Epx = Epx(5.0);

/// The most that what a row does takes under the rows: two lines of it.
const SAYS_HEIGHT: Epx = Epx(46.0);

/// Before the word of a row, the `padding_left=` of `WordRow` there.
const ROW_PADDING: Epx = Epx(8.0);

/// How wide the list is, where the text is as wide.
const LIST_WIDTH: Epx = Epx(380.0);

/// What the page of a `.gogo` file knows of the list.
#[derive(Debug, Default)]
pub(super) struct Completing {
    open: Option<Open>,
    /// The names of the file, with those of before that a mistake hides from
    /// the compiler now.
    names: Arc<WrittenNames>,
    /// How many times the text was typed in since the list was looked at: two
    /// keys in one frame are two.
    times_typed: usize,
    /// How long the text was before that: a paste adds more than a key does.
    length: usize,
}

/// The list while it shows.
#[derive(Debug)]
struct Open {
    list: Completions,
    /// The row that Tab writes, as a place in `list.rows`.
    picked: usize,
    /// Where the caret was when the list was made. Anywhere else, it is over.
    caret: usize,
    /// Ctrl+Space opened it, or a pick that leads on: it stays with no letter
    /// typed.
    is_asked: bool,
}

impl FilePage {
    /// Takes the names a compile of the file just found.
    pub(super) fn take_completion_names(&mut self, found: &GogoNames) {
        self.completing.names = Arc::new(if found.has_mistake() { found.written.filled_from(&self.completing.names) } else { found.written.clone() });
    }

    /// The person typed in the text.
    pub(super) fn note_typed(&mut self) {
        self.completing.times_typed += 1;
    }

    /// Opens the list at the caret, whatever is typed there (Ctrl+Space).
    ///
    /// Returns whether the file is one it opens in.
    pub(super) fn ask_for_words(&mut self, host: &mut Host<AppState>) -> bool {
        if !is_gogo(&self.path) || !self.can_type() || !has_keyboard(host) {
            return false;
        }
        if let Some(caret) = host.ui.lone_caret(NAMES.code) {
            self.offer_words(host, caret.0, true);
        }
        true
    }

    /// Keeps the list with what is typed and where the caret is, after a
    /// layout.
    pub(super) fn follow_caret(&mut self, host: &mut Host<AppState>) {
        let times_typed: usize = std::mem::take(&mut self.completing.times_typed);
        if times_typed == 0 {
            self.completing.length = host.ui.source_of(NAMES.code).map_or(0, str::len);
            if self.completing.open.is_none() {
                return;
            }
        }
        let caret: Option<usize> = host.ui.lone_caret(NAMES.code).map(|caret| caret.0).filter(|_| is_gogo(&self.path) && has_keyboard(host));
        match (caret, &self.completing.open) {
            (Some(caret), _) if times_typed > 0 => self.follow_typing(host, caret, times_typed),
            (Some(caret), Some(open)) if caret == open.caret => {}
            _ => {
                self.close_words(host);
            }
        }
        self.place_words(host);
    }

    /// Something was typed `times` times, and the caret is at `caret` now: the
    /// list follows the word, opens for it, or closes.
    fn follow_typing(&mut self, host: &mut Host<AppState>, caret: usize, times: usize) {
        let length: usize = host.ui.source_of(NAMES.code).map_or(0, str::len);
        let before: usize = std::mem::replace(&mut self.completing.length, length);
        // Backspace makes an open list longer, and opens none.
        let is_word_followed: bool = if length < before {
            self.completing.open.is_some()
        } else {
            // Each time a letter, or a bracket with the one that closes it.
            length - before <= 2 * times
        };
        if is_word_followed {
            let is_asked: bool = self.completing.open.as_ref().is_some_and(|open| open.is_asked);
            self.offer_words(host, caret, is_asked);
        } else {
            self.close_words(host);
        }
    }

    /// Shows what fits at `caret`, or no list when nothing does, or when too
    /// little is typed for it and nobody asked. `follow_caret` puts it in its
    /// place after the next layout, before it is drawn.
    ///
    /// Needed because a word picked at the pane's right edge has its caret past
    /// the edge until that layout scrolls to it: placed here, the list of what
    /// comes next would find it out of view and close.
    fn offer_words(&mut self, host: &mut Host<AppState>, caret: usize, is_asked: bool) {
        let text: String = host.ui.source_of(NAMES.code).unwrap_or_default().to_string();
        self.completing.length = text.len();
        let list: Option<Completions> = self.completing.names.completions(&text, caret, &mut |sort| self.files_to_name(host, sort, &text)).filter(|list| {
            // Its word is typed whole, and no other begins so.
            let is_over: bool = list.rows.len() == 1 && list.is_typed_whole(&list.rows[0], &text);
            !is_over && (is_asked || list.typed >= list.opens_at)
        });
        let Some(list) = list else {
            self.close_words(host);
            return;
        };
        let items: Vec<Item> = list.rows.iter().map(item_of).collect();
        // An error: two rows of one word, which the list has none of.
        let _ = host.ui.set_items(NAMES.words, &items);
        self.completing.open = Some(Open { list, picked: 0, caret, is_asked });
        host.ui.set_visible(NAMES.word_box, true);
        host.ui.hear_first(&KEYS);
        self.show_picked(host);
    }

    /// Lights the row that Tab writes, brings it into view, and says what it
    /// does.
    fn show_picked(&self, host: &mut Host<AppState>) {
        let Some(row) = self.completing.open.as_ref().and_then(|open| open.list.rows.get(open.picked)) else { return };
        let key: ItemKey = ItemKey::from(row.word.as_str());
        // An error: a row that is not there, which this one is.
        let _ = host.ui.set_selected(NAMES.word_rows, std::slice::from_ref(&key));
        host.ui.scroll_to_key(NAMES.word_rows, &key);
        host.ui.set_text(NAMES.word_says_text, &row.explained);
        host.ui.set_visible(NAMES.word_says, !row.explained.is_empty());
    }

    /// Hides the list. Returns whether it showed.
    pub(super) fn close_words(&mut self, host: &mut Host<AppState>) -> bool {
        let was_open: bool = self.completing.open.take().is_some();
        if was_open {
            host.ui.set_visible(NAMES.word_box, false);
            host.ui.hear_first(&[]);
        }
        was_open
    }

    /// A key that the open list hears before the text.
    ///
    /// Returns whether it was the list's: Enter on a word that is typed whole
    /// is a new line, the text's.
    pub(super) fn key_in_words(&mut self, host: &mut Host<AppState>, key: Key) -> bool {
        let Some(open) = &mut self.completing.open else { return false };
        let last: usize = open.list.rows.len() - 1;
        open.picked = match key {
            Key::Down => if open.picked == last { 0 } else { open.picked + 1 },
            Key::Up => open.picked.checked_sub(1).unwrap_or(last),
            Key::PageDown => (open.picked + ROWS_A_PAGE).min(last),
            Key::PageUp => open.picked.saturating_sub(ROWS_A_PAGE),
            Key::Enter if open.list.is_typed_whole(&open.list.rows[open.picked], host.ui.source_of(NAMES.code).unwrap_or_default()) => {
                self.close_words(host);
                return false;
            }
            Key::Tab | Key::Enter => {
                self.write_picked(host);
                return true;
            }
            _ => return false,
        };
        self.show_picked(host);
        true
    }

    /// A row was pressed with the mouse: it is written, and the text has the
    /// keyboard again, which the press took.
    pub(super) fn word_pressed(&mut self, host: &mut Host<AppState>, word: &ItemKey) {
        if let Some(open) = &mut self.completing.open
            && let Some(at) = open.list.rows.iter().position(|row| ItemKey::from(row.word.as_str()) == *word)
        {
            open.picked = at;
            self.write_picked(host);
        }
        host.focus(NAMES.code);
    }

    /// Whether the mouse is over the list: a press there takes the keyboard
    /// from the text for a moment, and nobody left it.
    pub(super) fn is_mouse_on_words(&self, host: &Host<AppState>) -> bool {
        self.completing.open.is_some() && host.device.mouse_at().zip(host.ui.layout()).is_some_and(|(at, layout)| layout.rect(NAMES.word_box).contains(at))
    }

    /// Writes the row picked into the text as one step of undo, with the caret
    /// after it, and opens the list of what comes next when it leads on.
    fn write_picked(&mut self, host: &mut Host<AppState>) {
        let Some(Open { list, picked, .. }) = self.completing.open.take() else { return };
        let row: &Completion = &list.rows[picked];
        let edits: Vec<(Range<SourceByte>, &str)> = list.edits(row).map(|(bytes, new)| (SourceByte(bytes.start)..SourceByte(bytes.end), new)).collect();
        let caret: usize = list.bytes.start + usize::from(list.comma_at.is_some()) + row.text.len();
        // An error: the text is another than the one the list was made for.
        let is_written: bool = host.ui.edit_text(NAMES.code, edits).is_ok();
        if is_written {
            host.ui.runtime.select_places(NAMES.code, SourceByte(caret)..SourceByte(caret));
            self.text_changed(host);
        }
        if is_written && row.leads_on {
            self.offer_words(host, caret, true);
        }
        if self.completing.open.is_none() {
            host.ui.set_visible(NAMES.word_box, false);
            host.ui.hear_first(&[]);
        }
    }

    /// Puts the list under the word typed, its words below each other, or over
    /// that line where there is more room, inside the text. Closes it when the
    /// word is scrolled out of view.
    fn place_words(&mut self, host: &mut Host<AppState>) {
        let Some(open) = &self.completing.open else { return };
        let place: SourceByte = SourceByte(open.list.bytes.start);
        let Some((word, text)) = host.place_box(NAMES.code, place).zip(host.ui.layout().map(|layout| layout.rect(NAMES.code))) else {
            self.close_words(host);
            return;
        };
        // The list zooms with the text: what is written on it is multiplied, so
        // the places on the screen are divided first.
        let zoom: f32 = host.ui.runtime.resolved().zoom_of(NAMES.word_box);
        let (over, under): (Epx, Epx) = ((word.y - text.y) / zoom, (text.bottom() - word.bottom()) / zoom);
        let around: Epx = BOX_PADDING * 2.0 + SAYS_HEIGHT;
        let rows: Epx = ROW_HEIGHT * open.list.rows.len().min(ROWS_SHOWN) as f32;
        let is_under: bool = rows + around <= under || over <= under;
        let rows: Epx = rows.min(if is_under { under } else { over } - around).max(ROW_HEIGHT);
        let room: Epx = text.w / zoom;
        let width: Epx = LIST_WIDTH.min(room);
        let left: Epx = (word.x - text.x) / zoom - BOX_PADDING - ROW_PADDING;
        // As high as its rows and the words under them: it hangs down from the
        // line, or stands on it.
        let (valign, top, bottom): (Valign, Epx, Epx) = if is_under { (Valign::Top, (word.bottom() - text.y) / zoom, Epx::ZERO) } else { (Valign::Bottom, Epx::ZERO, (text.bottom() - word.y) / zoom) };
        let ui = &mut host.ui.runtime;
        ui.set_prop(NAMES.word_rows, prop::MAX_HEIGHT, rows);
        ui.set_prop(NAMES.word_box, prop::WIDTH, Sizing::Exact(width));
        ui.set_prop(NAMES.word_box, prop::MARGIN_LEFT, left.min(room - width).max(Epx::ZERO));
        ui.set_prop(NAMES.word_box, prop::VALIGN, valign);
        ui.set_prop(NAMES.word_box, prop::MARGIN_TOP, top);
        ui.set_prop(NAMES.word_box, prop::MARGIN_BOTTOM, bottom);
    }
}

/// Whether the text is typed in: the find bar may be.
fn has_keyboard(host: &Host<AppState>) -> bool {
    host.ui.input.focused() == Some(NAMES.code)
}

/// A row of the list, as `file_page.gogo` reads it.
fn item_of(row: &Completion) -> Item {
    let color = if let CompletionSort::Value { color } = row.sort { color } else { None };
    Item::Record(vec![
        ("word".to_string(), ItemValue::Str(row.word.clone())),
        ("note".to_string(), ItemValue::Str(row.note.clone())),
        ("color".to_string(), ItemValue::Color(color.unwrap_or_default())),
        ("shows_color".to_string(), ItemValue::Str(if color.is_some() { "visible" } else { "gone" }.to_string())),
    ])
}
