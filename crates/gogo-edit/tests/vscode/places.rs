//! `editableTextModel.test.ts`: many places changed at once.

use crate::editor::{Editor, Place, sel};

/// `edits` change the lines `before` into `after`, in one step of undo.
#[track_caller]
fn check(before: &[&str], edits: &[(Place, &str)], after: &[&str]) {
    let mut e = Editor::new(&before.join("\n"));
    e.edit(edits);
    assert_eq!(e.text(), after.join("\n"));
    e.edit.undo();
    assert_eq!(e.text(), before.join("\n"));
    e.edit.redo();
    assert_eq!(e.text(), after.join("\n"));
}

#[test]
fn issue_19872_undo_is_funky() {
    check(&["something", " A", "", " B", "something else"], &[(sel(2, 1, 2, 2), ""), (sel(3, 1, 4, 2), "")], &["something", "A", "B", "something else"]);
}

#[test]
fn issue_19872_undo_is_funky_2() {
    check(&["something", "A", "B", "something else"], &[(sel(2, 1, 2, 1), " "), (sel(3, 1, 3, 1), "\n ")], &["something", " A", "", " B", "something else"]);
}

#[test]
fn insert_empty_text() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 1), "")], &["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn last_op_is_no_op() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 2), ""), (sel(4, 1, 4, 1), "")], &["y First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_text_without_newline_1() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 1), "foo ")], &["foo My First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_text_without_newline_2() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 3, 1, 3), " foo")], &["My foo First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_one_newline() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 4, 1, 4), "\n")], &["My ", "First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_text_with_one_newline() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 3, 1, 3), " new line\nNo longer")], &["My new line", "No longer First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_text_with_two_newlines() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 3, 1, 3), " new line\nOne more line in the middle\nNo longer")], &["My new line", "One more line in the middle", "No longer First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_text_with_many_newlines() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 3, 1, 3), "\n\n\n\n")], &["My", "", "", "", " First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn insert_multiple_newlines() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 3, 1, 3), "\n\n\n\n"), (sel(3, 15, 3, 15), "a\nb")], &["My", "", "", "", " First Line", "\t\tMy Second Line", "    Third Linea", "b", "", "1"]);
}

#[test]
fn delete_empty_text() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 1), "")], &["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn delete_text_from_one_line() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 2), "")], &["y First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn delete_text_from_one_line_2() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 3), "a")], &["a First Line", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn delete_all_text_from_a_line() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 1, 14), "")], &["", "\t\tMy Second Line", "    Third Line", "", "1"]);
}

#[test]
fn delete_text_from_two_lines() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 4, 2, 6), "")], &["My Second Line", "    Third Line", "", "1"]);
}

#[test]
fn delete_text_from_many_lines() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 4, 3, 5), "")], &["My Third Line", "", "1"]);
}

#[test]
fn delete_everything() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "1"], &[(sel(1, 1, 5, 2), "")], &[""]);
}

#[test]
fn two_unrelated_edits() {
    check(&["My First Line", "\t\tMy Second Line", "    Third Line", "", "123"], &[(sel(2, 1, 2, 3), "\t"), (sel(3, 1, 3, 5), "")], &["My First Line", "\tMy Second Line", "Third Line", "", "123"]);
}

#[test]
fn two_edits_on_one_line() {
    check(&["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\t<!@#fifth#@!>\t\t"], &[(sel(5, 3, 5, 7), ""), (sel(5, 12, 5, 16), "")], &["\t\tfirst\t    ", "\t\tsecond line", "\tthird line", "fourth line", "\t\tfifth\t\t"]);
}

#[test]
fn many_edits() {
    check(&["{\"x\" : 1}"], &[(sel(1, 2, 1, 2), "\n  "), (sel(1, 5, 1, 6), ""), (sel(1, 9, 1, 9), "\n")], &["{", "  \"x\": 1", "}"]);
}

#[test]
fn many_edits_reversed() {
    check(&["{", "  \"x\": 1", "}"], &[(sel(1, 2, 2, 3), ""), (sel(2, 6, 2, 6), " "), (sel(2, 9, 3, 1), "")], &["{\"x\" : 1}"]);
}

