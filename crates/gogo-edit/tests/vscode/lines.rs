//! `moveLinesCommand.test.ts`, `copyLinesCommand.test.ts` and
//! `shiftCommand.test.ts`: whole lines up, down, in and out.

use crate::editor::{Place, at, check_in, sel};
use gogo_edit::EditCommand::{self, *};
use gogo_edit::Language;

#[track_caller]
fn check(command: EditCommand, before: &[&str], from: &[Place], after: &[&str], to: &[Place]) {
    check_in(&Language::PLAIN, true, command, before, from, after, to);
}


#[test]
fn move_move_first_up_last_down_disabled() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)], &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)]);
    check(MoveLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 1, 5, 1)], &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 1, 5, 1)]);
}

#[test]
fn move_move_first_line_down() {
    check(MoveLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 4, 1, 1)], &["second line", "first", "third line", "fourth line", "fifth"], &[sel(2, 4, 2, 1)]);
}

#[test]
fn move_move_2nd_line_up() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 1, 2, 1)], &["second line", "first", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)]);
}

#[test]
fn move_issue_1322a_move_2nd_line_up() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 12, 2, 12)], &["second line", "first", "third line", "fourth line", "fifth"], &[sel(1, 12, 1, 12)]);
}

#[test]
fn move_issue_1322b_move_last_line_up() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 6, 5, 6)], &["first", "second line", "third line", "fifth", "fourth line"], &[sel(4, 6, 4, 6)]);
}

#[test]
fn move_issue_1322c_move_last_line_selected_up() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 6, 5, 1)], &["first", "second line", "third line", "fifth", "fourth line"], &[sel(4, 6, 4, 1)]);
}

#[test]
fn move_move_last_line_up() {
    check(MoveLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 1, 5, 1)], &["first", "second line", "third line", "fifth", "fourth line"], &[sel(4, 1, 4, 1)]);
}

#[test]
fn move_move_4th_line_down() {
    check(MoveLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(4, 1, 4, 1)], &["first", "second line", "third line", "fifth", "fourth line"], &[sel(5, 1, 5, 1)]);
}

#[test]
fn move_move_multiple_lines_down() {
    check(MoveLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(4, 4, 2, 2)], &["first", "fifth", "second line", "third line", "fourth line"], &[sel(5, 4, 3, 2)]);
}

#[test]
fn move_invisible_selection_is_ignored() {
    check(MoveLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 1)], &["second line", "first", "third line", "fourth line", "fifth"], &[sel(3, 1, 2, 1)]);
}

#[test]
fn copy_copy_first_line_down() {
    check(CopyLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 3, 1, 1)], &["first", "first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 3, 2, 1)]);
}

#[test]
fn copy_copy_first_line_up() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 3, 1, 1)], &["first", "first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 3, 1, 1)]);
}

#[test]
fn copy_copy_last_line_down() {
    check(CopyLinesDown, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 3, 5, 1)], &["first", "second line", "third line", "fourth line", "fifth", "fifth"], &[sel(6, 3, 6, 1)]);
}

#[test]
fn copy_copy_last_line_up() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 3, 5, 1)], &["first", "second line", "third line", "fourth line", "fifth", "fifth"], &[sel(5, 3, 5, 1)]);
}

#[test]
fn copy_issue_1322_copy_line_up() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(3, 11, 3, 11)], &["first", "second line", "third line", "third line", "fourth line", "fifth"], &[sel(3, 11, 3, 11)]);
}

#[test]
fn copy_issue_1322_copy_last_line_up() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 6, 5, 6)], &["first", "second line", "third line", "fourth line", "fifth", "fifth"], &[sel(5, 6, 5, 6)]);
}

#[test]
fn copy_copy_many_lines_up() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(4, 3, 2, 1)], &["first", "second line", "third line", "fourth line", "second line", "third line", "fourth line", "fifth"], &[sel(4, 3, 2, 1)]);
}

#[test]
fn copy_ignore_empty_selection() {
    check(CopyLinesUp, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 1)], &["first", "first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 1)]);
}

#[test]
fn issue_9503_shifting_without_any_selection() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 1, 1)], &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 2, 1, 2)]);
}

#[test]
fn shift_on_single_line_selection_1() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 3, 1, 1)], &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 4, 1, 1)]);
}

#[test]
fn shift_on_single_line_selection_2() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 1, 3)], &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 1, 4)]);
}

#[test]
fn simple_shift() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)], &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)]);
}

#[test]
fn shifting_on_two_separate_lines() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)], &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)]);
    check(IndentLines, &["\tMy First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 3, 1)], &["\tMy First Line", "\t\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 3, 1)]);
}

#[test]
fn shifting_on_two_lines() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 2, 2, 2)], &["\tMy First Line", "\t\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 3, 2, 2)]);
}

#[test]
fn shifting_on_two_lines_again() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 2, 1, 2)], &["\tMy First Line", "\t\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 2, 1, 3)]);
}

#[test]
fn shifting_at_end_of_file() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(4, 1, 5, 2)], &["My First Line", "\t\tMy Second Line", "    Third Line", "", "\t123"], &[sel(4, 1, 5, 3)]);
}

