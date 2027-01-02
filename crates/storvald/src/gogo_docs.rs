//! The docs of gogo, a page a word: what shows under a `.gogo` file's page
//! (`file_page::docs`). `DocsPage::Home` leads to all of them, to whole pages to
//! copy and to the answers of the cookbook.
//!
//! The pages are the cards of the repository's `docs/cards` and the questions of
//! its `docs/COOKBOOK.md`, in one file that the program carries.
//! `tests/gogo_docs_copy.rs` writes it, and fails while they say something else.

use std::sync::LazyLock;

use turbodot::gogo::{GogoWord, WordSort};

/// Every page: what it is of, then what it says. `<!-- property padding,
/// property padding_left -->` is of two words, `<!-- chapter _values -->` of
/// none, `<!-- question How do I …? -->` the answer to that.
const BOOK: &str = include_str!("../assets/gogo-docs.md");

/// The `.gogo` files of `docs/examples`, each after its path: `<!--
/// styles/theme.gogo -->`.
const EXAMPLE_FILES: &str = include_str!("../assets/gogo-docs-files.md");

/// What stands before what a page is of.
const HEAD: &str = "\n<!-- ";

/// The chapter all others are reached from.
const HOME: &str = "_home";

/// The pages of the book: what each is of, and its text.
///
/// Found once, at the first page that shows: the book is 450 KB.
static PAGES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| BOOK.split(HEAD).skip(1).filter_map(|page| page.split_once(" -->\n")).collect());

pub(crate) fn pages() -> impl Iterator<Item = (&'static str, &'static str)> {
    PAGES.iter().copied()
}

/// What the file at `path` says, one of `docs/examples` that the docs' examples
/// use: `styles/theme.gogo`.
pub(crate) fn file_of_docs(path: &str) -> Option<&'static str> {
    static FILES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| EXAMPLE_FILES.split(HEAD).skip(1).filter_map(|file| file.split_once(" -->\n")).collect());
    FILES.iter().find(|(at, _)| *at == path).map(|(_, text)| *text)
}

/// The questions of the cookbook, in its order, with their answers.
fn questions() -> impl Iterator<Item = (&'static str, &'static str)> {
    pages().filter_map(|(of, text)| Some((of.strip_prefix("question ")?, text)))
}

/// A page of the docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocsPage {
    /// Every word in groups, and the ways to the rest.
    Home,
    Word(GogoWord),
    /// The questions of the cookbook.
    Questions,
    /// The answer to one, by its place among them.
    Answer(usize),
    /// A page of no word: a whole page to copy, or what more than one word
    /// has to do with. By its card's name (`_values`).
    Chapter(&'static str),
}

impl DocsPage {
    /// The page that `address`, a link's, leads to. `None`: it leads elsewhere.
    pub fn at(address: &str) -> Option<DocsPage> {
        if let Some(word) = word_of_address(address) {
            return Some(DocsPage::Word(word));
        }
        match address.strip_prefix("docs:")? {
            "home" => Some(DocsPage::Home),
            "questions" => Some(DocsPage::Questions),
            other => match other.strip_prefix("question/") {
                Some(at) => at.parse().ok().filter(|at| questions().nth(*at).is_some()).map(DocsPage::Answer),
                None => pages().find_map(|(of, _)| of.strip_prefix("chapter ").filter(|name| *name == other)).map(DocsPage::Chapter),
            },
        }
    }

    /// What it is called, over its text.
    pub fn title(self) -> String {
        match self {
            DocsPage::Home => "gogo".to_string(),
            DocsPage::Word(word) if word.sort == WordSort::Event => format!("on:{}", word.word),
            DocsPage::Word(word) => word.word.to_string(),
            DocsPage::Questions => "How do I…?".to_string(),
            DocsPage::Answer(at) => questions().nth(at).map(|(question, _)| question.to_string()).unwrap_or_default(),
            DocsPage::Chapter(name) => titled(name).0.to_string(),
        }
    }

