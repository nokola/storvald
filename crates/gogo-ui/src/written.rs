//! Where the names of a `.gogo` file are written, and the colors its words
//! stand for: what a tool asks that shows the file's text (Ctrl+click on a
//! name, a bar of its color under `$accent`).
//!
//! Needed from the compiler, which has read the file and those it `uses`
//! already (`CompileOptions::keeps_word_lines`): a tool that looked for names
//! itself would read them all again, and by rules of its own.
//!
//! A file with a mistake has its names too: they come from the lines that read.
//!
//! The lines are those of the text that was compiled. A letter typed since
//! moves them until the next compile.

use std::ops::Range;
use std::sync::{Arc, OnceLock};

use crate::ast::{AstItem, AstNode, AstValue, Document};
use crate::compile::spell;
use crate::emit::pascal_case;
use crate::own_page_transitions::own_page_transition;
use crate::own_widgets::{OWN_WIDGETS, OwnWidget, line_that_writes};
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, PropKey};
use crate::parser::parse;
use crate::syntax::{CodeWord, ColorInLine, ColorsInLine, LineState, gogo_words};

/// What a name stands for. Names of two kinds may be the same word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NameKind {
    /// `$accent = #5B8CFF` of a theme, `$label=""` of a widget, the `$task`
    /// of a `repeat tasks as $task`.
    Value,
    Style,
    Widget,
    TextTheme,
    Anim,
    Arrangement,
    /// The name of a `page_transition` block: `slide` of
    /// `page_transition slide { … }`.
    PageTransition,
    Signal,
    Atlas,
    /// The name of a box: `title` of `Label title text="Hello"`.
    Box,
}

/// A name, and where it is written.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub kind: NameKind,
    pub name: String,
    /// What its line says of it: a value's value (`8`, `#5B8CFF`), the kind a
    /// style is for, the kind or the widget of a box. Empty for the others.
    pub says: String,
    /// The `$task` of a `repeat tasks as $task`, which stands for a row.
    pub is_item: bool,
    /// 0: the file compiled, k: `WrittenNames::files[k - 1]`.
    file: u16,
    line: u32,
    /// The lines of the file compiled that can say it; `None`: all of them.
    inside: Option<(u32, u32)>,
    /// A value of a theme variant (`theme dark { … }`): the one of the theme
    /// itself comes first.
    is_of_variant: bool,
}

/// Where the names of a `.gogo` file and of the files it `uses` are written
/// (`Compiled::written_names`).
#[derive(Clone, Debug, Default)]
pub struct WrittenNames {
    /// In the order the compiler takes them: of two of one name, the later is
    /// the one that counts.
    names: Vec<Name>,
    /// The widgets of those files, in the same order.
    widgets: Vec<WidgetWords>,
    /// The files `uses` read, as the loader was asked for them
    /// (`Compiled::uses`).
    pub(crate) files: Vec<String>,
    /// The colors the file's words stand for.
    pub(crate) colors: Arc<ColorNames>,
}

/// What the line that places a widget takes.
#[derive(Clone, Debug)]
pub(crate) struct WidgetWords {
    pub name: String,
    /// The kind or the widget that its box is.
    pub root: String,
    /// Its parameters with their defaults: `label` with `""`.
    pub params: Vec<(String, String)>,
    pub signals: Vec<String>,
}

impl Name {
    /// Whether only some lines can say it: a widget's parameter, a repeat's
    /// item, a name in a widget's block.
    pub fn is_of_lines(&self) -> bool {
        self.inside.is_some()
    }
}

/// A name in a text, and what it leads to (`WrittenNames::at`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameInText<'a> {
    /// The bytes of the text that say the name, `$` and `.` with it.
    pub bytes: Range<usize>,
    pub leads_to: LeadsTo<'a>,
}

/// What a name in a `.gogo` file leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeadsTo<'a> {
    /// The line that writes it.
    Line {
        /// The file, as `uses` names it; `""` for the file compiled.
        file: &'a str,
        /// The line, from 1.
        line: u32,
        /// The name as that line says it, with a value's `$`.
        name: String,
        /// What it is, in words to show beside it: `widget`, `style`, `color`.
        /// Of a box its kind or its widget: `Column`.
        sort: &'a str,
    },
    /// A `.gogo` file: of `uses "look.gogo"`, and of a ChildPage's `page=`.
    File(String),
    /// A picture or a font: `res://assets/play.svg`.
    Asset(String),
    /// A handler, by its name in the program's Rust code: `SavePressed` of
    /// `on:activate=SavePressed` is `Handler::SavePressed` there. No `.gogo`
    /// file says which line hears it.
    Handler(String),
}

