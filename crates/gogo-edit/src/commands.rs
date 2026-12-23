//! The commands of an editor, by name.

use crate::caret::{Caret, Carets};
use crate::changes::SourceByte;
use crate::edit::TextEdit;
use crate::moves::Move;
use crate::rows::TextRows;

/// What a key or a menu asks of a `TextEdit`.
///
/// Needed as a list of names so that whoever shows the text turns its keys
/// into them in one place. Letters have a call of their own
/// (`TextEdit::type_text`), and so do the clipboard (`copied`, `cut`,
/// `paste`) and the mouse (`press`, `press_extending`, `press_added`,
/// `press_box`, `press_handle`, and `drag` after each).
///
/// Beside each one its key in VS Code on Windows, which gogo uses too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditCommand {
    /// The arrows, Home, End, Page Up, Page Down; with Ctrl by words, and to
    /// the text's ends.
    Move(Move),
    /// The same with Shift: the letters on the way are selected.
    Select(Move),
    /// What is selected, or from the caret to there: Backspace (`Left`),
    /// Delete (`Right`), with Ctrl a word.
    Delete(Move),
    /// Enter.
    NewLine,
    /// Ctrl+Enter.
    NewLineUnder,
    /// Ctrl+Shift+Enter.
    NewLineOver,
    /// Tab: to the next stop, or the selected lines a level deeper.
    Tab,
    /// Ctrl+].
    IndentLines,
    /// Shift+Tab, Ctrl+[.
    OutdentLines,
    /// Ctrl+Z.
    Undo,
    /// Ctrl+Y, Ctrl+Shift+Z.
    Redo,
    /// Ctrl+U: the carets as they were before they last moved.
    UndoCaret,
    /// Alt+Up.
    MoveLinesUp,
    /// Alt+Down.
    MoveLinesDown,
    /// Shift+Alt+Up.
    CopyLinesUp,
    /// Shift+Alt+Down.
    CopyLinesDown,
    /// Ctrl+Shift+K.
    DeleteLines,
    /// Ctrl+L.
    SelectLines,
    /// Ctrl+A.
    SelectAll,
    /// Ctrl+Alt+Up.
    AddCaretUp,
    /// Ctrl+Alt+Down.
    AddCaretDown,
    /// Ctrl+D: the word at the caret, then the next one like it.
    AddNextMatch,
    /// Ctrl+Shift+L: every one like it.
    SelectAllMatches,
    /// Esc: the main caret alone, then nothing selected.
    OneCaret,
    /// Ctrl+/.
    ToggleComment,
    /// Ctrl+Shift+\.
    JumpToBracket,
}

impl EditCommand {
    /// Whether it can change the text, so a text that is only read does not
    /// take it.
    pub fn is_edit(self) -> bool {
        use EditCommand::*;
        match self {
            Delete(_) | NewLine | NewLineUnder | NewLineOver | Tab | IndentLines | OutdentLines | Undo | Redo | MoveLinesUp | MoveLinesDown | CopyLinesUp | CopyLinesDown | DeleteLines | ToggleComment => true,
            Move(_) | Select(_) | UndoCaret | SelectLines | SelectAll | AddCaretUp | AddCaretDown | AddNextMatch | SelectAllMatches | OneCaret | JumpToBracket => false,
        }
    }
}

impl TextEdit {
    /// Does `command`. `rows` answers where letters stand, for those that
    /// depend on it.
    pub fn run(&mut self, command: EditCommand, rows: &mut dyn TextRows) {
        match command {
            EditCommand::Move(to) => self.move_carets(to, false, rows),
            EditCommand::Select(to) => self.move_carets(to, true, rows),
            EditCommand::Delete(to) => self.delete(to),
            EditCommand::NewLine => self.new_line(),
            EditCommand::NewLineUnder => self.new_line_by(true),
            EditCommand::NewLineOver => self.new_line_by(false),
            EditCommand::Tab => self.tab(),
            EditCommand::IndentLines => self.shift_lines(true),
            EditCommand::OutdentLines => self.shift_lines(false),
            EditCommand::Undo => {
                self.undo();
            }
            EditCommand::Redo => {
                self.redo();
            }
            EditCommand::UndoCaret => self.undo_carets(),
            EditCommand::MoveLinesUp => self.move_lines(false),
            EditCommand::MoveLinesDown => self.move_lines(true),
            EditCommand::CopyLinesUp => self.copy_lines(false),
            EditCommand::CopyLinesDown => self.copy_lines(true),
            EditCommand::DeleteLines => self.delete_lines(),
            EditCommand::SelectLines => self.select_lines(),
            EditCommand::SelectAll => self.put_carets(Carets::one(Caret::selecting(SourceByte(0), SourceByte(self.text.len())))),
            EditCommand::AddCaretUp => self.add_carets_by_rows(false, rows),
            EditCommand::AddCaretDown => self.add_carets_by_rows(true, rows),
            EditCommand::AddNextMatch => self.add_next_match(),
            EditCommand::SelectAllMatches => self.select_all_matches(),
            EditCommand::OneCaret => {
                let main: Caret = self.main_caret();
                self.put_carets(Carets::one(if self.carets.len() > 1 { main } else { Caret::at(main.head()) }));
            }
            EditCommand::ToggleComment => self.toggle_comment(),
            EditCommand::JumpToBracket => self.jump_to_bracket(),
        }
    }
}
