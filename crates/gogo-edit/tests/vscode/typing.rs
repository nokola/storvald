//! `cursor.test.ts`, its second part: letters typed, deleted, pasted, undone.

use crate::editor::*;
use gogo_edit::EditCommand::*;
use gogo_edit::Move::*;

#[test]
fn issue_microsoft_monaco_editor_443_indentation_of_a_single_row_deletes_selected_text_in_som() {
    let mut e = Editor::new(&["Hello world!", "another line"].join("\n")).indent(4, true);
    e.select(&[sel(1, 1, 1, 13)]);
    e.run(Tab);
    e.assert_carets(&[sel(1, 1, 1, 14)]);
}

#[test]
fn issue_46208_allow_empty_selections_in_the_undo_redo_stack() {
    let mut e = Editor::new("");
    e.type_text("Hello");
    e.type_text(" ");
    e.type_text("world");
    e.type_text(" ");
    assert_eq!(e.line(1), "Hello world ");
    e.assert_carets(&[at(1, 13)]);
    e.run(Move(Left));
    e.run(Move(Right));
    e.edit(&[(sel(1, 12, 1, 13), "")]);
    assert_eq!(e.line(1), "Hello world");
    e.assert_carets(&[at(1, 12)]);
    e.run(Undo);
    assert_eq!(e.line(1), "Hello world ");
    e.assert_carets(&[sel(1, 13, 1, 13)]);
    e.run(Undo);
    assert_eq!(e.line(1), "Hello world");
    e.assert_carets(&[at(1, 12)]);
    e.run(Undo);
    assert_eq!(e.line(1), "Hello");
    e.assert_carets(&[at(1, 6)]);
    e.run(Undo);
    assert_eq!(e.line(1), "");
    e.assert_carets(&[at(1, 1)]);
    e.run(Redo);
    assert_eq!(e.line(1), "Hello");
    e.assert_carets(&[at(1, 6)]);
    e.run(Redo);
    assert_eq!(e.line(1), "Hello world");
    e.assert_carets(&[at(1, 12)]);
    e.run(Redo);
    assert_eq!(e.line(1), "Hello world ");
    e.assert_carets(&[at(1, 13)]);
    e.run(Redo);
    assert_eq!(e.line(1), "Hello world");
    e.assert_carets(&[at(1, 12)]);
    e.run(Redo);
    assert_eq!(e.line(1), "Hello world");
    e.assert_carets(&[at(1, 12)]);
}

