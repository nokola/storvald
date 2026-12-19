//! `multicursor.test.ts`, `bracketMatching.test.ts` and `cursorUndo.test.ts`:
//! more carets than one, brackets, and carets put back.

use crate::editor::*;
use gogo_edit::EditCommand::*;
use gogo_edit::Move::*;

#[test]
fn issue_2205_multi_cursor_pastes_in_reverse_order() {
    let mut e = Editor::new(&["abc", "def"].join("\n"));
    e.select(&[sel(2, 1, 2, 1)]);
    e.run(AddCaretUp);
    assert_eq!(e.edit.carets().len(), 2);
    e.paste("1\n2", false, &["1", "2"]);
    assert_eq!(e.line(1), "1abc");
    assert_eq!(e.line(2), "2def");
}

#[test]
fn issue_1336_insert_cursor_below_on_last_line_adds_a_cursor_to_the_end_of_the_current_line() {
    let mut e = Editor::new("abc");
    e.run(AddCaretDown);
    assert_eq!(e.edit.carets().len(), 1);
}

#[test]
fn addselectiontonextfindmatchaction_starting_with_single_collapsed_selection() {
    let mut e = Editor::new(&["abc pizza", "abc house", "abc bar"].join("\n"));
    e.select(&[sel(1, 2, 1, 2)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn addselectiontonextfindmatchaction_starting_with_two_selections_one_being_collapsed_1() {
    let mut e = Editor::new(&["abc pizza", "abc house", "abc bar"].join("\n"));
    e.select(&[sel(1, 1, 1, 4), sel(2, 2, 2, 2)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn addselectiontonextfindmatchaction_starting_with_two_selections_one_being_collapsed_2() {
    let mut e = Editor::new(&["abc pizza", "abc house", "abc bar"].join("\n"));
    e.select(&[sel(1, 2, 1, 2), sel(2, 1, 2, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn addselectiontonextfindmatchaction_starting_with_all_collapsed_selections() {
    let mut e = Editor::new(&["abc pizza", "abc house", "abc bar"].join("\n"));
    e.select(&[sel(1, 2, 1, 2), sel(2, 2, 2, 2), sel(3, 1, 3, 1)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn addselectiontonextfindmatchaction_starting_with_all_collapsed_selections_on_different_word() {
    let mut e = Editor::new(&["abc pizza", "abc house", "abc bar"].join("\n"));
    e.select(&[sel(1, 6, 1, 6), sel(2, 6, 2, 6), sel(3, 6, 3, 6)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 5, 1, 10), sel(2, 5, 2, 10), sel(3, 5, 3, 8)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 5, 1, 10), sel(2, 5, 2, 10), sel(3, 5, 3, 8)]);
}

#[test]
fn issue_20651_addselectiontonextfindmatchaction_case_insensitive() {
    let mut e = Editor::new(&["test", "testte", "Test", "testte", "test"].join("\n"));
    e.select(&[sel(1, 1, 1, 5)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 5), sel(2, 1, 2, 5)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 5), sel(2, 1, 2, 5), sel(3, 1, 3, 5)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 5), sel(2, 1, 2, 5), sel(3, 1, 3, 5), sel(4, 1, 4, 5)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 5), sel(2, 1, 2, 5), sel(3, 1, 3, 5), sel(4, 1, 4, 5), sel(5, 1, 5, 5)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 5), sel(2, 1, 2, 5), sel(3, 1, 3, 5), sel(4, 1, 4, 5), sel(5, 1, 5, 5)]);
}
#[test]
fn issue_183_jump_to_matching_bracket_position() {
    let mut e = Editor::new("var x = (3 + (5-7)) + ((5+3)+5);");
    e.select(&[at(1, 20)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 9)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 19)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 9)]);
    e.select(&[at(1, 23)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 31)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 23)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 31)]);
}

