//! Which word of gogo's a place of a `.gogo` text is about (`GogoWord::at`):
//! what a tool shows the docs of while the caret goes through a file.

use std::ops::Range;

use super::explained::{GogoWord, WordSort};
use super::place::{Place, Spot};
use crate::syntax::{CodeWord, gogo_words};
use crate::written::state_before;

/// A word of a `.gogo` text, and the word of gogo's that it is
/// (`GogoWord::word_at`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordAt {
    /// The bytes of the text that say the word, a value's `$` and a style's
    /// `.` with it.
    pub bytes: Range<usize>,
    /// The word of gogo's that it is, or that it is a value of. `None`: gogo
    /// has none for it: a property or a kind that is written wrong, or a name
    /// that nothing writes.
    pub word: Option<GogoWord>,
}

impl GogoWord {
    /// The word of gogo's that byte `at` of `text`, a `.gogo` file, is about.
    ///
    /// The word it is in; in a value, the property that gets it; else what its
    /// line makes, and on a line with nothing on it, what the box around it is.
    ///
    /// Returns `None` in a comment, and where all of that is the project's own:
    /// a widget's line and its parameters (`WrittenNames::at` has those).
    pub fn at(text: &str, at: usize) -> Option<GogoWord> {
        let start: usize = text.get(..at)?.rfind('\n').map_or(0, |end| end + 1);
        let is_of_word = |letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '.' | ':');
        let end_of_word = |from: usize| from + text[from..].find(|letter| !is_of_word(letter)).unwrap_or(text.len() - from);
        let mut place: usize = end_of_word(at);
        loop {
            // A number and a text say nothing of themselves: what is before
            // their `=` does.
            if let Some(spot) = Spot::read(text, place)
                && spot.place().is_some()
            {
                return spot.says();
            }
            let line: &str = &text[start..place.min(at)];
            match line.rfind('=') {
                Some(equals) => place = start + equals,
                None => break,
            }
        }
        // `gap 12`: what the line begins with.
        let first: usize = start + text[start..].find(|letter: char| !matches!(letter, ' ' | '\t'))?;
        Spot::read(text, end_of_word(first))?.says()
    }
}

impl GogoWord {
    /// The word that byte `at` of `text`, a `.gogo` file, is in, and the word
    /// of gogo's that it is.
    ///
    /// Needed by a tool that shows the docs of a word a person clicks. As
    /// `at`, but a property and the first word of a line are themselves or
    /// nothing: `widht=3` is no word of gogo's, where `at` says what its line
    /// makes, and a click on it should say so.
    ///
    /// A value says the property that gets it, and a name what its line
    /// makes, as `at` has them.
    ///
    /// Returns `None` where no word is: between words, in a number, in a
    /// text in quotes, in a comment, on a sign.
    pub fn word_at(text: &str, at: usize) -> Option<WordAt> {
        let start: usize = text.get(..at)?.rfind('\n').map_or(0, |end| end + 1);
        let line: &str = text[start..].split('\n').next().unwrap_or("").trim_end_matches('\r');
        let mut words: Vec<(usize, usize, CodeWord)> = Vec::new();
        gogo_words(line, &mut state_before(text, start), |from, to, sort| words.push((from, to, sort)));
        // A style's `.` is a sign of its own before its word.
        let from_of = |&(from, _, sort): &(usize, usize, CodeWord)| if sort == CodeWord::Style { from.saturating_sub(1) } else { from };
        let &(from, to, sort) = words.iter().find(|word| (from_of(word)..word.1).contains(&(at - start)) && word.2 != CodeWord::Symbol)?;
        let written: &str = &line[from..to];
        let bytes: Range<usize> = start + from_of(&(from, to, sort))..start + to;
        let word: Option<GogoWord> = match sort {
            CodeWord::Comment | CodeWord::Number | CodeWord::Symbol | CodeWord::Quoted | CodeWord::Added | CodeWord::Removed => return None,
            // The project's own: `WrittenNames::at` has those that are written.
            CodeWord::Reference | CodeWord::Style => None,
            CodeWord::Kind | CodeWord::Property => GogoWord::at(text, at).filter(|found| written == found.word || written.rsplit(['.', ':']).next() == Some(found.word) || written.ends_with(&format!(".{}", found.word))),
            CodeWord::Keyword | CodeWord::Value | CodeWord::Name => GogoWord::at(text, at),
        };
        Some(WordAt { bytes, word })
    }
}