#[test]
fn issue_1120_tab_should_not_indent_empty_lines_in_a_multi_line_selection() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 5, 2)], &["\tMy First Line", "\t\t\tMy Second Line", "\t\tThird Line", "", "\t123"], &[sel(1, 1, 5, 3)]);
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(4, 1, 5, 1)], &["My First Line", "\t\tMy Second Line", "    Third Line", "\t", "123"], &[sel(4, 1, 5, 1)]);
}

#[test]
fn unshift_on_single_line_selection_1() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 3, 2, 1)], &["My First Line", "\t\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 3, 2, 1)]);
}

#[test]
fn unshift_on_single_line_selection_2() {
    check(IndentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 2, 3)], &["My First Line", "\t\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 2, 3)]);
}

#[test]
fn simple_unshift() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)], &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 2, 1)]);
}

#[test]
fn unshifting_on_two_lines_1() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 2, 2, 2)], &["My First Line", "\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 2, 2, 2)]);
}

#[test]
fn unshifting_on_two_lines_2() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 3, 2, 1)], &["My First Line", "\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 2, 2, 1)]);
}

#[test]
fn unshifting_at_the_end_of_the_file() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(4, 1, 5, 2)], &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(4, 1, 5, 2)]);
}

#[test]
fn unshift_many_times_shift() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(1, 1, 5, 4)], &["My First Line", "\tMy Second Line", "Third Line", "", "123"], &[sel(1, 1, 5, 4)]);
    check(OutdentLines, &["My First Line", "\tMy Second Line", "Third Line", "", "123"], &[sel(1, 1, 5, 4)], &["My First Line", "My Second Line", "Third Line", "", "123"], &[sel(1, 1, 5, 4)]);
    check(IndentLines, &["My First Line", "My Second Line", "Third Line", "", "123"], &[sel(1, 1, 5, 4)], &["\tMy First Line", "\tMy Second Line", "\tThird Line", "", "\t123"], &[sel(1, 1, 5, 5)]);
}

#[test]
fn issue_9119_unshift_from_first_column_doesnt_work() {
    check(OutdentLines, &["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 2, 1)], &["My First Line", "\tMy Second Line", "    Third Line", "", "123"], &[sel(2, 1, 2, 1)]);
}
#[test]
fn move_line_should_still_work_as_before_if_there_is_no_indentation_rules() {
    check(MoveLinesUp, &["if (true) {", "    var task = new Task(() => {", "        var work = 1234;", "    });", "}"], &[at(3, 1)], &["if (true) {", "        var work = 1234;", "    var task = new Task(() => {", "    });", "}"], &[at(2, 1)]);
}

/// `issue #117255` without its indentation.
#[test]
fn moving_lines_preserves_a_selection_ending_at_the_next_line() {
    let (first, then) = (["foo;", "", "foo: {", "}"], ["foo: {", "foo;", "", "}"]);
    for (from, to) in [(sel(1, 1, 3, 1), sel(2, 1, 4, 1)), (sel(3, 1, 1, 1), sel(4, 1, 2, 1))] {
        check(MoveLinesDown, &first, &[from], &then, &[to]);
        check(MoveLinesUp, &then, &[to], &first, &[from]);
    }
}

/// `issue #1620` with gogo's stops: a line goes to the next whole level.
#[test]
fn lines_of_every_depth_go_to_the_next_level() {
    let before = ["   Written | Numeric", "       one | 1", "     three | 3", "    eleven | 11", ""];
    let after = ["    Written | Numeric", "        one | 1", "        three | 3", "        eleven | 11", ""];
    check_in(&Language::PLAIN, false, IndentLines, &before, &[sel(1, 1, 5, 1)], &after, &[sel(1, 1, 5, 1)]);
}


#[test]
fn delete_empty_selection_in_middle_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 3, 2, 3)], &["first", "third line", "fourth line", "fifth"], &[sel(2, 3, 2, 3)]);
}

#[test]
fn delete_empty_selection_at_top_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)], &["second line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn delete_empty_selection_at_end_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 2, 5, 2)], &["first", "second line", "third line", "fourth line"], &[sel(4, 2, 4, 2)]);
}

#[test]
fn delete_with_selection_in_middle_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(3, 3, 2, 2)], &["first", "fourth line", "fifth"], &[sel(2, 2, 2, 2)]);
}

#[test]
fn delete_with_selection_at_top_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(1, 4, 1, 5)], &["second line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn delete_with_selection_at_end_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(5, 1, 5, 2)], &["first", "second line", "third line", "fourth line"], &[sel(4, 2, 4, 2)]);
}

#[test]
fn delete_with_full_line_selection_in_middle_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(4, 1, 2, 1)], &["first", "fourth line", "fifth"], &[sel(2, 1, 2, 1)]);
}

#[test]
fn delete_with_full_line_selection_at_top_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 5)], &["second line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn delete_with_full_line_selection_at_end_of_lines() {
    check(DeleteLines, &["first", "second line", "third line", "fourth line", "fifth"], &[sel(4, 1, 5, 2)], &["first", "second line", "third line"], &[sel(3, 2, 3, 2)]);
}
