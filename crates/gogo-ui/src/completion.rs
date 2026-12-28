//! What fits at a place of a `.gogo` text: the list an editor opens under the
//! caret while a person types (`WrittenNames::completions`).
//!
//! The kinds, the properties and which kind takes which come from the tables
//! the compiler checks a file against (`page::kind_words`,
//! `PropKey::closed_words`), and the file's own names from the last compile
//! (`WrittenNames`): a list of its own would offer words that the compiler
//! refuses.

mod explained;
mod place;
mod rows;
mod word_at;

use std::borrow::Cow;
use std::ops::Range;

use crate::compile::{ATLAS_PICTURE_EXTS, FONT_EXTS, IMAGE_EXTS};
use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::written::WrittenNames;
pub use explained::{GogoWord, WordSort};
use place::{Place, Spot};
use rows::Rows;

/// The list for a place of a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Completions {
    /// The bytes of the text that a pick takes the place of: the word typed
    /// so far, and the rest of it after the caret.
    pub bytes: Range<usize>,
    /// Where a comma is missing before that word: after `text="OK"` in
    /// `text="OK" wi`. A pick writes it too.
    pub comma_at: Option<usize>,
    /// How many letters of the word are typed.
    pub typed: usize,
    /// How many of them it takes for the list to open by itself. 0: what
    /// comes next is one of a few, as after `halign=` and `$`.
    pub opens_at: usize,
    /// The best first.
    pub rows: Vec<Completion>,
}

/// A row of the list: one word that fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    /// What the row shows.
    pub word: String,
    /// What a pick writes: `width=` for `width`.
    pub text: String,
    /// At the row's right: what the word takes, its value, or the file that
    /// writes it. May be empty.
    pub note: String,
    /// What picking it does, in one sentence. Empty for a name that says
    /// nothing more of itself.
    pub explained: Cow<'static, str>,
    pub sort: CompletionSort,
    /// After a pick there is more to pick: the words of `halign=`.
    pub leads_on: bool,
}

/// What the word of a row is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompletionSort {
    /// A kind of gogo's, or a widget of the file's.
    Kind,
    /// A word that starts a line and makes no box: `when`, `style`.
    Keyword,
    Property,
    /// `on:activate`.
    Event,
    /// A word that a property takes.
    Word,
    /// A name the file gives: a style, a box, an anim.
    Name,
    /// A value of the theme or a widget's parameter, with its color when it
    /// is one; a color of the palette.
    Value { color: Option<Color_Straight_Srgb_4xU8_RGBA> },
    /// A file, by its path.
    File,
}

/// The files that a text in quotes can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSort {
    /// `uses "look.gogo"`, `page="menu.gogo"`.
    Gogo,
    /// `source="res://art/play.svg"`.
    Picture,
    /// `atlas toys source="res://toys.png"`: one made of pixels.
    AtlasPicture,
    /// `font="res://fonts/Light.ttf"`.
    Font,
}

impl FileSort {
    /// Whether a file called `name` is one, by its ending.
    pub fn takes(self, name: &str) -> bool {
        let endings: &[&str] = match self {
            FileSort::Gogo => &[".gogo"],
            FileSort::Picture => IMAGE_EXTS,
            FileSort::AtlasPicture => ATLAS_PICTURE_EXTS,
            FileSort::Font => FONT_EXTS,
        };
        endings.iter().any(|ending| name.len() > ending.len() && name.as_bytes()[name.len() - ending.len()..].eq_ignore_ascii_case(ending.as_bytes()))
    }
}

impl Completions {
    /// What picking `row` changes in the text: each range of bytes with what
    /// takes its place, in their order.
    pub fn edits<'a>(&self, row: &'a Completion) -> impl Iterator<Item = (Range<usize>, &'a str)> + use<'a> {
        self.comma_at.map(|at| (at..at, ",")).into_iter().chain([(self.bytes.clone(), row.text.as_str())])
    }

    /// Whether picking `row` changes nothing in `text`: its word is typed
    /// whole.
    pub fn is_typed_whole(&self, row: &Completion, text: &str) -> bool {
        self.comma_at.is_none() && text.get(self.bytes.clone()) == Some(row.text.as_str())
    }
}