#[test]
fn replacing_newlines_1() {
    check(&["{", "\"a\": true,", "", "\"b\": true", "}"], &[(sel(1, 2, 2, 1), "\n\t"), (sel(2, 11, 4, 1), "\n\t")], &["{", "\t\"a\": true,", "\t\"b\": true", "}"]);
}

#[test]
fn replacing_newlines_2() {
    check(&["some text", "some more text", "now comes an empty line", "", "after empty line", "and the last line"], &[(sel(1, 5, 3, 1), " text\nsome more text\nsome more text"), (sel(3, 2, 4, 1), "o more lines\nasd\nasd\nasd"), (sel(5, 1, 5, 6), "zzzzzzzz"), (sel(5, 11, 6, 16), "1\n2\n3\n4")], &["some text", "some more text", "some more textno more lines", "asd", "asd", "asd", "zzzzzzzz empt1", "2", "3", "4ne"]);
}

#[test]
fn advanced_1() {
    check(&[" {       \"d\": [", "             null", "        ] /*comment*/", "        ,\"e\": /*comment*/ [null] }"], &[(sel(1, 1, 1, 2), ""), (sel(1, 3, 1, 10), "\n  "), (sel(1, 16, 2, 14), "\n    "), (sel(2, 18, 3, 9), "\n  "), (sel(3, 22, 4, 9), ""), (sel(4, 10, 4, 10), "\n  "), (sel(4, 28, 4, 28), "\n    "), (sel(4, 32, 4, 32), "\n  "), (sel(4, 33, 4, 34), "\n")], &["{", "  \"d\": [", "    null", "  ] /*comment*/,", "  \"e\": /*comment*/ [", "    null", "  ]", "}"]);
}

#[test]
fn advanced_simplified() {
    check(&["   abc", " ,def"], &[(sel(1, 1, 1, 4), ""), (sel(1, 7, 2, 2), ""), (sel(2, 3, 2, 3), "\n")], &["abc,", "def"]);
}

#[test]
fn issue_144() {
    check(&["package caddy", "", "func main() {", "\tfmt.Println(\"Hello World! :)\")", "}", ""], &[(sel(1, 1, 6, 1), "package caddy\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello World! :)\")\n}\n")], &["package caddy", "", "import \"fmt\"", "", "func main() {", "\tfmt.Println(\"Hello World! :)\")", "}", ""]);
}

#[test]
fn issue_2586_replacing_selected_end_of_line_with_newline_locks_up_the_document() {
    check(&["something", "interesting"], &[(sel(1, 10, 2, 1), "\n")], &["something", "interesting"]);
}

#[test]
fn issue_3980() {
    check(&["class A {", "    someProperty = false;", "    someMethod() {", "    this.someMethod();", "    }", "}"], &[(sel(1, 8, 1, 9), "\n"), (sel(3, 17, 3, 18), "\n"), (sel(3, 18, 3, 18), "    "), (sel(4, 5, 4, 5), "    ")], &["class A", "{", "    someProperty = false;", "    someMethod()", "    {", "        this.someMethod();", "    }", "}"]);
}

#[test]
fn touching_edits_two_inserts_at_the_same_position() {
    check(&["hello world"], &[(sel(1, 1, 1, 1), "a"), (sel(1, 1, 1, 1), "b")], &["abhello world"]);
}

#[test]
fn touching_edits_insert_and_replace_touching() {
    check(&["hello world"], &[(sel(1, 1, 1, 1), "b"), (sel(1, 1, 1, 3), "ab")], &["babllo world"]);
}

#[test]
fn touching_edits_two_touching_replaces() {
    check(&["hello world"], &[(sel(1, 1, 1, 2), "H"), (sel(1, 2, 1, 3), "E")], &["HEllo world"]);
}

#[test]
fn touching_edits_two_touching_deletes() {
    check(&["hello world"], &[(sel(1, 1, 1, 2), ""), (sel(1, 2, 1, 3), "")], &["llo world"]);
}

#[test]
fn touching_edits_insert_and_replace() {
    check(&["hello world"], &[(sel(1, 1, 1, 1), "H"), (sel(1, 1, 1, 3), "e")], &["Hello world"]);
}

#[test]
fn touching_edits_replace_and_insert() {
    check(&["hello world"], &[(sel(1, 1, 1, 3), "H"), (sel(1, 3, 1, 3), "e")], &["Hello world"]);
}
