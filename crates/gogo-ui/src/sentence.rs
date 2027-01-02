//! A sentence written `rich"…"` on a Label: read for its marks
//! (`read_sentence`), checked against a translation of it
//! (`check_translation`), and built into the rich text the Label shows
//! (`build_sentence`).
//!
//! The marks are Markdown's, read as Markdown reads them: `**bold**`,
//! `*italic*`, `[words](https://…)` (a link to an address). A file adds
//! its names: `[words](name)` (the words take the format of the Label's
//! `Run` named `name`), `{$name}` (a value's text) and `{name}` (the place
//! of the Label's child `name`). Every mark letter is a mark: a `*`, `[`,
//! `]`, `{` or `}` meant as a letter is written `\*`, `\[`, `\]`, `\{`,
//! `\}`.
//!
//! A text with more of Markdown than these (a heading, a list, two
//! paragraphs, `` `code` ``) is read by Markdown's reader
//! (`is_markdown_text`, `markdown::read_markdown_in_file`); this one reads
//! a sentence and allocates nothing.

use crate::page::NodeId;
use crate::rich::{LinkId, RichText, Tap, TextFormat};

/// One piece of a sentence, in the order it reads (`read_sentence`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SentencePiece<'a> {
    /// Letters shown as they are, an escape already its letter.
    Text(&'a str),
    /// `{$name}`: the text of the value `name`.
    Value(&'a str),
    /// `{name}`: the place of the Label's child `name`, a box in the
    /// line.
    Child(&'a str),
}

/// The marks a piece of a sentence is under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SentenceMarks<'a> {
    pub is_bold: bool,
    pub is_italic: bool,
    /// `[words](name)`: the `Run` the words take their format from.
    pub run: Option<&'a str>,
    /// `[words](https://…)`: the address the words link to. Two links are
    /// told apart by where their address sits in the sentence, so two
    /// links to one address are two links.
    pub url: Option<&'a str>,
}

/// Why a sentence does not read: what is wrong, and the byte of the
/// sentence it was found at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentenceError {
    pub at: usize,
    pub message: String,
}

impl std::fmt::Display for SentenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (at byte {})", self.message, self.at)
    }
}

fn error<T>(at: usize, message: impl Into<String>) -> Result<T, SentenceError> {
    Err(SentenceError { at, message: message.into() })
}

