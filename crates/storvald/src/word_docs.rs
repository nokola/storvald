//! What each word of gogo's does, a page a word: what the docs under a `.gogo`
//! file's page show (`file_page::docs`).
//!
//! The pages are the cards of the repository's `docs/cards`, in one file that
//! the program carries. `tests/word_docs_copy.rs` writes it, and fails while a
//! card says something else or a word has none.

use turbodot::gogo::{GogoWord, WordSort};

/// Every page: `<!-- property padding, property padding_left -->`, the words it
/// is of, then what it says.
const BOOK: &str = include_str!("../assets/gogo-words.md");

/// What stands before the words of a page.
const HEAD: &str = "\n<!-- ";

/// The page of `word`, in Markdown: what it does in a line of plain words, an
/// example, then all that its card says. Its words of gogo's lead to their pages
/// (`word_of_address`).
///
/// The example comes that early so that it shows in a low pane too.
///
/// Returns `None` when it has no card, which a test forbids.
pub fn page_of(word: GogoWord) -> Option<String> {
    let card: &str = card_of(word)?;
    let (example, rest) = example_and_rest(card);
    let page: String = format!("{}\n\n{example}{rest}", word.explained());
    Some(with_links(&page, word))
}

/// What the card of `word` says. A card can be of more words than one:
/// `padding_left` is on the one of `padding`.
fn card_of(word: GogoWord) -> Option<&'static str> {
    let name: String = word.to_string();
    BOOK.split(HEAD).skip(1).find_map(|page| page.split_once(" -->\n").filter(|(words, _)| words.split(", ").any(|own| own == name)).map(|(_, text)| text))
}

/// The first example of `card` with an empty line after it, and the card
/// without it. A sentence that ends in `:` keeps its example under it: then
/// there is none.
fn example_and_rest(card: &str) -> (&str, String) {
    let whole = || ("", card.to_string());
    let Some(start) = card.find("```gogo\n") else { return whole() };
    let Some(end) = card[start..].find("\n```\n").map(|end| start + end + "\n```\n".len()) else { return whole() };
    if card[..start].trim_end().ends_with(':') {
        return whole();
    }
    let after: &str = card[end..].trim_start_matches('\n');
    (&card[start..end], format!("\n{}\n\n{after}", card[..start].trim_end()))
}

/// `text`, a page, with each word of gogo's in it that stands as code
/// (`` `padding=` ``) a link to that word's page, once: `word:property/padding`.
/// `own`: the word the page is of, no link.
fn with_links(text: &str, own: GogoWord) -> String {
    let mut linked: Vec<GogoWord> = vec![own];
    let mut out: String = String::with_capacity(text.len() + 512);
    let mut is_in_block: bool = false;
    for line in text.split_inclusive('\n') {
        let is_fence: bool = line.trim_start().starts_with("```");
        is_in_block ^= is_fence;
        if is_in_block || is_fence {
            out.push_str(line);
            continue;
        }
        // Every second piece is code. An odd number of marks: the last is none.
        let pieces: Vec<&str> = line.split('`').collect();
        for (at, piece) in pieces.iter().enumerate() {
            if at % 2 == 0 || at + 1 == pieces.len() {
                out.push_str(if at % 2 == 0 { "" } else { "`" });
                out.push_str(piece);
                continue;
            }
            match word_in_code(piece).filter(|word| !linked.contains(word)) {
                Some(word) => {
                    linked.push(word);
                    out.push_str(&format!("[`{piece}`]({})", address_of(word)));
                }
                None => out.push_str(&format!("`{piece}`")),
            }
        }
    }
    out
}

/// The address of a link to the page of `word`.
fn address_of(word: GogoWord) -> String {
    format!("word:{}", word.to_string().replacen(' ', "/", 1))
}

/// The word that `address`, a link's, leads to the page of.
pub fn word_of_address(address: &str) -> Option<GogoWord> {
    let name: String = address.strip_prefix("word:")?.replacen('/', " ", 1);
    GogoWord::every().find(|word| word.to_string() == name)
}

/// The word of gogo's that `code`, a piece of a page, says: `padding=`,
/// `padding=6`, `on:change=`, `Label`, `when`.
fn word_in_code(code: &str) -> Option<GogoWord> {
    let find = |sorts: &[WordSort], word: &str| sorts.iter().find_map(|sort| GogoWord::find(*sort, word));
    if let Some(event) = code.strip_prefix("on:") {
        return find(&[WordSort::Event], event.trim_end_matches('='));
    }
    match code.split_once('=') {
        Some((property, _)) => find(&[WordSort::Property, WordSort::Step], property),
        None => find(&[WordSort::Line, WordSort::State, WordSort::Property, WordSort::Event, WordSort::Part], code),
    }
}

/// What the page says a word is, beside its name. Nothing for a control and a
/// keyword: their pages show it.
pub fn sort_in_words(sort: WordSort) -> &'static str {
    match sort {
        WordSort::Line => "",
        WordSort::Property => "property",
        WordSort::Event => "event",
        WordSort::Step => "in an anim",
        WordSort::State => "state",
        WordSort::Part => "part of a text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(sort: WordSort, word: &str) -> GogoWord {
        GogoWord::find(sort, word).expect("a word of gogo's")
    }

    #[test]
    fn each_word_has_a_page() {
        for word in GogoWord::every() {
            let page: String = page_of(word).unwrap_or_else(|| panic!("`{word}` has no page"));
            assert!(page.len() > word.explained().len() + 80 && page.matches("```").count().is_multiple_of(2), "{page}");
        }
        let card = |own: &str| card_of(word(WordSort::Property, own));
        assert_eq!(card("padding"), card("padding_left"));
        let page: String = page_of(word(WordSort::Property, "padding_left")).unwrap();
        assert!(page.starts_with("The room inside it, at its left edge.\n\n```gogo\n"), "its own line, not that of `padding`: {page}");
    }

    #[test]
    fn a_page_starts_with_its_example() {
        let (example, rest) = example_and_rest("One.\n\n```gogo\nLabel a\n```\n\nTwo.\n\n```gogo\nLabel b\n```\n");
        assert_eq!((example, rest.as_str()), ("```gogo\nLabel a\n```\n", "\nOne.\n\nTwo.\n\n```gogo\nLabel b\n```\n"));
        for card in ["So:\n\n```gogo\nLabel a\n```\n", "No example.\n"] {
            assert_eq!(example_and_rest(card), ("", card.to_string()));
        }
    }

    #[test]
    fn a_page_leads_to_the_words_in_it() {
        let own: GogoWord = word(WordSort::Property, "clip_text");
        let text: &str = "Not `clip_text=`. A `Label` with `wrap=true` or `wrap=`, on `on:change=`, `hovered`, a `Label`, `none`.\n```gogo\n`Label`\n```\nA lone ` stays.";
        let linked: String = with_links(text, own);
        assert_eq!(linked, "Not `clip_text=`. A [`Label`](word:line/Label) with [`wrap=true`](word:property/wrap) or `wrap=`, on [`on:change=`](word:event/change), [`hovered`](word:state/hovered), a `Label`, `none`.\n```gogo\n`Label`\n```\nA lone ` stays.");
        for word in GogoWord::every() {
            assert_eq!(word_of_address(&address_of(word)), Some(word));
        }
    }
}