#[test]
fn issue_18293_regression_editor_cant_outdent_whitespace_line() {
    let mut e = Editor::new("      ");
    e.move_to(1, 7);
    e.assert_carets(&[sel(1, 7, 1, 7)]);
    e.run(OutdentLines);
    assert_eq!(e.line(1), "    ");
    e.assert_carets(&[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_16657_editor_tab_on_empty_line_of_zero_indentation_moves_cursor_to_position_1_1() {
    let mut e = Editor::new(&["function baz() {", "\tfunction hello() { // something here", "\t", "", "\t}", "}", ""].join("\n")).indent(4, true);
    e.move_to(7, 1);
    e.assert_carets(&[sel(7, 1, 7, 1)]);
    e.run(Tab);
    assert_eq!(e.line(7), "\t");
    e.assert_carets(&[sel(7, 2, 7, 2)]);
}

#[test]
fn issue_16740_editor_cut_line_doesnt_quite_cut_the_last_line() {
    {
        let mut e = Editor::new(&["asdasd", "qwerty"].join("\n"));
        e.move_to(2, 1);
        e.assert_carets(&[sel(2, 1, 2, 1)]);
        e.cut();
        assert_eq!(e.line_count(), 1);
        assert_eq!(e.line(1), "asdasd");
    }
    {
        let mut e = Editor::new(&["asdasd", ""].join("\n"));
        e.move_to(2, 1);
        e.assert_carets(&[sel(2, 1, 2, 1)]);
        e.cut();
        assert_eq!(e.line_count(), 1);
        assert_eq!(e.line(1), "asdasd");
        e.cut();
        assert_eq!(e.line_count(), 1);
        assert_eq!(e.line(1), "");
    }
}

#[test]
fn issue_128602_when_cutting_multiple_lines_ctrl_x_the_last_line_will_not_be_erased() {
    let mut e = Editor::new(&["a1", "a2", "a3"].join("\n"));
    e.select(&[sel(1, 1, 1, 1), sel(2, 1, 2, 1), sel(3, 1, 3, 1)]);
    e.cut();
    assert_eq!(e.line_count(), 1);
    assert_eq!(e.line(1), "");
}

#[test]
fn issue_11476_double_bracket_surrounding_undo_is_broken() {
    let mut e = Editor::new("hello").language(&SURROUNDING);
    e.move_to(1, 3);
    e.select_to(1, 5);
    e.assert_carets(&[sel(1, 3, 1, 5)]);
    e.type_text("(");
    e.assert_carets(&[sel(1, 4, 1, 6)]);
    e.type_text("(");
    e.assert_carets(&[sel(1, 5, 1, 7)]);
}

#[test]
fn issue_206774_surroundselectioncommand_with_empty_charafterselection_should_not_throw() {
    let mut e = Editor::new("hello world").language(&EMPTY_CLOSING_SURROUND);
    e.move_to(1, 1);
    e.select_to(1, 6);
    e.assert_carets(&[sel(1, 1, 1, 6)]);
    e.type_text("<");
    assert_eq!(e.text(), "<hello world");
}

#[test]
fn issue_1140_backspace_stops_prematurely() {
    let mut e = Editor::new(&["function baz() {", "  return 1;", "};"].join("\n"));
    e.move_to(3, 2);
    e.select_to(1, 14);
    e.assert_carets(&[sel(3, 2, 1, 14)]);
    e.run(Delete(Left));
    e.assert_carets(&[sel(1, 14, 1, 14)]);
    assert_eq!(e.line_count(), 1);
    assert_eq!(e.line(1), "function baz(;");
}

#[test]
fn issue_10212_pasting_entire_line_does_not_replace_selection() {
    let mut e = Editor::new(&["line1", "line2"].join("\n"));
    e.move_to(2, 1);
    e.select_to(2, 6);
    e.paste("line1\n", true, &[]);
    assert_eq!(e.line(1), "line1");
    assert_eq!(e.line(2), "line1");
    assert_eq!(e.line(3), "");
}

#[test]
fn issue_74722_pasting_whole_line_does_not_replace_selection() {
    let mut e = Editor::new(&["line1", "line sel 2", "line3"].join("\n"));
    e.select(&[sel(2, 6, 2, 9)]);
    e.paste("line1\n", true, &[]);
    assert_eq!(e.line(1), "line1");
    assert_eq!(e.line(2), "line line1");
    assert_eq!(e.line(3), " 2");
    assert_eq!(e.line(4), "line3");
}

#[test]
fn issue_4996_multiple_cursor_paste_pastes_contents_of_all_cursors() {
    let mut e = Editor::new(&["line1", "line2", "line3"].join("\n"));
    e.select(&[sel(1, 1, 1, 1), sel(2, 1, 2, 1)]);
    e.paste("a\nb\nc\nd", false, &["a\nb", "c\nd"]);
    assert_eq!(e.text(), ["a", "bline1", "c", "dline2", "line3"].join("\n"));
}

#[test]
fn issue_12950_cannot_double_click_to_insert_emoji_using_osx_emoji_panel() {
    let mut e = Editor::new(&["some lines", "and more lines", "just some text"].join("\n"));
    e.move_to(3, 1);
    e.type_text("😍");
    assert_eq!(e.text(), ["some lines", "and more lines", "😍just some text"].join("\n"));
}

#[test]
fn issue_3463_pressing_tab_adds_spaces_but_not_as_many_as_for_a_tab() {
    let mut e = Editor::new(&["function a() {", "\tvar a = {", "\t\tx: 3", "\t};", "}"].join("\n"));
    e.move_to(3, 2);
    e.run(Tab);
    assert_eq!(e.line(3), "\t    \tx: 3");
}

#[test]
fn issue_4312_trying_to_type_a_tab_character_over_a_sequence_of_spaces_results_in_unexpected() {
    let mut e = Editor::new(&["var foo = 123;       // this is a comment", "var bar = 4;       // another comment"].join("\n")).indent(4, true);
    e.move_to(1, 15);
    e.select_to(1, 22);
    e.run(Tab);
    assert_eq!(e.line(1), "var foo = 123;\t// this is a comment");
}

#[test]
fn issue_832_word_right() {
    let mut e = Editor::new("   /* Just some   more   text a+= 3 +5-3 + 7 */  ");
    e.move_to(1, 1);
    e.assert_word_right(1, "   ");
    e.assert_word_right(2, "   ");
    e.assert_word_right(3, "   ");
    e.assert_word_right(4, "   ");
    e.assert_word_right(5, "   /");
    e.assert_word_right(6, "   /*");
    e.assert_word_right(7, "   /* ");
    e.assert_word_right(8, "   /* Just");
    e.assert_word_right(9, "   /* Just");
    e.assert_word_right(10, "   /* Just");
    e.assert_word_right(11, "   /* Just");
    e.assert_word_right(12, "   /* Just ");
    e.assert_word_right(13, "   /* Just some");
    e.assert_word_right(14, "   /* Just some");
    e.assert_word_right(15, "   /* Just some");
    e.assert_word_right(16, "   /* Just some");
    e.assert_word_right(17, "   /* Just some ");
    e.assert_word_right(18, "   /* Just some  ");
    e.assert_word_right(19, "   /* Just some   ");
    e.assert_word_right(20, "   /* Just some   more");
    e.assert_word_right(21, "   /* Just some   more");
    e.assert_word_right(22, "   /* Just some   more");
    e.assert_word_right(23, "   /* Just some   more");
    e.assert_word_right(24, "   /* Just some   more ");
    e.assert_word_right(25, "   /* Just some   more  ");
    e.assert_word_right(26, "   /* Just some   more   ");
    e.assert_word_right(27, "   /* Just some   more   text");
    e.assert_word_right(28, "   /* Just some   more   text");
    e.assert_word_right(29, "   /* Just some   more   text");
    e.assert_word_right(30, "   /* Just some   more   text");
    e.assert_word_right(31, "   /* Just some   more   text ");
    e.assert_word_right(32, "   /* Just some   more   text a");
    e.assert_word_right(33, "   /* Just some   more   text a+");
    e.assert_word_right(34, "   /* Just some   more   text a+=");
    e.assert_word_right(35, "   /* Just some   more   text a+= ");
    e.assert_word_right(36, "   /* Just some   more   text a+= 3");
    e.assert_word_right(37, "   /* Just some   more   text a+= 3 ");
    e.assert_word_right(38, "   /* Just some   more   text a+= 3 +");
    e.assert_word_right(39, "   /* Just some   more   text a+= 3 +5");
    e.assert_word_right(40, "   /* Just some   more   text a+= 3 +5-");
    e.assert_word_right(41, "   /* Just some   more   text a+= 3 +5-3");
    e.assert_word_right(42, "   /* Just some   more   text a+= 3 +5-3 ");
    e.assert_word_right(43, "   /* Just some   more   text a+= 3 +5-3 +");
    e.assert_word_right(44, "   /* Just some   more   text a+= 3 +5-3 + ");
    e.assert_word_right(45, "   /* Just some   more   text a+= 3 +5-3 + 7");
    e.assert_word_right(46, "   /* Just some   more   text a+= 3 +5-3 + 7 ");
    e.assert_word_right(47, "   /* Just some   more   text a+= 3 +5-3 + 7 *");
    e.assert_word_right(48, "   /* Just some   more   text a+= 3 +5-3 + 7 */");
    e.assert_word_right(49, "   /* Just some   more   text a+= 3 +5-3 + 7 */ ");
    e.assert_word_right(50, "   /* Just some   more   text a+= 3 +5-3 + 7 */  ");
}

#[test]
fn issue_33788_wrong_cursor_position_when_double_click_to_select_a_word() {
    let mut e = Editor::new("Just some text");
    e.double_click(1, 8);
    e.assert_carets(&[sel(1, 6, 1, 10)]);
    e.double_drag(1, 8);
    e.assert_carets(&[sel(1, 6, 1, 10)]);
}

#[test]
fn issue_12887_double_click_highlighting_separating_white_space() {
    let mut e = Editor::new("abc def");
    e.double_click(1, 5);
    e.assert_carets(&[sel(1, 5, 1, 8)]);
}

#[test]
fn double_click_on_punctuation_should_select_the_character_not_adjacent_space() {
    let mut e = Editor::new("// a b c 1 2 3 ~ ! @ # $ % ^ & * ( ) _ + \\ /");
    e.double_click(1, 20);
    e.assert_carets(&[sel(1, 20, 1, 21)]);
    e.double_click(1, 22);
    e.assert_carets(&[sel(1, 22, 1, 23)]);
    e.double_click(1, 18);
    e.assert_carets(&[sel(1, 18, 1, 19)]);
    e.double_click(1, 1);
    e.assert_carets(&[sel(1, 1, 1, 3)]);
    e.double_click(1, 2);
    e.assert_carets(&[sel(1, 1, 1, 3)]);
    e.double_click(1, 42);
    e.assert_carets(&[sel(1, 42, 1, 43)]);
}

#[test]
fn issue_9675_undo_redo_adds_a_stop_in_between_chn_characters() {
    let mut e = Editor::new("");
    e.assert_carets(&[at(1, 1)]);
    e.start_compose();
    e.type_text("ｓ");
    e.compose("せ", 1);
    e.compose("せｎ", 1);
    e.compose("せん", 2);
    e.compose("せんｓ", 2);
    e.compose("せんせ", 3);
    e.compose("せんせ", 3);
    e.compose("せんせい", 3);
    e.compose("せんせい", 4);
    e.compose("せんせい", 4);
    e.compose("せんせい", 4);
    e.end_compose();
    assert_eq!(e.line(1), "せんせい");
    e.assert_carets(&[at(1, 5)]);
    e.run(Undo);
    assert_eq!(e.line(1), "");
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn issue_36740_wordwrap_creates_an_extra_step_character_at_the_wrapping_point() {
    let mut e = Editor::new("Lorem ipsum dolor sit amet consectetur adipiscing elit").folding(16);
    e.select(&[sel(1, 7, 1, 7)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 8, 1, 8)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 9, 1, 9)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 10, 1, 10)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 11, 1, 11)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 12, 1, 12)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 13, 1, 13)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 14, 1, 14)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 13, 1, 13)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 12, 1, 12)]);
}

#[test]
fn issue_110376_multiple_selections_with_wordwrap_behave_differently() {
    let mut e = Editor::new("just a sentence. just a sentence. just a sentence.").folding(25);
    e.select(&[sel(1, 1, 1, 16), sel(1, 18, 1, 33), sel(1, 35, 1, 50)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 1, 1, 1), sel(1, 18, 1, 18), sel(1, 35, 1, 35)]);
    e.select(&[sel(1, 1, 1, 16), sel(1, 18, 1, 33), sel(1, 35, 1, 50)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 16, 1, 16), sel(1, 33, 1, 33), sel(1, 50, 1, 50)]);
}

#[test]
fn issue_98320_multi_cursor_wrap_lines_and_cursorselectright_cursors_out_of_sync() {
    let mut e = Editor::new("lorem_ipsum-1993x11x13\ndolor_sit_amet-1998x04x27\nconsectetur-2007x10x08\nadipiscing-2012x07x27\nelit-2015x02x27").folding(16);
    e.select(&[sel(1, 13, 1, 13), sel(2, 16, 2, 16), sel(3, 13, 3, 13), sel(4, 12, 4, 12), sel(5, 6, 5, 6)]);
    e.assert_carets(&[sel(1, 13, 1, 13), sel(2, 16, 2, 16), sel(3, 13, 3, 13), sel(4, 12, 4, 12), sel(5, 6, 5, 6)]);
    e.run(Select(Right));
    e.assert_carets(&[sel(1, 13, 1, 14), sel(2, 16, 2, 17), sel(3, 13, 3, 14), sel(4, 12, 4, 13), sel(5, 6, 5, 7)]);
    e.run(Select(Right));
    e.assert_carets(&[sel(1, 13, 1, 15), sel(2, 16, 2, 18), sel(3, 13, 3, 15), sel(4, 12, 4, 14), sel(5, 6, 5, 8)]);
    e.run(Select(Right));
    e.assert_carets(&[sel(1, 13, 1, 16), sel(2, 16, 2, 19), sel(3, 13, 3, 16), sel(4, 12, 4, 15), sel(5, 6, 5, 9)]);
    e.run(Select(Right));
    e.assert_carets(&[sel(1, 13, 1, 17), sel(2, 16, 2, 20), sel(3, 13, 3, 17), sel(4, 12, 4, 16), sel(5, 6, 5, 10)]);
}