/// Whether `word` is a name, as a node's or a value's: letters, digits
/// and `_`, not starting with a digit.
pub(crate) fn is_name(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The part opened by the `[` at `open`: where its `]` is, what the
/// `(…)` after it holds (a `Run`'s name or an address), and where the
/// sentence goes on after that.
fn part_end(sentence: &str, open: usize) -> Result<(usize, &str, usize), SentenceError> {
    let bytes: &[u8] = sentence.as_bytes();
    let mut at: usize = open + 1;
    while at < bytes.len() {
        match bytes[at] {
            // An escape's letter is never a mark. A letter of more than
            // one byte is stepped over by its own bytes, none of which
            // is a mark's.
            b'\\' => at += 2,
            b'[' => return error(at, "a `[` inside `[…](name)` — a part holds no part; write `\\[` for a bracket"),
            b']' => {
                let Some(inner) = sentence[at + 1..].strip_prefix('(') else {
                    return error(at, "a `]` with no `(name)` after it — `[words](name)` gives words the format of the `Run` named `name`; write `\\]` for a bracket");
                };
                let Some(close) = inner.find(')') else {
                    return error(at + 1, "a `(` with no `)` after `[…]`");
                };
                let target: &str = &inner[..close];
                if target.is_empty() || target.contains(char::is_whitespace) {
                    return error(at + 2, format!("`({target})` after `[…]` is no `Run`'s name and no address — `[words](name)` gives words the format of the `Run` `name`, `[words](https://…)` links them; an address has no space (write `%20`)"));
                }
                if at == open + 1 {
                    return error(open, format!("`[](…)` holds no words — `[words]({target})` marks words"));
                }
                return Ok((at, target, at + 2 + close + 1));
            }
            _ => at += 1,
        }
    }
    error(open, "a `[` with no `]` — write `\\[` for a bracket")
}

/// Reads `sentence` for its marks, and hands `each` its pieces in order,
/// each with the marks it is under.
///
/// Needed by the build, which checks a sentence once, and by the
/// running program, which builds the sentence of the shown language:
/// one reading for both. Allocates nothing.
///
/// Returns the first thing that does not read: a mark with no end, a
/// letter that is a mark with nothing to mark. `each` has had the pieces
/// before it.
pub fn read_sentence<'a>(sentence: &'a str, mut each: impl FnMut(SentencePiece<'a>, SentenceMarks<'a>)) -> Result<(), SentenceError> {
    let bytes: &[u8] = sentence.as_bytes();
    let mut marks: SentenceMarks<'a> = SentenceMarks::default();
    // Where the bold and the italic in force were opened.
    let (mut bold_at, mut italic_at): (usize, usize) = (0, 0);
    // The part the walk is in: where it opened, where its `]` is, where
    // the walk goes on after its `(name)`, and the marks it opened under.
    let mut part: Option<(usize, usize, usize, bool, bool)> = None;
    let mut text_from: usize = 0;
    let mut at: usize = 0;
    while at < bytes.len() {
        let byte: u8 = bytes[at];
        if !matches!(byte, b'\\' | b'*' | b'[' | b']' | b'{' | b'}') {
            at += 1;
            continue;
        }
        if text_from < at {
            each(SentencePiece::Text(&sentence[text_from..at]), marks);
        }
        match byte {
            b'\\' => {
                let Some(letter) = sentence[at + 1..].chars().next() else {
                    return error(at, "a `\\` at the end escapes nothing — write `\\\\` for a backslash");
                };
                // Any ASCII punctuation escapes, as in Markdown: `\_` and
                // `\#` read the same here and in a text Markdown's reader
                // reads.
                let text: &'a str = match letter {
                    'n' => "\n",
                    't' => "\t",
                    letter if letter.is_ascii_punctuation() => &sentence[at + 1..at + 2],
                    other => return error(at, format!("unknown escape `\\{other}`")),
                };
                each(SentencePiece::Text(text), marks);
                at += 1 + letter.len_utf8();
            }
            b'*' => {
                let is_bold_mark: bool = bytes.get(at + 1) == Some(&b'*');
                let width: usize = if is_bold_mark { 2 } else { 1 };
                let is_opening: bool = if is_bold_mark { !marks.is_bold } else { !marks.is_italic };
                // Markdown opens a mark only right before a word and ends
                // it only right after one: `2 * 3` marks nothing there,
                // so it does not read here either.
                let mark: &str = if is_bold_mark { "**" } else { "*" };
                if is_opening && bytes.get(at + width).is_none_or(|next| next.is_ascii_whitespace()) {
                    return error(at, format!("a `{mark}` before a space opens nothing — Markdown's marks start right before a word; write `\\*` for a star"));
                }
                if !is_opening && (at == 0 || bytes[at - 1].is_ascii_whitespace()) {
                    return error(at, format!("a `{mark}` after a space ends nothing — Markdown's marks end right after a word; write `\\*` for a star"));
                }
                if is_bold_mark {
                    marks.is_bold = !marks.is_bold;
                    bold_at = at;
                } else {
                    marks.is_italic = !marks.is_italic;
                    italic_at = at;
                }
                at += width;
            }
            b'[' => {
                let (close, target, after): (usize, &'a str, usize) = part_end(sentence, at)?;
                part = Some((at, close, after, marks.is_bold, marks.is_italic));
                if is_name(target) {
                    marks.run = Some(target);
                } else {
                    marks.url = Some(target);
                }
                at += 1;
            }
            b']' => {
                let Some((open, _, after, was_bold, was_italic)) = part.filter(|part| part.1 == at) else {
                    return error(at, "a `]` with no `[` — write `\\]` for a bracket");
                };
                if marks.is_bold != was_bold {
                    return error(bold_at.max(open), "a `**` crosses the `]` of `[…](name)` — open and end it on one side");
                }
                if marks.is_italic != was_italic {
                    return error(italic_at.max(open), "a `*` crosses the `]` of `[…](name)` — open and end it on one side");
                }
                marks.run = None;
                marks.url = None;
                part = None;
                at = after;
            }
            b'{' => {
                let Some(close) = sentence[at..].find('}') else {
                    return error(at, "a `{` with no `}` — write `\\{` for a brace");
                };
                let inner: &'a str = &sentence[at + 1..at + close];
                match inner.strip_prefix('$') {
                    Some(name) if is_name(name) => each(SentencePiece::Value(name), marks),
                    None if is_name(inner) => each(SentencePiece::Child(inner), marks),
                    _ => return error(at, format!("`{{{inner}}}` is no place — `{{$name}}` shows a value, `{{name}}` a child of the Label; write `\\{{` for a brace")),
                }
                at += close + 1;
            }
            _ => return error(at, "a `}` with no `{` — write `\\}` for a brace"),
        }
        text_from = at;
    }
    if text_from < bytes.len() {
        each(SentencePiece::Text(&sentence[text_from..]), marks);
    }
    if marks.is_bold {
        return error(bold_at, "a `**` with no end — bold ends at the next `**`");
    }
    if marks.is_italic {
        return error(italic_at, "a `*` with no end — italic ends at the next `*`; write `\\*` for a star");
    }
    Ok(())
}

