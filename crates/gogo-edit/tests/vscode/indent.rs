//! `textModel.test.ts`, its guesses: how a text is indented.

use gogo_edit::Indent;

/// The width VS Code guesses.
#[derive(Clone, Copy)]
enum Size {
    /// None: the one given stays.
    Any,
    Is(usize),
    /// One, when the text is indented with spaces.
    WithSpaces(usize),
}

#[track_caller]
fn guess(is_spaces: Option<bool>, size: Size, lines: &[&str], what: &str) {
    let text: String = lines.join("\n");
    for unless_known in [Indent { width: 13370, is_tabs: false }, Indent { width: 13371, is_tabs: true }] {
        let is_tabs: bool = is_spaces.map_or(unless_known.is_tabs, |is_spaces| !is_spaces);
        let width: usize = match size {
            Size::Any => unless_known.width,
            Size::Is(width) => width,
            Size::WithSpaces(width) => if is_tabs { unless_known.width } else { width },
        };
        assert_eq!(Indent::of(&text, unless_known), Indent { width, is_tabs }, "{what}");
    }
}

#[test]
fn guess_indentation_1() {
    guess(None, Size::Any, &["x", "x", "x", "x", "x", "x", "x"], "no clues");
    guess(Some(false), Size::Any, &["\tx", "x", "x", "x", "x", "x", "x"], "no spaces, 1xTAB");
    guess(Some(true), Size::Is(2), &["  x", "x", "x", "x", "x", "x", "x"], "1x2");
    guess(Some(false), Size::Any, &["\tx", "\tx", "\tx", "\tx", "\tx", "\tx", "\tx"], "7xTAB");
    guess(None, Size::WithSpaces(2), &["\tx", "  x", "\tx", "  x", "\tx", "  x", "\tx", "  x"], "4x2, 4xTAB");
    guess(Some(false), Size::Any, &["\tx", " x", "\tx", " x", "\tx", " x", "\tx", " x"], "4x1, 4xTAB");
    guess(Some(false), Size::Any, &["\tx", "\tx", "  x", "\tx", "  x", "\tx", "  x", "\tx", "  x"], "4x2, 5xTAB");
    guess(Some(false), Size::Any, &["\tx", "\tx", "x", "\tx", "x", "\tx", "x", "\tx", "  x"], "1x2, 5xTAB");
    guess(Some(false), Size::Any, &["\tx", "\tx", "x", "\tx", "x", "\tx", "x", "\tx", "    x"], "1x4, 5xTAB");
    guess(Some(false), Size::Any, &["\tx", "\tx", "x", "\tx", "x", "\tx", "  x", "\tx", "    x"], "1x2, 1x4, 5xTAB");
    guess(None, Size::Any, &["x", " x", " x", " x", " x", " x", " x", " x"], "7x1 - 1 space is never guessed as an indentation");
    guess(Some(true), Size::Any, &["x", "          x", " x", " x", " x", " x", " x", " x"], "1x10, 6x1");
    guess(None, Size::Any, &["", "  ", "    ", "      ", "        ", "          ", "            ", "              "], "whitespace lines don't count");
    guess(Some(true), Size::Is(3), &["x", "   x", "   x", "    x", "x", "   x", "   x", "    x", "x", "   x", "   x", "    x"], "6x3, 3x4");
    guess(Some(true), Size::Is(5), &["x", "     x", "     x", "    x", "x", "     x", "     x", "    x", "x", "     x", "     x", "    x"], "6x5, 3x4");
    guess(Some(true), Size::Is(7), &["x", "       x", "       x", "     x", "x", "       x", "       x", "    x", "x", "       x", "       x", "    x"], "6x7, 1x5, 2x4");
    guess(Some(true), Size::Is(2), &["x", "  x", "  x", "  x", "  x", "x", "  x", "  x", "  x", "  x"], "8x2");
    guess(Some(true), Size::Is(2), &["x", "  x", "  x", "x", "  x", "  x", "x", "  x", "  x", "x", "  x", "  x"], "8x2");
    guess(Some(true), Size::Is(2), &["x", "  x", "    x", "x", "  x", "    x", "x", "  x", "    x", "x", "  x", "    x"], "4x2, 4x4");
    guess(Some(true), Size::Is(2), &["x", "  x", "  x", "    x", "x", "  x", "  x", "    x", "x", "  x", "  x", "    x"], "6x2, 3x4");
    guess(Some(true), Size::Is(2), &["x", "  x", "  x", "    x", "    x", "x", "  x", "  x", "    x", "    x"], "4x2, 4x4");
    guess(Some(true), Size::Is(2), &["x", "  x", "    x", "    x", "x", "  x", "    x", "    x"], "2x2, 4x4");
    guess(Some(true), Size::Is(4), &["x", "    x", "    x", "x", "    x", "    x", "x", "    x", "    x", "x", "    x", "    x"], "8x4");
    guess(Some(true), Size::Is(2), &["x", "  x", "    x", "    x", "      x", "x", "  x", "    x", "    x", "      x"], "2x2, 4x4, 2x6");
    guess(Some(true), Size::Is(2), &["x", "  x", "    x", "    x", "      x", "      x", "        x"], "1x2, 2x4, 2x6, 1x8");
    guess(Some(true), Size::Is(4), &["x", "    x", "    x", "    x", "     x", "        x", "x", "    x", "    x", "    x", "     x", "        x"], "6x4, 2x5, 2x8");
    guess(Some(true), Size::Is(4), &["x", "    x", "    x", "    x", "     x", "        x", "        x"], "3x4, 1x5, 2x8");
    guess(Some(true), Size::Is(4), &["x", "x", "    x", "    x", "     x", "        x", "        x", "x", "x", "    x", "    x", "     x", "        x", "        x"], "6x4, 2x5, 4x8");
    guess(Some(true), Size::Is(3), &["x", " x", " x", " x", " x", " x", "x", "   x", "    x", "    x"], "5x1, 2x0, 1x3, 2x4");
    guess(Some(false), Size::Any, &["\t x", " \t x", "\tx"], "mixed whitespace 1");
    guess(Some(false), Size::Any, &["\tx", "\t    x"], "mixed whitespace 2");
}

