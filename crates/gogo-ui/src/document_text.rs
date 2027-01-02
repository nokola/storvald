//! The text that a `.gogo` file gives a Document on its own line:
//! `Document help text=rich"""…"""`.
//!
//! Needed apart from the other kinds' `text=`: a Document shows a text that it
//! keeps itself and reads block by block (`Runtime::set_markdown`), and no
//! string on its node. A page with no such line has an empty list.

use crate::page::{NodeId, Page, Value};
use crate::runtime::{Runtime, deref};

/// A Document's `text=` (`Page::document_texts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DocumentText {
    pub document: NodeId,
    /// A text with its key, or a `$value` that holds one.
    pub text: Value,
    /// `rich"…"`: Markdown. Else plain text.
    pub is_markdown: bool,
}

impl Runtime {
    /// Writes each text that the file gives a Document, as code would
    /// (`set_markdown`, `set_text`), in the shown language.
    ///
    /// Needed before a frame's resolve, and as a page opens, so code that adds to
    /// the text (`append_markdown`) finds it. Again only for new words: another
    /// language, a page value that code wrote.
    ///
    /// Gotcha: leaves a Document alone once code wrote a text of its own there, or
    /// the person typed in it.
    pub(crate) fn take_file_texts(&mut self, page: &Page) {
        self.file_texts_words = self.sentence_words;
        let locale = self.locale.clone();
        for of in &page.document_texts {
            let Value::VText { text, key } = deref(page, self.variant, of.text) else { continue };
            if self.is_document_text_from_file(of.document) != Some(false) {
                self.write_file_text(of.document, crate::locale::display(page, locale.as_deref(), text, key), of.is_markdown);
            }
        }
    }

    /// `take_file_texts`, when there are new words since the last time.
    #[inline]
    pub(crate) fn follow_file_texts(&mut self, page: &Page) {
        if !page.document_texts.is_empty() && self.file_texts_words != self.sentence_words {
            self.take_file_texts(page);
        }
    }
}