/// A name a sentence uses: a value's, a child's or a `Run`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NameUse<'a> {
    Value(&'a str),
    Child(&'a str),
    Run(&'a str),
}

impl NameUse<'_> {
    /// The name as a sentence writes it.
    fn spelled(self) -> String {
        match self {
            NameUse::Value(name) => format!("`{{${name}}}`"),
            NameUse::Child(name) => format!("`{{{name}}}`"),
            NameUse::Run(name) => format!("`[…]({name})`"),
        }
    }
}

/// The names `sentence` uses, each once, in order; read as Markdown when
/// `is_markdown`, as the build read the English one.
fn names_of(sentence: &str, is_markdown: bool) -> Result<Vec<NameUse<'_>>, SentenceError> {
    if is_markdown {
        let mut names: FileNamesFound<'_> = FileNamesFound::default();
        read_file_markdown(sentence, true, &mut names)?;
        let mut used: Vec<NameUse<'_>> = Vec::new();
        used.extend(names.runs.iter().copied().map(NameUse::Run));
        used.extend(names.values.iter().copied().map(NameUse::Value));
        used.extend(names.children.iter().copied().map(NameUse::Child));
        used.sort_unstable();
        used.dedup();
        return Ok(used);
    }
    let mut names: Vec<NameUse<'_>> = Vec::new();
    read_sentence(sentence, |piece, marks| {
        match piece {
            SentencePiece::Value(name) => names.push(NameUse::Value(name)),
            SentencePiece::Child(name) => names.push(NameUse::Child(name)),
            SentencePiece::Text(_) => {}
        }
        if let Some(run) = marks.run {
            names.push(NameUse::Run(run));
        }
    })?;
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

/// Whether `translated` can stand for the sentence `english`: it reads,
/// and it names the same values, children and `Run`s, in any order.
///
/// Needed by a program's translation test: the build checks the English
/// sentence, and sees no translation file. A translation that fails here
/// shows the English sentence when the program runs.
///
/// Returns what is wrong: the translation does not read, lost a name, or
/// has one the English sentence lacks.
pub fn check_translation(english: &str, translated: &str) -> Result<(), String> {
    // A translation is read the way its English text is: a text of
    // headings and lists in each language.
    let is_markdown: bool = is_markdown_text(english);
    let theirs: Vec<NameUse<'_>> = match names_of(english, is_markdown) {
        Ok(theirs) => theirs,
        // A lone star or bracket builds in a Document's text alone, which names
        // nothing.
        Err(_) if markdown_names(english, false).is_ok() => return Ok(()),
        Err(e) => return Err(format!("the English sentence does not read: {e}")),
    };
    let ours: Vec<NameUse<'_>> = names_of(translated, is_markdown).map_err(|e| format!("the translation does not read: {e}"))?;
    if let Some(lost) = theirs.iter().find(|name| !ours.contains(name)) {
        return Err(format!("the translation lost {}", lost.spelled()));
    }
    if let Some(added) = ours.iter().find(|name| !theirs.contains(name)) {
        return Err(format!("the translation has {}, which the English sentence does not", added.spelled()));
    }
    let english_boxes: Vec<&str> = boxes_of(english, is_markdown);
    let translated_boxes: Vec<&str> = boxes_of(translated, is_markdown);
    if let Some(name) = english_boxes.iter().find(|name| english_boxes.iter().filter(|n| n == name).count() != translated_boxes.iter().filter(|n| n == name).count()) {
        return Err(format!("the translation writes `{{{name}}}` {} times, the English sentence {} — a box is written as often as in the English, which the build made its copies for", translated_boxes.iter().filter(|n| *n == name).count(), english_boxes.iter().filter(|n| *n == name).count()));
    }
    Ok(())
}

/// The names `sentence` writes as boxes, each time it writes one; none
/// when it does not read.
fn boxes_of(sentence: &str, is_markdown: bool) -> Vec<&str> {
    if is_markdown {
        let mut names: FileNamesFound<'_> = FileNamesFound::default();
        return match read_file_markdown(sentence, true, &mut names) {
            Ok(()) => names.children,
            Err(_) => Vec::new(),
        };
    }
    let mut boxes: Vec<&str> = Vec::new();
    let _ = read_sentence(sentence, |piece, _| {
        if let SentencePiece::Child(name) = piece {
            boxes.push(name);
        }
    });
    boxes
}

