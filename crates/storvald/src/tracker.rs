//! How much of a Markdown file's work is done: the items in it that have
//! a status, counted.
//!
//! Needed so any `.md` file is a tracker in Storvald as it stands, with
//! no form to fill in: the words its writer uses are read.

use std::collections::HashSet;

use crate::code_fences::{CodeFences, MarkdownLine};

/// The status of one item of a tracker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Todo,
    Pending,
    Later,
    Done,
    Decided,
    Cut,
    Moved,
}

impl Status {
    /// Every status, the open ones first, as a person reads them.
    pub const ALL: [Status; 7] = [Status::Todo, Status::Pending, Status::Later, Status::Done, Status::Decided, Status::Cut, Status::Moved];

    /// The word in a file, in capitals.
    pub const fn word(self) -> &'static str {
        match self {
            Status::Todo => "TODO",
            Status::Pending => "PENDING",
            Status::Later => "LATER",
            Status::Done => "DONE",
            Status::Decided => "DECIDED",
            Status::Cut => "CUT",
            Status::Moved => "MOVED",
        }
    }

    /// Whether an item with this status asks for no more work: it counts
    /// towards what is completed.
    pub const fn is_completed(self) -> bool {
        matches!(self, Status::Done | Status::Decided | Status::Cut | Status::Moved)
    }
}

/// The items of one file, by status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    counts: [u32; Status::ALL.len()],
}

impl Progress {
    /// How many items have the status `status`.
    pub fn count(&self, status: Status) -> u32 {
        self.counts[status as usize]
    }

    /// How many items there are.
    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }

    /// How many items ask for no more work (`Status::is_completed`).
    pub fn completed(&self) -> u32 {
        Status::ALL.into_iter().filter(|status| status.is_completed()).map(|status| self.count(status)).sum()
    }

    /// Adds the items of another file to these.
    pub fn add(&mut self, other: &Progress) {
        for (count, more) in self.counts.iter_mut().zip(other.counts) {
            *count += more;
        }
    }

    /// The completed share in whole percent, rounded down: 100 only when
    /// nothing is left.
    pub fn percent(&self) -> u32 {
        self.completed() * 100 / self.total().max(1)
    }

    /// Whether nothing is left to do.
    pub fn is_done(&self) -> bool {
        self.completed() == self.total()
    }

    /// What is left, in short: `15 of 26 · 6 todo · 4 later`.
    pub fn in_short(&self) -> String {
        let mut out: String = format!("{} of {}", self.completed(), self.total());
        self.add_counts(&mut out, |status| !status.is_completed());
        out
    }

    /// Every status that is in the file: `15 of 26 · 6 todo · 4 later ·
    /// 13 done · 2 decided`.
    pub fn in_full(&self) -> String {
        let mut out: String = format!("{} of {}", self.completed(), self.total());
        self.add_counts(&mut out, |_| true);
        out
    }

    fn add_counts(&self, out: &mut String, is_said: impl Fn(Status) -> bool) {
        for status in Status::ALL.into_iter().filter(|status| is_said(*status) && self.count(*status) > 0) {
            out.push_str(&format!(" · {} {}", self.count(status), status.word().to_lowercase()));
        }
    }
}

