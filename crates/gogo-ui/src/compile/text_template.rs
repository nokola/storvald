//! What the `template` lines of a `Document` become: a `repeat` each, whose
//! hidden row holds the template's boxes (`crate::text_template`).

use super::Compiler;
use super::dock::made;
use crate::ast::{AstItem, AstNode, AstValue};
use crate::page::{NO_NODE, NO_STR, NodeId, StrId};
use crate::syntax::Syntax;
use crate::text_template::{MOST_BULLET_TEMPLATES, MOST_CODE_TEMPLATES, TemplateOf, TextTemplate};

/// A `template` line of a Document that was read.
struct ReadTemplate {
    of: TemplateOf,
    /// What its `for_type=` says.
    for_type: Option<String>,
}

impl TemplateOf {
    const ALL: [TemplateOf; 2] = [TemplateOf::CodeBlock, TemplateOf::Bullet];

    /// The word after `template`.
    fn word(self) -> &'static str {
        match self {
            TemplateOf::CodeBlock => "CodeBlock",
            TemplateOf::Bullet => "Bullet",
        }
    }

    /// What is between a Document's name and the template's `for_type=` in the
    /// name of the `repeat` the build makes. No name a file writes has a `#`.
    fn in_name(self) -> &'static str {
        match self {
            TemplateOf::CodeBlock => "#code:",
            TemplateOf::Bullet => "#bullet:",
        }
    }

    /// A line to write inside the template, for an error.
    fn example(self) -> &'static str {
        match self {
            TemplateOf::CodeBlock => "Button copy halign=right, valign=top, text=\"Copy\", on:activate=CopyCode",
            TemplateOf::Bullet => "Circle dot size=8, halign=right, valign=center, color=#3FB950",
        }
    }
}