/// Whether `text` needs Markdown's reader (`markdown::read_markdown_in_file`)
/// and not `read_sentence`: it has a block (a heading, an item of a list,
/// a quote, a block of code, a rule, two paragraphs) or a mark the
/// sentence reader does not read (`` `code` ``, `_italic_`, `~~struck~~`,
/// a tag, an entity, a picture, a line end that breaks the line).
///
/// Needed so one text means the same whoever reads it, and a sentence (a
/// Label's few words, nearly every `rich"…"`) is read with no allocation.
pub fn is_markdown_text(text: &str) -> bool {
    let has_lines: bool = text.contains('\n');
    for line in text.split('\n') {
        let indent: usize = line.len() - line.trim_start_matches(' ').len();
        let line: &str = line.trim_start_matches(' ');
        if line.is_empty() {
            // An empty line between two lines starts a paragraph; an empty
            // text is none.
            if has_lines {
                return true;
            }
            continue;
        }
        if indent <= 3 && starts_block(line) {
            return true;
        }
        if line.ends_with('\\') && !line.ends_with("\\\\") {
            return true;
        }
    }
    let bytes: &[u8] = text.as_bytes();
    let mut at: usize = 0;
    while at < bytes.len() {
        let is_word = |at: usize| bytes.get(at).is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte >= 0x80);
        match bytes[at] {
            b'\\' => at += 1,
            b'`' => return true,
            b'_' if !is_word(at.wrapping_sub(1)) || !is_word(at + 1) => return true,
            b'~' if bytes.get(at + 1) == Some(&b'~') => return true,
            b'<' if bytes.get(at + 1).is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?')) => return true,
            b'&' if bytes.get(at + 1).is_some_and(|next| *next == b'#' || next.is_ascii_alphabetic()) && text[at..].find(';').is_some_and(|end| end > 1 && text[at + 1..at + end].bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'#')) => return true,
            b'!' if bytes.get(at + 1) == Some(&b'[') => return true,
            _ => {}
        }
        at += 1;
    }
    false
}

/// Whether `line`, its indent taken off, opens a block of Markdown: a
/// heading, a quote, an item of a list, a fence of code, a rule.
fn starts_block(line: &str) -> bool {
    let bytes: &[u8] = line.as_bytes();
    let is_gap = |at: usize| bytes.get(at).is_none_or(|byte| *byte == b' ' || *byte == b'\t');
    let hashes: usize = bytes.iter().take_while(|byte| **byte == b'#').count();
    if (1..=6).contains(&hashes) && is_gap(hashes) {
        return true;
    }
    if line.starts_with('>') || line.starts_with("```") || line.starts_with("~~~") {
        return true;
    }
    if matches!(bytes[0], b'-' | b'+' | b'*') && is_gap(1) {
        return true;
    }
    let digits: usize = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if (1..=9).contains(&digits) && matches!(bytes.get(digits), Some(b'.' | b')')) && is_gap(digits + 1) {
        return true;
    }
    // A rule (`---`, `***`, `___`) or a heading's underline (`===`).
    let first: u8 = bytes[0];
    matches!(first, b'-' | b'*' | b'_' | b'=') && bytes.iter().filter(|byte| **byte == first).count() >= 3 && bytes.iter().all(|byte| *byte == first || *byte == b' ')
}

/// The names a text Markdown's reader reads uses (`read_file_markdown`):
/// its `Run`s and values each once, its boxes each time, each in the
/// order the text writes them.
#[derive(Default)]
pub(crate) struct FileNamesFound<'a> {
    pub(crate) runs: Vec<&'a str>,
    pub(crate) values: Vec<&'a str>,
    pub(crate) children: Vec<&'a str>,
    /// The build's pictures it shows (`![words](res://…)`), each time.
    pub(crate) pictures: Vec<&'a str>,
}

/// The names a text Markdown's reader reads uses, for the build to check
/// them. `refuses_lone_marks`: see `markdown::FileNames`.
///
/// Returns the first thing that does not read.
pub(crate) fn markdown_names(text: &str, refuses_lone_marks: bool) -> Result<FileNamesFound<'_>, SentenceError> {
    let mut found: FileNamesFound<'_> = FileNamesFound::default();
    read_file_markdown(text, refuses_lone_marks, &mut found)?;
    Ok(found)
}

