//! A long text that a page shows cut: its first lines, in a block of code that
//! leads to a file with all of them (docs/todo-claude.md/CL91). Or no line of it,
//! and a link to that file (`link_to_all`). A press on the block or the link shows
//! the rest: in its place when that is short, else in a pane beside the page
//! (`show_rest`).
//!
//! Needed so a chat holds what it shows and no more: a build writes a thousand
//! lines, and one is read again and again.
//!
//! In Markdown the link stands on the line that opens the block, after its
//! language, and gogo makes the whole block that link:
//!
//! ````text
//! ```diff [48 more lines](</.storvald/sessions/boss-fight/said/boss.rs-3f2a.diff>)
//! ````
//!
//! A link alone ends a line: `[show 53 lines](<…>)`.

use std::path::Path;

use turbodot::prelude::*;

use crate::AppState;
use crate::file_page::linked_file;
use crate::project_page::ProjectPage;
use crate::sessions::said_folder;

/// A text of so many lines or fewer unfolds in its place; a longer one opens
/// beside the page, where it can be searched.
const UNFOLDS_UP_TO: usize = 20;

/// One of more bytes opens beside the page too: one line of it can be a whole
/// packed file.
const UNFOLDS_UP_TO_BYTES: usize = 8_000;

/// How many letters of a line show: one line of a packed file can be longer
/// than the whole chat.
const LINE_LETTERS: usize = 400;

/// What a cut text leads with on its last line once all of it shows.
const FOLD: &str = "Show less";
/// The same for a text with no more lines, but longer ones than show.
const WHOLE_LINES: &str = "Show whole lines";
/// What a text that a link alone stood for leads with on its last line.
const HIDE: &str = "Hide";
/// What that link starts with: `show 53 lines`.
const SHOW: &str = "show ";

/// What a text holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    /// What a command wrote.
    Output,
    /// The lines an edit changed, as `git diff` writes them.
    Change,
}

impl Lines {
    /// How many of them show at first.
    fn shown_at_first(self) -> usize {
        match self {
            Lines::Output => 12,
            Lines::Change => 20,
        }
    }

    /// The language their block of code is tagged with.
    fn tag(self) -> &'static str {
        match self {
            Lines::Output => "",
            Lines::Change => "diff",
        }
    }

    fn file_ending(self) -> &'static str {
        match self {
            Lines::Output => "txt",
            Lines::Change => "diff",
        }
    }
}

/// All of a text that shows cut, for the file its block leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WholeText {
    /// The file's name, in the folder `said_folder` of the session.
    pub file: String,
    pub text: String,
}

impl WholeText {
    /// Writes the file into `session_folder`, the session's own.
    pub fn write(&self, session_folder: &Path) -> std::io::Result<()> {
        let folder = session_folder.join(crate::sessions::SAID);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(&self.file), &self.text)
    }
}

/// `text` as a block of code. One longer than shows at first is cut, and leads
/// to the file with all of it, in the folder of `session`.
///
/// `about`: what the file is named after, a command or a file's name. `id`: of
/// the tool's use, so two builds have a file each.
///
/// Returns the block, and the whole text when the block is cut: write it where
/// the block leads (`WholeText::write`).
pub fn cut(lines: Lines, text: &str, about: &str, session: &str, id: &str) -> (String, Option<WholeText>) {
    let text: &str = text.trim_end();
    let file: String = format!("{}.{}", file_name(about, id), lines.file_ending());
    match folded(lines, text, &format!("/{}/{file}", said_folder(session))) {
        Some(block) => (block, Some(WholeText { file, text: text.to_string() })),
        None => (block(lines.tag(), text), None),
    }
}

/// A link to all of `text`, for a page that shows none of it: `show 53 lines`.
/// `about`, `session`, `id`: as `cut` takes them.
///
/// Put the link at the end of a line of its own or of a list's item: the text
/// unfolds under that line.
///
/// Returns the link, and the whole text: write it where the link leads
/// (`WholeText::write`). `None` for a text that says nothing.
pub fn link_to_all(text: &str, about: &str, session: &str, id: &str) -> Option<(String, WholeText)> {
    let text: &str = text.trim_end();
    if text.trim().is_empty() {
        return None;
    }
    let file: String = format!("{}.{}", file_name(about, id), Lines::Output.file_ending());
    Some((link_of(text.lines().count(), &format!("/{}/{file}", said_folder(session))), WholeText { file, text: text.to_string() }))
}

/// The link to a text of `count` lines at `address`.
fn link_of(count: usize, address: &str) -> String {
    format!("[{SHOW}{count} {}](<{address}>)", if count == 1 { "line" } else { "lines" })
}

