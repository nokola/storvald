//! Ctrl+F over every page of the docs (`gogo_docs`): the pages that say some
//! words, and the page that lists them.

use std::collections::HashMap;
use std::fmt::Write;
use std::ops::Range;
use std::sync::LazyLock;

use turbodot::gogo::GogoWord;
use turbodot::gogo::find_any_case;

use crate::code_fences::{CodeFences, MarkdownLine};
use crate::gogo_docs::{DocsPage, address, pages, sort_in_words};

/// How much of a line the list shows, in letters: the rest is cut, on both sides
/// of the words.
const LINE_LETTERS: usize = 110;

/// A page as a person reads it.
struct Plain {
    page: DocsPage,
    /// What it is called; for a card of more words than one, each of them.
    names: Vec<(DocsPage, String)>,
    /// A line for each paragraph, each item of a list and each line of an
    /// example, with none of Markdown's marks.
    lines: Vec<String>,
}

/// Every page with a text of its own: Home and the list of the questions say
/// what others are called.
///
/// Made once, at the first words looked for.
static PLAIN: LazyLock<Vec<Plain>> = LazyLock::new(|| {
    let words: HashMap<String, GogoWord> = GogoWord::every().map(|word| (word.to_string(), word)).collect();
    let mut question: usize = 0;
    pages().filter_map(|(of, text)| {
        let of_words: Vec<GogoWord> = of.split(", ").filter_map(|name| words.get(name).copied()).collect();
        let pages: Vec<DocsPage> = if of.starts_with("question ") {
            question += 1;
            vec![DocsPage::Answer(question - 1)]
        } else if of_words.is_empty() {
            vec![DocsPage::at(&format!("docs:{}", of.strip_prefix("chapter ")?)).filter(|page| page.text().is_some())?]
        } else {
            of_words.iter().copied().map(DocsPage::Word).collect()
        };
        let mut lines: Vec<String> = of_words.iter().map(|word| with_no_marks(word.explained())).take(1).collect();
        lines.extend(plain_lines(text));
        Some(Plain { page: pages[0], names: pages.into_iter().map(|page| (page, page.title())).collect(), lines })
    }).collect()
});

/// A page that says the words looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub page: DocsPage,
    /// The first line with the words, and where they are in it. A page that is
    /// only called so: its first line, and none.
    line: &'static str,
    at: Option<Range<usize>>,
    /// Its name has them.
    is_name: bool,
}

/// The pages that say `words`, big and small letters taken as the same: those
/// that are called so first, each kind in the order of the book.
///
/// `shown`: the page that shows, left out.
pub fn find(words: &str, shown: Option<DocsPage>) -> Vec<Found> {
    if words.trim().is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Found> = PLAIN.iter().filter(|plain| shown.is_none_or(|shown| plain.names.iter().all(|(page, _)| *page != shown))).filter_map(|plain| {
        let named: Option<DocsPage> = plain.names.iter().find(|(_, name)| find_any_case(name, words, 0).is_some()).map(|(page, _)| *page);
        let line: Option<(&'static str, Range<usize>)> = plain.lines.iter().find_map(|line| Some((line.as_str(), find_any_case(line, words, 0)?)));
        if named.is_none() && line.is_none() {
            return None;
        }
        let (line, at): (&'static str, Option<Range<usize>>) = line.map_or((plain.lines.first().map_or("", String::as_str), None), |(line, at)| (line, Some(at)));
        Some(Found { page: named.unwrap_or(plain.page), line, at, is_name: named.is_some() })
    }).collect();
    found.sort_by_key(|found| !found.is_name);
    found
}

/// The page, in Markdown, that lists `found`: a link to each, and the line of it
/// that has the words.
pub fn list_of(found: &[Found]) -> String {
    let mut list: String = String::new();
    for Found { page, line, at, .. } in found {
        let sort: &str = if let DocsPage::Word(GogoWord { sort, .. }) = page { sort_in_words(*sort) } else { "" };
        let sort: String = if sort.is_empty() { String::new() } else { format!(" ({sort})") };
        let _ = writeln!(list, "- [{}]({}){sort}\\\n  {}", as_words(&page.title()), address(*page), as_words(&cut(line, at.clone())));
    }
    list
}

/// `line` with "…" in the place of what is over `LINE_LETTERS`: a part of what
/// is before the words `at`, then what is after them.
fn cut(line: &str, at: Option<Range<usize>>) -> String {
    let letters: usize = line.chars().count();
    if letters <= LINE_LETTERS {
        return line.to_string();
    }
    let before: usize = at.map_or(0, |at| line[..at.start].chars().count());
    // A third of it before the words, more when they are near the line's end.
    let from: usize = before.saturating_sub(LINE_LETTERS / 3).min(letters - LINE_LETTERS);
    let part: String = line.chars().skip(from).take(LINE_LETTERS).collect();
    // Whole words alone, but for the ends of the line.
    let start: usize = if from == 0 { 0 } else { part.find(' ').map_or(0, |space| space + 1) };
    let end: usize = if from + LINE_LETTERS >= letters { part.len() } else { part.rfind(' ').filter(|space| *space > start).unwrap_or(part.len()) };
    format!("{}{}{}", if from == 0 { "" } else { "… " }, &part[start..end], if from + LINE_LETTERS >= letters { "" } else { " …" })
}

/// `text` as Markdown that shows each of its letters.
fn as_words(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len() + 8), |mut out, letter| {
        if letter.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(letter);
        out
    })
}