/// Reads `text` as Markdown with a file's names, for the names alone.
#[cfg(feature = "markdown")]
fn read_file_markdown<'a>(text: &'a str, refuses_lone_marks: bool, found: &mut FileNamesFound<'a>) -> Result<(), SentenceError> {
    struct Collect<'f, 'a> {
        found: &'f mut FileNamesFound<'a>,
        text: &'a str,
        refuses_lone_marks: bool,
    }
    impl Collect<'_, '_> {
        /// `name` as a slice of the text, so it lives as long as the
        /// text: every name a text uses is written in it.
        fn in_text<'s>(text: &'s str, name: &str) -> &'s str {
            text.find(name).map_or("", |at| &text[at..at + name.len()])
        }
    }
    impl crate::markdown::FileNames for Collect<'_, '_> {
        fn run_format(&mut self, name: &str) -> TextFormat {
            let name: &str = Collect::in_text(self.text, name);
            if !self.found.runs.contains(&name) {
                self.found.runs.push(name);
            }
            TextFormat::PLAIN
        }
        fn push_value(&mut self, name: &str, _: &TextFormat, _: &mut crate::blocks::Blocks) {
            let name: &str = Collect::in_text(self.text, name);
            if !self.found.values.contains(&name) {
                self.found.values.push(name);
            }
        }
        fn push_child(&mut self, name: &str, _: usize, _: &TextFormat, _: &mut crate::blocks::Blocks) {
            self.found.children.push(Collect::in_text(self.text, name));
        }
        fn picture(&mut self, address: &str) {
            self.found.pictures.push(Collect::in_text(self.text, address));
        }
        fn refuses_lone_marks(&self) -> bool {
            self.refuses_lone_marks
        }
    }
    let formats: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(crate::units::Epx(16.0), crate::page::Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255]));
    let mut blocks: crate::blocks::Blocks = crate::blocks::Blocks::new();
    crate::markdown::read_markdown_in_file(text, &formats, &mut Collect { found, text, refuses_lone_marks }, &mut blocks)
}

/// With no Markdown reader, a text that needs one does not read.
#[cfg(not(feature = "markdown"))]
fn read_file_markdown<'a>(_: &'a str, _: bool, _: &mut FileNamesFound<'a>) -> Result<(), SentenceError> {
    error(0, "a text with Markdown's blocks needs gogo's `markdown` feature")
}

/// The boxes of a sentence whose places are counted
/// (`build_sentence`): a box written past them is laid out at its first
/// place's copy.
pub(crate) const BOXES_COUNTED: usize = 16;

