//! What the `template CodeBlock` lines of a `Document` become: a `repeat`
//! each, whose hidden row holds the template's boxes (`crate::text_template`).

use super::Compiler;
use super::dock::made;
use crate::ast::{AstItem, AstNode, AstValue};
use crate::text_template::{CodeBlockTemplate, MOST_TEMPLATES};
use crate::page::{NO_NODE, NO_STR, NodeId, StrId};
use crate::syntax::Syntax;

/// What is between a Document's name and a template's language in the name of
/// the `repeat` the build makes. No name a file writes has a `#`.
const IN_NAME: &str = "#code:";

impl Compiler<'_> {
    /// Whether the Document `n` has `template` lines still to read
    /// (`document_lines`).
    pub(super) fn has_code_templates(n: &AstNode) -> bool {
        n.children.iter().any(|child| matches!(child, AstItem::Node(line) if line.type_word == "template"))
    }

    /// Reads the `template CodeBlock` lines of the Document `n`.
    ///
    /// Returns the lines to build in its place: its own children, then a
    /// counted `repeat` for each template, with a `Layers` that holds the
    /// template's boxes as its row.
    pub(super) fn document_lines(&mut self, n: &AstNode) -> AstNode {
        let mut out: AstNode = n.clone();
        out.children.retain(|child| !matches!(child, AstItem::Node(line) if line.type_word == "template"));
        let mut languages: Vec<Option<String>> = Vec::new();
        for child in &n.children {
            let AstItem::Node(template) = child else { continue };
            if template.type_word != "template" {
                continue;
            }
            let Some(language) = self.code_template(template, &languages) else { continue };
            let boxes: Vec<AstNode> = template.children.iter().filter_map(|item| if let AstItem::Node(line) = item { Some(line.clone()) } else { None }).collect();
            let row: AstNode = made(template, "Layers", None, Vec::new(), boxes);
            // A Document with no name is told from another one by its line.
            let of: String = n.name.clone().unwrap_or_else(|| format!("document{}", n.line));
            out.children.push(AstItem::Node(made(template, "repeat", Some(format!("{of}{IN_NAME}{}", language.as_deref().unwrap_or_default())), Vec::new(), vec![row])));
            languages.push(language);
        }
        out
    }

    /// Checks one `template` line of a Document. `languages`: what the ones
    /// before it are for.
    ///
    /// Returns the word of its `for_type=`, or `Some(None)` for a line with
    /// none. `None` for a line that was refused (its error is out).
    fn code_template(&mut self, t: &AstNode, languages: &[Option<String>]) -> Option<Option<String>> {
        if t.name.as_deref() != Some("CodeBlock") {
            let shown: &str = t.name.as_deref().unwrap_or("");
            self.error_in(t.origin, "G9023", t.line, format!("`template {shown}` in a Document — a Document has one template, `template CodeBlock`: what shows over each block of code of its text, as in `template CodeBlock for_type=sh {{ Button copy halign=right, valign=top, text=\"Copy\", on:activate=CopyCode }}`"));
            return None;
        }
        if self.row_level.is_some() {
            self.error_in(t.origin, "G9023", t.line, "`template CodeBlock` in a row of a `repeat` is not built yet — write the Document outside the `repeat`, or take the template out");
            return None;
        }
        let mut language: Option<String> = None;
        for p in &t.props {
            match (p.key.as_str(), &p.value) {
                // A word with a sign is written in quotes: `for_type="c++"`.
                ("for_type", AstValue::Ident { word, .. }) => language = Some(word.clone()),
                ("for_type", AstValue::Str { text, key: None, .. }) if !text.is_empty() && !text.contains(char::is_whitespace) => language = Some(text.clone()),
                ("for_type", _) => {
                    self.error_in(p.origin, "G9023", p.line, "`for_type=` of a `template CodeBlock` takes one word, the language a text says after the three backticks: `for_type=sh`, `for_type=\"c++\"`");
                    return None;
                }
                (other, _) => {
                    self.error_in(p.origin, "G9023", p.line, format!("`{other}=` on a `template CodeBlock` line — the line says what code it is for (`for_type=sh`) and no more; a look goes on a box inside, and the looks of the block itself are its text theme's (`text_theme Reader {{ code_block background=#222 }}`)"));
                    return None;
                }
            }
        }
        if let Some(param) = t.params.first() {
            self.error_in(param.origin, "G9023", param.line, format!("`${}` on a `template CodeBlock` line — no line places a block of code, so none can give it a value; a handler in the template gets the block itself: `Handler::CopyCode(code)`, with `code.language` and `code.text`", param.key));
            return None;
        }
        if let Some(style) = t.styles.first() {
            self.error_in(t.origin, "G9023", t.line, format!("`.{style}` on a `template CodeBlock` line is worn by nothing — put it on a box inside"));
            return None;
        }
        // The template's own box is the build's: a `when hovered` there would
        // light with a button, not with the block the file means.
        if let Some(line) = t.children.iter().find_map(|item| if let AstItem::Node(line) = item { matches!(line.type_word.as_str(), "when" | "transition" | "theme").then_some(line) } else { None }) {
            self.error_in(line.origin, "G9023", line.line, format!("`{}` right in a `template CodeBlock` — the template is no box of its own; write the line in the box it is about: `Button copy text=\"Copy\", on:activate=CopyCode {{ when hovered {{ background = accent }} }}`", line.type_word));
            return None;
        }
        if !t.children.iter().any(|item| matches!(item, AstItem::Node(_))) {
            self.error_in(t.origin, "G9023", t.line, "an empty `template CodeBlock` shows nothing — write in it what lies over each block of code: `Button copy halign=right, valign=top, text=\"Copy\", on:activate=CopyCode`");
            return None;
        }
        for line in t.children.iter().filter_map(|item| if let AstItem::Assign { key, dollar: false, line, .. } = item { Some((key, *line)) } else { None }) {
            self.error_in(t.origin, "G0022", line.1, format!("`{} = …` is only legal inside a `when` block; a look goes on a box inside the `template`", line.0));
        }
        let is_same = |other: &Option<String>| match (&language, other) {
            (Some(word), Some(other)) => word.eq_ignore_ascii_case(other) || (Syntax::of_tag(word) != Syntax::None && Syntax::of_tag(word) == Syntax::of_tag(other)),
            (word, other) => word == other,
        };
        if let Some(other) = languages.iter().find(|other| is_same(other)) {
            match (&language, other) {
                (Some(word), Some(other)) => self.error_in(t.origin, "G9023", t.line, format!("a second `template CodeBlock` for one language: `for_type={word}`, after `for_type={other}` — one template serves every word of a language (`sh`, `bash`, `zsh`)")),
                _ => self.error_in(t.origin, "G9023", t.line, "a second `template CodeBlock` with no `for_type=` — one serves every block of code the others leave; say which code this one is for: `for_type=sh`"),
            }
            return None;
        }
        if languages.len() == MOST_TEMPLATES {
            self.error_in(t.origin, "G9023", t.line, format!("more than {MOST_TEMPLATES} `template CodeBlock` lines in one Document — write one with no `for_type=` for the languages that show the same"));
            return None;
        }
        Some(language)
    }

    /// Lists the `template CodeBlock` lines with the nodes they became
    /// (`Page::code_block_templates`).
    pub(super) fn list_code_templates(&mut self) {
        for at in 0..self.page.repeats.len() {
            let repeat: NodeId = self.page.repeats[at].node;
            let name: StrId = self.page.nodes[repeat].name;
            let Some(language) = (name != NO_STR).then(|| self.page.str(name).rsplit_once(IN_NAME)).flatten().map(|(_, language)| language.to_string()) else { continue };
            let document: NodeId = self.page.nodes[repeat].parent;
            debug_assert!(document != NO_NODE, "a template is written in a Document");
            let language: StrId = if language.is_empty() { NO_STR } else { self.intern(&language) };
            self.page.code_block_templates.push(CodeBlockTemplate { document, repeat, language });
        }
    }
}