/// Counts the items of the Markdown file `text`.
///
/// An item is one of these:
/// - a list line that starts with a status (`- TODO write it`,
///   `- **DONE** …`, `- P1 · <span …>DONE</span> · **TR1: …**`);
/// - a task (`- [ ] …` is TODO, `- [x] …` is DONE);
/// - a row of a table with a cell that starts with a status.
///
/// A status is one of the words of `Status`, in capitals.
///
/// Left out, as they are no items: a line under an item, whose `DECIDED
/// 2026-12-14: …` says how the item went; a status in the middle of a
/// line; and code blocks.
///
/// An item with an id (`TR1: …`, `SV99.1`) counts once, however often the
/// file lists it. A tracker names each in a table and again in a section
/// below: the first one, the table's, says the status.
///
/// Returns `None` when no item is found: the file tracks nothing.
pub fn progress_of(text: &str) -> Option<Progress> {
    let mut progress: Progress = Progress::default();
    let mut seen: HashSet<&str> = HashSet::new();
    // The list lines the current one is under: how far each is in, and
    // whether it has a status.
    let mut above: Vec<(usize, bool)> = Vec::new();
    let mut fences: CodeFences<'_> = CodeFences::default();
    for line in text.lines() {
        if fences.read(line) != MarkdownLine::Words {
            continue;
        }
        let body: &str = line.trim_start();
        let found: Option<(Option<&str>, Status)> = if body.starts_with('|') {
            row_item(body)
        } else {
            let Some(item) = after_list_mark(body) else { continue };
            let indent: usize = line.len() - body.len();
            while above.last().is_some_and(|(of, _)| *of >= indent) {
                above.pop();
            }
            let is_under_an_item: bool = above.iter().any(|(_, has_status)| *has_status);
            let found = match task(item) {
                Some((status, title)) => Some((id_at(title), status)),
                None => list_item(item),
            };
            above.push((indent, found.is_some()));
            found.filter(|_| !is_under_an_item || task(item).is_some())
        };
        let Some((id, status)) = found else { continue };
        if let Some(id) = id
            && !seen.insert(id)
        {
            continue;
        }
        progress.counts[status as usize] += 1;
    }
    (progress.total() > 0).then_some(progress)
}

/// What follows a list mark (`- `, `* `, `+ `, `12. `, `3) `).
///
/// Returns `None` when `line` starts with none.
fn after_list_mark(line: &str) -> Option<&str> {
    let rest: &str = match line.as_bytes().first()? {
        b'-' | b'*' | b'+' => &line[1..],
        b'0'..=b'9' => line.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix(['.', ')'])?,
        _ => return None,
    };
    rest.starts_with(' ').then(|| rest.trim_start())
}

/// The status and the words of a task (`[ ] …`, `[x] …`).
fn task(item: &str) -> Option<(Status, &str)> {
    let status: Status = match item.get(..4)? {
        "[ ] " => Status::Todo,
        "[x] " | "[X] " => Status::Done,
        _ => return None,
    };
    Some((status, &item[4..]))
}

/// The id and the status of a list line: the status first, or after the
/// priority a tracker writes before it (`P1 · `).
fn list_item(item: &str) -> Option<(Option<&str>, Status)> {
    let item: &str = after_priority(item);
    let (status, rest) = status_at(item)?;
    Some((id_at(rest.trim_start_matches([' ', '·', '-', ':'])), status))
}

/// `P1 · <rest>` as its rest; any other text as it is.
fn after_priority(item: &str) -> &str {
    let bytes: &[u8] = item.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'P' && bytes[1].is_ascii_digit() && bytes[2] == b' ' { item[2..].trim_start_matches([' ', '·', '-', ':']) } else { item }
}

/// The id and the status of a table's row: the first cell that starts
/// with a status, and the first that starts with an id.
fn row_item(row: &str) -> Option<(Option<&str>, Status)> {
    let cells = || row.trim().trim_matches('|').split('|').map(str::trim);
    let (status, _) = cells().find_map(status_at)?;
    Some((cells().find_map(id_at), status))
}

/// The marks of bold, italic and code text.
const MARKS: [char; 4] = ['*', '_', '`', '~'];

/// The status `text` starts with, and what follows it: the bare word, the
/// word in bold, or the word at the start of a colored `<span …>`.
fn status_at(text: &str) -> Option<(Status, &str)> {
    if let Some(tag) = text.strip_prefix("<span") {
        let (_, inside) = tag.split_once('>')?;
        let (words, rest) = inside.split_once("</span>")?;
        return Some((status_at(words.trim_start())?.0, rest));
    }
    let word: &str = text.trim_start_matches(MARKS);
    let end: usize = word.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(word.len());
    let status: Status = Status::ALL.into_iter().find(|status| status.word() == &word[..end])?;
    let rest: &str = &word[end..];
    // `TODO_LIST` and `DONE/TODO` are other words.
    (!rest.starts_with(['/', '_'])).then(|| (status, rest.trim_start_matches(MARKS)))
}

