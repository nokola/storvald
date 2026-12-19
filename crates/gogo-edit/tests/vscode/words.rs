//! `wordOperations.test.ts`: carets that go by words, and words deleted.

use crate::editor::*;
use gogo_edit::EditCommand::{self, *};
use gogo_edit::Move::*;

/// `command`, done again and again, stops at each `|` of `expected` and
/// nowhere else. A move to the left, and a deletion, start at the end.
#[track_caller]
fn assert_stops(command: EditCommand, expected: &str) {
    let text: String = expected.replace('|', "");
    let mut e = Editor::new(&text);
    let is_left: bool = matches!(command, Move(WordLeft) | Delete(WordLeft));
    e.run(Move(if is_left { TextEnd } else { TextStart }));
    let mut stops: Vec<usize> = Vec::new();
    loop {
        let before: (String, usize) = (e.text().to_string(), e.edit.main_caret().head().0);
        e.run(command);
        let after: (&str, usize) = (e.text(), e.edit.main_caret().head().0);
        if after == (before.0.as_str(), before.1) {
            break;
        }
        // Where the caret is in the whole text.
        stops.push(match command {
            Delete(WordRight) => text.len() - after.0.len(),
            _ => after.1,
        });
    }
    stops.sort();
    let mut actual: String = text.clone();
    for stop in stops.iter().rev() {
        actual.insert(*stop, '|');
    }
    assert_eq!(actual, expected);
}

#[test]
fn cursorwordleft_simple() {
    assert_stops(Move(WordLeft), &["|    \t|My |First |Line\t ", "|\t|My |Second |Line", "|    |Third |Line🐶", "|", "|1"].join("\n"));
}

#[test]
fn cursorwordleft_with_selection() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(5, 2)]);
    e.run(Select(WordLeft));
    e.assert_carets(&[sel(5, 2, 5, 1)]);
}

#[test]
fn cursorwordleft_issue_832() {
    assert_stops(Move(WordLeft), "|   |/* |Just |some   |more   |text |a|+= |3 |+|5-|3 |+ |7 |*/  ");
}

#[test]
fn cursorwordleft_issue_48046_word_selection_doesnt_work_as_usual() {
    assert_stops(Move(WordLeft), "|deep.|object.|property");
}

#[test]
fn cursorwordleft_issue_169904_cursors_out_of_sync() {
    let mut e = Editor::new(&[".grid1 {", "  display: grid;", "  grid-template-columns:", "    [full-start] minmax(1em, 1fr)", "    [main-start] minmax(0, 40em) [main-end]", "    minmax(1em, 1fr) [full-end];", "}", ".grid2 {", "  display: grid;", "  grid-template-columns:", "    [full-start] minmax(1em, 1fr)", "    [main-start] minmax(0, 40em) [main-end] minmax(1em, 1fr) [full-end];", "}"].join("\n"));
    e.select(&[sel(5, 44, 5, 44), sel(6, 32, 6, 32), sel(12, 44, 12, 44), sel(12, 72, 12, 72)]);
    e.run(Move(WordLeft));
    e.assert_carets(&[sel(5, 43, 5, 43), sel(6, 31, 6, 31), sel(12, 43, 12, 43), sel(12, 71, 12, 71)]);
}

#[test]
fn cursorwordright_simple() {
    assert_stops(Move(WordRight), &["    \tMy| First| Line|\t |", "\tMy| Second| Line|", "    Third| Line🐶|", "|", "1|"].join("\n"));
}

#[test]
fn cursorwordright_selection() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(1, 1)]);
    e.run(Select(WordRight));
    e.assert_carets(&[sel(1, 1, 1, 8)]);
}

#[test]
fn cursorwordright_issue_832() {
    assert_stops(Move(WordRight), "   /*| Just| some|   more|   text| a|+=| 3| +5|-3| +| 7| */|  |");
}

#[test]
fn cursorwordright_issue_41199() {
    assert_stops(Move(WordRight), "console|.log|(err|)|");
}