impl WrittenNames {
    /// Takes the names of `doc`, the file `file` (`AstNode::origin`).
    ///
    /// Called by the compiler after it took the files `doc` uses: what a file
    /// says itself comes after what it brings in.
    pub(crate) fn read(&mut self, doc: &Document, file: u16) {
        for (at, item) in doc.items.iter().enumerate() {
            let next: u32 = doc.items.get(at + 1).map_or(u32::MAX, line_of);
            match item {
                AstItem::Assign { key, dollar: true, value, line } => self.push(NameKind::Value, key, file, *line, None).says = spell(value),
                AstItem::Assign { .. } => {}
                AstItem::Node(node) => self.read_node(node, file, next.saturating_sub(1).max(node.line)),
            }
        }
    }

    /// Takes the names of `node`, a line at the top of a file with what is
    /// under it, down to line `last`.
    fn read_node(&mut self, node: &AstNode, file: u16, last: u32) {
        let kind: NameKind = match node.type_word.as_str() {
            "theme" => {
                for item in &node.children {
                    if let AstItem::Assign { key, dollar: true, value, line } = item {
                        let name: &mut Name = self.push(NameKind::Value, key, file, *line, None);
                        (name.says, name.is_of_variant) = (spell(value), node.name.is_some());
                    }
                }
                return;
            }
            "style" => NameKind::Style,
            "text_theme" => NameKind::TextTheme,
            "anim" => NameKind::Anim,
            "arrangement" => NameKind::Arrangement,
            "page_transition" => NameKind::PageTransition,
            "atlas" => NameKind::Atlas,
            "widget" | "control" => NameKind::Widget,
            "page" => {
                // Its `signal` lines, and the View.
                self.read_inside(node, file, last, None);
                return;
            }
            "uses" | "allow" | "when" | "transition" => return,
            _ => {
                self.read_box(node, file, last, None);
                return;
            }
        };
        if let Some(name) = &node.name {
            self.push(kind, name, file, node.line, None).says = style_is_for(node);
            if kind == NameKind::Widget {
                self.widgets.push(widget_words(name, node));
            }
        }
        if kind == NameKind::Widget && file == 0 {
            for param in &node.params {
                self.push(NameKind::Value, &param.key, file, param.line, Some((node.line, last))).says = spell(&param.value);
            }
            self.read_inside(node, file, last, Some((node.line, last)));
        }
    }

    /// Takes the names of a box and of what is in it, down to line `last`.
    /// `inside` as in `read_inside`. Only the file compiled can say its boxes'
    /// names.
    fn read_box(&mut self, node: &AstNode, file: u16, last: u32, inside: Option<(u32, u32)>) {
        if file != 0 {
            return;
        }
        if let Some(name) = &node.name {
            self.push(NameKind::Box, name, file, node.line, inside).says = node.type_word.clone();
        }
        self.read_inside(node, file, last, inside);
    }

    /// Takes the names of what is under `node`, down to line `last`.
    ///
    /// `inside`: the lines that can say them, for the body of a widget. `None`
    /// for the View's: an `anim` and a `when` beside it say its boxes' names.
    fn read_inside(&mut self, node: &AstNode, file: u16, last: u32, inside: Option<(u32, u32)>) {
        for (at, item) in node.children.iter().enumerate() {
            let AstItem::Node(child) = item else { continue };
            let last: u32 = node.children.get(at + 1).map_or(last, |next| line_of(next).saturating_sub(1).max(child.line));
            let of_kind: Option<NameKind> = match child.type_word.as_str() {
                "style" => Some(NameKind::Style),
                "anim" => Some(NameKind::Anim),
                "arrangement" => Some(NameKind::Arrangement),
                "signal" => {
                    for signal in &child.args {
                        if let AstValue::Ident { word, .. } | AstValue::Call { name: word, .. } = signal {
                            self.push(NameKind::Signal, word, file, child.line, inside);
                        }
                    }
                    continue;
                }
                "when" | "transition" | "theme" | "gap" | "skip" | "state" | "state_builtin" | "keys" | "code" | "behavior" => continue,
                "repeat" => {
                    let binding: &str = child.clauses.iter().find_map(|(word, value)| if let (true, AstValue::Ref { name, .. }) = (word == "as", value) { Some(name.as_str()) } else { None }).unwrap_or("item");
                    self.push(NameKind::Value, binding, file, child.line, Some((child.line, last))).is_item = true;
                    None
                }
                "template" => {
                    for param in &child.params {
                        self.push(NameKind::Value, &param.key, file, param.line, Some((child.line, last))).says = spell(&param.value);
                    }
                    None
                }
                _ => None,
            };
            match (of_kind, &child.name) {
                (Some(kind), Some(name)) => self.push(kind, name, file, child.line, inside).says = style_is_for(child),
                (Some(_), None) => {}
                (None, _) => self.read_box(child, file, last, inside),
            }
        }
    }

