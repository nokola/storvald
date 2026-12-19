//! `cursor.test.ts`, its first part: carets that move.

use crate::editor::{Editor, Place, at, sel};
use gogo_edit::EditCommand::{Move, Select, SelectAll};
use gogo_edit::Move::*;

const LINE1: &str = "    \tMy First Line\t ";
const LINE2: &str = "\tMy Second Line";
const LINE3: &str = "    Third Line🐶";

/// The text most of these cases start with, its line ends of both kinds.
fn first() -> Editor {
    Editor::new(&format!("{LINE1}\r\n{LINE2}\n{LINE3}\n\r\n1"))
}

#[test]
fn absolute_moves() {
    let cases: [(&str, usize, usize, bool, Place); 7] = [
        ("no move", 1, 1, false, at(1, 1)),
        ("move", 1, 2, false, at(1, 2)),
        ("move in selection mode", 1, 2, true, sel(1, 1, 1, 2)),
        ("move beyond line end", 1, 25, false, at(1, 21)),
        ("move empty line", 4, 20, false, at(4, 1)),
        ("move one char line", 5, 20, false, at(5, 2)),
        ("selection down", 2, 1, true, sel(1, 1, 2, 1)),
    ];
    for (name, line, column, is_selecting, expected) in cases {
        println!("{name}");
        let mut e = first();
        if is_selecting { e.select_to(line, column) } else { e.move_to(line, column) }
        e.assert_carets(&[expected]);
    }
}

#[test]
fn one_move_from_a_place() {
    let cases = [
        ("move left", 1, 3, Move(Left), at(1, 2)),
        ("move left with surrogate pair", 3, 17, Move(Left), at(3, 15)),
        ("move left goes to previous row", 2, 1, Move(Left), at(1, 21)),
        ("move left selection", 2, 1, Select(Left), sel(2, 1, 1, 21)),
        ("move right on bottom right position", 5, 2, Move(Right), at(5, 2)),
        ("move right", 1, 3, Move(Right), at(1, 4)),
        ("move right with surrogate pair", 3, 15, Move(Right), at(3, 17)),
        ("move right goes to next row", 1, 21, Move(Right), at(2, 1)),
        ("move right selection", 1, 21, Select(Right), sel(1, 21, 2, 1)),
        ("move to end of line from within line", 1, 6, Move(RowEnd), at(1, 21)),
        ("move to end of line from whitespace at end of line", 1, 20, Move(RowEnd), at(1, 21)),
        ("move to end of line from within line selection", 1, 6, Select(RowEnd), sel(1, 6, 1, 21)),
        ("move to beginning of buffer from within first line", 1, 3, Move(TextStart), at(1, 1)),
        ("move to beginning of buffer from within another line", 3, 3, Move(TextStart), at(1, 1)),
        ("move to beginning of buffer from within first line selection", 1, 3, Select(TextStart), sel(1, 3, 1, 1)),
        ("move to beginning of buffer from within another line selection", 3, 3, Select(TextStart), sel(3, 3, 1, 1)),
        ("move to end of buffer from within last line", 5, 1, Move(TextEnd), at(5, 2)),
        ("move to end of buffer from within another line", 3, 3, Move(TextEnd), at(5, 2)),
        ("move to end of buffer from within last line selection", 5, 1, Select(TextEnd), sel(5, 1, 5, 2)),
        ("move to end of buffer from within another line selection", 3, 3, Select(TextEnd), sel(3, 3, 5, 2)),
    ];
    for (name, line, column, command, expected) in cases {
        println!("{name}");
        let mut e = first();
        e.move_to(line, column);
        e.assert_carets(&[at(line, column)]);
        e.run(command);
        e.assert_carets(&[expected]);
        // Once there, it stays there.
        if matches!(command, Move(RowEnd | TextStart | TextEnd) | Select(RowEnd | TextStart | TextEnd)) {
            e.run(command);
            e.assert_carets(&[expected]);
        }
    }
}

#[test]
fn move_to_beginning_of_line_twice() {
    let cases = [
        ("from within line", 8, Move(RowStart), at(1, 6), at(1, 1)),
        ("from whitespace at beginning of line", 2, Move(RowStart), at(1, 6), at(1, 1)),
        ("from within line selection", 8, Select(RowStart), sel(1, 8, 1, 6), sel(1, 8, 1, 1)),
    ];
    for (name, column, command, once, twice) in cases {
        println!("move to beginning of line {name}");
        let mut e = first();
        e.move_to(1, column);
        e.run(command);
        e.assert_carets(&[once]);
        e.run(command);
        e.assert_carets(&[twice]);
    }
}

