//! The docs of gogo that the program carries against the files they are made
//! of: the cards and the cookbook.

use std::path::Path;

/// The words a card is of: its own by its file (`prop/wrap.md`), and those its
/// first line adds (`<!-- also: property padding_left -->`).
fn words_of<'t>(path: &str, text: &'t str) -> (Vec<String>, &'t str) {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    let name: &str = file.trim_end_matches(".md");
    let sorts: &[&str] = match folder {
        "" => &["line"],
        "keyword" => &["line", "state"],
        "prop" => &["property", "step"],
        "event" => &["event"],
        _ => panic!("no word has its page in docs/cards/{folder}"),
    };
    let mut words: Vec<String> = sorts.iter().map(|sort| format!("{sort} {name}")).collect();
    let Some((also, text)) = text.strip_prefix("<!-- also: ").and_then(|rest| rest.split_once(" -->\n")) else { return (words, text) };
    words.extend(also.split(", ").map(str::to_string));
    (words, text)
}

/// Every card, by its path in `docs/cards`.
fn cards(folder: &Path, under: &str, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())).map(|entry| entry.expect("an entry")) {
        let name: String = format!("{under}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            cards(&entry.path(), &format!("{name}/"), out);
        } else {
            out.push((name, std::fs::read_to_string(entry.path()).expect("a text").replace("\r\n", "\n")));
        }
    }
}

/// The questions of the cookbook with their answers.
fn answers(cookbook: &str) -> Vec<(String, String)> {
    let mut answers: Vec<(String, String)> = Vec::new();
    // A heading in a block of code is a comment of that code. Further in than 3
    // spaces the marks are of a text in an example.
    let mut is_in_block: bool = false;
    let mut is_in_answer: bool = false;
    for line in cookbook.lines() {
        is_in_block ^= line.trim_start().starts_with("```") && !line.starts_with("    ");
        if let Some(question) = line.strip_prefix("## ").filter(|_| !is_in_block) {
            answers.push((question.to_string(), String::new()));
            is_in_answer = true;
        } else if line.starts_with("# ") && !is_in_block {
            is_in_answer = false;
        } else if line == "---" && !is_in_block {
            // The line between two parts of the cookbook.
        } else if let Some((_, answer)) = answers.last_mut().filter(|_| is_in_answer) {
            answer.push_str(line);
            answer.push('\n');
        }
    }
    answers
}

/// `assets/gogo-docs.md` is the cards of `docs/cards` and the questions of
/// `docs/COOKBOOK.md`, one after the other. To write it again after one
/// changed, run this test with `STORVALD_WRITE_DOCS=1` set.
///
/// Needed because the program carries this copy: the docs beside a file would
/// else say what a card said once.
#[test]
fn the_carried_docs_are_the_cards_and_the_cookbook() {
    let own: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<(String, String)> = Vec::new();
    cards(&own.join("../../docs/cards"), "", &mut found);
    found.sort();
    let mut book: String = "<!-- Made of docs/cards and docs/COOKBOOK.md by tests/gogo_docs_copy.rs: change those, then run it with STORVALD_WRITE_DOCS=1. -->\n".to_string();
    let mut add = |head: &str, text: &str| book.push_str(&format!("\n<!-- {head} -->\n{}\n", text.trim()));
    for (path, text) in &found {
        if path.starts_with('_') {
            add(&format!("chapter {}", path.trim_end_matches(".md")), text);
        } else {
            let (words, text) = words_of(path, text);
            add(&words.join(", "), text);
        }
    }
    let cookbook: String = std::fs::read_to_string(own.join("../../docs/COOKBOOK.md")).expect("the cookbook").replace("\r\n", "\n");
    let answers: Vec<(String, String)> = answers(&cookbook);
    assert!(answers.len() > 130, "{}", answers.len());
    for (question, answer) in &answers {
        // The other docs are on the web.
        add(&format!("question {question}"), &answer.replace("](assets.md", "](https://github.com/nokola/storvald/blob/main/docs/assets.md"));
    }
    assert_carried(&own.join("assets/gogo-docs.md"), &book, "docs/cards or docs/COOKBOOK.md");
}

/// `assets/gogo-docs-files.md` is the `.gogo` files of `docs/examples`, one after
/// the other. To write it again after one changed: as the docs' copy, above.
///
/// Needed because an example in the docs `uses` them, and the docs show what it
/// draws.
#[test]
fn the_carried_example_files_are_those_of_the_docs() {
    let own: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<(String, String)> = Vec::new();
    cards(&own.join("../../docs/examples"), "", &mut found);
    found.retain(|(path, _)| path.ends_with(".gogo"));
    found.sort();
    let mut files: String = "<!-- Made of docs/examples by tests/gogo_docs_copy.rs: change those, then run it with STORVALD_WRITE_DOCS=1. -->\n".to_string();
    for (path, text) in &found {
        files.push_str(&format!("\n<!-- {path} -->\n{}\n", text.trim()));
    }
    assert!(found.iter().any(|(path, _)| path == "styles/theme.gogo"), "{found:?}");
    assert_carried(&own.join("assets/gogo-docs-files.md"), &files, "docs/examples");
}

/// Fails when `file`, a copy that the program carries, is not `text`, made of
/// `of`; with `STORVALD_WRITE_DOCS=1` it is written first.
fn assert_carried(file: &Path, text: &str, of: &str) {
    if std::env::var_os("STORVALD_WRITE_DOCS").is_some() {
        std::fs::write(file, text).expect("written");
    }
    assert!(std::fs::read_to_string(file).is_ok_and(|carried| carried.replace("\r\n", "\n") == text), "{} is older than {of}: run this test with STORVALD_WRITE_DOCS=1", file.display());
}