    /// Adds a name that says nothing more yet, and returns it.
    fn push(&mut self, kind: NameKind, name: &str, file: u16, line: u32, inside: Option<(u32, u32)>) -> &mut Name {
        self.names.push(Name { kind, name: name.to_string(), says: String::new(), is_item: false, file, line, inside, is_of_variant: false });
        self.names.last_mut().expect("just pushed")
    }

    /// The names of `kind` that line `line` of the file compiled can say, each
    /// once, as `find` finds it: the file's own first, then those of the files
    /// it uses.
    pub(crate) fn said(&self, kind: NameKind, line: u32) -> Vec<&Name> {
        let mut said: Vec<&Name> = Vec::new();
        for is_own in [true, false] {
            for name in self.names.iter().filter(|name| name.kind == kind && (name.file == 0) == is_own) {
                if !said.iter().any(|listed| listed.name == name.name)
                    && let Some(found) = self.find(kind, &name.name, line)
                {
                    said.push(found);
                }
            }
        }
        said
    }

    /// The file that writes `name`, as `uses` names it; `""` for the file
    /// compiled.
    pub(crate) fn file_of(&self, name: &Name) -> &str {
        usize::from(name.file).checked_sub(1).and_then(|at| self.files.get(at)).map_or("", String::as_str)
    }

    /// The widget `name`: of two of one name, the later; else gogo's own.
    pub(crate) fn widget(&self, name: &str) -> Option<&WidgetWords> {
        self.files_widget(name).or_else(|| own_widgets().iter().find(|widget| widget.name == name))
    }

    /// The widget `name` that a file declares.
    fn files_widget(&self, name: &str) -> Option<&WidgetWords> {
        self.widgets.iter().rev().find(|widget| widget.name == name)
    }