impl Spot<'_> {
    /// The word of gogo's that the caret's word is, or is about.
    fn says(&self) -> Option<GogoWord> {
        let line = |word: &str| GogoWord::find(WordSort::Line, word);
        let own: Option<GogoWord> = match self.place()? {
            Place::LineStart if self.block_head(0) == Some("text_theme") => GogoWord::find(WordSort::Part, self.typed),
            Place::LineStart => line(self.typed).or_else(|| self.key(self.typed)),
            Place::PropertyOf { name } => self.key(&self.typed[name.len() + 1..]),
            Place::Member => self.key(self.typed),
            Place::Condition => GogoWord::find(WordSort::State, self.typed),
            Place::Value { key } => self.key(key),
            Place::Reference { .. } | Place::Argument { .. } | Place::ItemField { .. } | Place::File { .. } => {
                let last = self.line().iter().rev().find(|word| word.sort == CodeWord::Property);
                last.and_then(|word| self.key(word.text))
            }
            Place::Style => None,
        };
        own.or_else(|| match self.head() {
            Some(head) => line(head).or_else(|| if self.block_head(0) == Some("text_theme") { GogoWord::find(WordSort::Part, head) } else { None }),
            None if self.typed.is_empty() => line(self.block_head(0)?),
            None => None,
        })
    }

    /// The word before an `=`: a property, an event, a word of an anim's step.
    /// In `menu.background` the property of the box `menu`.
    fn key(&self, key: &str) -> Option<GogoWord> {
        if let Some(event) = key.strip_prefix("on:") {
            return GogoWord::find(WordSort::Event, event);
        }
        let is_step: bool = matches!(self.head(), Some("transition" | "key")) || matches!(self.block_head(0), Some("anim" | "group" | "each" | "then" | "and"));
        let sorts: [WordSort; 2] = if is_step { [WordSort::Step, WordSort::Property] } else { [WordSort::Property, WordSort::Step] };
        let parts: [Option<&str>; 3] = [Some(key), key.split_once('.').map(|(_, rest)| rest), key.rsplit_once('.').map(|(_, last)| last)];
        parts.into_iter().flatten().find_map(|part| sorts.iter().find_map(|sort| GogoWord::find(*sort, part)))
    }
}

#[cfg(test)]
mod tests {
    use super::GogoWord;

    /// What the place marked `|` in `text` is about: `property width`.
    fn at(text: &str) -> String {
        let caret: usize = text.find('|').expect("a mark");
        GogoWord::at(&text.replace('|', ""), caret).map_or("nothing".to_string(), |word| word.to_string())
    }

    #[test]
    fn a_place_is_about_its_word_or_what_holds_it() {
        // On, before and after a word.
        for line in ["Lab|el title text=\"Hi\"", "|Label title", "Label| title"] {
            assert_eq!(at(line), "line Label", "{line}");
        }
        assert_eq!(at("Label title te|xt=\"Hi\", clip_text=end"), "property text");
        assert_eq!(at("Label title text=\"Hi\", clip_text|=end"), "property clip_text");
        // A value: the property that gets it.
        assert_eq!(at("Label title text=\"H|i\", clip_text=end"), "property text");
        assert_eq!(at("Label title text=\"a = |b\", clip_text=end"), "property text");
        assert_eq!(at("Label title text=\"Hi\", clip_text=e|nd"), "property clip_text");
        assert_eq!(at("Label title width=30|0, clip_text=end"), "property width");
        assert_eq!(at("Label title font_color=$acc|ent"), "property font_color");
        assert_eq!(at("Image a source=\"res://a|.svg\""), "property source");
        assert_eq!(at("Button ok text=\"OK\", on:acti|vate=Save"), "event activate");
        assert_eq!(at("Button ok text=\"OK\", on:activate=Sa|ve"), "event activate");
        assert_eq!(at("Button ok on:activate=go(wi|de)"), "event activate");
        // A name, a style, a number with no word: what the line makes.
        assert_eq!(at("Label tit|le text=\"Hi\""), "line Label");
        assert_eq!(at("Button ok .Qui|et text=\"OK\""), "line Button");
        assert_eq!(at("Column {\n    gap 1|2\n}"), "line gap");
        assert_eq!(at("uses \"lo|ok.gogo\""), "line uses");
        // On further lines of a line.
        assert_eq!(at("Label title text=\"Hi\",\n    wrap=tr|ue,\n    width=20"), "property wrap");
    }

