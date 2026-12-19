//! `lineCommentCommand.test.ts`: lines that become comments and back.

use crate::editor::{Place, at, check_in, sel};
use gogo_edit::EditCommand::{self, *};
use gogo_edit::Language;

/// The language of most cases: `!@#` starts a comment.
static BY_LINE: Language = Language { name: "commentMode", line_comments: &["!@#"], block_comment: Some(("<!@#", "#@!>")), ..Language::PLAIN };
static BRACKETS: Language = Language { name: "commentMode", block_comment: Some(("(", ")")), ..Language::PLAIN };
static BLOCK: Language = Language { name: "commentMode", block_comment: Some(("<!@#", "#@!>")), ..Language::PLAIN };
static REM: Language = Language { name: "commentMode", line_comments: &["rem"], ..Language::PLAIN };

#[track_caller]
fn check(command: EditCommand, before: &[&str], from: &[Place], after: &[&str], to: &[Place]) {
    check_in(&BY_LINE, false, command, before, from, after, to);
}

#[test]
fn case_insensitive() {
    check_in(&REM, false, ToggleComment, &["REM some text"], &[at(1, 1)], &["some text"], &[at(1, 1)]);
}

#[test]
fn issue_2837_add_line_comment_fault_when_blank_lines_involved() {
    let before = ["    if displayName == \"\":", "        displayName = groupName", "    mailAddress = getAttr(attributes, \"mail\")", "", "    print \"||Group name|%s|\" % displayName"];
    let after = ["    !@# if displayName == \"\":", "    !@#     displayName = groupName", "    !@# mailAddress = getAttr(attributes, \"mail\")", "", "    !@# print \"||Group name|%s|\" % displayName"];
    check(ToggleComment, &before, &[sel(1, 1, 5, 43)], &after, &[sel(1, 1, 5, 47)]);
}

#[test]
fn issue_47004_toggle_comments_shouldnt_move_cursor() {
    check(ToggleComment, &["    A line", "    Another line"], &[sel(2, 7, 1, 1)], &["    !@# A line", "    !@# Another line"], &[sel(2, 11, 1, 1)]);
}


#[test]
fn comment_single_line() {
    check(ToggleComment, &["some text", "\tsome more text"], &[sel(1, 1, 1, 1)], &["!@# some text", "\tsome more text"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn detects_indentation() {
    check(ToggleComment, &["\tsome text", "\tsome more text"], &[sel(2, 2, 1, 1)], &["\t!@# some text", "\t!@# some more text"], &[sel(2, 2, 1, 1)]);
}

#[test]
fn detects_mixed_indentation() {
    check(ToggleComment, &["\tsome text", "    some more text"], &[sel(2, 2, 1, 1)], &["\t!@# some text", "    !@# some more text"], &[sel(2, 2, 1, 1)]);
}

#[test]
fn ignores_whitespace_lines() {
    check(ToggleComment, &["\tsome text", "\t   ", "", "\tsome more text"], &[sel(4, 2, 1, 1)], &["\t!@# some text", "\t   ", "", "\t!@# some more text"], &[sel(4, 2, 1, 1)]);
}

#[test]
fn removes_its_own() {
    check(ToggleComment, &["\t!@# some text", "\t   ", "\t\t!@# some more text"], &[sel(3, 2, 1, 1)], &["\tsome text", "\t   ", "\t\tsome more text"], &[sel(3, 2, 1, 1)]);
}

#[test]
fn works_in_only_whitespace() {
    check(ToggleComment, &["\t    ", "\t", "\t\tsome more text"], &[sel(3, 1, 1, 1)], &["\t!@#     ", "\t!@# ", "\t\tsome more text"], &[sel(3, 1, 1, 1)]);
}

#[test]
fn issue_9697_whitespace_before_comment_token() {
    check(ToggleComment, &["\t !@#first", "\tsecond line"], &[sel(1, 1, 1, 1)], &["\t first", "\tsecond line"], &[sel(1, 1, 1, 1)]);
}

#[test]
fn issue_10162_line_comment_before_caret() {
    check(ToggleComment, &["first!@#", "\tsecond line"], &[sel(1, 1, 1, 1)], &["!@# first!@#", "\tsecond line"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn comment_single_line_leading_whitespace() {
    check(ToggleComment, &["first!@#", "\tsecond line"], &[sel(2, 3, 2, 1)], &["first!@#", "\t!@# second line"], &[sel(2, 7, 2, 1)]);
}

#[test]
fn ignores_invisible_selection() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 1)], &["!@# first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 1, 1, 5)]);
}

#[test]
fn multiple_lines() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 4, 1, 1)], &["!@# first", "!@# \tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 8, 1, 5)]);
}

#[test]
fn multiple_modes_on_multiple_lines() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(4, 4, 3, 1)], &["first", "\tsecond line", "!@# third line", "!@# fourth line", "fifth"], &[sel(4, 8, 3, 5)]);
}

