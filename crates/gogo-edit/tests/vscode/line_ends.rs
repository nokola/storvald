//! `linesOperations.test.ts`: deleting to a line's end, lines put over and
//! under.

use crate::editor::*;
use gogo_edit::EditCommand::*;
use gogo_edit::Move::*;

#[test]
fn should_delete_to_the_left_of_the_cursor() {
    let mut e = Editor::new(&["one", "two", "three"].join("\n"));
    e.select(&[sel(1, 2, 1, 2)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "ne");
    e.select(&[sel(2, 2, 2, 2), sel(3, 2, 3, 2)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(2), "wo");
    assert_eq!(e.line(3), "hree");
}

#[test]
fn should_jump_to_the_previous_line_when_on_first_column() {
    let mut e = Editor::new(&["one", "two", "three"].join("\n"));
    e.select(&[sel(2, 1, 2, 1)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "onetwo");
    e.select(&[sel(1, 1, 1, 1), sel(2, 1, 2, 1)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "onetwothree");
    assert_eq!(e.line_count(), 1);
    e.select(&[sel(1, 1, 1, 1)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "onetwothree");
}

#[test]
fn should_work_in_multi_cursor_mode() {
    let mut e = Editor::new(&["hello", "world", "hello world", "hello", "bonjour", "hola", "world", "hello world"].join("\n"));
    e.select(&[sel(1, 2, 1, 2), sel(1, 4, 1, 4)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "lo");
    e.select(&[sel(2, 2, 2, 2), sel(2, 4, 2, 5)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(2), "d");
    e.select(&[sel(3, 2, 3, 5), sel(3, 7, 3, 7)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(3), "world");
    e.select(&[sel(4, 3, 4, 3), sel(4, 5, 5, 4)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(4), "jour");
    e.select(&[sel(5, 3, 6, 3), sel(6, 5, 7, 5), sel(7, 7, 7, 7)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(5), "world");
}

#[test]
fn issue_36234_should_push_undo_stop() {
    let mut e = Editor::new(&["one", "two", "three"].join("\n"));
    e.select(&[sel(1, 1, 1, 1)]);
    e.type_text("Typing some text here on line ");
    assert_eq!(e.line(1), "Typing some text here on line one");
    e.assert_carets(&[sel(1, 31, 1, 31)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "one");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.run(Undo);
    assert_eq!(e.line(1), "Typing some text here on line one");
    e.assert_carets(&[sel(1, 31, 1, 31)]);
}

#[test]
fn should_be_noop_on_empty() {
    let mut e = Editor::new("");
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.select(&[sel(1, 1, 1, 1)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.select(&[sel(1, 1, 1, 1), sel(1, 1, 1, 1), sel(1, 1, 1, 1)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
}

#[test]
fn should_delete_selected_range() {
    let mut e = Editor::new(&["hello", "world"].join("\n"));
    e.select(&[sel(1, 2, 1, 5)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "ho\nworld");
    e.assert_carets(&[sel(1, 2, 1, 2)]);
    e.select(&[sel(1, 1, 2, 4)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "ld");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.select(&[sel(1, 1, 1, 3)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
}

#[test]
fn should_delete_to_the_right_of_the_cursor() {
    let mut e = Editor::new(&["hello", "world"].join("\n"));
    e.select(&[sel(1, 3, 1, 3)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "he\nworld");
    e.assert_carets(&[sel(1, 3, 1, 3)]);
    e.select(&[sel(2, 1, 2, 1)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "he\n");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
}

#[test]
fn should_join_two_lines_if_at_the_end_of_the_line() {
    let mut e = Editor::new(&["hello", "world"].join("\n"));
    e.select(&[sel(1, 6, 1, 6)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "helloworld");
    e.assert_carets(&[sel(1, 6, 1, 6)]);
    e.select(&[sel(1, 6, 1, 6)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "hello");
    e.assert_carets(&[sel(1, 6, 1, 6)]);
    e.select(&[sel(1, 6, 1, 6)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "hello");
    e.assert_carets(&[sel(1, 6, 1, 6)]);
}

#[test]
fn should_work_with_multiple_cursors() {
    let mut e = Editor::new(&["hello", "there", "world"].join("\n"));
    e.select(&[sel(1, 3, 1, 3), sel(1, 6, 1, 6), sel(3, 4, 3, 4)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "hethere\nwor");
    e.assert_carets(&[sel(1, 3, 1, 3), sel(2, 4, 2, 4)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "he\nwor");
    e.assert_carets(&[sel(1, 3, 1, 3), sel(2, 4, 2, 4)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "hewor");
    e.assert_carets(&[sel(1, 3, 1, 3), sel(1, 6, 1, 6)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "he");
    e.assert_carets(&[sel(1, 3, 1, 3)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "he");
    e.assert_carets(&[sel(1, 3, 1, 3)]);
}

#[test]
fn should_work_with_undo_redo() {
    let mut e = Editor::new(&["hello", "there", "world"].join("\n"));
    e.select(&[sel(1, 3, 1, 3), sel(1, 6, 1, 6), sel(3, 4, 3, 4)]);
    e.run(Delete(RowEnd));
    assert_eq!(e.text(), "hethere\nwor");
    e.assert_carets(&[sel(1, 3, 1, 3), sel(2, 4, 2, 4)]);
    e.run(Undo);
    e.assert_carets(&[sel(1, 3, 1, 3), sel(1, 6, 1, 6), sel(3, 4, 3, 4)]);
    e.run(Redo);
    e.assert_carets(&[sel(1, 3, 1, 3), sel(2, 4, 2, 4)]);
}

#[test]
fn issue_18276_editor_indentation_broken_when_selection_is_empty() {
    let mut e = Editor::new("function baz() {").indent(4, true);
    e.select(&[at(1, 2)]);
    e.run(IndentLines);
    assert_eq!(e.line(1), "\tfunction baz() {");
    e.assert_carets(&[sel(1, 3, 1, 3)]);
    e.run(Tab);
    assert_eq!(e.line(1), "\tf\tunction baz() {");
}

#[test]
fn issue_80736_indenting_while_the_cursor_is_at_the_start_of_a_line_of_text_causes_the_added() {
    let mut e = Editor::new("Some text").indent(4, true);
    e.select(&[at(1, 1)]);
    e.run(IndentLines);
    assert_eq!(e.line(1), "\tSome text");
    e.assert_carets(&[sel(1, 2, 1, 2)]);
}

#[test]
fn issue_62112_delete_line_does_not_work_properly_when_multiple_cursors_are_on_line() {
    let mut e = Editor::new(&["a", "foo boo", "too", "c"].join("\n"));
    e.select(&[sel(2, 4, 2, 4), sel(2, 8, 2, 8), sel(3, 4, 3, 4)]);
    e.run(DeleteLines);
    assert_eq!(e.text(), ["a", "c"].join("\n"));
}

#[test]
fn should_keep_deleting_lines_in_multi_cursor_mode() {
    let mut e = Editor::new(&["hi my name is Carlos Matos", "BCC", "waso waso waso", "my wife doesnt believe in me", "nonononono", "bitconneeeect"].join("\n"));
    e.select(&[sel(3, 5, 3, 5), sel(2, 4, 2, 4), sel(5, 11, 5, 11)]);
    e.run(Delete(RowStart));
    assert_eq!((e.line(2), e.line(3), e.line(5)), ("", " waso waso", ""));
    e.assert_carets(&[at(3, 1), at(2, 1), at(5, 1)]);
    e.run(Delete(RowStart));
    assert_eq!(e.line(1), "hi my name is Carlos Matos waso waso");
    e.assert_carets(&[at(1, 27), at(2, 29)]);
}

#[test]
fn insert_line_before_and_after() {
    const TEXT: &str = "First line\nSecond line\nThird line";
    for (command, line, expected, caret) in [
        (NewLineOver, 1, "\nFirst line\nSecond line\nThird line", 1),
        (NewLineOver, 2, "First line\n\nSecond line\nThird line", 2),
        (NewLineOver, 3, "First line\nSecond line\n\nThird line", 3),
        (NewLineUnder, 1, "First line\n\nSecond line\nThird line", 2),
        (NewLineUnder, 2, "First line\nSecond line\n\nThird line", 3),
        (NewLineUnder, 3, "First line\nSecond line\nThird line\n", 4),
    ] {
        let mut e = Editor::new(TEXT);
        e.move_to(line, 3);
        e.run(command);
        assert_eq!(e.text(), expected);
        e.assert_carets(&[at(caret, 1)]);
    }
}

#[test]
fn indenting_on_empty_line_should_move_cursor() {
    let mut e = Editor::new("");
    e.run(IndentLines);
    assert_eq!(e.text(), "    ");
    e.assert_carets(&[at(1, 5)]);
}