#[test]
fn jump_to_next_bracket() {
    let mut e = Editor::new("var x = (3 + (5-7)); y();");
    e.select(&[at(1, 16)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 18)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 14)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 18)]);
    e.select(&[at(1, 21)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 23)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 24)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 23)]);
    e.select(&[at(1, 26)]);
    e.run(JumpToBracket);
    e.assert_carets(&[at(1, 26)]);
}

#[test]
fn issue_1772_jump_to_enclosing_brackets() {
    let mut e = Editor::new("const x = {\n    something: [0, 1, 2],\n    another: true,\n    somethingmore: [0, 2, 4]\n};");
    e.select(&[at(3, 5)]);
    e.run(JumpToBracket);
    e.assert_carets(&[sel(5, 1, 5, 1)]);
}
#[test]
fn issue_82535_edge_case_with_cursorundo() {
    let mut e = Editor::new("");
    e.type_text("hello");
    e.run(Move(Left));
    e.run(Delete(Right));
    assert_eq!(e.text(), "hell");
    e.assert_carets(&[sel(1, 5, 1, 5)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 4, 1, 4)]);
    e.run(UndoCaret);
    e.assert_carets(&[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_82535_edge_case_with_cursorundo_reverse() {
    let mut e = Editor::new("");
    e.type_text("hell");
    e.type_text("o");
    assert_eq!(e.text(), "hello");
    e.assert_carets(&[sel(1, 6, 1, 6)]);
    e.run(UndoCaret);
    e.assert_carets(&[sel(1, 6, 1, 6)]);
}

#[test]
fn issue_26393_multiple_cursors_word_wrap() {
    let mut e = Editor::new("a bc defghij klmn opqrs tuvwx yz").folding(10);
    e.run(AddCaretDown);
    assert_eq!(e.edit.carets().len(), 2);
    e.move_to(1, MAX);
    e.run(AddCaretUp);
    assert_eq!(e.edit.carets().len(), 2);
}

#[test]
fn issue_8817_cursor_position_changes_when_you_cancel_multicursor() {
    let mut e = Editor::new(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"].join("\n"));
    e.select(&[sel(2, 9, 2, 16)]);
    e.run(SelectAllMatches);
    e.assert_carets(&[sel(2, 9, 2, 16), sel(1, 9, 1, 16), sel(3, 9, 3, 16)]);
    e.run(OneCaret);
    e.assert_carets(&[sel(2, 9, 2, 16)]);
}

#[test]
fn issue_23541_multiline_ctrl_d_does_not_work_in_crlf_files() {
    let mut e = Editor::new(&["", "qwe", "rty", "", "qwe", "", "rty", "qwe", "rty"].join("\r\n"));
    e.select(&[sel(2, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(2, 1, 3, 4), sel(8, 1, 9, 4)]);
    e.run(OneCaret);
    e.assert_carets(&[sel(2, 1, 3, 4)]);
}

#[test]
fn addselectiontonextfindmatchaction_can_work_with_multiline() {
    let mut e = Editor::new(&["", "qwe", "rty", "", "qwe", "", "rty", "qwe", "rty"].join("\n"));
    e.select(&[sel(2, 1, 3, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(2, 1, 3, 4), sel(8, 1, 9, 4)]);
}

#[test]
fn issue_6661_addselectiontonextfindmatchaction_can_work_with_touching_ranges() {
    let mut e = Editor::new(&["abcabc", "abc", "abcabc"].join("\n"));
    e.select(&[sel(1, 1, 1, 4)]);
    e.run(AddNextMatch);
    e.assert_carets(&[sel(1, 1, 1, 4), sel(1, 4, 1, 7)]);
    for _ in 0..3 {
        e.run(AddNextMatch);
    }
    e.assert_carets(&[sel(1, 1, 1, 4), sel(1, 4, 1, 7), sel(2, 1, 2, 4), sel(3, 1, 3, 4), sel(3, 4, 3, 7)]);
    e.type_text("z");
    e.assert_carets(&[at(1, 2), at(1, 3), at(2, 2), at(3, 2), at(3, 3)]);
    assert_eq!(e.text(), ["zz", "z", "zz"].join("\n"));
}