    /// The name at byte `at` of `text`, the file compiled, and what it leads
    /// to. `None`: no name is there, nothing writes it, or it is the line that
    /// writes it.
    pub fn at(&self, text: &str, at: usize) -> Option<NameInText<'_>> {
        let start: usize = text.get(..at)?.rfind('\n').map_or(0, |end| end + 1);
        let line: &str = text[start..].split('\n').next().unwrap_or("");
        let number: u32 = text.as_bytes()[..start].iter().filter(|byte| **byte == b'\n').count() as u32 + 1;
        let word: WordInLine<'_> = WordInLine::find(line, at - start, state_before(text, start))?;
        let leads_to: LeadsTo<'_> = match word.says {
            Says::File => LeadsTo::File(word.name.to_string()),
            Says::Asset => LeadsTo::Asset(word.name.to_string()),
            Says::Handler => LeadsTo::Handler(pascal_case(word.name)),
            Says::Name(kind) => {
                // The line that writes it: there is nowhere to go.
                if self.names.iter().any(|name| (name.kind, name.file, name.line) == (kind, 0, number) && name.name == word.name && word.is_at_its_line) {
                    return None;
                }
                match self.find(kind, word.name, number) {
                    Some(name) => {
                        let sign: &str = if kind == NameKind::Value { "$" } else { "" };
                        LeadsTo::Line { file: if name.file == 0 { "" } else { self.files.get(usize::from(name.file) - 1)? }, line: name.line, name: format!("{sign}{}", name.name), sort: self.sort_of(name) }
                    }
                    None => own_line(kind, word.name)?,
                }
            }
        };
        Some(NameInText { bytes: start + word.bytes.start..start + word.bytes.end, leads_to })
    }

    /// What `name` is, as `LeadsTo::Line` says it.
    fn sort_of<'a>(&'a self, name: &'a Name) -> &'a str {
        match name.kind {
            NameKind::Value if name.is_item => "item",
            NameKind::Value if name.is_of_lines() => "parameter",
            NameKind::Value if self.colors.value(&name.name).is_some() => "color",
            NameKind::Value => "value",
            NameKind::Style => "style",
            NameKind::Widget => "widget",
            NameKind::TextTheme => "text theme",
            NameKind::Anim => "anim",
            NameKind::Arrangement => "arrangement",
            NameKind::PageTransition => "page transition",
            NameKind::Signal => "signal",
            NameKind::Atlas => "atlas",
            NameKind::Box => &name.says,
        }
    }

    /// The name `name` of `kind` that line `line` of the file compiled says:
    /// the innermost widget's or repeat's first, then the file's.
    fn find(&self, kind: NameKind, name: &str, line: u32) -> Option<&Name> {
        let is_said = |found: &&Name| found.kind == kind && found.name == name && found.inside.is_none_or(|(first, last)| (first..=last).contains(&line));
        // Of equal ones, the last.
        self.names.iter().filter(is_said).max_by_key(|found| (found.inside.map(|(first, _)| first), !found.is_of_variant))
    }

    /// These names, and of `before` those that none here has: an earlier
    /// compile of the same file.
    ///
    /// Needed while a file is typed in: half a line may hide the lines after it
    /// from the compiler, and what they name would be offered no more until the
    /// line is whole.
    pub fn filled_from(&self, before: &WrittenNames) -> WrittenNames {
        let mut all: WrittenNames = self.clone();
        let is_new = |name: &&Name| !self.names.iter().any(|now| now.kind == name.kind && now.name == name.name);
        for name in before.names.iter().filter(is_new) {
            // The file's place among those of this compile.
            let file: u16 = match before.file_of(name) {
                "" => 0,
                file => match all.files.iter().position(|listed| listed == file) {
                    Some(at) => at as u16 + 1,
                    None => {
                        all.files.push(file.to_string());
                        all.files.len() as u16
                    }
                },
            };
            all.names.push(Name { file, ..name.clone() });
        }
        all.widgets.extend(before.widgets.iter().filter(|widget| self.files_widget(&widget.name).is_none()).cloned());
        all.colors = Arc::new(self.colors.filled_from(&before.colors));
        all
    }

    /// The colors the file's words stand for. Shared, for
    /// `Runtime::show_colors`.
    pub fn colors(&self) -> &Arc<ColorNames> {
        &self.colors
    }

    /// Gives a `$name` no color when a widget of the file compiled has a
    /// parameter of that name: the line that places the widget says its color.
    pub(crate) fn set_colors(&mut self, mut colors: ColorNames) {
        colors.values.retain(|(value, _)| !self.names.iter().any(|name| name.kind == NameKind::Value && name.inside.is_some() && name.name == *value));
        colors.values.sort_by(|(a, _), (b, _)| a.cmp(b));
        colors.words.sort_by(|(a, _), (b, _)| a.cmp(b));
        self.colors = Arc::new(colors);
    }
}

/// Where `name`, as `LeadsTo::Line` gives it, is in `line`.
pub fn name_in_line(line: &str, name: &str) -> Option<Range<usize>> {
    let is_word = |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let bytes: &[u8] = line.as_bytes();
    line.match_indices(name).map(|(at, _)| at..at + name.len()).find(|found| !is_word(bytes.get(found.end)) && !found.start.checked_sub(1).is_some_and(|before| is_word(bytes.get(before))))
}

/// What the lines that place gogo's own widgets take. Read at the first ask:
/// a program with no editor in it never does.
fn own_widgets() -> &'static [WidgetWords] {
    static WORDS: OnceLock<Vec<WidgetWords>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let words = |own: &OwnWidget| parse(own.text, &mut Vec::new()).items.iter().find_map(|item| if let AstItem::Node(line) = item { Some(widget_words(own.name, line)) } else { None });
        OWN_WIDGETS.iter().filter_map(words).collect()
    })
}