    /// What it says, in Markdown. Words of gogo's in it lead to their pages.
    ///
    /// Returns `None` when the book has no such page, which a test forbids.
    pub fn text(self) -> Option<String> {
        match self {
            DocsPage::Home => Some(with_links(&with_sentences(chapter(HOME)?), None)),
            DocsPage::Word(word) => page_of(word),
            DocsPage::Questions => Some(list_of_questions()),
            DocsPage::Answer(at) => questions().nth(at).map(|(_, answer)| with_links(answer, None)),
            DocsPage::Chapter(name) => Some(with_links(titled(name).1, None)),
        }
    }
}

/// The text of the card `name`, one of no word.
fn chapter(name: &str) -> Option<&'static str> {
    pages().find(|(of, _)| of.strip_prefix("chapter ") == Some(name)).map(|(_, text)| text)
}

/// The title of the chapter `name`, its first heading, and its text without
/// it. One that has no heading is called by its name (`_naming`: "naming").
fn titled(name: &'static str) -> (&'static str, &'static str) {
    let text: &str = chapter(name).unwrap_or_default();
    match text.split_once('\n').filter(|(first, _)| first.starts_with('#')) {
        Some((first, rest)) => (first.trim_start_matches('#').trim(), rest.trim_start_matches('\n')),
        None => (name.trim_start_matches('_'), text),
    }
}

/// `text` with what a word does beside each that stands alone on a line of a
/// list (``- `Label` ``).
fn with_sentences(text: &str) -> String {
    let sentence = |line: &str| -> Option<&'static str> { Some(word_in_code(line.strip_prefix("- `")?.strip_suffix('`')?)?.explained()) };
    text.lines().map(|line| sentence(line).map_or_else(|| format!("{line}\n"), |says| format!("{line} {says}\n"))).collect()
}

/// The questions, each a link to its answer. The page's title says the "How do
/// I" of most.
fn list_of_questions() -> String {
    const HOW: &str = "How do I ";
    let (how, others): (Vec<_>, Vec<_>) = questions().map(|(question, _)| question).enumerate().partition(|(_, question)| question.starts_with(HOW));
    let line = |(at, question): (usize, &str)| format!("- [{}](docs:question/{at})\n", question.trim_start_matches(HOW));
    format!("{}\nOther questions:\n\n{}", how.into_iter().map(line).collect::<String>(), others.into_iter().map(line).collect::<String>())
}

/// The page of `word`, in Markdown: what it does in a line of plain words, an
/// example, then all that its card says. Its words of gogo's lead to their pages
/// (`word_of_address`).
///
/// The example comes that early so that it shows in a low pane too.
///
/// Returns `None` when it has no card, which a test forbids.
fn page_of(word: GogoWord) -> Option<String> {
    let card: &str = card_of(word)?;
    let (example, rest) = example_and_rest(card);
    let page: String = format!("{}\n\n{example}{rest}", word.explained());
    Some(with_links(&page, Some(word)))
}

/// What the card of `word` says. A card can be of more words than one:
/// `padding_left` is on the one of `padding`.
fn card_of(word: GogoWord) -> Option<&'static str> {
    let name: String = word.to_string();
    pages().find(|(words, _)| words.split(", ").any(|own| own == name)).map(|(_, text)| text)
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

/// Whether `line` of a page of the docs starts or ends a block of code. Further in
/// than 3 spaces it is a line of an example: a Document's text has such blocks too.
pub(crate) fn is_fence(line: &str) -> bool {
    line.trim_start_matches(' ').starts_with("```") && !line.starts_with("    ")
}

