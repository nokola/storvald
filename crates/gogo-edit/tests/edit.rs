//! What `TextEdit` does beyond VS Code's cases, or on purpose otherwise.

use gogo_edit::{Caret, EditCommand, EditError, Indent, Language, MonospaceRows, Move, Pair, Quote, RowPlace, SelectBy, SourceByte, TextEdit};

static CODE: Language = Language {
    name: "code",
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &[Quote::new("\"")],
    closing_pairs: &[Pair::new("(", ")"), Pair::new("{", "}"), Pair::new("[", "]"), Pair::in_code("\"", "\"")],
    surrounding_pairs: &[Pair::new("(", ")")],
    ..Language::PLAIN
};

/// A text with its caret at each `|`.
fn edit(text: &str) -> TextEdit {
    let mut edit = TextEdit::new(text.replace('|', ""));
    edit.set_language(&CODE);
    edit.set_indent(Indent::DEFAULT);
    let carets: Vec<Caret> = text.match_indices('|').enumerate().map(|(before, (at, _))| Caret::at(SourceByte(at - before))).collect();
    edit.set_carets(carets);
    edit
}

/// The text with a `|` at each caret, and `«»` around what is selected.
fn shown(edit: &TextEdit) -> String {
    let mut out: String = edit.text().to_string();
    for caret in edit.carets().iter().rev() {
        let (range, head) = (caret.range(), caret.head());
        if caret.is_empty() {
            out.insert(head.0, '|');
            continue;
        }
        out.insert_str(range.end.0, if head == range.end { "»|" } else { "»" });
        out.insert_str(range.start.0, if head == range.start { "|«" } else { "«" });
    }
    out
}

#[track_caller]
fn check(before: &str, command: EditCommand, after: &str) {
    let mut edit = edit(before);
    edit.run(command, &mut MonospaceRows::default());
    assert_eq!(shown(&edit), after);
}

#[test]
fn spaces_after_the_caret_do_not_start_the_new_line() {
    check("    call(a,| b)", EditCommand::NewLine, "    call(a,\n    |b)");
}

#[test]
fn a_closing_bracket_after_the_caret_goes_under_its_openings_line() {
    check("    call(\n        a,\n        b|)", EditCommand::NewLine, "    call(\n        a,\n        b\n    |)");
}

/// Enter at many places of one line, before brackets that close, after ones
/// that open, in strings and before spaces, gives each caret the line it gets
/// alone.
///
/// Red when the brackets read for all carets at once say something else than
/// those read back from one.
#[test]
fn enter_at_many_places_is_enter_at_each() {
    let part: &str = "    {|\"a|\": [1,| 2|], ((b)|  ), \"c|)\"|}, // {| x|)\n  f(\n        g[1,\n3|]|)\n  s(\n        \"x|)\",\n)\n";
    let count: usize = 20;
    let mut together: TextEdit = edit(&part.repeat(count));
    together.run(EditCommand::NewLine, &mut MonospaceRows::default());
    let shown_together: String = shown(&together);
    // From the last caret, so the places before it stay.
    let mut alone: TextEdit = edit(&part.repeat(count).replace('|', ""));
    let places: Vec<SourceByte> = edit(&part.repeat(count)).carets().iter().map(Caret::head).collect();
    assert!(places.len() > 150);
    for place in places.into_iter().rev() {
        alone.set_carets([Caret::at(place)]);
        alone.run(EditCommand::NewLine, &mut MonospaceRows::default());
    }
    assert_eq!(shown_together.replace('|', ""), alone.text());
    assert!(alone.text().contains("\n3\n        ]\n"), "under the line of its own opening one: {}", alone.text());
    assert!(alone.text().contains("\"x\n        )\""), "a letter of a string closes nothing: {}", alone.text());
}

#[test]
fn enter_between_two_brackets_gives_the_closing_one_a_line() {
    check("fn a() {|}", EditCommand::NewLine, "fn a() {\n    |\n}");
    // A comment after the opening bracket changes nothing.
    check("fn a() { // all of it|", EditCommand::NewLine, "fn a() { // all of it\n    |");
    // One in a string is none.
    check("a(\"{|\")", EditCommand::NewLine, "a(\"{\n|\")");
}

#[test]
fn home_in_a_folded_line_goes_to_its_row_then_to_the_line() {
    let mut rows = MonospaceRows { columns: Some(8), ..MonospaceRows::default() };
    let mut edit = edit("  one two three|");
    edit.run(EditCommand::Move(Move::RowStart), &mut rows);
    assert_eq!(shown(&edit), "  one two |three");
    edit.run(EditCommand::Move(Move::RowStart), &mut rows);
    assert_eq!(shown(&edit), "  |one two three");
}

#[test]
fn end_in_a_folded_line_goes_to_its_row_then_to_the_line() {
    let mut rows = MonospaceRows { columns: Some(8), ..MonospaceRows::default() };
    let mut edit = edit("|one two three");
    edit.run(EditCommand::Move(Move::RowEnd), &mut rows);
    let caret = edit.main_caret();
    assert_eq!((caret.head(), caret.is_row_end()), (SourceByte(8), true), "the end of the upper row, not the start of the lower");
    edit.run(EditCommand::Move(Move::RowEnd), &mut rows);
    assert_eq!(shown(&edit), "one two three|");
}