/// The id `text` starts with: capitals, then a number, with more after
/// dots (`TR1`, `SV99.1`).
fn id_at(text: &str) -> Option<&str> {
    let text: &str = text.trim_start_matches(['*', '_', '`', '~', '[', ' ']);
    let letters: usize = text.bytes().take_while(u8::is_ascii_uppercase).count();
    if letters == 0 || letters > 5 {
        return None;
    }
    let number: &str = &text[letters..];
    let digits: usize = number.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
    let id: &str = text[..letters + digits].trim_end_matches('.');
    let follows: Option<char> = text[id.len()..].chars().next();
    (number.starts_with(|c: char| c.is_ascii_digit()) && !follows.is_some_and(char::is_alphanumeric)).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counts of `text`, in the order of `Status::ALL`.
    fn counts(text: &str) -> [u32; 7] {
        progress_of(text).unwrap_or_default().counts
    }

    #[test]
    fn each_way_to_write_a_status_is_an_item() {
        let text: &str = "# Plan

- TODO write it
- **PENDING** - the art
- `LATER`: sounds
* DONE 2026-12-15: the menu
+ DECIDED (the user): one window
1. CUT a second window
2) MOVED to plan-2.md
- <span style='color:red'>TODO</span> **MP9: A bar.**
- P1 · <span style='color:lightgreen'>DONE</span> · **TR2: A tree.**
- [ ] a task
- [x] a task that is done
";
        assert_eq!(counts(text), [3, 1, 1, 3, 1, 1, 1]);
    }

    /// Red when a tracker's legend, its notes, its code blocks or a word
    /// in a sentence are counted as items.
    #[test]
    fn what_is_no_item_is_not_counted() {
        let text: &str = "Statuses: <span style='color:red'>TODO</span> / <span>DONE</span> / CUT.
TODO in a sentence, and DONE in another.

- a point with TODO in it
- TODOS are many, TODO_LIST is a name, DONE/TODO is a pair
- Decided and done are words
````md
- TODO in code
```
- TODO in a block of that code
```
````
- TODO the one item
  - DECIDED 2026-12-14 (the user): a note under it
    - DONE a note under the note
- a point
  - TODO the second item, under a plain point
";
        assert_eq!(counts(text), [2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(progress_of("# A page\n\nSome words.\n- a point\n"), None);
        assert_eq!(progress_of(""), None);
    }

    /// Tasks under an item are work of their own.
    #[test]
    fn tasks_under_an_item_are_counted() {
        assert_eq!(counts("- [ ] build it\n  - [x] the base\n  - [ ] the roof\n"), [2, 0, 0, 1, 0, 0, 0]);
    }

    /// A tracker lists each item in a table and in a section: it is one
    /// item, with the status the table says.
    #[test]
    fn an_item_with_an_id_is_counted_once() {
        let text: &str = "
| Title | Pri | Status | What |
|---|---|---|---|
| TR1: Rows in view | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-15: `row_height=` | slow |
| TR2: Keys | P2 | <span style='color:red'>PENDING - typed letters; DONE: Up, Down</span> | mouse only |
| SV99.1 | a part | LATER |

- P1 · <span style='color:red'>TODO</span> · **TR1: Rows in view.**
- P2 · <span style='color:red'>PENDING - typed letters</span> · **TR2: Keys.**
- LATER **SV99.1: A part.**
- LATER **SV99.2: Another part.**
";
        assert_eq!(counts(text), [0, 1, 2, 1, 0, 0, 0]);
    }

    #[test]
    fn what_is_completed_and_what_is_left() {
        let progress: Progress = progress_of("- TODO a\n- LATER b\n- LATER c\n- DONE d\n- DECIDED e\n- CUT f\n- MOVED g\n").expect("items");
        assert_eq!((progress.completed(), progress.total(), progress.percent()), (4, 7, 57));
        assert_eq!(progress.in_short(), "4 of 7 · 1 todo · 2 later");
        assert_eq!(progress.in_full(), "4 of 7 · 1 todo · 2 later · 1 done · 1 decided · 1 cut · 1 moved");
        let almost: String = format!("- TODO a\n{}", "- DONE b\n".repeat(300));
        assert_eq!(progress_of(&almost).expect("items").percent(), 99, "100 is for nothing left");
    }
}