#[test]
fn issue_22717_moving_text_cursor_cause_an_incorrect_position_in_chinese() {
    let mut e = Editor::new("一二三四五六七八九十\n12345678901234567890");
    e.select(&[sel(1, 5, 1, 5)]);
    e.run(Move(Down));
    e.assert_carets(&[sel(2, 9, 2, 9)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(2, 10, 2, 10)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(2, 11, 2, 11)]);
    e.run(Move(Up));
    e.assert_carets(&[sel(1, 6, 1, 6)]);
}

#[test]
fn issue_15761_cursor_doesnt_move_in_a_redo_operation() {
    let mut e = Editor::new("hello");
    e.select(&[sel(1, 4, 1, 4)]);
    e.edit(&[(sel(1, 1, 1, 1), "*")]);
    e.assert_carets(&[sel(1, 5, 1, 5)]);
    e.run(Undo);
    e.assert_carets(&[sel(1, 4, 1, 4)]);
    e.run(Redo);
    e.assert_carets(&[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_42783_api_calls_with_undo_leave_cursor_in_wrong_position() {
    let mut e = Editor::new("ab");
    e.select(&[sel(1, 1, 1, 1)]);
    e.edit(&[(sel(1, 1, 1, 3), "")]);
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.run(Undo);
    e.assert_carets(&[sel(1, 1, 1, 1)]);
    e.edit(&[(sel(1, 1, 1, 2), "")]);
    e.assert_carets(&[sel(1, 1, 1, 1)]);
}

#[test]
fn issue_85712_paste_line_moves_cursor_to_start_of_current_line_rather_than_start_of_next_lin() {
    let mut e = Editor::new(&["abc123", ""].join("\n"));
    e.select(&[sel(2, 1, 2, 1)]);
    e.paste("something\n", true, &[]);
    assert_eq!(e.text(), ["abc123", "something", ""].join("\n"));
    e.assert_carets(&[at(3, 1)]);
}

#[test]
fn issue_105730_move_left_behaves_differently_for_multiple_cursors() {
    let mut e = Editor::new("asdfghjkl, asdfghjkl, asdfghjkl, ").folding(24);
    e.select(&[sel(1, 10, 1, 12), sel(1, 21, 1, 23), sel(1, 32, 1, 34)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 10, 1, 10), sel(1, 21, 1, 21), sel(1, 32, 1, 32)]);
    e.select(&[sel(1, 10, 1, 12), sel(1, 21, 1, 23), sel(1, 32, 1, 34)]);
    e.run(Select(Left));
    e.assert_carets(&[sel(1, 10, 1, 11), sel(1, 21, 1, 22), sel(1, 32, 1, 33)]);
}

#[test]
fn issue_105730_move_right_should_always_skip_wrap_point() {
    let mut e = Editor::new(&["asdfghjkl, asdfghjkl, asdfghjkl, ", "asdfghjkl,"].join("\n")).folding(24);
    e.select(&[sel(1, 22, 1, 22)]);
    e.run(Move(Right));
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 24, 1, 24)]);
    e.select(&[sel(1, 22, 1, 22)]);
    e.run(Select(Right));
    e.run(Select(Right));
    e.assert_carets(&[sel(1, 22, 1, 24)]);
}

#[test]
fn cursor_honors_insertspaces_configuration_on_new_line() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "\tMy Second Line", "    Third Line", "", "1"].join("\n"));
    e.move_to(1, 21);
    e.type_text("\n");
    assert_eq!(e.line(1), "    \tMy First Line\t ");
    assert_eq!(e.line(2), "        ");
}