/// `text`, a page, with each word of gogo's in it that stands as code
/// (`` `padding=` ``) a link to that word's page, once: `word:property/padding`.
/// `own`: the word the page is of, no link.
fn with_links(text: &str, own: Option<GogoWord>) -> String {
    let mut linked: Vec<GogoWord> = own.into_iter().collect();
    let mut out: String = String::with_capacity(text.len() + 512);
    let mut is_in_block: bool = false;
    for line in text.split_inclusive('\n') {
        let is_fence: bool = is_fence(line);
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

/// The address of a link to `page` (`DocsPage::at`).
pub(crate) fn address(page: DocsPage) -> String {
    match page {
        DocsPage::Home => "docs:home".to_string(),
        DocsPage::Word(word) => address_of(word),
        DocsPage::Questions => "docs:questions".to_string(),
        DocsPage::Answer(at) => format!("docs:question/{at}"),
        DocsPage::Chapter(name) => format!("docs:{name}"),
    }
}

/// The address of a link to the page of `word`.
fn address_of(word: GogoWord) -> String {
    format!("word:{}", word.to_string().replacen(' ', "/", 1))
}

/// The word that `address`, a link's, leads to the page of.
fn word_of_address(address: &str) -> Option<GogoWord> {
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

/// What the page of a word says it is, beside its name. Nothing for a control
/// and a keyword: their pages show it.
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

    /// Every page is one link or two away from Home, and every link leads to one.
    ///
    /// Red when a word gogo got has no place on Home, or a link has a page that
    /// was renamed.
    #[test]
    fn every_page_is_reached_from_home() {
        let links = |page: DocsPage| -> Vec<String> {
            let text: String = page.text().unwrap_or_else(|| panic!("{page:?} has no text"));
            text.split("](").skip(1).filter_map(|link| link.split_once(')')).map(|(address, _)| address.to_string()).filter(|address| address.starts_with("docs:") || address.starts_with("word:")).collect()
        };
        let lead_to = |page: DocsPage| -> Vec<DocsPage> { links(page).iter().map(|address| DocsPage::at(address).unwrap_or_else(|| panic!("{page:?} links to {address}"))).collect() };
        let from_home: Vec<DocsPage> = lead_to(DocsPage::Home);
        // A word may share its card with one that is there: `padding_left`.
        let cards: Vec<Option<&str>> = from_home.iter().filter_map(|page| if let DocsPage::Word(word) = page { Some(card_of(*word)) } else { None }).collect();
        for word in GogoWord::every() {
            assert!(cards.contains(&card_of(word)), "`{word}` is not on Home (docs/cards/_home.md)");
        }
        let of_book: Vec<&str> = pages().filter_map(|(of, _)| of.strip_prefix("chapter ")).filter(|name| *name != HOME).collect();
        for name in of_book {
            assert!(from_home.contains(&DocsPage::Chapter(name)), "{name} is not on Home");
        }
        let answers: Vec<DocsPage> = lead_to(DocsPage::Questions);
        assert_eq!(answers.len(), questions().count());
        for page in from_home.iter().chain(&answers) {
            assert!(!page.title().is_empty());
            lead_to(*page);
        }
        let home: String = DocsPage::Home.text().unwrap();
        assert!(home.contains("- [`Label`](word:line/Label) Words to read.\n"), "{home}");
        assert_eq!((DocsPage::Chapter("_values").title().as_str(), DocsPage::Answer(0).title().as_str()), ("Values in gogo", "How do I create a button?"));
        assert_eq!((DocsPage::at("docs:_none"), DocsPage::at("docs:question/9999"), DocsPage::at("place:")), (None, None, None));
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
        let text: &str = "Not `clip_text=`. A `Label` with `wrap=true` or `wrap=`, on `on:change=`, `hovered`, a `Label`, `none`.\n```gogo\n`Label`\n    ```\n    `Row`\n```\nA lone ` stays.";
        let linked: String = with_links(text, Some(own));
        assert_eq!(linked, "Not `clip_text=`. A [`Label`](word:line/Label) with [`wrap=true`](word:property/wrap) or `wrap=`, on [`on:change=`](word:event/change), [`hovered`](word:state/hovered), a `Label`, `none`.\n```gogo\n`Label`\n    ```\n    `Row`\n```\nA lone ` stays.");
        for word in GogoWord::every() {
            assert_eq!(word_of_address(&address_of(word)), Some(word));
        }
    }
}