/// `about`'s letters and digits, a `-` for what is between them, and the end of
/// `id`: `cargo-test-3f2a`.
fn file_name(about: &str, id: &str) -> String {
    const MOST_LETTERS: usize = 32;
    let mut name: String = String::new();
    for letter in about.chars().take(MOST_LETTERS) {
        if letter.is_alphanumeric() || matches!(letter, '.' | '_') {
            name.push(letter);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    let id: Vec<char> = id.chars().filter(char::is_ascii_alphanumeric).collect();
    let end: String = id[id.len().saturating_sub(6)..].iter().collect();
    let name: &str = name.trim_matches(['-', '.']);
    format!("{}-{end}", if name.is_empty() { "said" } else { name })
}

/// The first lines of `text`, in a block that leads to `address`; `None` when
/// nothing of it is left out.
fn folded(lines: Lines, text: &str, address: &str) -> Option<String> {
    let (shown, more, is_a_line_cut): (String, usize, bool) = first_lines(text, lines.shown_at_first());
    let words: String = match more {
        0 if !is_a_line_cut => return None,
        0 => WHOLE_LINES.to_string(),
        1 => "1 more line".to_string(),
        _ => format!("{more} more lines"),
    };
    Some(block(&format!("{} [{words}](<{address}>)", lines.tag()), &shown))
}

/// The first `most` lines of `text`, each cut to `LINE_LETTERS`, how many more
/// there are, and whether one of them is cut.
pub fn first_lines(text: &str, most: usize) -> (String, usize, bool) {
    let mut shown: String = String::new();
    let mut is_a_line_cut: bool = false;
    for (at, line) in text.lines().take(most).enumerate() {
        if at > 0 {
            shown.push('\n');
        }
        match line.char_indices().nth(LINE_LETTERS) {
            Some((end, _)) => {
                shown.push_str(&line[..end]);
                shown.push_str(" …");
                is_a_line_cut = true;
            }
            None => shown.push_str(line),
        }
    }
    (shown, text.lines().count().saturating_sub(most), is_a_line_cut)
}

/// The longest run of backticks in `text`.
pub fn ticks_in(text: &str) -> usize {
    let mut longest: usize = 0;
    let mut run: usize = 0;
    for letter in text.chars() {
        run = if letter == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// `lines` as a block of code opened with `tag`. Backticks inside close
/// nothing: the block's own marks are longer.
pub fn block(tag: &str, lines: &str) -> String {
    let marks: String = "`".repeat(ticks_in(lines).max(2) + 1);
    format!("{marks}{tag}\n{lines}\n{marks}")
}

/// What leads to a whole text, as a page's Markdown has it: a block, or a link
/// at the end of a line.
struct Found<'a> {
    /// Its first byte and the one past its last, with the spaces before it.
    bytes: std::ops::Range<usize>,
    /// The spaces each line of its block starts with: it belongs to an item of a
    /// list.
    indent: &'a str,
    lines: Lines,
    /// The words of its link.
    words: &'a str,
}

/// What in `markdown` leads to `address`.
fn find<'a>(markdown: &'a str, address: &str) -> Option<Found<'a>> {
    let end_of_link: String = format!("](<{address}>)");
    let link: usize = markdown.find(&end_of_link)?;
    let start: usize = markdown[..link].rfind('\n').map_or(0, |end| end + 1);
    let (marked, words): (&str, &str) = markdown[start..link].rsplit_once('[')?;
    if words.starts_with(SHOW) {
        let room: usize = marked.len() - marked.trim_end().len();
        // A block under an item's first line stands below its words.
        let indent: &str = if marked.starts_with("- ") { "  " } else { &marked[..marked.len() - marked.trim_start().len()] };
        return Some(Found { bytes: start + marked.len() - room..link + end_of_link.len(), indent, lines: Lines::Output, words });
    }
    let (indent, marked): (&str, &str) = marked.split_at(marked.len() - marked.trim_start().len());
    let tag: &str = marked.trim_start_matches('`');
    let marks: &str = &marked[..marked.len() - tag.len()];
    let lines: Lines = if tag.trim() == Lines::Change.tag() { Lines::Change } else { Lines::Output };
    let mut end: usize = link + markdown[link..].find('\n')? + 1;
    for line in markdown[end..].split_inclusive('\n') {
        end += line.len();
        if line.trim() == marks {
            return Some(Found { bytes: start..end - (line.len() - line.trim_end_matches('\n').len()), indent, lines, words });
        }
    }
    None
}

/// What a press on a cut text shows.
#[derive(Debug, PartialEq)]
enum Rest {
    /// The page's Markdown with the text unfolded, or folded again.
    InPlace(String),
    /// The file, in a pane beside the page.
    Beside,
}

/// What a press on the block or the link in `markdown` that leads to `address`
/// shows.
/// `read`: reads the file, for a text short enough to unfold.
fn rest_of(markdown: &str, address: &str, read: impl FnOnce() -> Option<String>) -> Rest {
    let Some(found) = find(markdown, address) else { return Rest::Beside };
    let with = |start: usize, now: &str| -> Rest {
        let mut whole: String = String::with_capacity(markdown.len() + now.len());
        whole.push_str(&markdown[..start]);
        whole.push_str(now);
        whole.push_str(&markdown[found.bytes.end..]);
        Rest::InPlace(whole)
    };
    if found.words == HIDE {
        // Two of its lines are the marks that open and close it.
        let count: usize = markdown[found.bytes.clone()].lines().count().saturating_sub(2);
        return with(markdown[..found.bytes.start].trim_end().len(), &format!(" {}", link_of(count, address)));
    }
    let is_link: bool = found.words.starts_with(SHOW);
    let is_unfolded: bool = found.words == FOLD;
    if !is_unfolded && found.words != WHOLE_LINES {
        let count: usize = found.words.trim_start_matches(SHOW).split(' ').next().and_then(|count| count.parse().ok()).unwrap_or(usize::MAX);
        if count.saturating_add(if is_link { 0 } else { found.lines.shown_at_first() }) > UNFOLDS_UP_TO {
            return Rest::Beside;
        }
    }
    let Some(text) = read().filter(|text| is_unfolded || text.len() <= UNFOLDS_UP_TO_BYTES) else { return Rest::Beside };
    let now: Option<String> = if is_unfolded { folded(found.lines, &text, address) } else { Some(block(&format!("{} [{}](<{address}>)", found.lines.tag(), if is_link { HIDE } else { FOLD }), &text)) };
    let Some(now) = now else { return Rest::Beside };
    let mut block: String = String::with_capacity(now.len());
    if is_link {
        block.push_str("\n\n");
    }
    for (at, line) in now.lines().enumerate() {
        if at > 0 {
            block.push('\n');
        }
        if !line.is_empty() {
            block.push_str(found.indent);
        }
        block.push_str(line);
    }
    with(found.bytes.start, &block)
}

/// As `rest_of`, with the file in the project's folder `of`.
fn after_press(markdown: &str, of: &Path, address: &str) -> Rest {
    rest_of(markdown, address, || std::fs::read_to_string(of.join(linked_file("", address)?)).ok())
}

/// `markdown` with the text that `address` leads to unfolded in its place.
///
/// Needed for a part of a page's text that is written anew, where the person
/// unfolded one (`show_rest`).
///
/// Returns `None` when `markdown` does not lead there.
pub fn unfolded(markdown: &str, of: &Path, address: &str) -> Option<String> {
    match after_press(markdown, of, address) {
        Rest::InPlace(markdown) => Some(markdown),
        Rest::Beside => None,
    }
}

/// Where the page's text is after a press on one of its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The block shows more or less of its text, in its place.
    InPlace,
    /// The whole text shows in a pane beside the page.
    Beside,
}