#[test]
fn cursor_honors_insertspaces_configuration_on_tab() {
    let mut e = Editor::new(&["    \tMy First Line\t ", "My Second Line123", "    Third Line", "", "1"].join("\n")).indent(13, false);
    e.move_to(2, 1);
    e.run(Tab);
    assert_eq!(e.line(2), "             My Second Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 2);
    e.run(Tab);
    assert_eq!(e.line(2), "M            y Second Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 3);
    e.run(Tab);
    assert_eq!(e.line(2), "My            Second Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 4);
    e.run(Tab);
    assert_eq!(e.line(2), "My           Second Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 5);
    e.run(Tab);
    assert_eq!(e.line(2), "My S         econd Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 5);
    e.run(Tab);
    assert_eq!(e.line(2), "My S         econd Line123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 13);
    e.run(Tab);
    assert_eq!(e.line(2), "My Second Li ne123");
    e.run(Undo);
    assert_eq!(e.line(2), "My Second Line123");
    e.move_to(2, 14);
    e.run(Tab);
    assert_eq!(e.line(2), "My Second Lin             e123");
}

#[test]
fn issue_148256_pressing_enter_creates_line_with_bad_indent_with_insertspaces_true() {
    let mut e = Editor::new("  \t");
    e.move_to(1, 4);
    e.type_text("\n");
    assert_eq!(e.text(), ["  \t", "    "].join("\n"));
}

#[test]
fn removeautowhitespace_on_removes_only_whitespace_the_cursor_added_1() {
    let mut e = Editor::new("    ");
    e.move_to(1, MAX);
    e.type_text("\n");
    assert_eq!(e.line(1), "    ");
    assert_eq!(e.line(2), "    ");
    e.type_text("\n");
    assert_eq!(e.line(1), "    ");
    assert_eq!(e.line(2), "");
    assert_eq!(e.line(3), "    ");
}

#[test]
fn removeautowhitespace_on_test_1() {
    let mut e = Editor::new("    some  line abc  ");
    e.move_to(1, MAX);
    e.type_text("\n");
    assert_eq!(e.line(1), "    some  line abc  ");
    assert_eq!(e.line(2), "    ");
    e.type_text("\n");
    assert_eq!(e.line(1), "    some  line abc  ");
    assert_eq!(e.line(2), "");
    assert_eq!(e.line(3), "    ");
    e.run(Tab);
    assert_eq!(e.line(1), "    some  line abc  ");
    assert_eq!(e.line(2), "");
    assert_eq!(e.line(3), "        ");
    e.type_text("\n");
    assert_eq!(e.line(1), "    some  line abc  ");
    assert_eq!(e.line(2), "");
    assert_eq!(e.line(3), "");
    assert_eq!(e.line(4), "        ");
    e.move_to(1, 5);
    e.type_text("\n");
    assert_eq!(e.line(1), "    ");
    assert_eq!(e.line(2), "    some  line abc  ");
    assert_eq!(e.line(3), "");
    assert_eq!(e.line(4), "");
    assert_eq!(e.line(5), "");
    e.move_to(2, 5);
    e.select_to(3, 1);
    e.type_text("\n");
    assert_eq!(e.line(1), "    ");
    assert_eq!(e.line(2), "    ");
    assert_eq!(e.line(3), "    ");
    assert_eq!(e.line(4), "");
    assert_eq!(e.line(5), "");
}

#[test]
fn issue_40695_maintain_cursor_position_when_copying_lines_using_ctrl_c_ctrl_v() {
    let mut e = Editor::new(&["    function f() {", "        // I'm gonna copy this line", "        // Another line", "        return 3;", "    }"].join("\n"));
    e.select(&[sel(4, 10, 4, 10)]);
    e.paste("        // I'm gonna copy this line\n", true, &[]);
    assert_eq!(e.text(), ["    function f() {", "        // I'm gonna copy this line", "        // Another line", "        // I'm gonna copy this line", "        return 3;", "    }"].join("\n"));
    e.assert_carets(&[at(5, 10)]);
}

#[test]
fn backspace_removes_whitespaces_with_tab_size() {
    let mut e = Editor::new(&[" \t \t     x", "        a    ", "    "].join("\n"));
    e.move_to(2, MAX);
    e.run(Delete(Left));
    assert_eq!(e.line(2), "        a   ");
    e.move_to(2, 9);
    e.run(Delete(Left));
    assert_eq!(e.line(2), "    a   ");
    e.run(Delete(Left));
    assert_eq!(e.line(2), "a   ");
    e.run(Undo);
    assert_eq!(e.line(2), "        a   ");
    e.move_to(1, 1);
    e.run(Delete(Left));
    assert_eq!(e.line(1), " \t \t     x");
    e.move_to(1, 10);
    e.run(Delete(Left));
    assert_eq!(e.line(1), " \t \t    x");
    e.run(Delete(Left));
    assert_eq!(e.line(1), " \t \tx");
    e.run(Delete(Left));
    assert_eq!(e.line(1), " \tx");
    e.run(Delete(Left));
    assert_eq!(e.line(1), "x");
    e.move_to(3, MAX);
    e.run(Delete(Left));
    assert_eq!(e.line(3), "");
    e.run(Delete(Left));
    assert_eq!(e.text(), ["x", "        a   "].join("\n"));
    e.move_to(2, 3);
    e.select_to(2, 4);
    e.run(Delete(Left));
    assert_eq!(e.line(2), "       a   ");
}

#[test]
fn pr_5423_auto_indent_undo_redo_is_funky() {
    let mut e = Editor::new("").indent(4, true);
    e.type_text("\n");
    assert_eq!(e.text(), ["", ""].join("\n"));
    e.run(Tab);
    assert_eq!(e.text(), ["", "\t"].join("\n"));
    e.type_text("y");
    assert_eq!(e.text(), ["", "\ty"].join("\n"));
    e.type_text("\n");
    assert_eq!(e.text(), ["", "\ty", "\t"].join("\n"));
    e.type_text("x");
    assert_eq!(e.text(), ["", "\ty", "\tx"].join("\n"));
    e.run(Move(Left));
    assert_eq!(e.text(), ["", "\ty", "\tx"].join("\n"));
    e.run(Delete(Left));
    assert_eq!(e.text(), ["", "\ty", "x"].join("\n"));
    e.run(Delete(Left));
    assert_eq!(e.text(), ["", "\tyx"].join("\n"));
    e.run(Delete(Left));
    assert_eq!(e.text(), ["", "\tx"].join("\n"));
    e.run(Delete(Left));
    assert_eq!(e.text(), ["", "x"].join("\n"));
    e.run(Delete(Left));
    assert_eq!(e.text(), "x", "assert10");
    e.run(Undo);
    assert_eq!(e.text(), ["", "x"].join("\n"));
    e.run(Undo);
    assert_eq!(e.text(), ["", "\ty", "x"].join("\n"));
    e.run(Undo);
    assert_eq!(e.text(), ["", "\ty", "\tx"].join("\n"));
    e.run(Redo);
    assert_eq!(e.text(), ["", "\ty", "x"].join("\n"));
    e.run(Redo);
    assert_eq!(e.text(), ["", "x"].join("\n"));
    e.run(Redo);
    assert_eq!(e.text(), "x", "assert16");
}

#[test]
fn issue_90973_undo_brings_back_model_alternative_version() {
    let mut e = Editor::new("").indent(4, true);
    e.type_text("Hello");
    e.run(Undo);
}

#[test]
fn enter_honors_increaseindentpattern() {
    let mut e = Editor::new(&["if (true) {", "\tif (true) {"].join("\n")).indent(4, true).language(&INDENT_RULES);
    e.move_to(1, 12);
    e.assert_carets(&[sel(1, 12, 1, 12)]);
    e.type_text("\n");
    e.assert_carets(&[sel(2, 2, 2, 2)]);
    e.move_to(3, 13);
    e.assert_carets(&[sel(3, 13, 3, 13)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 3, 4, 3)]);
}

#[test]
fn type_honors_decreaseindentpattern() {
    let mut e = Editor::new(&["if (true) {", "\t"].join("\n")).language(&INDENT_RULES);
    e.move_to(2, 2);
    e.assert_carets(&[sel(2, 2, 2, 2)]);
    e.type_text("}");
    e.assert_carets(&[sel(2, 2, 2, 2)]);
    assert_eq!(e.line(2), "}", "001");
}

#[test]
fn enter_honors_intential_indent() {
    let mut e = Editor::new(&["if (true) {", "\tif (true) {", "return true;", "}}"].join("\n")).language(&INDENT_RULES);
    e.move_to(3, 13);
    e.assert_carets(&[sel(3, 13, 3, 13)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 1, 4, 1)]);
    assert_eq!(e.line(3), "return true;", "001");
}

#[test]
fn enter_supports_selection_1() {
    let mut e = Editor::new(&["if (true) {", "\tif (true) {", "\t\treturn true;", "\t}a}"].join("\n")).indent(4, true).language(&INDENT_RULES);
    e.move_to(4, 3);
    e.select_to(4, 4);
    e.assert_carets(&[sel(4, 3, 4, 4)]);
    e.type_text("\n");
    e.assert_carets(&[sel(5, 1, 5, 1)]);
    assert_eq!(e.line(4), "\t}", "001");
}

#[test]
fn enter_honors_tabsize_and_insertspaces_1() {
    let mut e = Editor::new(&["if (true) {", "\tif (true) {"].join("\n")).language(&INDENT_RULES);
    e.move_to(1, 12);
    e.assert_carets(&[sel(1, 12, 1, 12)]);
    e.type_text("\n");
    e.assert_carets(&[sel(2, 5, 2, 5)]);
    e.move_to(3, 13);
    e.assert_carets(&[sel(3, 13, 3, 13)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 9, 4, 9)]);
}

#[test]
fn enter_supports_intentional_indentation() {
    let mut e = Editor::new(&["\tif (true) {", "\t\tswitch(true) {", "\t\t\tcase true:", "\t\t\t\tbreak;", "\t\t}", "\t}"].join("\n")).indent(4, true).language(&INDENT_RULES);
    e.move_to(5, 4);
    e.assert_carets(&[sel(5, 4, 5, 4)]);
    e.type_text("\n");
    assert_eq!(e.line(5), "\t\t}");
    e.assert_carets(&[sel(6, 3, 6, 3)]);
}

#[test]
fn enter_should_adjust_cursor_position_when_press_enter_in_the_middle_of_leading_whitespaces() {
    let mut e = Editor::new(&["if (true) {", "  if (true) {", "    return true;", "}a}"].join("\n")).language(&INDENT_RULES);
    e.move_to(3, 2);
    e.assert_carets(&[sel(3, 2, 3, 2)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 2, 4, 2)]);
    assert_eq!(e.line(4), "    return true;", "001");
    e.move_to(4, 3);
    e.type_text("\n");
    e.assert_carets(&[sel(5, 3, 5, 3)]);
    assert_eq!(e.line(5), "    return true;", "002");
}

#[test]
fn enter_should_adjust_cursor_position_when_press_enter_in_the_middle_of_leading_whitespaces_2() {
    let mut e = Editor::new(&["if (true) {", "  if (true) {", "\t  return true;", "}a}", "", "if (true) {", "  if (true) {", "\t  return true;", "}a}"].join("\n")).indent(2, false).language(&INDENT_RULES);
    e.move_to(3, 3);
    e.assert_carets(&[sel(3, 3, 3, 3)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 4, 4, 4)]);
    assert_eq!(e.line(4), "    return true;", "001");
    e.move_to(9, 4);
    e.type_text("\n");
    e.assert_carets(&[sel(10, 5, 10, 5)]);
    assert_eq!(e.line(10), "    return true;", "001");
}

#[test]
fn enter_should_adjust_cursor_position_when_press_enter_in_the_middle_of_leading_whitespaces_3() {
    let mut e = Editor::new(&["if (true) {", "  if (true) {", "    return true;", "    return true;", ""].join("\n")).indent(2, false).language(&INDENT_RULES);
    e.move_to(3, 5);
    e.select_to(4, 3);
    e.assert_carets(&[sel(3, 5, 4, 3)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 3, 4, 3)]);
    assert_eq!(e.line(4), "    return true;", "001");
}