/// The line of gogo's own file that writes `name`, a page transition or a
/// widget that no file of the program writes: `feather` of
/// `page_transition=feather`, `ProgressBar`.
///
/// Its `file` is one no folder has (`own_widgets::is_own_file`): a tool shows
/// its text from `own_widgets::own_file_text`.
fn own_line(kind: NameKind, name: &str) -> Option<LeadsTo<'static>> {
    let (file, text, head, sort): (&str, &str, &str, &str) = match kind {
        NameKind::PageTransition => own_page_transition(name).map(|own| (own.file, own.text, "page_transition", "page transition"))?,
        NameKind::Widget => OWN_WIDGETS.iter().find(|own| own.name == name).map(|own| (own.file, own.text, "widget", "widget"))?,
        _ => return None,
    };
    Some(LeadsTo::Line { file, line: line_that_writes(text, head, name)?, name: name.to_string(), sort })
}

/// What a widget's line and its block say to the line that places it.
fn widget_words(name: &str, widget: &AstNode) -> WidgetWords {
    let mut words: WidgetWords = WidgetWords { name: name.to_string(), root: String::new(), params: widget.params.iter().map(|param| (param.key.clone(), spell(&param.value))).collect(), signals: Vec::new() };
    for item in &widget.children {
        let AstItem::Node(line) = item else { continue };
        if line.type_word == "signal" {
            words.signals.extend(line.args.iter().filter_map(|signal| if let AstValue::Ident { word, .. } | AstValue::Call { name: word, .. } = signal { Some(word.clone()) } else { None }));
        } else if line.type_word.starts_with(|first: char| first.is_ascii_uppercase()) || line.type_word == "choice" {
            words.root = line.type_word.clone();
        }
    }
    words
}

/// The kind or the widget that `node`, when it is a style, is for.
fn style_is_for(node: &AstNode) -> String {
    node.props.iter().find(|prop| prop.key == "for" && node.type_word == "style").and_then(|prop| prop.value.as_ident()).unwrap_or("").to_string()
}

/// The line an item starts on.
fn line_of(item: &AstItem) -> u32 {
    match item {
        AstItem::Node(node) => node.line,
        AstItem::Assign { line, .. } => *line,
    }
}

/// What the line of `text` that starts at byte `start` starts inside of: a
/// text of several lines (`"""`), or nothing.
pub(crate) fn state_before(text: &str, start: usize) -> LineState {
    let mut state: LineState = LineState::default();
    for line in text[..start].split_inclusive('\n') {
        if state != LineState::default() || line.contains("\"\"\"") {
            gogo_words(line.trim_end_matches(['\n', '\r']), &mut state, |_, _, _| {});
        }
    }
    state
}

/// What a word in a line of a `.gogo` file says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Says {
    Name(NameKind),
    File,
    Asset,
    Handler,
}

/// A word in a line of a `.gogo` file that leads somewhere.
struct WordInLine<'a> {
    /// Its bytes of the line, `$` and `.` with it.
    bytes: Range<usize>,
    /// The name, with no sign.
    name: &'a str,
    says: Says,
    /// The line may be the one that writes it: a `$name` with a `=` after it.
    is_at_its_line: bool,
}

