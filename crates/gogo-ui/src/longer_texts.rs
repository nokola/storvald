//! Longer texts: a made-up language a page is tried in before it is
//! translated, every text it shows about 40% longer.
//!
//! A translation is often longer than its English (German runs about a
//! third longer), and a box sized to the English cuts it off or wraps it.

use crate::page::{Page, Prop, PropKey, Sentence, StrId, ThemeEntry, Value};
use crate::sentence::{SentencePiece, read_sentence};

impl Page {
    /// Makes every text the page shows about 40% longer, its vowels with
    /// marks over them (`Save` → `Sávésá`, `Open file` → `Öpénöp
    /// fíléfí`): a made-up language. A sentence keeps its marks and the
    /// names it writes (`{count}`); a path (`res://…`), a font, a link's
    /// address and a text with no letter stay as written.
    ///
    /// Needed by a tool that previews a `.gogo` file: a box sized to its
    /// English cuts off or wraps a translation, which is often longer,
    /// and a letter with a mark over it is taller than the font's
    /// capitals.
    ///
    /// Gotchas: a text code writes (`Runtime::set_text`, a repeat's
    /// items) stays as code writes it, and a sentence Markdown reads (a
    /// heading, a list) stays as written.
    pub fn lengthen_texts(&mut self) {
        // Each text once: one written in many places is one string.
        let mut made: Vec<(StrId, StrId)> = Vec::new();
        for at in 0..self.props.len() {
            let prop: Prop = self.props[at];
            let Value::VText { text, key } = prop.value else { continue };
            if is_no_shown_text(prop.key) {
                continue;
            }
            let longer: StrId = self.longer_of(text, &mut made);
            self.props[at].value = Value::VText { text: longer, key };
        }
        // A page value (`$title = "Settings"`), but for one a picture, a
        // font or an address is read from.
        let kept: Vec<StrId> = self.props.iter().filter(|prop| is_no_shown_text(prop.key)).filter_map(|prop| if let Value::VRef { name, .. } = prop.value { Some(name) } else { None }).collect();
        for at in 0..self.theme.len() {
            let entry: ThemeEntry = self.theme[at];
            let Value::VText { text, key } = entry.value else { continue };
            if kept.contains(&entry.name) {
                continue;
            }
            let longer: StrId = self.longer_of(text, &mut made);
            self.theme[at].value = Value::VText { text: longer, key };
        }
        for at in 0..self.document_texts.len() {
            let Value::VText { text, key } = self.document_texts[at].text else { continue };
            // Markdown's marks would be made longer too.
            if !self.document_texts[at].is_markdown {
                self.document_texts[at].text = Value::VText { text: self.longer_of(text, &mut made), key };
            }
        }
        for at in 0..self.sentences.len() {
            let sentence: Sentence = self.sentences[at];
            if sentence.is_markdown {
                continue;
            }
            if let Some(longer) = longer_sentence(self.str(sentence.english)) {
                self.sentences[at].english = self.intern(&longer);
            }
        }
    }

    /// The made-up language's string for the page's string `text`, made
    /// once (`made`): `text` itself for a path or a text with no letter.
    fn longer_of(&mut self, text: StrId, made: &mut Vec<(StrId, StrId)>) -> StrId {
        if let Some((_, longer)) = made.iter().find(|(from, _)| *from == text) {
            return *longer;
        }
        let words: &str = self.str(text);
        let longer: StrId = if words.starts_with("res://") || !words.chars().any(char::is_alphabetic) {
            text
        } else {
            let longer: String = longer_text(words);
            self.intern(&longer)
        };
        made.push((text, longer));
        longer
    }
}

/// Whether property `key` holds a text the page does not show as words:
/// a path, a font, a page's file, a link's address, a mark.
fn is_no_shown_text(key: PropKey) -> bool {
    matches!(key, PropKey::Source | PropKey::Font | PropKey::Areas | PropKey::PageFile | PropKey::Bullet | PropKey::Url)
}

/// `text` in the made-up language: each word with its vowels marked, and
/// 2 letters more for every 5, from its own start.
fn longer_text(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len() * 2);
    let mut word: Vec<char> = Vec::new();
    for letter in text.chars() {
        if letter.is_alphabetic() {
            word.push(letter);
            continue;
        }
        push_longer_word(&mut out, &word);
        word.clear();
        out.push(letter);
    }
    push_longer_word(&mut out, &word);
    out
}

/// Writes `word` in the made-up language: one word, with no space in it,
/// as a long German word is, so a box cannot wrap it.
fn push_longer_word(out: &mut String, word: &[char]) {
    let more: usize = (word.len() * 2).div_ceil(5);
    out.extend(word.iter().map(|letter| marked(*letter)));
    out.extend(word.iter().cycle().take(more).flat_map(|letter| marked(*letter).to_lowercase()));
}

/// `letter` with a mark over it, for a vowel.
fn marked(letter: char) -> char {
    match letter {
        'a' => 'á',
        'e' => 'é',
        'i' => 'í',
        'o' => 'ö',
        'u' => 'ü',
        'A' => 'Á',
        'E' => 'É',
        'I' => 'Í',
        'O' => 'Ö',
        'U' => 'Ü',
        other => other,
    }
}

/// `sentence`, a `text=rich"…"`, in the made-up language: its words
/// longer, its marks, names and addresses as written.
///
/// Returns `None` for a sentence that does not read: it stays as written.
fn longer_sentence(sentence: &str) -> Option<String> {
    let (start, end): (usize, usize) = (sentence.as_ptr() as usize, sentence.as_ptr() as usize + sentence.len());
    // Where each run of words is in the sentence. An escaped mark comes
    // as a letter of its own, from no place in the sentence: it stays.
    let mut words: Vec<(usize, usize)> = Vec::new();
    read_sentence(sentence, |piece, _| {
        if let SentencePiece::Text(text) = piece {
            let at: usize = text.as_ptr() as usize;
            if at >= start && at + text.len() <= end {
                words.push((at - start, at - start + text.len()));
            }
        }
    })
    .ok()?;
    let mut out: String = String::with_capacity(sentence.len() * 2);
    let mut written: usize = 0;
    for (from, to) in words {
        if from < written {
            continue;
        }
        out.push_str(&sentence[written..from]);
        out.push_str(&longer_text(&sentence[from..to]));
        written = to;
    }
    out.push_str(&sentence[written..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word gets its vowels marked and 2 letters more for every 5; what
    /// is no letter stays.
    #[test]
    fn a_word_is_two_fifths_longer() {
        assert_eq!(longer_text("Save"), "Sávésá");
        assert_eq!(longer_text("Open file"), "Öpénöp fíléfí");
        assert_eq!(longer_text("OK!"), "ÖKö!");
        assert_eq!(longer_text("100%"), "100%");
    }

    /// A sentence's names and marks stay as written.
    #[test]
    fn a_sentence_keeps_its_marks_and_names() {
        assert_eq!(longer_sentence("Delete *{count}* files?").as_deref(), Some("Délétédél *{count}* fílésfí?"));
        assert_eq!(longer_sentence("Read [the terms](https://a.b)").as_deref(), Some("Réádré [théth térmsté](https://a.b)"));
    }
}