#[test]
fn onenter_works_if_there_are_no_indentation_rules() {
    let mut e = Editor::new(&["<?", "\tif (true) {", "\t\techo $hi;", "\t\techo $bye;", "\t}", "?>"].join("\n")).indent(4, true);
    e.move_to(5, 3);
    e.assert_carets(&[sel(5, 3, 5, 3)]);
    e.type_text("\n");
    assert_eq!(e.line(6), "\t");
    e.assert_carets(&[sel(6, 2, 6, 2)]);
    assert_eq!(e.line(5), "\t}");
}

#[test]
fn onenter_works_if_there_are_no_indentation_rules_2() {
    let mut e = Editor::new(&["\tif (5)", "\t\treturn 5;", "\t"].join("\n")).indent(4, true);
    e.move_to(3, 2);
    e.assert_carets(&[sel(3, 2, 3, 2)]);
    e.type_text("\n");
    e.assert_carets(&[sel(4, 2, 4, 2)]);
    assert_eq!(e.line(4), "\t");
}

#[test]
fn issue_16543_tab_should_indent_to_correct_indentation_spot_immediately() {
    let mut e = Editor::new(&["function baz() {", "\tfunction hello() { // something here", "\t", "", "\t}", "}"].join("\n")).indent(4, true).language(&INDENT_RULES);
    e.move_to(4, 1);
    e.assert_carets(&[sel(4, 1, 4, 1)]);
    e.run(Tab);
    assert_eq!(e.line(4), "\t\t");
}

#[test]
fn auto_indent_on_type_increaseindentpattern_has_higher_priority_than_decreaseindent_when_inh() {
    let mut e = Editor::new(&["\tif (true) {", "\t\tconsole.log();", "\t} else if {", "\t\tconsole.log()", "\t}"].join("\n")).language(&INDENT_RULES);
    e.move_to(5, 3);
    e.assert_carets(&[sel(5, 3, 5, 3)]);
    e.type_text("e");
    e.assert_carets(&[sel(5, 4, 5, 4)]);
    assert_eq!(e.line(5), "\t}e", "This line should not decrease indent");
}

#[test]
fn type_honors_users_indentation_adjustment() {
    let mut e = Editor::new(&["\tif (true ||", "\t ) {", "\t}", "if (true ||", ") {", "}"].join("\n")).language(&INDENT_RULES);
    e.move_to(2, 3);
    e.assert_carets(&[sel(2, 3, 2, 3)]);
    e.type_text(" ");
    e.assert_carets(&[sel(2, 4, 2, 4)]);
    assert_eq!(e.line(2), "\t  ) {", "This line should not decrease indent");
}

#[test]
fn issue_29972_if_a_line_is_line_comment_open_bracket_should_not_indent_next_line() {
    let mut e = Editor::new(&["if (true) {", "\t// {", "\t\t"].join("\n")).language(&INDENT_RULES);
    e.move_to(3, 3);
    e.assert_carets(&[sel(3, 3, 3, 3)]);
    e.type_text("}");
    e.assert_carets(&[sel(3, 2, 3, 2)]);
    assert_eq!(e.line(3), "}");
}

#[test]
fn issue_111128_multicursor_enter_issue_with_indentation() {
    let mut e = Editor::new("    let a, b, c;").indent(4, true).language(&INDENT_RULES);
    e.select(&[sel(1, 11, 1, 11), sel(1, 14, 1, 14)]);
    e.type_text("\n");
    assert_eq!(e.text(), ["    let a,", "\tb,", "\tc;"].join("\n"));
}

#[test]
fn electriccharacter_issue_23711_replacing_selected_text_with_fails_to_delete_old_text_with_b() {
    let mut e = Editor::new(&["{", "word"].join("\n")).language(&ELECTRIC_CHAR);
    e.move_to(2, 5);
    e.select_to(2, 1);
    e.type_text("}");
    assert_eq!(e.line(2), "}");
}

#[test]
fn issue_61070_backtick_should_auto_close_after_a_word_character() {
    let mut e = Editor::new("const markup = highlight").language(&AUTO_CLOSING);
    e.assert_type(1, 25, "`", "``", "auto closes ` @ (1, 25)");
}

#[test]
fn autoclosingpairs_open_parens_default() {
    let mut e = Editor::new(&["var a = [];", "var b = `asd`;", "var c = 'asd';", "var d = \"asd\";", "var e = /*3*/\t3;", "var f = /** 3 */3;", "var g = (3+5);", "var h = { a: 'value' };"].join("\n")).language(&AUTO_CLOSING);
    e.assert_closing(&["var| a| |=| [|]|;|", "var| b| |=| `asd|`|;|", "var| c| |=| 'asd|'|;|", "var| d| |=| \"asd|\"|;|", "var| e| |=| /*3*/|\t3|;|", "var| f| |=| /**| 3| */3|;|", "var| g| |=| (3+5|)|;|", "var| h| |=| {| a|:| 'value|'| |}|;|"], "(", "()");
}

#[test]
fn autoclosingpairs_quote() {
    let mut e = Editor::new(&["var a = [];", "var b = `asd`;", "var c = 'asd';", "var d = \"asd\";", "var e = /*3*/\t3;", "var f = /** 3 */3;", "var g = (3+5);", "var h = { a: 'value' };"].join("\n")).language(&AUTO_CLOSING);
    e.assert_closing(&["var a |=| [|]|;|", "var b |=| `asd`|;|", "var c |=| 'asd'|;|", "var d |=| \"asd\"|;|", "var e |=| /*3*/|\t3;|", "var f |=| /** 3 */3;|", "var g |=| (3+5)|;|", "var h |=| {| a:| 'value'| |}|;|"], "'", "''");
}

#[test]
fn autoclosingpairs_multi_character_autoclose() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.set_text("begi");
    e.select(&[sel(1, 5, 1, 5)]);
    e.type_text("n");
    assert_eq!(e.line(1), "beginend");
    e.set_text("/*");
    e.select(&[sel(1, 3, 1, 3)]);
    e.type_text("*");
    assert_eq!(e.line(1), "/** */");
}

#[test]
fn issue_27937_trying_to_add_an_item_to_the_front_of_a_list_is_cumbersome() {
    let mut e = Editor::new("var arr = [\"b\", \"c\"];").language(&AUTO_CLOSING);
    e.assert_type(1, 12, "\"", "\"", "does not over type and will not auto close");
}

#[test]
fn issue_37315_overtypes_only_those_characters_that_it_inserted() {
    let mut e = Editor::new(&["", "y=();"].join("\n")).language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.type_text("x=(");
    assert_eq!(e.line(1), "x=()");
    e.type_text("asd");
    assert_eq!(e.line(1), "x=(asd)");
    e.type_text(")");
    assert_eq!(e.line(1), "x=(asd)");
    e.select(&[sel(2, 4, 2, 4)]);
    e.type_text(")");
    assert_eq!(e.line(2), "y=());");
}

#[test]
fn issue_37315_stops_overtyping_once_cursor_leaves_area() {
    let mut e = Editor::new(&["", "y=();"].join("\n")).language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.type_text("x=(");
    assert_eq!(e.line(1), "x=()");
    e.select(&[sel(1, 5, 1, 5)]);
    e.type_text(")");
    assert_eq!(e.line(1), "x=())");
}

#[test]
fn issue_37315_it_overtypes_only_once() {
    let mut e = Editor::new(&["", "y=();"].join("\n")).language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.type_text("x=(");
    assert_eq!(e.line(1), "x=()");
    e.type_text(")");
    assert_eq!(e.line(1), "x=()");
    e.select(&[sel(1, 4, 1, 4)]);
    e.type_text(")");
    assert_eq!(e.line(1), "x=())");
}

#[test]
fn issue_37315_it_can_remember_multiple_auto_closed_instances() {
    let mut e = Editor::new(&["", "y=();"].join("\n")).language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.type_text("x=(");
    assert_eq!(e.line(1), "x=()");
    e.type_text("(");
    assert_eq!(e.line(1), "x=(())");
    e.type_text(")");
    assert_eq!(e.line(1), "x=(())");
    e.type_text(")");
    assert_eq!(e.line(1), "x=(())");
}

