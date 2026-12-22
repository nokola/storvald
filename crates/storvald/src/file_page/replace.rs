//! The bars over an open file's text beside Ctrl+F's: Replace (Ctrl+H),
//! under the words looked for, and "Go to line" (Ctrl+G).

use std::ops::Range;

use turbodot::gogo::SourceByte;
use turbodot::prelude::*;

use super::{FilePage, NAMES};
use crate::AppState;

/// "Go to line" while it shows: where the text was before it, which Esc goes
/// back to.
#[derive(Debug)]
pub(super) struct GoToLine {
    selected: Range<SourceByte>,
    top: SourceByte,
    /// The bar showed in this frame: its field takes the keyboard after the
    /// layout that shows it.
    pub(super) is_focus_due: bool,
}

/// Where line `line` of `text` starts and ends, from 1; the last line for one
/// past it.
pub(super) fn line_places(text: &str, line: usize) -> Range<SourceByte> {
    let start: usize = if line <= 1 { 0 } else { text.match_indices('\n').nth(line - 2).map_or_else(|| text.rfind('\n').map_or(0, |at| at + 1), |(at, _)| at + 1) };
    let end: usize = text[start..].find('\n').map_or(text.len(), |length| start + length);
    SourceByte(start)..SourceByte(end)
}

/// Where the first letter of line `line` of `text` is, from 1; the line's end
/// when it has none.
pub(super) fn first_letter(text: &str, line: usize) -> SourceByte {
    let Range { start: SourceByte(start), end: SourceByte(end) } = line_places(text, line);
    let words: &str = &text[start..end];
    SourceByte(start + words.len() - words.trim_start_matches([' ', '\t']).len())
}

impl FilePage {
    /// Shows the find bar with the field for what comes in the place of the
    /// words found. A Markdown file turns to its text as it is written.
    pub(super) fn open_replace(&mut self, host: &mut Host<AppState>) {
        self.show_source(host, true);
        self.open_find(host);
        host.ui.set_visible(NAMES.replace_bar, true);
    }

    /// Puts the words of the Replace field in the place of the ones found and
    /// selected, and goes to the next. With another place selected, only goes
    /// to the next: what is replaced was in view before.
    pub(super) fn replace_one(&mut self, host: &mut Host<AppState>) {
        self.find_again(host);
        let Some(find) = &self.find else { return };
        let length: usize = find.words.len();
        let found: Option<usize> = find.at.map(|at| find.places[at]).filter(|start| host.ui.runtime.selected_places(NAMES.code) == Some(SourceByte(*start)..SourceByte(start + length)));
        let Some(start) = found.filter(|_| self.can_type()) else {
            self.find_step(host, false);
            return;
        };
        let new: String = host.ui.text_of(NAMES.replace_text).unwrap_or_default().to_string();
        host.ui.edit_text(NAMES.code, [(SourceByte(start)..SourceByte(start + length), new.as_str())]).expect("a place found in the text as it is");
        self.replaced(host);
        self.find_from(host, start + new.len());
    }

    /// Puts the words of the Replace field in the place of all that are
    /// found, in one step of undo, and says how many they were.
    pub(super) fn replace_all(&mut self, host: &mut Host<AppState>) {
        self.find_again(host);
        let Some(find) = self.find.as_ref().filter(|find| !find.places.is_empty() && self.can_type()) else { return };
        let (count, length): (usize, usize) = (find.places.len(), find.words.len());
        let new: String = host.ui.text_of(NAMES.replace_text).unwrap_or_default().to_string();
        let edits = find.places.iter().map(|start| (SourceByte(*start)..SourceByte(start + length), new.as_str()));
        host.ui.edit_text(NAMES.code, edits).expect("places found in the text as it is, none over another");
        self.replaced(host);
        self.find_again(host);
        host.ui.set_text(NAMES.find_count, &format!("{count} replaced"));
    }

    /// The text changed while the keyboard was in a bar: nobody leaves the
    /// text after it, so it is saved now.
    fn replaced(&mut self, host: &mut Host<AppState>) {
        self.text_changed(host);
        self.save(host);
    }

    /// Shows "Go to line". A Markdown file turns to its text as it is written:
    /// the lines are that text's.
    pub(super) fn open_go_to_line(&mut self, host: &mut Host<AppState>) {
        self.show_source(host, true);
        if self.is_markdown {
            return;
        }
        let Some(text) = host.ui.source_of(NAMES.code) else { return };
        let lines: usize = text.matches('\n').count() + 1;
        let at: SourceByte = host.ui.runtime.selection_start(NAMES.code).unwrap_or_default();
        let selected: Range<SourceByte> = host.ui.runtime.selected_places(NAMES.code).unwrap_or(at..at);
        let top: SourceByte = host.ui.place_at_top(NAMES.code).unwrap_or_default();
        self.go_to_line = Some(GoToLine { selected, top, is_focus_due: true });
        host.ui.set_text(NAMES.line_text, "");
        host.ui.set_text(NAMES.line_count, &format!("of {lines}"));
        host.ui.set_visible(NAMES.line_bar, true);
    }

    /// The line whose number the bar's field holds. `None`: it holds none.
    fn line_typed(host: &Host<AppState>) -> Option<usize> {
        host.ui.text_of(NAMES.line_text).and_then(|text| text.trim().parse().ok())
    }

    /// Shows the line as its number is typed.
    pub(super) fn show_line_typed(&mut self, host: &mut Host<AppState>) {
        if let Some(line) = FilePage::line_typed(host) {
            let start: SourceByte = line_places(host.ui.source_of(NAMES.code).unwrap_or_default(), line).start;
            host.ui.runtime.select_places(NAMES.code, start..start);
        }
    }

    /// Closes the bar. `goes`: the caret goes to the start of the line typed;
    /// else, or with none typed, the text is as it was before the bar. The
    /// text takes the keyboard.
    ///
    /// Returns whether the bar was open.
    pub(super) fn close_go_to_line(&mut self, host: &mut Host<AppState>, goes: bool) -> bool {
        let Some(before) = self.go_to_line.take() else { return false };
        host.ui.set_visible(NAMES.line_bar, false);
        match FilePage::line_typed(host).filter(|_| goes) {
            Some(line) => {
                let start: SourceByte = line_places(host.ui.source_of(NAMES.code).unwrap_or_default(), line).start;
                host.ui.runtime.select_places(NAMES.code, start..start);
                self.note_jump(host, Some(before.selected.start));
            }
            None => {
                host.ui.runtime.select_places(NAMES.code, before.selected);
                host.ui.runtime.set_place_at_top(NAMES.code, before.top);
            }
        }
        host.focus(NAMES.code);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_its_places() {
        let at = |text: &str, line: usize| {
            let places: Range<SourceByte> = line_places(text, line);
            (places.start.0, places.end.0)
        };
        let text: &str = "ab\n\ncd";
        assert_eq!([0, 1, 2, 3, 4, 99].map(|line| at(text, line)), [(0, 2), (0, 2), (3, 3), (4, 6), (4, 6), (4, 6)]);
        assert_eq!((at("ab\n", 9), at("", 1)), ((3, 3), (0, 0)));
        assert_eq!([1, 2, 3, 4].map(|line| first_letter("ab\n\t  cd\n  \n", line).0), [0, 6, 11, 12]);
    }
}