#[test]
fn line_ends_from_a_selection() {
    let cases = [
        ("move to beginning of line with selection multiline forward", sel(1, 8, 3, 9), Move(RowStart), at(3, 5)),
        ("move to beginning of line with selection multiline backward", sel(3, 9, 1, 8), Move(RowStart), at(1, 6)),
        ("move to beginning of line with selection single line forward", sel(3, 2, 3, 9), Move(RowStart), at(3, 5)),
        ("move to beginning of line with selection single line backward", sel(3, 9, 3, 2), Move(RowStart), at(3, 5)),
        ("issue #17011: Shift+home/end now go to the end of the selection start's line, not the selection's end", sel(1, 8, 3, 9), Select(RowStart), sel(1, 8, 3, 5)),
        ("move to end of line with selection multiline forward", sel(1, 1, 3, 9), Move(RowEnd), at(3, 17)),
        ("move to end of line with selection multiline backward", sel(3, 9, 1, 1), Move(RowEnd), at(1, 21)),
        ("move to end of line with selection single line forward", sel(3, 1, 3, 9), Move(RowEnd), at(3, 17)),
        ("move to end of line with selection single line backward", sel(3, 9, 3, 1), Move(RowEnd), at(3, 17)),
    ];
    for (name, from, command, expected) in cases {
        println!("{name}");
        let mut e = first();
        e.select(&[from]);
        e.run(command);
        e.assert_carets(&[expected]);
    }
}

/// `issue #144041` with the rows gogo has: a lower row of a folded line
/// starts at the line's edge, not under its indentation.
#[test]
fn issue_144041_cursor_up_down_works() {
    let mut e = Editor::new("Word1 Word2 Word3 Word4\nWord5 Word6 Word7 Word8").folding(20);
    e.run(Move(Down));
    e.assert_carets(&[at(1, 19)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 19)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 24)]);
    e.run(Move(Up));
    e.assert_carets(&[at(2, 1)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 19)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 1)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn savestate_restorestate() {
    let mut e = first();
    e.select_to(2, 1);
    let saved = e.edit.carets().to_vec();
    e.move_to(1, 1);
    e.assert_carets(&[at(1, 1)]);
    e.edit.set_carets(saved);
    e.assert_carets(&[sel(1, 1, 2, 1)]);
}

#[test]
fn independent_model_edit_1() {
    let mut e = first();
    e.select_to(2, 16);
    e.edit(&[(sel(2, 1, 2, 2), "")]);
    e.assert_carets(&[sel(1, 1, 2, 15)]);
}

#[test]
fn column_select_1() {
    let mut e = Editor::new(&["\tprivate compute(a:number): boolean {", "\t\tif (a + 3 === 0 || a + 5 === 0) {", "\t\t\treturn false;", "\t\t}", "\t}"].join("\n"));
    e.move_to(1, 7);
    e.assert_carets(&[at(1, 7)]);
    e.box_to(4, 15);
    e.assert_carets(&[sel(1, 7, 1, 12), sel(2, 4, 2, 9), sel(3, 3, 3, 6), at(4, 4)]);
}

#[test]
fn issue_4905_column_select_is_biased_to_the_right() {
    let mut e = Editor::new(&["var gulp = require(\"gulp\");", "var path = require(\"path\");", "var rimraf = require(\"rimraf\");", "var isarray = require(\"isarray\");", "var merge = require(\"merge-stream\");"].join("\n"));
    e.move_to(1, 4);
    e.box_to(4, 1);
    e.assert_carets(&[sel(1, 4, 1, 1), sel(2, 4, 2, 1), sel(3, 4, 3, 1), sel(4, 4, 4, 1)]);
}

#[test]
fn issue_20087_column_select_with_mouse() {
    let mut e = Editor::new(&["<property id=\"SomeThing\" key=\"SomeKey\" value=\"000\"/>"; 10].join("\n"));
    e.move_to(10, 10);
    e.box_to(1, 1);
    let expected: Vec<Place> = (1..=10).rev().map(|line| sel(line, 10, line, 1)).collect();
    e.assert_carets(&expected);
    e.select(&[at(10, 10)]);
    e.box_to(1, 1);
    e.assert_carets(&expected);
}

