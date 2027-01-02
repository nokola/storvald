//! What a tool wrote in a chat: all of it in a file of the session, and a link to
//! that file at the end of the tool's line (docs/todo-claude.md/CL91).
//!
//! Needed so a chat holds what it shows and no more: a build writes a thousand
//! lines, and few of them are read. The steps' sheet reads the file when a person
//! opens that step (`steps::Step::in_full`).
//!
//! The link in Markdown: `[show 53 lines](</.storvald/sessions/boss-fight/said/cargo-test-3f2a.txt>)`.

use std::borrow::Cow;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use turbodot::prelude::*;

use crate::AppState;
use crate::file_page::linked_file;
use crate::project_page::ProjectPage;
use crate::sessions::said_folder;

/// How many letters of a line show: one line of a packed file can be longer
/// than the whole chat.
const LINE_LETTERS: usize = 400;

/// What the words of a link to a whole text start with: `show 53 lines`.
const SHOW: &str = "show ";

/// What a text holds. Its file's ending says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lines {
    /// What a command wrote, or a tool gave back.
    Output,
    /// The lines an edit changed, as `git diff` writes them.
    Change,
    /// An answer in Markdown: an agent's.
    Words,
}

impl Lines {
    /// The language a block of code with them is tagged with.
    pub fn tag(self) -> &'static str {
        match self {
            Lines::Output | Lines::Words => "",
            Lines::Change => "diff",
        }
    }

    fn file_ending(self) -> &'static str {
        match self {
            Lines::Output => "txt",
            Lines::Change => "diff",
            Lines::Words => "md",
        }
    }

    /// What the file holds that a link to `address` leads to.
    pub fn in_file(address: &str) -> Lines {
        let ending: &str = address.rsplit('.').next().unwrap_or_default();
        [Lines::Change, Lines::Words].into_iter().find(|lines| lines.file_ending() == ending).unwrap_or(Lines::Output)
    }
}

/// All of a text that a link alone stands for, for the file it leads to.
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

/// A link to all of `text`: `show 53 lines`.
///
/// `about`: what the file is named after, a command or a file's name. `id`: of
/// the tool's use, so two builds have a file each.
///
/// Returns the link, and the whole text: write it where the link leads
/// (`WholeText::write`). `None` for a text that says nothing.
pub fn link_to_all(lines: Lines, text: &str, about: &str, session: &str, id: &str) -> Option<(String, WholeText)> {
    let text: &str = text.trim_end();
    if text.trim().is_empty() {
        return None;
    }
    let file: String = format!("{}.{}", file_name(about, id), lines.file_ending());
    let count: usize = text.lines().count();
    Some((format!("[{SHOW}{count} {}](</{}/{file}>)", if count == 1 { "line" } else { "lines" }, said_folder(session)), WholeText { file, text: text.to_string() }))
}

/// `line` without the link of `link_to_all` at its end, and how many lines that
/// one leads to, with its address.
pub fn take_link_to_all(line: &str) -> (&str, Option<(usize, &str)>) {
    let link = || {
        let (rest, link): (&str, &str) = line.strip_suffix(">)")?.rsplit_once(&format!("[{SHOW}"))?;
        let (words, address): (&str, &str) = link.split_once("](<")?;
        Some((rest.trim_end(), (words.split(' ').next()?.parse().ok()?, address)))
    };
    link().map_or((line, None), |(rest, link)| (rest, Some(link)))
}

/// The whole text that a link to `address` leads to, from its file in the
/// project's folder `of`. `None` once the file is gone.
pub fn whole_text(of: &Path, address: &str) -> Option<String> {
    let bytes: Vec<u8> = std::fs::read(of.join(linked_file("", address)?)).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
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

/// The end of a file that may still be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEnd {
    pub text: String,
    /// There is more before it, or a line of it is cut.
    pub is_cut: bool,
}