/// A node's name as its file writes it: `guide` for `card/guide`, the
/// `guide` in a widget placed as `card`.
///
/// Needed because a sentence is written beside its Label's children: it
/// names them as they are written there, wherever its widget is placed.
pub(crate) fn name_in_file(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Whether `node_name`, a child's name, is the child for the `place`-th
/// `{name}` of a sentence: `name` for the first, `name#2` for the second.
///
/// Needed to find the copies the compiler made for a box written more
/// than once, with no name made for the search.
pub(crate) fn is_box_place(node_name: &str, name: &str, place: usize) -> bool {
    let written: &str = name_in_file(node_name);
    if place == 1 {
        return written == name;
    }
    written.strip_prefix(name).and_then(|rest| rest.strip_prefix('#')).and_then(|digits| digits.parse::<usize>().ok()) == Some(place)
}

/// Builds `sentence` into `out`, emptied first: its letters in the
/// formats its marks give. `run_format(name)` is the format of the `Run`
/// named `name`; `value(name)` the text of the value `name`, in a run of
/// its own kept apart from the words around it (`TextFormat::is_isolated`),
/// so a Latin file name in an Arabic sentence stays whole; `child(name)`
/// the Label's child `name` that a `{name}` lays into the line as a box;
/// `link` the format of a link's words (`[words](https://…)`), each link
/// an id from 0 in the order the sentence writes them.
///
/// Needed by the running program for the sentence of the shown
/// language. `out` keeps its room: built again, it allocates nothing
/// once its letters and runs have had their most.
///
/// Returns an error, with `out` holding the sentence up to it, when the
/// sentence does not read.
pub(crate) fn build_sentence<'v>(out: &mut RichText, sentence: &str, run_format: impl Fn(&str) -> TextFormat, value: impl Fn(&str) -> &'v str, child: impl Fn(&str, usize) -> Option<NodeId>, link: &TextFormat) -> Result<(), SentenceError> {
    out.clear();
    // The boxes written so far, to count each one's place: the third
    // `{save}` is `save#3`.
    let mut written: [&str; BOXES_COUNTED] = [""; BOXES_COUNTED];
    let mut count: usize = 0;
    // The link being read, by where its address sits in the sentence, and
    // how many links came before it: the next one's id.
    let mut open_link: Option<(usize, LinkId)> = None;
    let mut links: u32 = 0;
    read_sentence(sentence, |piece, marks| {
        let mut format: TextFormat = match (marks.run, marks.url) {
            (Some(run), _) => run_format(run),
            (None, Some(url)) => {
                let id: LinkId = match open_link {
                    Some((at, id)) if at == url.as_ptr() as usize => id,
                    _ => {
                        let id: LinkId = LinkId(links);
                        links += 1;
                        out.set_link_url(id, url);
                        open_link = Some((url.as_ptr() as usize, id));
                        id
                    }
                };
                TextFormat { tap: Some(Tap::Link(id)), ..link.clone() }
            }
            (None, None) => TextFormat::PLAIN,
        };
        format.is_bold |= marks.is_bold;
        format.is_italic |= marks.is_italic;
        match piece {
            SentencePiece::Text(text) => out.push_with(text, &format),
            SentencePiece::Value(name) => {
                format.is_isolated = true;
                out.push_with(value(name), &format);
            }
            // A name that is no child is a build error (G2029).
            SentencePiece::Child(name) => {
                let place: usize = 1 + written[..count.min(BOXES_COUNTED)].iter().filter(|before| **before == name).count();
                if count < BOXES_COUNTED {
                    written[count] = name;
                }
                count += 1;
                if let Some(node) = child(name, place) {
                    out.push_box_with(node, &format);
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A translation writes a box as often as the English does, the build
    /// having made the copies from the English; a value any number of
    /// times.
    #[test]
    fn a_translation_writes_a_box_as_often_as_the_english() {
        assert!(check_translation("Press {save} or {save}.", "Drücke {save} oder {save}.").is_ok());
        assert!(check_translation("Press {save} or {save}.", "Drücke {save}.").is_err());
        assert!(check_translation("Press {save}.", "Drücke {save} {save}.").is_err());
        assert!(check_translation("Saved {$name}.", "{$name}: {$name} gespeichert.").is_ok());
    }

    /// The child for each place of a box: `save`, then `save#2`, `save#3`.
    #[test]
    fn each_place_of_a_box_is_its_own_child() {
        assert!(is_box_place("save", "save", 1));
        assert!(is_box_place("save#2", "save", 2));
        assert!(!is_box_place("save#2", "save", 1));
        assert!(!is_box_place("save", "save", 2));
        assert!(!is_box_place("saved#2", "save", 2));
    }

    /// The pieces of `sentence`, each as `(piece, bold, italic, run)`.
    fn pieces(sentence: &str) -> Vec<(SentencePiece<'_>, bool, bool, Option<&str>)> {
        let mut out: Vec<(SentencePiece<'_>, bool, bool, Option<&str>)> = Vec::new();
        read_sentence(sentence, |piece, marks| out.push((piece, marks.is_bold, marks.is_italic, marks.run))).expect("reads");
        out
    }

    fn fails(sentence: &str) -> String {
        read_sentence(sentence, |_, _| {}).expect_err(sentence).message
    }

    #[test]
    fn marks_give_bold_italic_and_a_runs_format() {
        use SentencePiece::*;
        assert_eq!(pieces("Saved to **{$file}** in [your *own* docs](docs)."), vec![
            (Text("Saved to "), false, false, None),
            (Value("file"), true, false, None),
            (Text(" in "), false, false, None),
            (Text("your "), false, false, Some("docs")),
            (Text("own"), false, true, Some("docs")),
            (Text(" docs"), false, false, Some("docs")),
            (Text("."), false, false, None),
        ]);
        assert_eq!(pieces("***both*** {icon}"), vec![(Text("both"), true, true, None), (Text(" "), false, false, None), (Child("icon"), false, false, None)]);
    }

    #[test]
    fn an_escape_is_its_letter_and_marks_nothing() {
        use SentencePiece::*;
        assert_eq!(pieces(r"2 \* 3 \[x\] \{y\} a\\b"), vec![
            (Text("2 "), false, false, None),
            (Text("*"), false, false, None),
            (Text(" 3 "), false, false, None),
            (Text("["), false, false, None),
            (Text("x"), false, false, None),
            (Text("]"), false, false, None),
            (Text(" "), false, false, None),
            (Text("{"), false, false, None),
            (Text("y"), false, false, None),
            (Text("}"), false, false, None),
            (Text(" a"), false, false, None),
            (Text("\\"), false, false, None),
            (Text("b"), false, false, None),
        ]);
    }

    #[test]
    fn a_mark_with_nothing_to_mark_does_not_read() {
        assert!(fails("2 * 3").contains("before a space opens nothing"));
        assert!(fails("*a *").contains("after a space ends nothing"));
        assert!(fails("*a").contains("`*` with no end"));
        assert!(fails("**bold").contains("`**` with no end"));
        assert!(fails("a ] b").contains("`]` with no `[`"));
        assert!(fails("a [b c").contains("`[` with no `]`"));
        assert!(fails("[words] here").contains("no `(name)`"));
        assert!(fails("[words](two words)").contains("no address"));
        assert!(fails("[a [b](x)](y)").contains("holds no part"));
        assert!(fails("[](x)").contains("holds no words"));
        assert!(fails("[a **b](x) c**").contains("crosses the `]`"));
        assert!(fails("a } b").contains("`}` with no `{`"));
        assert!(fails("a { b").contains("`{` with no `}`"));
        assert!(fails("{two words}").contains("is no place"));
        assert!(fails("{$}").contains("is no place"));
        assert!(fails(r"a \q").contains("unknown escape"));
    }

    /// Any ASCII punctuation escapes, as in Markdown; a link to an address
    /// is no `Run`'s name.
    #[test]
    fn an_address_links_and_any_punctuation_escapes() {
        use SentencePiece::*;
        assert_eq!(pieces(r"a\_b \# [guide](https://example.com/g)"), vec![
            (Text("a"), false, false, None),
            (Text("_"), false, false, None),
            (Text("b "), false, false, None),
            (Text("#"), false, false, None),
            (Text(" "), false, false, None),
            (Text("guide"), false, false, None),
        ]);
        let mut urls: Vec<Option<&str>> = Vec::new();
        read_sentence("[guide](https://example.com/g) [notes](notes)", |_, marks| urls.push(marks.url)).expect("reads");
        assert_eq!(urls, vec![Some("https://example.com/g"), None, None]);
    }

    /// A text with a block or a mark the sentence reader does not read goes
    /// to Markdown's reader; a sentence stays.
    #[test]
    fn a_block_or_a_markdown_mark_needs_markdowns_reader() {
        for text in ["# Help", "Line\n\nNext paragraph", "- one", "1. first", "> said", "```", "---", "a `code` b", "_italic_", "~~gone~~", "<b>", "&amp;", "![x](y)", "line\\\nnext"] {
            assert!(is_markdown_text(text), "{text:?}");
        }
        for text in ["Saved to **{$file}** in [docs](docs).", "file_name", "Save & close", "a < b", "2 \\* 3", "#hashtag", "10.5 km", "x - y"] {
            assert!(!is_markdown_text(text), "{text:?}");
        }
    }

    /// The format a test's `Run` `name` gives: a size and a press of its
    /// own, so a word in the wrong format shows.
    #[cfg(feature = "markdown")]
    fn test_run_format(name: &str) -> TextFormat {
        TextFormat { font_size: Some(crate::units::Epx(name.len() as f32)), tap: Some(Tap::Run(NodeId::from_index(name.len()))), ..TextFormat::PLAIN }
    }

    /// The text of a test's value `name`.
    #[cfg(feature = "markdown")]
    fn test_value(name: &str) -> &'static str {
        if name == "file" { "notes.md" } else { "?" }
    }

    /// The node a test's box `name` holds at its `place`-th place.
    #[cfg(feature = "markdown")]
    fn test_child(name: &str, place: usize) -> Option<NodeId> {
        Some(NodeId::from_index(name.len() * 10 + place))
    }

    /// Each sentence, built by the sentence reader and read by Markdown's
    /// reader with the same names, gives the same letters, formats, boxes
    /// and links.
    ///
    /// Red when the two readers read a mark they share differently: the
    /// same `rich"…"` would mean two things.
    #[cfg(feature = "markdown")]
    #[test]
    fn a_sentence_reads_the_same_with_markdowns_reader() {
        struct Names;
        impl crate::markdown::FileNames for Names {
            fn run_format(&mut self, name: &str) -> TextFormat {
                test_run_format(name)
            }
            fn push_value(&mut self, name: &str, format: &TextFormat, out: &mut crate::blocks::Blocks) {
                out.push_with(test_value(name), format);
            }
            fn push_child(&mut self, name: &str, place: usize, format: &TextFormat, out: &mut crate::blocks::Blocks) {
                if let Some(node) = test_child(name, place) {
                    out.push_box_with(node, format);
                }
            }
            fn picture(&mut self, _: &str) {}
        }
        let parts: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(crate::units::Epx(16.0), crate::page::Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255]));
        for sentence in [
            "Saved to **{$file}** in [your *own* docs](docs).",
            "***both*** {icon} and {icon}",
            "Read [the **guide**](https://example.com/g) or [notes](https://example.com/n).",
            r"2 \* 3 \[x\] \{y\} a\\b \_c\_",
            r"Tab\tand a line\nbreak",
            "a*b*c, **{$file}**{icon}",
        ] {
            let mut by_sentence: RichText = RichText::new();
            build_sentence(&mut by_sentence, sentence, test_run_format, test_value, test_child, &parts.link).expect("reads as a sentence");
            let mut blocks: crate::blocks::Blocks = crate::blocks::Blocks::new();
            crate::markdown::read_markdown_in_file(sentence, &parts, &mut Names, &mut blocks).expect("reads as Markdown");
            let mut by_markdown: RichText = RichText::new();
            blocks.write_rich(&mut by_markdown);
            let (one, other) = (by_sentence.as_rich_str(), by_markdown.as_rich_str());
            let spans = |rich: crate::rich::RichStr<'_>| -> Vec<(String, TextFormat)> { rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect() };
            assert_eq!(spans(one), spans(other), "{sentence:?}");
            assert_eq!(one.boxes().iter().map(|line_box| (line_box.at, line_box.node)).collect::<Vec<_>>(), other.boxes().iter().map(|line_box| (line_box.at, line_box.node)).collect::<Vec<_>>(), "{sentence:?}");
            for link in 0..2 {
                assert_eq!(one.link_url(LinkId(link)), other.link_url(LinkId(link)), "{sentence:?}");
            }
        }
    }

    /// A link to an address gets an id from 0 and its address, in the
    /// link's format.
    #[test]
    fn a_link_to_an_address_gets_an_id_and_its_address() {
        let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let mut out: RichText = RichText::new();
        build_sentence(&mut out, "Read [the **guide**](https://example.com/g) or [notes](https://example.com/n).", |_| TextFormat::PLAIN, |_| "", |_, _| None, &link).expect("reads");
        let rich = out.as_rich_str();
        assert_eq!(rich.link_url(LinkId(0)), Some("https://example.com/g"));
        assert_eq!(rich.link_url(LinkId(1)), Some("https://example.com/n"));
        let taps: Vec<(String, Option<Tap>, bool)> = rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).tap, rich.format(format).is_bold)).collect();
        assert_eq!(taps, vec![
            ("Read ".to_string(), None, false),
            ("the ".to_string(), Some(Tap::Link(LinkId(0))), false),
            ("guide".to_string(), Some(Tap::Link(LinkId(0))), true),
            (" or ".to_string(), None, false),
            ("notes".to_string(), Some(Tap::Link(LinkId(1))), false),
            (".".to_string(), None, false),
        ]);
    }

    #[test]
    fn a_translation_names_what_the_english_names() {
        let english: &str = "Saved to **{$file}** in [your docs](docs) {draft}.";
        assert_eq!(check_translation(english, "{draft} **{$file}** wurde in [deinen Dokumenten](docs) gespeichert."), Ok(()));
        assert_eq!(check_translation(english, "**{$file}** gespeichert {draft}."), Err("the translation lost `[…](docs)`".to_string()));
        assert_eq!(check_translation(english, "[{$file}](docs) {draft} {$where}"), Err("the translation has `{$where}`, which the English sentence does not".to_string()));
        assert!(check_translation(english, "**{$file} [x](docs) {draft}").expect_err("no end").starts_with("the translation does not read"));
        // A Document's text, which no Label's sentence could be.
        #[cfg(feature = "markdown")]
        for (english, translated) in [("2 * 3", "3 * 2"), ("- [worked] Built\n- 2 * 3", "- [worked] Gebaut\n- 2 * 3")] {
            assert_eq!(check_translation(english, translated), Ok(()));
        }
    }

    #[test]
    fn a_sentence_is_built_in_its_formats_and_values_are_kept_apart() {
        let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let mut out: RichText = RichText::new();
        build_sentence(&mut out, "Saved to **{$file}** in [docs](docs).", |run| if run == "docs" { link.clone() } else { TextFormat::PLAIN }, |name| if name == "file" { "notes.md" } else { "" }, |_, _| None, &TextFormat::PLAIN).expect("reads");
        assert_eq!(out.text(), "Saved to notes.md in docs.");
        let rich = out.as_rich_str();
        let formats: Vec<(String, TextFormat)> = rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect();
        assert_eq!(formats, vec![
            ("Saved to ".to_string(), TextFormat::PLAIN),
            ("notes.md".to_string(), TextFormat { is_bold: true, is_isolated: true, ..TextFormat::PLAIN }),
            (" in ".to_string(), TextFormat::PLAIN),
            ("docs".to_string(), link.clone()),
            (".".to_string(), TextFormat::PLAIN),
        ]);
    }
}