impl<'a> WordInLine<'a> {
    /// The word at byte `at` of `line`. `state`: what the line starts inside
    /// of.
    fn find(line: &'a str, at: usize, mut state: LineState) -> Option<WordInLine<'a>> {
        let mut words: Vec<(usize, usize, CodeWord)> = Vec::new();
        gogo_words(line, &mut state, |start, end, word| words.push((start, end, word)));
        // A style's `.` is a sign of its own before its word.
        let place: usize = words.iter().position(|&(start, end, word)| (if word == CodeWord::Style { start - 1 } else { start }..end).contains(&at) && word != CodeWord::Symbol)?;
        let (start, end, word): (usize, usize, CodeWord) = words[place];
        let text: &str = &line[start..end];
        let head: &str = words.first().map_or("", |&(start, end, _)| &line[start..end]);
        // The word before a sign right before this one: `go` of `go(open`.
        let before = |sign: &str| -> Option<&str> {
            let [(word_from, word_to, _), (from, to, _)] = words[place.checked_sub(2)?..place] else { return None };
            (&line[from..to] == sign && to == start && word_to == from).then(|| &line[word_from..word_to])
        };
        // The property whose value the word is.
        let key: Option<&str> = words[..place].iter().rev().find(|(_, _, word)| *word == CodeWord::Property).filter(|(_, to, _)| line[*to..start].trim() == "=").map(|&(from, to, _)| &line[from..to]);
        let whole = |says: Says| Some(WordInLine { bytes: start..end, name: text, says, is_at_its_line: false });
        // `menu` of `menu.visibility`, when the mouse is on it.
        let box_of_path = || {
            let name: &str = text.split('.').next().filter(|name| name.len() < text.len() && at < start + name.len())?;
            Some(WordInLine { bytes: start..start + name.len(), name, says: Says::Name(NameKind::Box), is_at_its_line: false })
        };
        match word {
            CodeWord::Quoted => {
                let inner: &str = text.strip_prefix('"')?.strip_suffix('"').filter(|inner| !inner.is_empty() && !inner.contains('"'))?;
                let says: Says = if head == "uses" || key == Some("page") {
                    Says::File
                } else if inner.starts_with("res://") {
                    Says::Asset
                } else {
                    return None;
                };
                Some(WordInLine { bytes: start + 1..end - 1, name: inner, says, is_at_its_line: false })
            }
            CodeWord::Reference => {
                let name: &str = text.strip_prefix('$')?.split('.').next()?;
                let is_at_its_line: bool = line[end..].trim_start().starts_with('=');
                Some(WordInLine { bytes: start..end, name, says: Says::Name(NameKind::Value), is_at_its_line })
            }
            CodeWord::Style => Some(WordInLine { bytes: start - 1..end, name: text, says: Says::Name(NameKind::Style), is_at_its_line: false }),
            // The first word of a line: a widget, or the lane of an anim
            // (`title.opacity from=0`).
            CodeWord::Kind => box_of_path().or_else(|| whole(Says::Name(NameKind::Widget))),
            CodeWord::Property => box_of_path(),
            CodeWord::Value => match key? {
                "extends" => whole(Says::Name(if head == "text_theme" { NameKind::TextTheme } else { NameKind::Style })),
                "text_theme" => whole(Says::Name(NameKind::TextTheme)),
                "for" => whole(Says::Name(NameKind::Widget)),
                "anim" => whole(Says::Name(NameKind::Anim)),
                "page_transition" => whole(Says::Name(NameKind::PageTransition)),
                "in" | "seat" | "unused_keys_to" | "keyboard_target" => whole(Says::Name(NameKind::Box)),
                key if key.starts_with("on:") => whole(Says::Handler),
                "source" => box_of_path().map(|word| WordInLine { says: Says::Name(NameKind::Atlas), ..word }),
                _ => None,
            },
            CodeWord::Name => match before("(") {
                Some("go" | "toggle") => whole(Says::Name(NameKind::Arrangement)),
                Some("play") => whole(Says::Name(NameKind::Anim)),
                Some("emit") => whole(Says::Name(NameKind::Signal)),
                Some(_) => None,
                None => match (head, words.get(place.wrapping_sub(1))) {
                    ("when", _) => whole(Says::Name(NameKind::Arrangement)),
                    ("transition", _) => box_of_path().or_else(|| whole(Says::Name(NameKind::Arrangement))),
                    (_, Some(&(from, to, _))) if &line[from..to] == "play" => whole(Says::Name(NameKind::Anim)),
                    _ => box_of_path(),
                },
            },
            CodeWord::Keyword | CodeWord::Number | CodeWord::Comment | CodeWord::Symbol | CodeWord::Added | CodeWord::Removed => None,
        }
    }
}

/// The colors the words of a `.gogo` file stand for: each `$value` that is a
/// color, in the theme with no variant on, and each color of gogo's palette,
/// as the file's `theme` changed it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColorNames {
    /// By name, with no `$`.
    pub(crate) values: Vec<(String, Color_Straight_Srgb_4xU8_RGBA)>,
    pub(crate) words: Vec<(String, Color_Straight_Srgb_4xU8_RGBA)>,
}

impl ColorNames {
    /// The color `$name` stands for.
    pub fn value(&self, name: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        ColorNames::find(&self.values, name)
    }

    /// The color of the palette that `word` names: `red`, `surface`.
    pub fn word(&self, word: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        ColorNames::find(&self.words, word)
    }