#[test]
fn issue_118270_auto_closing_deletes_only_those_characters_that_it_inserted() {
    let mut e = Editor::new(&["", "y=();"].join("\n")).language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.type_text("x=(");
    assert_eq!(e.line(1), "x=()");
    e.type_text("asd");
    assert_eq!(e.line(1), "x=(asd)");
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    assert_eq!(e.line(1), "x=()");
    e.run(Delete(Left));
    assert_eq!(e.line(1), "x=");
    e.select(&[sel(2, 4, 2, 4)]);
    e.run(Delete(Left));
    assert_eq!(e.line(2), "y=);");
}

#[test]
fn issue_78527_does_not_close_quote_on_odd_count() {
    let mut e = Editor::new("std::cout << '\"' << entryMap").language(&AUTO_CLOSING);
    e.select(&[sel(1, 29, 1, 29)]);
    e.type_text("[");
    assert_eq!(e.line(1), "std::cout << '\"' << entryMap[]");
    e.type_text("\"");
    assert_eq!(e.line(1), "std::cout << '\"' << entryMap[\"\"]");
    e.type_text("a");
    assert_eq!(e.line(1), "std::cout << '\"' << entryMap[\"a\"]");
    e.type_text("\"");
    assert_eq!(e.line(1), "std::cout << '\"' << entryMap[\"a\"]");
    e.type_text("]");
    assert_eq!(e.line(1), "std::cout << '\"' << entryMap[\"a\"]");
}

#[test]
fn issue_15825_accents_on_mac_us_intl_keyboard() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.start_compose();
    e.type_text("`");
    e.compose("è", 1);
    e.end_compose();
    assert_eq!(e.text(), "è");
}

#[test]
fn issue_90016_allow_accents_on_mac_us_intl_keyboard_to_surround_selection() {
    let mut e = Editor::new("test").language(&AUTO_CLOSING);
    e.select(&[sel(1, 1, 1, 5)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "'test'");
}

#[test]
fn issue_53357_over_typing_ignores_characters_after_backslash() {
    let mut e = Editor::new("console.log();").language(&AUTO_CLOSING);
    e.select(&[sel(1, 13, 1, 13)]);
    e.type_text("'");
    assert_eq!(e.text(), "console.log('');");
    e.type_text("it");
    assert_eq!(e.text(), "console.log('it');");
    e.type_text("\\");
    assert_eq!(e.text(), "console.log('it\\');");
    e.type_text("'");
    assert_eq!(e.text(), "console.log('it\\'');");
}

#[test]
fn issue_84998_overtyping_brackets_doesnt_work_after_backslash() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.select(&[sel(1, 1, 1, 1)]);
    e.type_text("\\");
    assert_eq!(e.text(), "\\");
    e.type_text("(");
    assert_eq!(e.text(), "\\()");
    e.type_text("abc");
    assert_eq!(e.text(), "\\(abc)");
    e.type_text("\\");
    assert_eq!(e.text(), "\\(abc\\)");
    e.type_text(")");
    assert_eq!(e.text(), "\\(abc\\)");
}