#[test]
fn movewordendright() {
    assert_stops(Move(WordRight), "   /*| Just| some|   more|   text| a|+=| 3| +5|-3| +| 7| */|  |");
}

#[test]
fn deletewordleft_for_non_empty_selection() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[sel(3, 7, 3, 9)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(3), "    Thd Line🐶");
    e.assert_carets(&[at(3, 7)]);
}

#[test]
fn deletewordleft_for_cursor_at_beginning_of_document() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(1, 1)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(1), "    \tMy First Line\t ");
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn deletewordleft_for_cursor_at_end_of_whitespace() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(3, 11)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(3), "    Line🐶");
    e.assert_carets(&[at(3, 5)]);
}

#[test]
fn deletewordleft_for_cursor_just_behind_a_word() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(2, 11)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(2), "\tMy  Line");
    e.assert_carets(&[at(2, 5)]);
}

#[test]
fn deletewordleft_for_cursor_inside_of_a_word() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(1, 12)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(1), "    \tMy st Line\t ");
    e.assert_carets(&[at(1, 9)]);
}

#[test]
fn deletewordright_for_non_empty_selection() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[sel(3, 7, 3, 9)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(3), "    Thd Line🐶");
    e.assert_carets(&[at(3, 7)]);
}

#[test]
fn deletewordright_for_cursor_at_end_of_document() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(5, 3)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(5), "1");
    e.assert_carets(&[at(5, 2)]);
}

#[test]
fn deletewordright_for_cursor_at_beggining_of_whitespace() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(3, 1)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(3), "Third Line🐶");
    e.assert_carets(&[at(3, 1)]);
}

#[test]
fn deletewordright_for_cursor_just_before_a_word() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(2, 5)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(2), "\tMy  Line");
    e.assert_carets(&[at(2, 5)]);
}

#[test]
fn deletewordright_for_cursor_inside_of_a_word() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line🐶", "", "1"].join("\n"));
    e.select(&[at(1, 11)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(1), "    \tMy Fi Line\t ");
    e.assert_carets(&[at(1, 11)]);
}

#[test]
fn deletewordleft_issue_832() {
    assert_stops(Delete(WordLeft), "|   |/* |Just |some |text |a|+= |3 |+|5 |*/|  ");
}

#[test]
fn deletewordright_issue_832() {
    assert_stops(Delete(WordRight), "   |/*| |Just| |some| |text| |a|+=| |3| |+|5|-|3| |*/|  |");
}

#[test]
fn deletewordright_issue_3882() {
    let mut e = Editor::new(&["public void Add( int x,", "                 int y )"].join("\n"));
    e.select(&[at(1, 24)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(1), "public void Add( int x,int y )", "001");
}

#[test]
fn deletewordright_issue_3882_1_ctrl_delete_removing_entire_line_when_used_at_the_end_of_line() {
    let mut e = Editor::new(&["A line with text.", "   And another one"].join("\n"));
    e.select(&[at(1, 18)]);
    e.run(Delete(WordRight));
    assert_eq!(e.line(1), "A line with text.And another one", "001");
}

#[test]
fn deletewordleft_issue_3882_2_ctrl_delete_removing_entire_line_when_used_at_the_end_of_line() {
    let mut e = Editor::new(&["A line with text.", "   And another one"].join("\n"));
    e.select(&[at(2, 1)]);
    e.run(Delete(WordLeft));
    assert_eq!(e.line(1), "A line with text.   And another one", "001");
}

#[test]
fn deletewordleft_issue_91855_matching_quote_doesnt_get_deleted_when_hitting_ctrl_backspace() {
    let mut e = Editor::new("a ").language(&AUTO_CLOSING);
    e.move_to(1, 3);
    e.type_text("\"");
    assert_eq!(e.text(), "a \"\"");
    e.run(Delete(WordLeft));
    assert_eq!(e.text(), "a ");
}