/// Shows the rest of a cut text of `session` after a press on its block, a link
/// to `address`: in its place in the Document `shown_in` when it is short, else
/// in a pane beside the pane `pane`. The next such text takes that pane over,
/// as the next file does. A second press on an unfolded one folds it.
///
/// For any page whose Document shows a `cut` text, in a project's page. `of`:
/// the project's folder. `pane`: the page's own pane, from there.
///
/// Returns `None` for an address that leads elsewhere: not a cut text's.
pub fn show_rest(host: &mut Host<AppState>, shown_in: NodeId, of: &Path, session: &str, pane: &str, address: &str) -> Option<Pressed> {
    let path: String = linked_file("", address).filter(|path| path.strip_prefix(&said_folder(session)).is_some_and(|rest| rest.starts_with('/')))?;
    match after_press(host.ui.source_of(shown_in).unwrap_or_default(), of, address) {
        Rest::InPlace(markdown) => {
            host.ui.set_markdown(shown_in, &markdown);
            host.ui.runtime.keep_view_still(shown_in);
            Some(Pressed::InPlace)
        }
        Rest::Beside => {
            host.with_parent_page(|project: &mut ProjectPage, host| project.go_beside_pane_of(host, of, pane, &path, None));
            Some(Pressed::Beside)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(count: usize) -> String {
        (1..=count).map(|line| format!("line {line}\n")).collect()
    }

    const ADDRESS: &str = "/.storvald/sessions/s/said/cargo-test-abcdef.txt";

    /// A text that fits shows whole, with no link and no file. A longer one
    /// shows its first lines, says how many more there are, and its file has
    /// all of them.
    ///
    /// Red when lines are left out with no word, or cannot be had.
    #[test]
    fn a_long_text_is_cut_and_leads_to_all_of_it() {
        assert_eq!(cut(Lines::Output, &numbered(2), "cargo test", "s", "toolu_01abcdef"), ("```\nline 1\nline 2\n```".to_string(), None));
        let (shown, whole) = cut(Lines::Output, &numbered(40), "cargo test", "s", "toolu_01abcdef");
        assert!(shown.starts_with(&format!("``` [28 more lines](<{ADDRESS}>)\nline 1\n")) && shown.ends_with("\nline 12\n```"), "{shown}");
        assert_eq!(whole, Some(WholeText { file: "cargo-test-abcdef.txt".to_string(), text: numbered(40).trim_end().to_string() }));
        let (shown, _) = cut(Lines::Change, &numbered(21), "boss.rs", "s", "1");
        assert!(shown.starts_with("```diff [1 more line](</.storvald/sessions/s/said/boss.rs-1.diff>)\n"), "{shown}");
        let (shown, whole) = cut(Lines::Output, &"x".repeat(900), "", "s", "1");
        assert!(shown.starts_with("``` [Show whole lines](</.storvald/sessions/s/said/said-1.txt>)\n") && shown.contains("x …\n") && whole.is_some_and(|whole| whole.text.len() == 900), "one line, too long");
    }

    /// A press unfolds a text of 20 lines, in the item of the list it belongs
    /// to, and folds it again to what it was. A longer one opens beside.
    ///
    /// Red when a press changes the words around the block, or a build of a
    /// thousand lines unfolds in the chat.
    #[test]
    fn a_short_text_unfolds_in_its_place() {
        let talk = |count: usize| format!("Hi\n\n{}\n- Read a\n\nDone ``` x", crate::chat_text::in_item(&format!("Bash\n\n{}", cut(Lines::Output, &numbered(count), "cargo test", "s", "toolu_01abcdef").0), None));
        let (before, read): (String, fn() -> Option<String>) = (talk(20), || Some(numbered(20).trim_end().to_string()));
        let Rest::InPlace(unfolded) = rest_of(&before, ADDRESS, read) else { panic!("in its place") };
        assert!(unfolded.starts_with(&format!("Hi\n\n- Bash\n\n  ``` [Show less](<{ADDRESS}>)\n  line 1\n")) && unfolded.ends_with("\n  line 20\n  ```\n- Read a\n\nDone ``` x"), "{unfolded}");
        assert_eq!(rest_of(&unfolded, ADDRESS, read), Rest::InPlace(before), "folded again");
        assert_eq!(rest_of(&talk(21), ADDRESS, || panic!("not read here")), Rest::Beside);
        assert_eq!(rest_of(&talk(20), ADDRESS, || None), Rest::Beside, "its file is gone");
    }

    /// A press on `show 20 lines` shows them under the item it ends, and a
    /// second one puts the link back. More lines open beside, and so does one
    /// line of a whole packed file.
    ///
    /// Red when the text lands outside its item, or the link is lost.
    #[test]
    fn a_link_alone_unfolds_under_its_line() {
        let talk = |does: &str, count: usize| {
            let (link, whole) = link_to_all(&numbered(count), "cargo test", "s", "toolu_01abcdef").expect("it wrote something");
            assert_eq!(whole.text.lines().count(), count, "all of it");
            format!("Hi\n\n{}\n- Read a", crate::chat_text::in_item(&format!("{does} {link}"), Some(crate::ui::chat_page::Bullet::ToolWorked)))
        };
        let read = || Some(numbered(20).trim_end().to_string());
        for does in ["Bash **Test [it]**  \n`cargo test`", "Bash `a[1]`"] {
            let before: String = talk(does, 20);
            assert!(before.contains(&format!("` [show 20 lines](<{ADDRESS}>)\n- Read a")), "{before}");
            let Rest::InPlace(unfolded) = rest_of(&before, ADDRESS, read) else { panic!("in its place") };
            assert!(unfolded.contains(&format!("`\n\n  ``` [Hide](<{ADDRESS}>)\n  line 1\n")) && unfolded.ends_with("\n  line 20\n  ```\n- Read a"), "{unfolded}");
            assert_eq!(rest_of(&unfolded, ADDRESS, || panic!("not read here")), Rest::InPlace(before), "hidden again");
        }
        assert!(talk("Bash `a`", 1).contains("[show 1 line]("));
        assert_eq!(rest_of(&talk("Bash `a`", 21), ADDRESS, || panic!("not read here")), Rest::Beside);
        assert_eq!(rest_of(&talk("Bash `a`", 1), ADDRESS, || Some("x".repeat(9_000))), Rest::Beside, "one long line");
        assert_eq!(link_to_all(" \n", "a", "s", "1"), None, "nothing was written");
    }
}