impl Compiler<'_> {
    /// Whether the Document `n` has `template` lines still to read
    /// (`document_lines`).
    pub(super) fn has_text_templates(n: &AstNode) -> bool {
        n.children.iter().any(|child| matches!(child, AstItem::Node(line) if line.type_word == "template"))
    }

    /// Reads the `template` lines of the Document `n`.
    ///
    /// Returns the lines to build in its place: its own children, then a
    /// counted `repeat` for each template, with a `Layers` that holds the
    /// template's boxes as its row.
    pub(super) fn document_lines(&mut self, n: &AstNode) -> AstNode {
        let mut out: AstNode = n.clone();
        out.children.retain(|child| !matches!(child, AstItem::Node(line) if line.type_word == "template"));
        let mut read: Vec<ReadTemplate> = Vec::new();
        for child in &n.children {
            let AstItem::Node(template) = child else { continue };
            if template.type_word != "template" {
                continue;
            }
            let Some(one) = self.text_template(template, &read) else { continue };
            let boxes: Vec<AstNode> = template.children.iter().filter_map(|item| if let AstItem::Node(line) = item { Some(line.clone()) } else { None }).collect();
            let row: AstNode = made(template, "Layers", None, Vec::new(), boxes);
            // A Document with no name is told from another one by its line.
            let of: String = n.name.clone().unwrap_or_else(|| format!("document{}", n.line));
            out.children.push(AstItem::Node(made(template, "repeat", Some(format!("{of}{}{}", one.of.in_name(), one.for_type.as_deref().unwrap_or_default())), Vec::new(), vec![row])));
            read.push(one);
        }
        out
    }

    /// Checks one `template` line of a Document. `before`: the ones before it.
    ///
    /// Returns `None` for a line that was refused (its error is out).
    fn text_template(&mut self, t: &AstNode, before: &[ReadTemplate]) -> Option<ReadTemplate> {
        let Some(of) = TemplateOf::ALL.into_iter().find(|of| t.name.as_deref() == Some(of.word())) else {
            let shown: &str = t.name.as_deref().unwrap_or("");
            self.error_in(t.origin, "G9023", t.line, format!("`template {shown}` in a Document — a Document has two templates: `template CodeBlock`, what shows over each block of code of its text, as in `template CodeBlock for_type=sh {{ {} }}`, and `template Bullet`, what shows in place of an item's bullet, as in `template Bullet for_type=worked {{ {} }}`", TemplateOf::CodeBlock.example(), TemplateOf::Bullet.example()));
            return None;
        };
        let word: &str = of.word();
        if self.row_level.is_some() {
            self.error_in(t.origin, "G9023", t.line, format!("`template {word}` in a row of a `repeat` is not built yet — write the Document outside the `repeat`, or take the template out"));
            return None;
        }
        let for_type: Option<String> = self.for_type_of(t, of)?;
        if let Some(param) = t.params.first() {
            let why: &str = match of {
                TemplateOf::CodeBlock => "no line places a block of code, so none can give it a value; a handler in the template gets the block itself: `Handler::CopyCode(code)`, with `code.language` and `code.text`",
                TemplateOf::Bullet => "no line places an item, so none can give it a value; a handler in the template gets the item itself: `Handler::TryAgain(item)`, with `item.bullet` and `item.text`",
            };
            self.error_in(param.origin, "G9023", param.line, format!("`${}` on a `template {word}` line — {why}", param.key));
            return None;
        }
        if let Some(style) = t.styles.first() {
            self.error_in(t.origin, "G9023", t.line, format!("`.{style}` on a `template {word}` line is worn by nothing — put it on a box inside"));
            return None;
        }
        // The template's own box is the build's: a `when hovered` there would
        // light with a button, not with the block the file means.
        if let Some(line) = t.children.iter().find_map(|item| if let AstItem::Node(line) = item { matches!(line.type_word.as_str(), "when" | "transition" | "theme").then_some(line) } else { None }) {
            self.error_in(line.origin, "G9023", line.line, format!("`{}` right in a `template {word}` — the template is no box of its own; write the line in the box it is about: `Button copy text=\"Copy\", on:activate=CopyCode {{ when hovered {{ background = accent }} }}`", line.type_word));
            return None;
        }
        if !t.children.iter().any(|item| matches!(item, AstItem::Node(_))) {
            let shows: &str = match of {
                TemplateOf::CodeBlock => "what lies over each block of code",
                TemplateOf::Bullet => "what shows in place of the bullet",
            };
            self.error_in(t.origin, "G9023", t.line, format!("an empty `template {word}` shows nothing — write in it {shows}: `{}`", of.example()));
            return None;
        }
        for line in t.children.iter().filter_map(|item| if let AstItem::Assign { key, dollar: false, line, .. } = item { Some((key, *line)) } else { None }) {
            self.error_in(t.origin, "G0022", line.1, format!("`{} = …` is only legal inside a `when` block; a look goes on a box inside the `template`", line.0));
        }
        let one: ReadTemplate = ReadTemplate { of, for_type };
        self.is_first_of_its_type(t, &one, before).then_some(one)
    }

    /// The word of the `for_type=` on the line `t`, a template `of` a text's
    /// part; `Some(None)` for a line with none. `None` for a line that was
    /// refused.
    fn for_type_of(&mut self, t: &AstNode, of: TemplateOf) -> Option<Option<String>> {
        let mut for_type: Option<String> = None;
        for p in &t.props {
            let word: Option<&String> = match (p.key.as_str(), &p.value) {
                // A language with a sign is written in quotes: `for_type="c++"`.
                ("for_type", AstValue::Ident { word, .. }) => Some(word),
                ("for_type", AstValue::Str { text, key: None, .. }) if !text.is_empty() && !text.contains(char::is_whitespace) => Some(text),
                ("for_type", _) => None,
                (other, _) => {
                    let says: &str = match of {
                        TemplateOf::CodeBlock => "the line says what code it is for (`for_type=sh`) and no more; a look goes on a box inside, and the looks of the block itself are its text theme's (`text_theme Reader { code_block background=#222 }`)",
                        TemplateOf::Bullet => "the line says which items it is for (`for_type=worked`) and no more; a look goes on a box inside, and how far items move in is the text theme's (`text_theme Reader { list indent=24 }`)",
                    };
                    self.error_in(p.origin, "G9023", p.line, format!("`{other}=` on a `template {}` line — {says}", of.word()));
                    return None;
                }
            };
            match of {
                TemplateOf::CodeBlock if word.is_none() => {
                    self.error_in(p.origin, "G9023", p.line, "`for_type=` of a `template CodeBlock` takes one word, the language a text says after the three backticks: `for_type=sh`, `for_type=\"c++\"`");
                    return None;
                }
                // A name, so the build can make `Bullet::Worked` of it.
                TemplateOf::Bullet if word.is_none_or(|word| !word.starts_with(|first: char| first.is_ascii_lowercase()) || !word.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_')) => {
                    self.error_in(p.origin, "G9023", p.line, "`for_type=` of a `template Bullet` takes one word of small letters, digits and `_`, the name an item starts with: `for_type=worked` is for `- [worked] Build it`");
                    return None;
                }
                TemplateOf::Bullet if word.is_some_and(|word| word == "x") => {
                    self.error_in(p.origin, "G9023", p.line, "`for_type=x` of a `template Bullet` — `- [x]` is a task that is done, and shows a Check; give the bullet another name: `for_type=worked`");
                    return None;
                }
                _ => for_type = word.cloned(),
            }
        }
        Some(for_type)
    }

    /// Whether `one`, the template of the line `t`, serves something none of
    /// `before` does, with its error out when not.
    fn is_first_of_its_type(&mut self, t: &AstNode, one: &ReadTemplate, before: &[ReadTemplate]) -> bool {
        let of_same_part = || before.iter().filter(|other| other.of == one.of);
        let is_same_language = |word: &str, other: &str| word.eq_ignore_ascii_case(other) || (Syntax::of_tag(word) != Syntax::None && Syntax::of_tag(word) == Syntax::of_tag(other));
        let is_same = |other: &Option<String>| match (one.of, &one.for_type, other) {
            (TemplateOf::CodeBlock, Some(word), Some(other)) => is_same_language(word, other),
            (_, word, other) => word == other,
        };
        if let Some(other) = of_same_part().find(|other| is_same(&other.for_type)) {
            let says: String = match (one.of, &one.for_type, &other.for_type) {
                (TemplateOf::CodeBlock, Some(word), Some(other)) => format!("a second `template CodeBlock` for one language: `for_type={word}`, after `for_type={other}` — one template serves every word of a language (`sh`, `bash`, `zsh`)"),
                (TemplateOf::CodeBlock, ..) => "a second `template CodeBlock` with no `for_type=` — one serves every block of code the others leave; say which code this one is for: `for_type=sh`".to_string(),
                (TemplateOf::Bullet, Some(word), _) => format!("a second `template Bullet for_type={word}` — one serves every item that starts `[{word}]`"),
                (TemplateOf::Bullet, None, _) => "a second `template Bullet` with no `for_type=` — one serves every item that names no bullet; say which items this one is for: `for_type=worked`".to_string(),
            };
            self.error_in(t.origin, "G9023", t.line, says);
            return false;
        }
        let (most, instead): (usize, &str) = match one.of {
            TemplateOf::CodeBlock => (MOST_CODE_TEMPLATES, "write one with no `for_type=` for the languages that show the same"),
            TemplateOf::Bullet => (MOST_BULLET_TEMPLATES, "write one with no `for_type=` for the items that show the same"),
        };
        if of_same_part().count() == most {
            self.error_in(t.origin, "G9023", t.line, format!("more than {most} `template {}` lines in one Document — {instead}", one.of.word()));
            return false;
        }
        true
    }

    /// Lists the `template` lines of Documents with the nodes they became
    /// (`Page::text_templates`).
    pub(super) fn list_text_templates(&mut self) {
        for at in 0..self.page.repeats.len() {
            let repeat: NodeId = self.page.repeats[at].node;
            let name: StrId = self.page.nodes[repeat].name;
            if name == NO_STR {
                continue;
            }
            let Some((of, for_type)) = TemplateOf::ALL.into_iter().find_map(|of| self.page.str(name).rsplit_once(of.in_name()).map(|(_, for_type)| (of, for_type.to_string()))) else { continue };
            let document: NodeId = self.page.nodes[repeat].parent;
            debug_assert!(document != NO_NODE, "a template is written in a Document");
            let for_type: StrId = if for_type.is_empty() { NO_STR } else { self.intern(&for_type) };
            self.page.text_templates.push(TextTemplate { document, repeat, of, for_type });
        }
    }
}