impl WrittenNames {
    /// What fits at byte `at` of `text`, the file these names are of: the word
    /// that is typed there whole, those that begin with it, then those with a
    /// part that does, then those that have its letters in order.
    ///
    /// `files` gives the files of a sort that a line can name, each as it
    /// writes them (`look.gogo`, `res://art/play.svg`), the first in the list
    /// first. Asked only where a file's name is typed: gogo knows no folder.
    ///
    /// Returns `None` where nothing is picked (a comment, a number, the words
    /// of a `text=`) and where no word fits.
    ///
    /// Gotcha: the names are those of the last compile. A line written since
    /// has none yet.
    pub fn completions(&self, text: &str, at: usize, files: &mut dyn FnMut(FileSort) -> Vec<String>) -> Option<Completions> {
        let spot: Spot<'_> = Spot::read(text, at)?;
        let place: Place<'_> = spot.place()?;
        let mut bytes: Range<usize> = spot.bytes.clone();
        let mut typed: &str = spot.typed;
        let list: Vec<Completion> = match place {
            Place::File { sort, is_closed } => {
                // A pick writes the second `"` too, and the caret goes after it.
                bytes.end += usize::from(is_closed);
                // `res://` and the start of it say nothing of which file.
                typed = typed.strip_prefix(RES).unwrap_or(if RES.starts_with(typed) { "" } else { typed });
                rows::files(files(sort))
            }
            Place::Used => {
                let mut rows: Vec<Completion> = rows::own_parts();
                rows.extend(rows::files_in_quotes(files(FileSort::Gogo)));
                rows
            }
            _ => Rows::of(self, &spot, text, place),
        };
        if let Place::PropertyOf { name } = place {
            bytes.start += name.len() + 1;
            typed = &typed[name.len() + 1..];
        }
        // A name that a person makes up may be typed here: `Button ok`. A list
        // for a part of it would put a word in its place at Enter.
        let is_free: bool = place == Place::Member && spot.may_be_name();
        let mut ranked: Vec<(Fit, Completion)> = list.into_iter().filter_map(|row| Some((Fit::of(&row.word, typed)?, row))).filter(|(fit, _)| !is_free || *fit <= Fit::Start).collect();
        ranked.sort_by_key(|(fit, _)| *fit);
        let rows: Vec<Completion> = ranked.into_iter().map(|(_, row)| row).collect();
        let comma_at: Option<usize> = if place == Place::Member { spot.missing_comma() } else { None };
        (!rows.is_empty()).then(|| Completions { bytes, comma_at, typed: typed.chars().count(), opens_at: opens_at(place), rows })
    }
}

/// What the path of a picture and of a font starts with.
const RES: &str = "res://";

/// How many letters of a word at `place` open the list by themselves.
fn opens_at(place: Place<'_>) -> usize {
    match place {
        Place::LineStart | Place::Member | Place::Condition => 2,
        Place::Value { key } if !rows::is_one_of_few(key) => 1,
        _ => 0,
    }
}

/// How well a word fits the letters typed: the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// It is them: `$accent` before `$accent_dim`, so that Enter after a whole
    /// word writes no other.
    Whole,
    /// It begins with them.
    Start,
    /// A part of it does: `font_size` for `si`.
    PartStart,
    /// It has them in order, from its first letter on: `font_size` for `fsz`.
    Letters,
}

impl Fit {
    /// How well `word` fits `typed`, capitals or not; `None`: not at all.
    fn of(word: &str, typed: &str) -> Option<Fit> {
        // `$accent` begins with `acc` too.
        let bytes: &[u8] = word.strip_prefix('$').unwrap_or(word).as_bytes();
        let starts_at = |from: usize| bytes.get(from..from + typed.len()).is_some_and(|part| part.eq_ignore_ascii_case(typed.as_bytes()));
        if starts_at(0) {
            return Some(if bytes.len() == typed.len() { Fit::Whole } else { Fit::Start });
        }
        let is_part_start = |at: usize| matches!(bytes[at - 1], b'_' | b'.' | b':' | b'/' | b'-' | b' ') || (bytes[at].is_ascii_uppercase() && bytes[at - 1].is_ascii_lowercase());
        if (1..bytes.len()).any(|at| is_part_start(at) && starts_at(at)) {
            return Some(Fit::PartStart);
        }
        // Two letters in order are in most words.
        if typed.len() < 3 || !bytes.first()?.eq_ignore_ascii_case(&typed.as_bytes()[0]) {
            return None;
        }
        let mut rest = bytes.iter();
        typed.bytes().all(|letter| rest.any(|byte| byte.eq_ignore_ascii_case(&letter))).then_some(Fit::Letters)
    }
}

#[cfg(test)]
mod tests {
    use super::Fit;

    #[test]
    fn a_word_fits_by_its_start_a_part_or_its_letters() {
        assert_eq!(Fit::of("width", "wi"), Some(Fit::Start));
        assert_eq!(Fit::of("width", "width"), Some(Fit::Whole));
        assert_eq!(Fit::of("Button", "bu"), Some(Fit::Start));
        assert_eq!(Fit::of("$accent", "acc"), Some(Fit::Start));
        assert_eq!(Fit::of("font_size", "si"), Some(Fit::PartStart));
        assert_eq!(Fit::of("on:activate", "act"), Some(Fit::PartStart));
        assert_eq!(Fit::of("menuPanel", "pa"), Some(Fit::PartStart));
        assert_eq!(Fit::of("font_size", "fsz"), Some(Fit::Letters));
        assert_eq!(Fit::of("font_size", "fz"), None, "two letters are in most words");
        assert_eq!(Fit::of("font_size", "ize"), None, "not from its first letter");
        assert_eq!(Fit::of("gone", ""), Some(Fit::Start));
        assert_eq!(Fit::of("art/play-all.svg", "pl"), Some(Fit::PartStart));
        assert_eq!(Fit::of("art/play-all.svg", "all"), Some(Fit::PartStart));
    }
}
