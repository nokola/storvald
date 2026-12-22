//! The docs of gogo's words that the program carries against the cards they
//! are made of.
//!
//! Not in the crates.io package (`exclude` in Cargo.toml): it reads `docs/` at
//! the top of the repository, which a package does not carry.

use std::path::{Path, PathBuf};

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

/// Every card, by its path in `docs/cards`. One that starts with `_` is of no
/// word.
fn cards(folder: &Path, under: &str, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())).map(|entry| entry.expect("an entry")) {
        let name: String = format!("{under}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            cards(&entry.path(), &format!("{name}/"), out);
        } else if !name.starts_with('_') {
            out.push((name, std::fs::read_to_string(entry.path()).expect("a text").replace("\r\n", "\n")));
        }
    }
}

/// `assets/gogo-words.md` is the cards of `docs/cards`, one after the other. To
/// write it again after a card changed, run this test with
/// `STORVALD_WRITE_WORDS=1` set.
///
/// Needed because a crates.io package has no `docs/`: the program carries a
/// copy. The docs beside a file would else say what a card said once.
#[test]
fn the_carried_words_are_the_cards() {
    let own: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found: Vec<(String, String)> = Vec::new();
    cards(&own.join("../../docs/cards"), "", &mut found);
    found.sort();
    let mut book: String = "<!-- Made of docs/cards by tests/word_docs_copy.rs: change a card, then run it with STORVALD_WRITE_WORDS=1. -->\n".to_string();
    for (path, text) in &found {
        let (words, text) = words_of(path, text);
        book.push_str(&format!("\n<!-- {} -->\n{}\n", words.join(", "), text.trim_end()));
    }
    let file: PathBuf = own.join("assets/gogo-words.md");
    if std::env::var_os("STORVALD_WRITE_WORDS").is_some() {
        std::fs::write(&file, &book).expect("written");
    }
    assert!(std::fs::read_to_string(&file).is_ok_and(|carried| carried.replace("\r\n", "\n") == book), "assets/gogo-words.md is older than docs/cards: run this test with STORVALD_WRITE_WORDS=1");
}
