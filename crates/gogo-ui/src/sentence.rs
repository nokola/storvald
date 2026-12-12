//! A sentence written `rich"…"` on a Label: read for its marks
//! (`read_sentence`), checked against a translation of it
//! (`check_translation`), and built into the rich text the Label shows
//! (`build_sentence`).
//!
//! The marks: `**bold**`, `*italic*`, `[words](name)` (the words take
//! the format of the Label's `Run` named `name`), `{$name}` (a value's
//! text) and `{name}` (the place of the Label's child `name`). Every
//! mark letter is a mark: a `*`, `[`, `]`, `{` or `}` meant as a letter
//! is written `\*`, `\[`, `\]`, `\{`, `\}`.

use crate::page::NodeId;
use crate::rich::{RichText, TextFormat};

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
fn is_name(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The part opened by the `[` at `open`: where its `]` is, the name in
/// the `(name)` after it, and where the sentence goes on after that.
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
                let name: &str = &inner[..close];
                if !is_name(name) {
                    return error(at + 2, format!("`({name})` after `[…]` names no `Run` — a name is letters, digits and `_`"));
                }
                if at == open + 1 {
                    return error(open, format!("`[](…)` holds no words — `[words]({name})` gives words a format"));
                }
                return Ok((at, name, at + 2 + close + 1));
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
                let text: &'a str = match letter {
                    'n' => "\n",
                    't' => "\t",
                    '"' | '\\' | '{' | '}' | '*' | '[' | ']' => &sentence[at + 1..at + 2],
                    other => return error(at, format!("unknown escape `\\{other}`")),
                };
                each(SentencePiece::Text(text), marks);
                at += 1 + letter.len_utf8();
            }
            b'*' => {
                if bytes.get(at + 1) == Some(&b'*') {
                    marks.is_bold = !marks.is_bold;
                    bold_at = at;
                    at += 2;
                } else {
                    marks.is_italic = !marks.is_italic;
                    italic_at = at;
                    at += 1;
                }
            }
            b'[' => {
                let (close, name, after): (usize, &'a str, usize) = part_end(sentence, at)?;
                part = Some((at, close, after, marks.is_bold, marks.is_italic));
                marks.run = Some(name);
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

/// The names `sentence` uses, each once, in order.
fn names_of(sentence: &str) -> Result<Vec<NameUse<'_>>, SentenceError> {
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
    let theirs: Vec<NameUse<'_>> = names_of(english).map_err(|e| format!("the English sentence does not read: {e}"))?;
    let ours: Vec<NameUse<'_>> = names_of(translated).map_err(|e| format!("the translation does not read: {e}"))?;
    if let Some(lost) = theirs.iter().find(|name| !ours.contains(name)) {
        return Err(format!("the translation lost {}", lost.spelled()));
    }
    if let Some(added) = ours.iter().find(|name| !theirs.contains(name)) {
        return Err(format!("the translation has {}, which the English sentence does not", added.spelled()));
    }
    let english_boxes: Vec<&str> = boxes_of(english);
    let translated_boxes: Vec<&str> = boxes_of(translated);
    if let Some(name) = english_boxes.iter().find(|name| english_boxes.iter().filter(|n| n == name).count() != translated_boxes.iter().filter(|n| n == name).count()) {
        return Err(format!("the translation writes `{{{name}}}` {} times, the English sentence {} — a box is written as often as in the English, which the build made its copies for", translated_boxes.iter().filter(|n| *n == name).count(), english_boxes.iter().filter(|n| *n == name).count()));
    }
    Ok(())
}

/// The names `sentence` writes as boxes, each time it writes one; none
/// when it does not read.
fn boxes_of(sentence: &str) -> Vec<&str> {
    let mut boxes: Vec<&str> = Vec::new();
    let _ = read_sentence(sentence, |piece, _| {
        if let SentencePiece::Child(name) = piece {
            boxes.push(name);
        }
    });
    boxes
}

/// Builds `sentence` into `out`, emptied first: its letters in the
/// formats its marks give. `run_format(name)` is the format of the `Run`
/// named `name`; `value(name)` the text of the value `name`, in a run of
/// its own kept apart from the words around it (`TextFormat::is_isolated`),
/// so a Latin file name in an Arabic sentence stays whole; `child(name)`
/// the Label's child `name` that a `{name}` lays into the line as a box.
///
/// Needed by the running program for the sentence of the shown
/// language. `out` keeps its room: built again, it allocates nothing
/// once its letters and runs have had their most.
///
/// Returns an error, with `out` holding the sentence up to it, when the
/// sentence does not read.
/// The boxes of a sentence whose places are counted
/// (`build_sentence`): a box written past them is laid out at its first
/// place's copy.
const BOXES_COUNTED: usize = 16;

/// Whether `written`, a child's name, is the child for the `place`-th
/// `{name}` of a sentence: `name` for the first, `name#2` for the second.
///
/// Needed to find the copies the compiler made for a box written more
/// than once, with no name made for the search.
pub(crate) fn is_box_place(written: &str, name: &str, place: usize) -> bool {
    if place == 1 {
        return written == name;
    }
    written.strip_prefix(name).and_then(|rest| rest.strip_prefix('#')).and_then(|digits| digits.parse::<usize>().ok()) == Some(place)
}

pub(crate) fn build_sentence<'v>(out: &mut RichText, sentence: &str, run_format: impl Fn(&str) -> TextFormat, value: impl Fn(&str) -> &'v str, child: impl Fn(&str, usize) -> Option<NodeId>) -> Result<(), SentenceError> {
    out.clear();
    // The boxes written so far, to count each one's place: the third
    // `{save}` is `save#3`.
    let mut written: [&str; BOXES_COUNTED] = [""; BOXES_COUNTED];
    let mut count: usize = 0;
    read_sentence(sentence, |piece, marks| {
        let mut format: TextFormat = marks.run.map_or(TextFormat::PLAIN, &run_format);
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
        assert!(fails("2 * 3").contains("`*` with no end"));
        assert!(fails("**bold").contains("`**` with no end"));
        assert!(fails("a ] b").contains("`]` with no `[`"));
        assert!(fails("a [b c").contains("`[` with no `]`"));
        assert!(fails("[words] here").contains("no `(name)`"));
        assert!(fails("[a [b](x)](y)").contains("holds no part"));
        assert!(fails("[](x)").contains("holds no words"));
        assert!(fails("[a **b](x) c**").contains("crosses the `]`"));
        assert!(fails("a } b").contains("`}` with no `{`"));
        assert!(fails("a { b").contains("`{` with no `}`"));
        assert!(fails("{two words}").contains("is no place"));
        assert!(fails("{$}").contains("is no place"));
        assert!(fails(r"a \q").contains("unknown escape"));
    }

    #[test]
    fn a_translation_names_what_the_english_names() {
        let english: &str = "Saved to **{$file}** in [your docs](docs) {draft}.";
        assert_eq!(check_translation(english, "{draft} **{$file}** wurde in [deinen Dokumenten](docs) gespeichert."), Ok(()));
        assert_eq!(check_translation(english, "**{$file}** gespeichert {draft}."), Err("the translation lost `[…](docs)`".to_string()));
        assert_eq!(check_translation(english, "[{$file}](docs) {draft} {$where}"), Err("the translation has `{$where}`, which the English sentence does not".to_string()));
        assert!(check_translation(english, "**{$file} [x](docs) {draft}").expect_err("no end").starts_with("the translation does not read"));
    }

    #[test]
    fn a_sentence_is_built_in_its_formats_and_values_are_kept_apart() {
        let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let mut out: RichText = RichText::new();
        build_sentence(&mut out, "Saved to **{$file}** in [docs](docs).", |run| if run == "docs" { link.clone() } else { TextFormat::PLAIN }, |name| if name == "file" { "notes.md" } else { "" }, |_, _| None).expect("reads");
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