#[test]
fn toggle_single_line() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)], &["!@# first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)]);
    check(ToggleComment, &["!@# first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 4, 1, 4)], &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)]);
}

#[test]
fn toggle_multiple_lines() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 4, 1, 1)], &["!@# first", "!@# \tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 8, 1, 5)]);
    check(ToggleComment, &["!@# first", "!@# \tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 7, 1, 4)], &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 3, 1, 1)]);
}

#[test]
fn issue_5964_ctrl_to_create_comment_when_cursor_is_at_the_beginning_of_the_line_puts_the_cur() {
    check(ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)], &["!@# first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_35673_comment_hotkeys_throws_the_cursor_before_the_comment() {
    check(ToggleComment, &["first", "", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 1, 2, 1)], &["first", "!@# ", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 5, 2, 5)]);
    check(ToggleComment, &["first", "\t", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 2, 2, 2)], &["first", "\t!@# ", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(2, 6, 2, 6)]);
}
/// A language whose comments have a start and an end, and no mark for a line.
mod as_block {
    use super::*;


    #[test]
    fn fall_back_to_block_comment_command() {
        check_in(&BRACKETS, false, ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)], &["( first )", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 3, 1, 3)]);
    }

    #[test]
    fn fall_back_to_block_comment_command_toggle() {
        check_in(&BRACKETS, false, ToggleComment, &["(first)", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 7, 1, 2)], &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 6, 1, 1)]);
    }

    #[test]
    fn issue_9513_expand_single_line_to_uncomment_auto_block() {
        check_in(&BRACKETS, false, ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 1, 1, 1)], &["( first )", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(1, 3, 1, 3)]);
    }

    #[test]
    fn issue_9691_always_expand_selection_to_line_boundaries() {
        check_in(&BRACKETS, false, ToggleComment, &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(3, 2, 1, 3)], &["( first", "\tsecond line", "third line )", "fourth line", "fifth"], &[sel(3, 2, 1, 5)]);
        check_in(&BRACKETS, false, ToggleComment, &["(first", "\tsecond line", "third line)", "fourth line", "fifth"], &[sel(3, 11, 1, 2)], &["first", "\tsecond line", "third line", "fourth line", "fifth"], &[sel(3, 11, 1, 1)]);
    }

    #[test]
    fn no_selection_uses_indentation() {
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(1, 1, 1, 1)], &["\t\t<!@# first\t     #@!>", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(1, 1, 1, 1)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\t<!@#first\t    #@!>", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(1, 1, 1, 1)], &["\t\tfirst\t   ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(1, 1, 1, 1)]);
    }

    #[test]
    fn can_remove() {
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 1, 5, 1)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 1, 5, 1)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 3, 5, 3)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 3, 5, 3)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 4, 5, 4)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 3, 5, 3)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 16, 5, 3)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 8, 5, 3)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 12, 5, 7)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 8, 5, 3)]);
        check_in(&BLOCK, false, ToggleComment, &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[sel(5, 18, 5, 18)], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"], &[sel(5, 10, 5, 10)]);
    }

    #[test]
    fn issue_993_remove_comment_does_not_work_consistently_in_html() {
        check_in(&BLOCK, false, ToggleComment, &["     asd qwe", "     asd qwe", ""], &[sel(1, 1, 3, 1)], &["     <!@# asd qwe", "     asd qwe #@!>", ""], &[sel(1, 1, 3, 1)]);
        check_in(&BLOCK, false, ToggleComment, &["     <!@#asd qwe", "     asd qwe#@!>", ""], &[sel(1, 1, 3, 1)], &["     asd qwe", "     asd qwe", ""], &[sel(1, 1, 3, 1)]);
    }
}