    /// What `GogoWord::word_at` says of the place marked `|`: the letters of
    /// the word, and the word of gogo's.
    fn word_at(text: &str) -> String {
        let caret: usize = text.find('|').expect("a mark");
        let text: String = text.replace('|', "");
        GogoWord::word_at(&text, caret).map_or("no word".to_string(), |found| format!("{} -> {}", &text[found.bytes], found.word.map_or("nothing".to_string(), |word| word.to_string())))
    }

    #[test]
    fn a_clicked_word_is_itself_or_nothing() {
        assert_eq!(word_at("Col|umn main spacing=4 {"), "Column -> line Column");
        assert_eq!(word_at("Column main spa|cing=4 {"), "spacing -> property spacing");
        assert_eq!(word_at("Button ok on:acti|vate=Save"), "on:activate -> event activate");
        assert_eq!(word_at("when open {\n    menu.wid|th = 20\n}"), "menu.width -> property width");
        assert_eq!(word_at("anim go {\n    card.opa|city from=0, to=1\n}"), "card.opacity -> property opacity");
        assert_eq!(word_at("Button ok {\n    wh|en hovered background=red\n}"), "when -> line when");
        assert_eq!(word_at("Button ok {\n    when hov|ered background=red\n}"), "hovered -> state hovered");
        // A value: the property that gets it. A name: what its line makes.
        assert_eq!(word_at("Label title halign=cen|ter"), "center -> property halign");
        assert_eq!(word_at("Label tit|le text=\"Hi\""), "title -> line Label");
        // Written wrong: no word of gogo's, where `at` says the line's.
        assert_eq!(word_at("Label title wid|ht=3"), "widht -> nothing");
        assert_eq!(word_at("Col|um main {\n}"), "Colum -> nothing");
        assert_eq!(word_at("Label title font_color=$acc|ent"), "$accent -> nothing");
        assert_eq!(word_at("Button ok .Qui|et text=\"OK\""), ".Quiet -> nothing");
        // No word.
        for line in ["Label title text=\"H|i\"", "Label title width=30|0", "// a no|te", "Label title width|=300", "Label | title"] {
            assert_eq!(word_at(line), "no word", "{line}");
        }
    }

    #[test]
    fn a_word_is_what_its_block_makes_it() {
        assert_eq!(at("Button ok {\n    when sele|cted background=red\n}"), "state selected");
        assert_eq!(at("Button ok sele|cted=true"), "property selected");
        assert_eq!(at("when screen.land|scape {\n    menu.width = 20\n}"), "state screen.landscape");
        assert_eq!(at("when open {\n    menu.wid|th = 20\n}"), "property width");
        assert_eq!(at("when open {\n    menu.translate.|y = 20\n}"), "property translate.y");
        assert_eq!(at("anim go {\n    card.opacity from=0, t|o=1, duration=0.2\n}"), "step to");
        assert_eq!(at("anim go {\n    card.opa|city from=0, to=1\n}"), "property opacity");
        assert_eq!(at("Gradient g from=0x0, t|o=1x1"), "property to");
        assert_eq!(at("text_theme Reader {\n    h|2 font_size=20\n}"), "part h2");
        assert_eq!(at("text_theme Reader {\n    h2 font_|size=20\n}"), "property font_size");
        // Nothing is on the line: the box around it.
        assert_eq!(at("Column {\n    |\n    Label a\n}"), "line Column");
        // Words that are none of gogo's.
        assert_eq!(at("// a no|te = 3"), "nothing");
        assert_eq!(at("FileMenu can_ch|ange=true"), "nothing");
        assert_eq!(at("Column {\n    File|Menu on:rename=Rename\n}"), "nothing");
        assert_eq!(at("|"), "nothing");
    }
}