#[test]
fn cursor_initialized() {
    let e = first();
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn move_and_then_select() {
    let mut e = first();
    e.move_to(2, 3);
    e.assert_carets(&[at(2, 3)]);
    e.select_to(2, 15);
    e.assert_carets(&[sel(2, 3, 2, 15)]);
    e.select_to(1, 2);
    e.assert_carets(&[sel(2, 3, 1, 2)]);
}

#[test]
fn move_left_on_top_left_position() {
    let mut e = first();
    e.run(Move(Left));
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn move_down() {
    let mut e = first();
    e.run(Move(Down));
    e.assert_carets(&[at(2, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(3, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(4, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(5, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(5, 2)]);
}

#[test]
fn move_down_with_selection() {
    let mut e = first();
    e.run(Select(Down));
    e.assert_carets(&[sel(1, 1, 2, 1)]);
    e.run(Select(Down));
    e.assert_carets(&[sel(1, 1, 3, 1)]);
    e.run(Select(Down));
    e.assert_carets(&[sel(1, 1, 4, 1)]);
    e.run(Select(Down));
    e.assert_carets(&[sel(1, 1, 5, 1)]);
    e.run(Select(Down));
    e.assert_carets(&[sel(1, 1, 5, 2)]);
}

#[test]
fn move_down_with_tabs() {
    let mut e = first();
    e.move_to(1, 5);
    e.assert_carets(&[at(1, 5)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 2)]);
    e.run(Move(Down));
    e.assert_carets(&[at(3, 5)]);
    e.run(Move(Down));
    e.assert_carets(&[at(4, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(5, 2)]);
}

#[test]
fn move_up() {
    let mut e = first();
    e.move_to(3, 5);
    e.assert_carets(&[at(3, 5)]);
    e.run(Move(Up));
    e.assert_carets(&[at(2, 2)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 5)]);
}

#[test]
fn move_up_with_selection() {
    let mut e = first();
    e.move_to(3, 5);
    e.assert_carets(&[at(3, 5)]);
    e.run(Select(Up));
    e.assert_carets(&[sel(3, 5, 2, 2)]);
    e.run(Select(Up));
    e.assert_carets(&[sel(3, 5, 1, 5)]);
}

#[test]
fn move_up_and_down_with_tabs() {
    let mut e = first();
    e.move_to(1, 5);
    e.assert_carets(&[at(1, 5)]);
    e.run(Move(Down));
    e.run(Move(Down));
    e.run(Move(Down));
    e.run(Move(Down));
    e.assert_carets(&[at(5, 2)]);
    e.run(Move(Up));
    e.assert_carets(&[at(4, 1)]);
    e.run(Move(Up));
    e.assert_carets(&[at(3, 5)]);
    e.run(Move(Up));
    e.assert_carets(&[at(2, 2)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 5)]);
}

#[test]
fn move_up_and_down_with_end_of_lines_starting_from_a_long_one() {
    let mut e = first();
    e.run(Move(RowEnd));
    e.assert_carets(&[at(1, 21)]);
    e.run(Move(RowEnd));
    e.assert_carets(&[at(1, 21)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 16)]);
    e.run(Move(Down));
    e.assert_carets(&[at(3, 17)]);
    e.run(Move(Down));
    e.assert_carets(&[at(4, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(5, 2)]);
    e.run(Move(Up));
    e.run(Move(Up));
    e.run(Move(Up));
    e.run(Move(Up));
    e.assert_carets(&[at(1, 21)]);
}

#[test]
fn issue_44465_cursor_position_not_correct_when_move() {
    let mut e = first();
    e.select(&[sel(1, 5, 1, 5)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 2)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 5)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 1)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 1)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 1)]);
}

#[test]
fn move_to_beginning_of_line() {
    let mut e = first();
    e.run(Move(RowStart));
    e.assert_carets(&[at(1, 6)]);
    e.run(Move(RowStart));
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn move_to_end_of_line() {
    let mut e = first();
    e.run(Move(RowEnd));
    e.assert_carets(&[at(1, 21)]);
    e.run(Move(RowEnd));
    e.assert_carets(&[at(1, 21)]);
}

#[test]
fn move_to_beginning_of_buffer() {
    let mut e = first();
    e.run(Move(TextStart));
    e.assert_carets(&[at(1, 1)]);
}

#[test]
fn move_to_end_of_buffer() {
    let mut e = first();
    e.run(Move(TextEnd));
    e.assert_carets(&[at(5, 2)]);
}

#[test]
fn select_all() {
    let mut e = first();
    e.run(SelectAll);
    e.assert_carets(&[sel(1, 1, 5, 2)]);
}

#[test]
fn grapheme_breaking() {
    let mut e = Editor::new(&["abcabc", "ãããããã", "辻󠄀辻󠄀辻󠄀", "பு"].join("\n"));
    e.select(&[sel(2, 1, 2, 1)]);
    e.run(Move(Right));
    e.assert_carets(&[at(2, 3)]);
    e.run(Move(Left));
    e.assert_carets(&[at(2, 1)]);
    e.select(&[sel(3, 1, 3, 1)]);
    e.run(Move(Right));
    e.assert_carets(&[at(3, 4)]);
    e.run(Move(Left));
    e.assert_carets(&[at(3, 1)]);
    e.select(&[sel(4, 1, 4, 1)]);
    e.run(Move(Right));
    e.assert_carets(&[at(4, 3)]);
    e.run(Move(Left));
    e.assert_carets(&[at(4, 1)]);
    e.select(&[sel(1, 3, 1, 3)]);
    e.run(Move(Down));
    e.assert_carets(&[at(2, 5)]);
    e.run(Move(Down));
    e.assert_carets(&[at(3, 4)]);
    e.run(Move(Up));
    e.assert_carets(&[at(2, 5)]);
    e.run(Move(Up));
    e.assert_carets(&[at(1, 3)]);
}
