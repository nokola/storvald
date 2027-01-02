//! A Document's `text=`: read at its line, then moved from its node to the
//! page's list (`crate::document_text`).

use super::Compiler;
use crate::document_text::DocumentText;
use crate::page::{KeyId, Kind, NO_KEY, NO_NODE, NodeId, PropKey, RichId, StrId, Value};

/// What to do about a Document's text that the build cannot give it.
const CODE_WRITES_IT: &str = "code writes it with `set_markdown`, or `set_text` for plain text";

impl Compiler<'_> {
    /// A Document's `text=rich"…"/key`: Markdown, as `set_markdown` reads it.
    ///
    /// Returns what the node's `text=` holds until `place_document_texts`: the
    /// text's place in `markdown_texts`.
    pub(super) fn document_markdown(&mut self, text: &str, term: Option<&str>, line: u32) -> Value {
        if cfg!(feature = "markdown") {
            match crate::sentence::markdown_names(text, false) {
                Ok(found) => {
                    let name: Option<String> = found.runs.first().map(|run| format!("[…]({run})")).or_else(|| found.values.first().map(|value| format!("{{${value}}}"))).or_else(|| found.children.first().map(|child| format!("{{{child}}}")));
                    if let Some(name) = name {
                        self.error("G2041", line, format!("`{name}` in a Document's text names something of the file, and only a Label's `text=rich\"…\"` does — give a link its whole address, write `\\{{` for a brace, or show the words in a Label"));
                    }
                    // The build puts each picture into the program.
                    for address in &found.pictures {
                        self.image_key(address, line);
                    }
                }
                Err(e) => self.error("G2026", line, format!("this text does not read: {}", e.message)),
            }
        } else {
            self.error("G2038", line, "a Document's `text=rich\"…\"` is Markdown — gogo reads it with its `markdown` feature, which this program turned off; turn the feature on, or write plain text: `text=\"…\"`");
        }
        let key: KeyId = match term {
            Some("_") | None => NO_KEY,
            Some(term) => self.key(term, text, line),
        };
        let text: StrId = self.intern(text);
        self.markdown_texts.push((text, key));
        Value::VRich(RichId::from_index(self.markdown_texts.len() - 1))
    }

    /// Moves each Document's `text=` from its node to `Page::document_texts`.
    ///
    /// Needed once the nodes have their numbers, and before the Labels' rich
    /// texts are tied to them (`place_sentences`), which are found by the same
    /// kind of value.
    pub(super) fn place_document_texts(&mut self) {
        let markdown_texts: Vec<(StrId, KeyId)> = std::mem::take(&mut self.markdown_texts);
        for at in 0..self.page.nodes.len() {
            let document: NodeId = NodeId::from_index(at);
            let (first, count): (u32, u32) = self.page.nodes[document].props;
            if self.page.nodes[document].kind != Kind::Document {
                continue;
            }
            let words: std::ops::Range<usize> = first as usize..(first + count) as usize;
            // A style's comes before the line's own.
            let Some(place) = self.page.props[words.clone()].iter().rposition(|prop| prop.key == PropKey::Text) else { continue };
            let written: Value = self.page.props[first as usize + place].value;
            let others: Vec<crate::page::Prop> = self.page.props[words.clone()].iter().filter(|prop| prop.key != PropKey::Text).copied().collect();
            self.page.props[words.start..words.start + others.len()].copy_from_slice(&others);
            self.page.nodes[document].props = (first, others.len() as u32);
            let (text, is_markdown): (Value, bool) = match written {
                Value::VRich(rich) => {
                    let (text, key): (StrId, KeyId) = markdown_texts[rich.index()];
                    (Value::VText { text, key }, true)
                }
                text => (text, false),
            };
            let is_in_row: bool = std::iter::successors(Some(document), |node| Some(self.page.nodes[*node].parent).filter(|above| *above != NO_NODE)).any(|node| self.page.nodes[node].kind == Kind::Repeat);
            if is_in_row {
                self.error_at(at, "G2041", self.page.nodes[document].line, format!("`text=` on a Document in a row of a `repeat` is not built yet — {CODE_WRITES_IT}, on each row's Document"));
            }
            self.page.document_texts.push(DocumentText { document, text, is_markdown });
        }
    }

    /// Refuses a Document's `text=` in a `when`. Returns whether it did.
    pub(super) fn refuses_document_text_in_when(&mut self, kind: Option<Kind>, key: PropKey, line: u32) -> bool {
        let is_refused: bool = kind == Some(Kind::Document) && key == PropKey::Text && self.in_when > 0;
        if is_refused {
            self.error("G2041", line, format!("`text=` on a Document in a `when` — the text is read once, and a state changes nothing of it; {CODE_WRITES_IT}"));
        }
        is_refused
    }
}