#[test]
fn issue_44991_wrong_indentation_size_auto_detection() {
    guess(Some(true), Size::Is(4), &["a = 10             # 0 space indent", "b = 5              # 0 space indent", "if a > 10:         # 0 space indent", "    a += 1         # 4 space indent      delta 4 spaces", "    if b > 5:      # 4 space indent", "        b += 1     # 8 space indent      delta 4 spaces", "        b += 1     # 8 space indent", "        b += 1     # 8 space indent", "# comment line 1   # 0 space indent      delta 8 spaces", "# comment line 2   # 0 space indent", "# comment line 3   # 0 space indent", "        b += 1     # 8 space indent      delta 8 spaces", "        b += 1     # 8 space indent", "        b += 1     # 8 space indent"], "");
}

#[test]
fn issue_55818_broken_indentation_detection() {
    guess(Some(true), Size::Is(2), &["", "/* REQUIRE */", "", "const foo = require ( 'foo' ),", "      bar = require ( 'bar' );", "", "/* MY FN */", "", "function myFn () {", "", "  const asd = 1,", "        dsa = 2;", "", "  return bar ( foo ( asd ) );", "", "}", "", "/* EXPORT */", "", "module.exports = myFn;", ""], "");
}

#[test]
fn issue_70832_broken_indentation_detection() {
    guess(Some(false), Size::Any, &["x", "x", "x", "x", "\tx", "\t\tx", "    x", "\t\tx", "\tx", "\t\tx", "\tx", "\tx", "\tx", "\tx", "x"], "");
}

#[test]
fn issue_62143_broken_indentation_detection() {
    guess(Some(true), Size::Is(2), &["x", "x", "  x", "  x"], "");
    guess(Some(true), Size::Is(2), &["x", "  - item2", "  - item3"], "");
}

#[test]
fn issue_84217_broken_indentation_detection() {
    guess(Some(true), Size::Is(4), &["def main():", "    print('hello')"], "");
    guess(Some(true), Size::Is(4), &["def main():", "    with open('foo') as fp:", "        print(fp.read())"], "");
}

#[test]
fn issue_65668_yaml_file_indented_with_2_spaces() {
    guess(Some(true), Size::Is(2), &["version: 2", "", "jobs:", "  build:", "    docker:", "      - circleci/golang:1.11", "", "  environment:", "    TEST_RESULTS: /tmp/test-results", "", "  steps:", "    - checkout", "    - run: mkdir -p $TEST_RESULTS", "", "    - restore_cache:", "        keys:", "          - v1-pkg-cache", "", "    - run:", "        name: dep ensure", "        command: dep ensure -v", "", "    - run:", "        name: Run unit tests", "        command: |", "          trap \"go-junit-report <${TEST_RESULTS}/go-test.out > ${TEST_RESULTS}/go-test-report.xml\" EXIT", "          go test -v ./... | tee ${TEST_RESULTS}/go-test.out", "", "    - run:", "        name: Build", "        command: go build -v", "", "    - save_cache:", "        key: v1-pkg-cache", "        paths:", "          - \"/go/pkg\"", "", "    - store_artifacts:", "        path: /tmp/test-results", "        destination: raw-test-output", "", "    - store_test_results:", "        path: /tmp/test-results"], "");
}