/// The last `most` lines of the file at `path`, each cut as `first_lines` has
/// it.
///
/// Needed for what a build writes as it runs: its newest lines matter, and it can
/// write for hours. No more than the last 256 KB are read.
///
/// Returns `None` for a file that is gone.
pub fn end_of_file(path: &Path, most: usize) -> Option<FileEnd> {
    const MOST_BYTES: u64 = 256 * 1024;
    let mut file: File = File::open(path).ok()?;
    let start: u64 = file.metadata().ok()?.len().saturating_sub(MOST_BYTES);
    let mut bytes: Vec<u8> = Vec::new();
    file.seek(SeekFrom::Start(start)).ok()?;
    file.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    let text: Cow<'_, str> = String::from_utf8_lossy(&bytes);
    // A read that starts inside a line leaves that one out, when others follow.
    let whole_lines: &str = if start == 0 { &text } else { text.split_once('\n').map(|(_, rest)| rest).filter(|rest| !rest.is_empty()).unwrap_or(&text) };
    let lines: &str = whole_lines.trim_end();
    let first: usize = lines.rmatch_indices('\n').nth(most.saturating_sub(1)).map_or(0, |(at, _)| at + 1);
    let (shown, _, is_a_line_cut) = first_lines(&lines[first..], most);
    Some(FileEnd { text: shown, is_cut: start > 0 || first > 0 || is_a_line_cut })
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

/// Shows a whole text of `session` in a pane beside the pane `pane` of a
/// project's page, where it can be searched: a link to `address` was pressed.
/// The next such text takes that pane over, as the next file does.
///
/// `of`: the project's folder.
///
/// Returns false for an address that leads elsewhere: not to a whole text.
pub fn open_beside(host: &mut Host<AppState>, of: &Path, session: &str, pane: &str, address: &str) -> bool {
    let Some(path) = linked_file("", address).filter(|path| path.strip_prefix(&said_folder(session)).is_some_and(|rest| rest.starts_with('/'))) else { return false };
    host.with_parent_page(|project: &mut ProjectPage, host| project.go_beside_pane_of(host, of, pane, &path, None));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tool's line leads to all it wrote, in a file that says what it holds.
    ///
    /// Red when a build's lines cannot be had, or two builds share a file.
    #[test]
    fn a_link_leads_to_all_that_was_written() {
        let numbered: String = (1..=53).map(|line| format!("line {line}\n")).collect();
        let (link, whole) = link_to_all(Lines::Output, &numbered, "cargo test", "s", "toolu_01abcdef").expect("it wrote something");
        assert_eq!(link, "[show 53 lines](</.storvald/sessions/s/said/cargo-test-abcdef.txt>)");
        assert_eq!(whole, WholeText { file: "cargo-test-abcdef.txt".to_string(), text: numbered.trim_end().to_string() });
        let line: String = format!("Bash `a[1]` {link}");
        assert_eq!(take_link_to_all(&line), ("Bash `a[1]`", Some((53, "/.storvald/sessions/s/said/cargo-test-abcdef.txt"))));
        for other in ["Bash `a`", "Read [a.rs](</a.rs>)", "Bash `[show it](<x>)`"] {
            assert_eq!(take_link_to_all(other), (other, None));
        }
        let named = |lines: Lines, about: &str| link_to_all(lines, "a", about, "s", "1").expect("it says something");
        assert!(named(Lines::Change, "boss.rs").0.starts_with("[show 1 line](<") && named(Lines::Change, "boss.rs").1.file == "boss.rs-1.diff");
        assert_eq!(named(Lines::Words, "").1.file, "said-1.md");
        assert_eq!([Lines::Output, Lines::Change, Lines::Words].map(|lines| Lines::in_file(&named(lines, "a.b").0.replace(">)", ""))), [Lines::Output, Lines::Change, Lines::Words]);
        assert_eq!(link_to_all(Lines::Output, " \n", "a", "s", "1"), None, "nothing was written");
    }

    /// Lines past the most there may be are counted, and one too long is cut.
    ///
    /// Red when a page shows a packed file of one line in full.
    #[test]
    fn the_first_lines_of_a_text_are_counted_and_cut() {
        assert_eq!(first_lines("a\nb\nc", 2), ("a\nb".to_string(), 1, false));
        let (shown, more, is_a_line_cut) = first_lines(&"x".repeat(900), 2);
        assert!(shown.len() == LINE_LETTERS + " …".len() && shown.ends_with("x …") && more == 0 && is_a_line_cut);
        assert_eq!(block("", "a\n```\nb"), "````\na\n```\nb\n````");
    }

    /// The end of a long file is its last lines, whole ones, and of a short file
    /// all of it.
    ///
    /// Red when the newest lines of a build are not there, or half a line stands
    /// over them.
    #[test]
    fn the_end_of_a_file_is_its_last_lines() {
        let path = std::env::temp_dir().join(format!("storvald_end_of_file_{}.output", std::process::id()));
        let end_of = |text: &str, most: usize| {
            std::fs::write(&path, text).expect("the file is written");
            end_of_file(&path, most).map(|end| (end.text, end.is_cut))
        };
        assert_eq!(end_of("a\nb\nc\n", 2), Some(("b\nc".to_string(), true)));
        assert_eq!(end_of("a\nb\nc\n", 3), Some(("a\nb\nc".to_string(), false)));
        assert_eq!(end_of("", 3), Some((String::new(), false)));
        let long: String = (0..100_000).map(|line| format!("line {line}\n")).collect();
        let (text, is_cut) = end_of(&long, 50_000).expect("it is there");
        assert!(is_cut && text.ends_with("\nline 99999") && text.lines().all(|line| line.len() == 10), "{:?}", text.lines().next());
        std::fs::remove_file(&path).expect("the file is deleted");
        assert_eq!(end_of_file(&path, 3), None);
    }
}