#[test]
fn issue_26820_auto_close_quotes_when_not_used_as_accents() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "''");
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "''");
    e.set_text("'abc");
    e.select(&[sel(1, 5, 1, 5)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "'abc'");
    e.set_text("'abc'def ");
    e.select(&[sel(1, 10, 1, 10)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "'abc'def ''");
    e.set_text("abc");
    e.select(&[sel(1, 1, 1, 1)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    e.set_text("abc");
    e.select(&[sel(1, 4, 1, 4)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.end_compose();
    assert_eq!(e.text(), "abc'");
}

#[test]
fn issue_144690_quotes_do_not_overtype_when_using_us_intl_pc_keyboard_layout() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.assert_carets(&[at(1, 1)]);
    e.start_compose();
    e.type_text("'");
    e.compose("'", 1);
    e.compose("'", 1);
    e.end_compose();
    e.start_compose();
    e.type_text("'");
    e.compose("';", 1);
    e.compose("';", 2);
    e.end_compose();
    assert_eq!(e.text(), "'';");
}

#[test]
fn issue_144693_typing_a_quote_using_us_intl_pc_keyboard_layout_always_surrounds_words() {
    let mut e = Editor::new("const hello = 3;").language(&AUTO_CLOSING);
    e.select(&[sel(1, 7, 1, 12)]);
    e.start_compose();
    e.type_text("'");
    e.compose("é", 1);
    e.compose("é", 1);
    e.end_compose();
    assert_eq!(e.text(), "const é = 3;");
}

#[test]
fn issue_82701_auto_close_does_not_execute_when_ime_is_canceled_via_backspace() {
    let mut e = Editor::new("{}").language(&AUTO_CLOSING);
    e.select(&[sel(1, 2, 1, 2)]);
    e.start_compose();
    e.type_text("a");
    e.compose("", 1);
    e.end_compose();
    assert_eq!(e.text(), "{}");
}

#[test]
fn issue_20891_all_cursors_should_do_the_same_thing() {
    let mut e = Editor::new("var a = asd").language(&AUTO_CLOSING);
    e.select(&[sel(1, 9, 1, 9), sel(1, 12, 1, 12)]);
    e.type_text("`");
    assert_eq!(e.text(), "var a = `asd`");
}

#[test]
fn all_cursors_should_do_the_same_thing_when_deleting_left() {
    let mut e = Editor::new("var a = ()").language(&AUTO_CLOSING);
    e.select(&[sel(1, 4, 1, 4), sel(1, 10, 1, 10)]);
    e.run(Delete(Left));
    assert_eq!(e.text(), "va a = )");
}

#[test]
fn issue_7100_mouse_word_selection_is_strange_when_non_word_character_is_at_the_end_of_line() {
    let mut e = Editor::new(&["before.a", "before", "hello:", "there:", "this is strange:", "here", "it", "is"].join("\n"));
    e.double_click(3, 7);
    e.assert_carets(&[sel(3, 7, 3, 7)]);
    e.double_drag(4, 7);
    e.assert_carets(&[sel(3, 7, 4, 7)]);
}

#[test]
fn issue_112039_shift_continuing_a_double_triple_click_and_drag_selection_does_not_remember_i() {
    let mut e = Editor::new(&["just some text", "and another line", "and another one"].join("\n"));
    e.double_click(2, 6);
    e.select_to(1, 8);
    e.assert_carets(&[sel(2, 12, 1, 6)]);
}

#[test]
fn there_is_an_undo_stop_between_deleting_left_and_typing() {
    let mut e = Editor::new(&["A  line", "Another line"].join("\n"));
    e.select(&[sel(2, 8, 2, 8)]);
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    assert_eq!(e.line(2), " line");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
    e.type_text("Second");
    assert_eq!(e.line(2), "Second line");
    e.assert_carets(&[sel(2, 7, 2, 7)]);
    e.run(Undo);
    assert_eq!(e.line(2), " line");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another line");
    e.assert_carets(&[sel(2, 8, 2, 8)]);
}

#[test]
fn there_is_an_undo_stop_between_deleting_left_and_deleting_right() {
    let mut e = Editor::new(&["A  line", "Another line"].join("\n"));
    e.select(&[sel(2, 8, 2, 8)]);
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    assert_eq!(e.line(2), " line");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    assert_eq!(e.line(2), "");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
    e.run(Undo);
    assert_eq!(e.line(2), " line");
    e.assert_carets(&[sel(2, 1, 2, 1)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another line");
    e.assert_carets(&[sel(2, 8, 2, 8)]);
}

#[test]
fn there_is_an_undo_stop_between_deleting_right_and_typing() {
    let mut e = Editor::new(&["A  line", "Another line"].join("\n"));
    e.select(&[sel(2, 9, 2, 9)]);
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    assert_eq!(e.line(2), "Another ");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
    e.type_text("text");
    assert_eq!(e.line(2), "Another text");
    e.assert_carets(&[sel(2, 13, 2, 13)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another ");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another line");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
}

#[test]
fn there_is_an_undo_stop_between_deleting_right_and_deleting_left() {
    let mut e = Editor::new(&["A  line", "Another line"].join("\n"));
    e.select(&[sel(2, 9, 2, 9)]);
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    e.run(Delete(Right));
    assert_eq!(e.line(2), "Another ");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    e.run(Delete(Left));
    assert_eq!(e.line(2), "An");
    e.assert_carets(&[sel(2, 3, 2, 3)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another ");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
    e.run(Undo);
    assert_eq!(e.line(2), "Another line");
    e.assert_carets(&[sel(2, 9, 2, 9)]);
}

#[test]
fn inserts_undo_stop_when_typing_space() {
    let mut e = Editor::new(&["A  line", "Another line"].join("\n"));
    e.select(&[sel(1, 3, 1, 3)]);
    e.type_text("first and interesting");
    assert_eq!(e.line(1), "A first and interesting line");
    e.assert_carets(&[sel(1, 24, 1, 24)]);
    e.run(Undo);
    assert_eq!(e.line(1), "A first and line");
    e.assert_carets(&[sel(1, 12, 1, 12)]);
    e.run(Undo);
    assert_eq!(e.line(1), "A first line");
    e.assert_carets(&[sel(1, 8, 1, 8)]);
    e.run(Undo);
    assert_eq!(e.line(1), "A  line");
    e.assert_carets(&[sel(1, 3, 1, 3)]);
}

#[test]
fn issue_93585_undo_multi_cursor_edit_corrupts_document() {
    let mut e = Editor::new(&["hello world", "hello world"].join("\n"));
    e.select(&[sel(2, 7, 2, 12), sel(1, 7, 1, 12)]);
    e.type_text("no");
    assert_eq!(e.text(), ["hello no", "hello no"].join("\n"));
    e.run(Undo);
    assert_eq!(e.text(), ["hello world", "hello world"].join("\n"));
}

#[test]
fn there_is_a_single_undo_stop_for_consecutive_whitespaces() {
    let mut e = Editor::new("").indent(4, true);
    e.type_text("a");
    e.type_text("b");
    e.type_text(" ");
    e.type_text(" ");
    e.type_text("c");
    e.type_text("d");
    assert_eq!(e.text(), "ab  cd", "assert1");
    e.run(Undo);
    assert_eq!(e.text(), "ab  ", "assert2");
    e.run(Undo);
    assert_eq!(e.text(), "ab", "assert3");
    e.run(Undo);
    assert_eq!(e.text(), "", "assert4");
}

#[test]
fn there_is_no_undo_stop_after_a_single_whitespace() {
    let mut e = Editor::new("").indent(4, true);
    e.type_text("a");
    e.type_text("b");
    e.type_text(" ");
    e.type_text("c");
    e.type_text("d");
    assert_eq!(e.text(), "ab cd", "assert1");
    e.run(Undo);
    assert_eq!(e.text(), "ab", "assert3");
    e.run(Undo);
    assert_eq!(e.text(), "", "assert4");
}

#[test]
fn issue_47733_undo_mangles_unicode_characters() {
    let mut e = Editor::new("'👁'").language(&PERCENT);
    e.select(&[sel(1, 1, 1, 2)]);
    e.type_text("%");
    assert_eq!(e.text(), "%'%👁'", "assert1");
    e.run(Undo);
    assert_eq!(e.text(), "'👁'", "assert2");
}

#[test]
fn issue_16815_shift_tab_doesnt_go_back_to_tabstop() {
    let mut e = Editor::new("     function baz() {");
    e.move_to(1, 6);
    e.assert_carets(&[sel(1, 6, 1, 6)]);
    e.run(OutdentLines);
    assert_eq!(e.line(1), "    function baz() {");
    e.assert_carets(&[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_95591_unindenting_moves_cursor_to_beginning_of_line() {
    let mut e = Editor::new("        ");
    e.move_to(1, 9);
    e.assert_carets(&[sel(1, 9, 1, 9)]);
    e.run(OutdentLines);
    assert_eq!(e.line(1), "    ");
    e.assert_carets(&[sel(1, 5, 1, 5)]);
}

#[test]
fn issue_256039_paste_from_multiple_cursors_with_empty_selections_and_multicursorpaste_full() {
    let mut e = Editor::new(&["line1", "line2", "line3"].join("\n"));
    e.select(&[sel(1, 1, 1, 1), sel(2, 1, 2, 1)]);
    e.paste("line1\nline2\n", true, &["line1\n", "line2\n"]);
    assert_eq!(e.text(), ["line1", "line1", "line2", "line2", "line3"].join("\n"));
}

#[test]
fn issue_23983_calling_model_setvalue_resets_cursor_position() {
    let mut e = Editor::new(&["first line", "second line"].join("\n"));
    e.select(&[sel(2, 2, 2, 2)]);
    e.set_text("different first line\ndifferent second line\nnew third line");
    e.assert_carets(&[sel(1, 1, 1, 1)]);
}

#[test]
fn issue_112301_new_stickytabstops_feature_interferes_with_word_wrap() {
    let mut e = Editor::new("function hello() {\n        console.log(`this is a long console message`)\n}").folding(32);
    e.select(&[sel(2, 31, 2, 31)]);
    e.run(Move(Right));
    e.assert_carets(&[at(2, 32)]);
    e.run(Move(Right));
    e.assert_carets(&[at(2, 33)]);
    e.run(Move(Right));
    e.assert_carets(&[at(2, 34)]);
    e.run(Move(Left));
    e.assert_carets(&[at(2, 33)]);
    e.run(Move(Left));
    e.assert_carets(&[at(2, 32)]);
    e.run(Move(Left));
    e.assert_carets(&[at(2, 31)]);
}

#[test]
fn issue_123178_sticky_tab_in_consecutive_wrapped_lines() {
    let mut e = Editor::new("    aaaa        aaaa").indent(4, false).folding(8);
    e.select(&[sel(1, 9, 1, 9)]);
    e.run(Move(Right));
    e.assert_carets(&[sel(1, 10, 1, 10)]);
    e.run(Move(Left));
    e.assert_carets(&[sel(1, 9, 1, 9)]);
}

#[test]
fn issue_99629_emoji_modifiers_in_text_treated_separately_when_using_backspace() {
    let mut e = Editor::new("👶🏾");
    e.move_to(1, MAX);
    e.run(Delete(Left));
    assert_eq!(e.text(), "");
}

#[test]
fn issue_148256_pressing_enter_creates_line_with_bad_indent_with_insertspaces_false() {
    let mut e = Editor::new("  \t").indent(4, true);
    e.move_to(1, 4);
    e.type_text("\n");
    assert_eq!(e.text(), ["  \t", "\t"].join("\n"));
}

#[test]
fn issue_15118_remove_auto_whitespace_when_pasting_entire_line() {
    let mut e = Editor::new(&["    function f() {", "        // I'm gonna copy this line", "        return 3;", "    }"].join("\n"));
    e.move_to(3, MAX);
    e.type_text("\n");
    assert_eq!(e.text(), ["    function f() {", "        // I'm gonna copy this line", "        return 3;", "        ", "    }"].join("\n"));
    e.assert_carets(&[at(4, 9)]);
    e.paste("        // I'm gonna copy this line\n", true, &[]);
    assert_eq!(e.text(), ["    function f() {", "        // I'm gonna copy this line", "        return 3;", "        // I'm gonna copy this line", "", "    }"].join("\n"));
    e.assert_carets(&[at(5, 1)]);
}

#[test]
fn issue_31015_when_pressing_tab_on_lines_and_enter_rules_are_avail_indent_straight_to_the_ri() {
    let mut e = Editor::new(&["    if (a) {", "        ", "", "", "    }"].join("\n"));
    e.move_to(3, 1);
    e.run(Tab);
    assert_eq!(e.line(1), "    if (a) {");
    assert_eq!(e.line(2), "        ");
    assert_eq!(e.line(3), "        ");
    assert_eq!(e.line(4), "");
    assert_eq!(e.line(5), "    }");
}

#[test]
fn issue_38261_tab_key_results_in_bizarre_indentation_in_c_mode() {
    let mut e = Editor::new(&["int main() {", "  return 0;", "}", "", "bool Foo::bar(const string &a,", "              const string &b) {", "  foo();", "", ")"].join("\n")).indent(2, false);
    e.move_to(8, 1);
    e.assert_carets(&[sel(8, 1, 8, 1)]);
    e.run(Tab);
    assert_eq!(e.text(), ["int main() {", "  return 0;", "}", "", "bool Foo::bar(const string &a,", "              const string &b) {", "  foo();", "  ", ")"].join("\n"));
    e.assert_carets(&[sel(8, 3, 8, 3)]);
}

#[test]
fn typing_in_json() {
    let mut e = Editor::new(&["{", "  \"scripts: {\"", "    \"watch\": \"a {\"", "    \"build{\": \"b\"", "    \"tasks\": []", "    \"tasks\": [\"a\"]", "  \"}\"", "\"}\""].join("\n")).indent(2, false).language(&INDENT_RULES);
    e.move_to(3, 19);
    e.assert_carets(&[sel(3, 19, 3, 19)]);
    e.type_text("\n");
    assert_eq!(e.line(4), "    ");
    e.move_to(5, 18);
    e.assert_carets(&[sel(5, 18, 5, 18)]);
    e.type_text("\n");
    assert_eq!(e.line(6), "    ");
    e.move_to(7, 15);
    e.assert_carets(&[sel(7, 15, 7, 15)]);
    e.type_text("\n");
    assert_eq!(e.line(8), "      ");
    assert_eq!(e.line(9), "    ]");
    e.move_to(10, 18);
    e.assert_carets(&[sel(10, 18, 10, 18)]);
    e.type_text("\n");
    assert_eq!(e.line(11), "    ]");
}

#[test]
fn issue_57197_indent_rules_regex_should_be_stateless() {
    let mut e = Editor::new("Project:").indent(4, true).language(&COLON);
    e.move_to(1, 9);
    e.assert_carets(&[sel(1, 9, 1, 9)]);
    e.type_text("\n");
    e.assert_carets(&[sel(2, 2, 2, 2)]);
    e.move_to(1, 9);
    e.assert_carets(&[sel(1, 9, 1, 9)]);
    e.type_text("\n");
    e.assert_carets(&[sel(2, 2, 2, 2)]);
}

#[test]
fn issue_122714_tabsize_1_prevent_typing_a_string_matching_decreaseindentpattern_in_an_empty() {
    let mut e = Editor::new("\\end").indent(1, false).language(&AUTO_CLOSING);
    e.move_to(1, 5);
    e.assert_carets(&[sel(1, 5, 1, 5)]);
    e.type_text("{");
    assert_eq!(e.line(1), "\\end{}");
}

#[test]
fn electriccharacter_is_no_op_if_matching_bracket_is_on_the_same_line() {
    let mut e = Editor::new("(div").language(&ELECTRIC_CHAR);
    e.move_to(1, 5);
    e.type_text(")");
    assert_eq!(e.line(1), "(div)");
}

#[test]
fn issue_132912_quotes_should_not_auto_close_if_they_are_closing_a_string() {
    let mut e = Editor::new("const t2 = `something ${t1}").language(&AUTO_CLOSING);
    e.assert_type(1, 28, "`", "`", "does not auto close ` @ (1, 28)");
}

#[test]
fn issue_338693_undo_after_multi_character_autoclose_first_removes_only_the_auto_closed_chara() {
    let mut e = Editor::new("begi begi").language(&AUTO_CLOSING);
    e.select(&[sel(1, 5, 1, 5), sel(1, 10, 1, 10)]);
    e.type_text("n");
    assert_eq!(e.text(), "beginend beginend");
    e.assert_carets(&[at(1, 6), at(1, 15)]);
    e.run(Undo);
    assert_eq!(e.text(), "begin begin");
    e.assert_carets(&[at(1, 6), at(1, 12)]);
    e.run(Undo);
    assert_eq!(e.text(), "begi begi");
    e.assert_carets(&[at(1, 5), at(1, 10)]);
}

#[test]
fn issue_55314_do_not_auto_close_when_ending_with_open() {
    let mut e = Editor::new(&["little goat", "little LAMB", "little sheep", "Big LAMB"].join("\n")).language(&AUTO_CLOSING);
    e.assert_type(1, 4, "\"", "\"", "does not double quote when ending with open");
    e.assert_type(2, 4, "\"", "\"", "does not double quote when ending with open");
    e.assert_type(3, 4, "\"", "\"", "does not double quote when ending with open");
    e.assert_type(4, 2, "\"", "\"", "does not double quote when ending with open");
    e.assert_type(4, 3, "\"", "\"", "does not double quote when ending with open");
}

#[test]
fn issue_25658_do_not_auto_close_single_double_quotes_after_word_characters() {
    let mut e = Editor::new("").language(&AUTO_CLOSING);
    e.type_text("teste1 = teste' ok");
    assert_eq!(e.line(1), "teste1 = teste' ok");
    e.select(&[sel(1, 1000, 1, 1000)]);
    e.type_text("\n");
    e.type_text("teste2 = teste 'ok");
    assert_eq!(e.line(2), "teste2 = teste 'ok'");
    e.select(&[sel(2, 1000, 2, 1000)]);
    e.type_text("\n");
    e.type_text("teste3 = teste\" ok");
    assert_eq!(e.line(3), "teste3 = teste\" ok");
    e.select(&[sel(3, 1000, 3, 1000)]);
    e.type_text("\n");
    e.type_text("teste4 = teste \"ok");
    assert_eq!(e.line(4), "teste4 = teste \"ok\"");
    e.select(&[sel(4, 1000, 4, 1000)]);
    e.type_text("\n");
    e.type_text("teste '");
    assert_eq!(e.line(5), "teste ''");
    e.select(&[sel(5, 1000, 5, 1000)]);
    e.type_text("\n");
    e.type_text("teste \"");
    assert_eq!(e.line(6), "teste \"\"");
    e.select(&[sel(6, 1000, 6, 1000)]);
    e.type_text("\n");
    e.type_text("teste'");
    assert_eq!(e.line(7), "teste'");
    e.select(&[sel(7, 1000, 7, 1000)]);
    e.type_text("\n");
    e.type_text("teste\"");
    assert_eq!(e.line(8), "teste\"");
}

#[test]
fn issue_41825_special_handling_of_quotes_in_surrounding_pairs() {
    let mut e = Editor::new("var x = 'hi';").language(&AUTO_CLOSING);
    e.select(&[sel(1, 9, 1, 10), sel(1, 12, 1, 13)]);
    e.type_text("\"");
    assert_eq!(e.text(), "var x = \"hi\";", "assert1");
    e.select(&[sel(1, 9, 1, 10), sel(1, 12, 1, 13)]);
    e.type_text("'");
    assert_eq!(e.text(), "var x = 'hi';", "assert2");
}

#[test]
fn issue_6841_auto_closing_brackets_should_balance_brackets() {
    let cases = [
        ("\n}", at(1, 1), "{", "{\n}"),
        ("", at(1, 1), "{", "{}"),
        ("{}", at(1, 2), "{", "{{}}"),
        ("{\n", at(2, 1), "{", "{\n{}"),
        ("\n]", at(1, 1), "{", "{}\n]"),
        (")\n", at(2, 1), "(", ")\n()"),
        ("function foo() {\n\n}", at(2, 1), "{", "function foo() {\n{}\n}"),
        ("someFunction);", at(1, 13), "(", "someFunction();"),
        ("someFunction;", at(1, 13), "(", "someFunction();"),
        ("someFunctionsomeParam);", at(1, 13), "(", "someFunction(someParam);"),
        // A bracket in a string or a comment is none.
        ("\n\"}\"", at(1, 1), "{", "{}\n\"}\""),
        ("\n\"}\"\n// }", at(1, 1), "{", "{}\n\"}\"\n// }"),
    ];
    for (text, caret, typed, expected) in cases {
        let mut e = Editor::new(text).language(&AUTO_CLOSING);
        e.select(&[caret]);
        e.type_text(typed);
        assert_eq!(e.text(), expected, "{typed} typed into {text:?}");
    }
    let mut e = Editor::new("\n}\n").language(&AUTO_CLOSING);
    e.select(&[at(1, 1), at(3, 1)]);
    e.type_text("{");
    assert_eq!(e.text(), "{\n}\n{");
}