    /// The colors of the palette, each with its word.
    pub fn words(&self) -> impl Iterator<Item = (&str, Color_Straight_Srgb_4xU8_RGBA)> {
        self.words.iter().map(|(word, color)| (word.as_str(), *color))
    }

    /// These colors, and of `before` the ones whose name has none here.
    ///
    /// Needed while a file is typed in: half a line may hide the lines after it
    /// from the compiler, and the colors they say would go away until the line
    /// is whole.
    pub fn filled_from(&self, before: &ColorNames) -> ColorNames {
        let fill = |now: &[(String, Color_Straight_Srgb_4xU8_RGBA)], before: &[(String, Color_Straight_Srgb_4xU8_RGBA)]| {
            let mut all: Vec<(String, Color_Straight_Srgb_4xU8_RGBA)> = now.to_vec();
            all.extend(before.iter().filter(|(name, _)| ColorNames::find(now, name).is_none()).cloned());
            all.sort_by(|(a, _), (b, _)| a.cmp(b));
            all
        };
        ColorNames { values: fill(&self.values, &before.values), words: fill(&self.words, &before.words) }
    }

    fn find(list: &[(String, Color_Straight_Srgb_4xU8_RGBA)], name: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        list.binary_search_by(|(listed, _)| listed.as_str().cmp(name)).ok().map(|at| list[at].1)
    }
}

impl ColorsInLine for ColorNames {
    /// The colors of `line`, a line of a `.gogo` file: `#5B8CFF`, `$accent`,
    /// `alpha(black, 0.5)`. A word of the palette counts where a color is asked for; a
    /// `$name` that is given its value does not.
    ///
    /// Reads the line alone: a line of a text between two `"""` counts too.
    fn colors_in(&self, line: &str, each: &mut dyn FnMut(ColorInLine)) {
        if !line.contains(['#', '$', '=']) {
            return;
        }
        // Whether the last `key=` takes a color, and whether a list is open
        // after it (`stops=[white@0, black@1]`).
        let (mut takes_color, mut is_in_list): (bool, bool) = (false, false);
        gogo_words(line, &mut LineState::default(), |start, end, word| {
            let text: &str = &line[start..end];
            let is_given = || line[end..].trim_start().strip_prefix('=').is_some_and(|rest| !rest.starts_with('='));
            let color: Option<Color_Straight_Srgb_4xU8_RGBA> = match word {
                CodeWord::Property => {
                    let key: &str = text.rsplit('.').next().unwrap_or(text);
                    (takes_color, is_in_list) = (PropKey::from_word(key).is_some_and(crate::compile::is_color_key) || self.word(text).is_some(), false);
                    None
                }
                CodeWord::Symbol => {
                    match text {
                        "[" => is_in_list = true,
                        "]" => is_in_list = false,
                        _ => {}
                    }
                    None
                }
                CodeWord::Number if matches!(text.len(), 7 | 9) && text.starts_with('#') => u32::from_str_radix(&text[1..], 16).ok().map(|number| if text.len() == 7 { Color_Straight_Srgb_4xU8_RGBA::opaque(number) } else { Color_Straight_Srgb_4xU8_RGBA(number.to_be_bytes()) }),
                CodeWord::Reference if is_given() => {
                    (takes_color, is_in_list) = (true, false);
                    None
                }
                CodeWord::Reference => text.strip_prefix('$').and_then(|name| self.value(name)),
                CodeWord::Value if takes_color => self.word(text),
                CodeWord::Name if takes_color && is_in_list => self.word(text),
                _ => None,
            };
            if let Some(color) = color {
                // `alpha(<the color>, 0.5)`: how much of it shows. The
                // bytes that say the color are then the whole call.
                let in_alpha = || -> Option<(Range<usize>, f32)> {
                    let opens: usize = line[..start].strip_suffix("alpha(")?.len();
                    let rest: &str = line[end..].strip_prefix(',')?;
                    let closes: usize = rest.find(')')?;
                    Some((opens..end + 1 + closes + 1, rest[..closes].trim().parse().ok()?))
                };
                let (bytes, color) = in_alpha().map_or((start..end, color), |(bytes, opacity)| (bytes, color.with_opacity(opacity)));
                let tinted: Range<usize> = if word == CodeWord::Reference { start..start } else { start..end };
                each(ColorInLine { bytes, color, tinted });
            }
        });
    }
}