#[test]
fn a_press_with_alt_adds_a_caret_and_takes_it_away() {
    let mut edit = edit("|one two");
    let press = |edit: &mut TextEdit, at: usize| edit.press(RowPlace::new(SourceByte(at)), SelectBy::Letter, true);
    press(&mut edit, 4);
    assert_eq!(shown(&edit), "|one |two");
    press(&mut edit, 4);
    assert_eq!(shown(&edit), "|one two");
    // The last one stays.
    press(&mut edit, 0);
    assert_eq!(shown(&edit), "|one two");
}

#[test]
fn letters_being_composed_are_one_step_with_what_they_become() {
    let mut edit = edit("ab|");
    edit.compose("k");
    edit.compose("か");
    assert_eq!((edit.text(), edit.composed()), ("abか", Some(SourceByte(2)..SourceByte(5))));
    edit.end_compose("日");
    assert_eq!((edit.text(), edit.composed()), ("ab日", None));
    edit.undo();
    assert_eq!(edit.text(), "ab");
    // Given up: as if nothing was typed.
    edit.compose("k");
    edit.end_compose("");
    assert_eq!(edit.text(), "ab");
    assert!(!edit.can_undo() && !edit.is_changed());
}

#[test]
fn composing_over_a_selection_goes_around_it_as_typing_does() {
    let mut edit = edit("word");
    edit.set_carets([Caret::selecting(SourceByte(0), SourceByte(4))]);
    edit.compose("(");
    edit.end_compose("(");
    assert_eq!(shown(&edit), "(«word»|)");
}

#[test]
fn saved_and_changed_and_undone_back() {
    let mut edit = edit("a|");
    assert!(!edit.is_changed());
    edit.type_text("b");
    assert!(edit.is_changed());
    edit.mark_saved();
    edit.type_text("c");
    assert!(edit.is_changed());
    edit.undo();
    assert_eq!((edit.text(), edit.is_changed()), ("ab", false), "undo comes back to what was saved");
    edit.undo();
    assert_eq!((edit.text(), edit.is_changed()), ("a", true));
    edit.redo();
    assert!(!edit.is_changed());
}

#[test]
fn an_edit_from_code_moves_the_carets_with_their_letters() {
    let mut edit = edit("one two| three");
    edit.edit([(SourceByte(8)..SourceByte(13), "3"), (SourceByte(0)..SourceByte(3), "1")]).unwrap();
    assert_eq!(shown(&edit), "1 two| 3");
    edit.undo();
    assert_eq!(shown(&edit), "one two| three");
}

#[test]
fn an_edit_from_code_that_cannot_be_says_why_and_changes_nothing() {
    let mut edit = edit("añb|");
    assert_eq!(edit.edit([(SourceByte(0)..SourceByte(2), "")]), Err(EditError::NoSuchPlace(SourceByte(0)..SourceByte(2))));
    assert_eq!(edit.edit([(SourceByte(0)..SourceByte(9), "")]), Err(EditError::NoSuchPlace(SourceByte(0)..SourceByte(9))));
    let overlap = edit.edit([(SourceByte(0)..SourceByte(3), "x"), (SourceByte(1)..SourceByte(4), "y")]);
    assert_eq!(overlap, Err(EditError::Overlap(SourceByte(1)..SourceByte(4))));
    assert_eq!(overlap.unwrap_err().to_string(), "the edit at bytes 1..4 starts inside the one before it: two edits cannot change the same letters");
    assert_eq!(shown(&edit), "añb|");
}

#[test]
fn lines_keep_their_own_line_ends_when_they_move() {
    check("one|\r\ntwo\nthree", EditCommand::MoveLinesDown, "two\r\none|\nthree");
    check("one\r\ntwo\nthree|", EditCommand::MoveLinesUp, "one\r\nthree|\ntwo");
}

#[test]
fn typed_and_pasted_lines_end_as_the_texts_own() {
    let mut edit = edit("one\r\ntwo|");
    edit.type_text("\n");
    edit.paste("a\nb", None);
    assert_eq!(edit.text(), "one\r\ntwo\r\na\r\nb");
}

#[test]
fn a_wide_text_is_walked_by_whole_letters() {
    check("👨‍👩🏽‍👧‍👦|", EditCommand::Delete(Move::Left), "|");
    check("|🇧🇬a", EditCommand::Move(Move::Right), "🇧🇬|a");
}

#[test]
fn lines_and_columns_are_counted_from_zero() {
    let edit = edit("one\n\ttwo|");
    let head = edit.main_caret().head();
    assert_eq!((edit.line_of(head), edit.column_of(head)), (1, 7));
    assert_eq!((edit.line_start(0), edit.line_start(1), edit.line_start(99)), (SourceByte(0), SourceByte(4), SourceByte(4)));
}

#[test]
fn the_same_word_is_never_a_part_of_a_letter() {
    let select_all = |text: &str, from: usize, to: usize| {
        let mut edit = TextEdit::new(text.to_string());
        edit.set_carets([Caret::selecting(SourceByte(from), SourceByte(to))]);
        edit.run(EditCommand::SelectAllMatches, &mut MonospaceRows::default());
        edit.carets().len()
    };
    assert_eq!(select_all("e e\u{301} e", 0, 1), 2, "not the `e` under an accent");
    assert_eq!(select_all("a\nb\r\nc\n", 1, 2), 2, "not the second half of a Windows line end");
}