/// The lines of `text`, Markdown, as a person reads them (`Plain::lines`).
fn plain_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut fences: CodeFences<'_> = CodeFences::default();
    // The next line goes on with the paragraph before it.
    let mut goes_on: bool = false;
    for line in text.lines() {
        let own: &str = line.trim();
        match fences.read(line) {
            MarkdownLine::Words => {}
            MarkdownLine::Fence => {
                goes_on = false;
                continue;
            }
            MarkdownLine::Code => {
                if !own.is_empty() {
                    lines.push(own.to_string());
                }
                continue;
            }
        }
        // An empty line, or the one under the head of a table.
        if own.is_empty() || own.starts_with("|--") || own.starts_with("|:-") || own == "---" {
            goes_on = false;
            continue;
        }
        let item: Option<&str> = own.strip_prefix("- ").or_else(|| own.split_once(". ").filter(|(number, _)| number.bytes().all(|digit| digit.is_ascii_digit())).map(|(_, words)| words));
        let is_whole: bool = own.starts_with(['#', '|']);
        let words: String = if own.starts_with('|') { own.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>().join(", ") } else { item.unwrap_or(own).trim_start_matches(['#', '>']).trim_start().to_string() };
        let words: String = with_no_marks(&words);
        match lines.last_mut().filter(|_| goes_on && !is_whole && item.is_none()) {
            Some(before) => {
                before.push(' ');
                before.push_str(&words);
            }
            None => lines.push(words),
        }
        goes_on = !is_whole;
    }
    lines
}

/// `words`, a part of a paragraph, with no marks for code and bold, and the
/// words of a link alone.
fn with_no_marks(words: &str) -> String {
    let mut out: String = String::with_capacity(words.len());
    // Every second piece is code: its letters are no marks.
    for (at, piece) in words.split('`').enumerate() {
        if at % 2 == 1 {
            out.push_str(piece);
            continue;
        }
        let mut rest: &str = piece;
        while let Some(at) = rest.find("**").into_iter().chain(rest.find('[')).chain(rest.find("](")).min() {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            rest = match rest.strip_prefix("](") {
                Some(address) => address.split_once(')').map_or("", |(_, after)| after),
                None => rest.strip_prefix("**").or_else(|| rest.strip_prefix('[')).unwrap_or_default(),
            };
        }
        out.push_str(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbodot::gogo::WordSort;

    #[test]
    fn a_page_is_read_as_a_person_does() {
        let text: &str = "# Title\nOne `code` line\nthat **goes** on, [here](docs:home).\n\n- An item\n  with more\n- `[a]` too\n\n```gogo\nLabel a {\n\n    text=rich\"\"\"\n        - b\n        ```\n        - c\n        ```\"\"\"\n```\n| Word | Does |\n|---|---|\n| `x` | sits **there** |\n1. First";
        assert_eq!(plain_lines(text), ["Title", "One code line that goes on, here.", "An item with more", "[a] too", "Label a {", "text=rich\"\"\"", "- b", "```", "- c", "```\"\"\"", "Word, Does", "x, sits there", "First"]);
    }

    /// Red when a page is not found by a word of its text, of its name or of the
    /// name of another word on its card; when the one that shows is counted; or
    /// when a page called so is not first.
    #[test]
    fn words_are_found_in_every_page() {
        let word = |sort: WordSort, word: &str| DocsPage::Word(GogoWord::find(sort, word).expect("a word of gogo's"));
        let of = |words: &str, shown: Option<DocsPage>| find(words, shown).into_iter().map(|found| found.page).collect::<Vec<_>>();
        let scroll: Vec<DocsPage> = of("SCROLL", None);
        assert!(scroll.len() > 20 && scroll.contains(&DocsPage::Word(GogoWord::find(WordSort::Line, "List").unwrap())), "{scroll:?}");
        assert_eq!(scroll[0], word(WordSort::Line, "Scroll"), "called so");
        assert_eq!(of("scroll", Some(word(WordSort::Line, "Scroll"))).len(), scroll.len() - 1);
        assert_eq!(of("padding_l", None)[0], word(WordSort::Property, "padding_left"));
        assert_eq!(of("padding", Some(word(WordSort::Property, "padding_left"))).len(), of("padding", None).len() - 1, "they share a card");
        assert!(of("how do i create a button", None).contains(&DocsPage::Answer(0)));
        assert_eq!((of("word:line/", None).len(), of("", None).len(), of("  ", None).len(), of("zzqzz", None).len()), (0, 0, 0, 0));
        for Plain { page, lines, .. } in PLAIN.iter() {
            assert!(!lines.is_empty(), "{page:?}");
        }
        assert!(find("scroll", None).iter().all(|found| DocsPage::at(&address(found.page)) == Some(found.page)));
    }

    #[test]
    fn a_long_line_is_cut_around_the_words() {
        assert_eq!(cut("short", None), "short");
        let long: String = format!("{}here {}", "before ".repeat(30), "after ".repeat(40));
        let at: usize = long.find("here").unwrap();
        let shown: String = cut(&long, Some(at..at + 4));
        assert!(shown.starts_with("… before ") && shown.contains(" here after") && shown.ends_with("after …") && shown.chars().count() <= LINE_LETTERS + 4, "{shown}");
        assert!(cut(&long, None).starts_with("before "));
        assert!(cut(&long, Some(long.len() - 6..long.len())).ends_with("after "));
    }

    #[test]
    fn the_list_leads_to_each_page() {
        let found: Vec<Found> = find("clip_text", None);
        let list: String = list_of(&found);
        assert!(list.starts_with("- [clip\\_text](word:property/clip_text) (property)\\\n  "), "{list}");
        assert_eq!(list.lines().count(), 2 * found.len());
    }
}
