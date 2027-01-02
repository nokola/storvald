//! The words that fit at each place of a `.gogo` text (`place::Place`), before
//! the letters typed choose among them.

use std::borrow::Cow;

use super::explained::{WordSort, explained};
use super::place::{Place, Spot, Word, value_of};
use super::{Completion, CompletionSort, RES};
use crate::anim::EASING_PARAM_KEYS;
use crate::compile::RAW_POINTER_EVENTS;
use crate::own_page_transitions::OWN_PAGE_TRANSITIONS;
use crate::own_widgets::OWN_WIDGETS;
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, GRID_CELL, ItemOrder, KIND_WORDS, Kind, PropKey, SCREEN_CLASSES, SCREEN_ORIENTATIONS, TILES_CELL, TextPart, WORDS, kind_words, legal};
use crate::popup::{PopupAlign, PopupSide};
use crate::written::{Name, NameKind, WidgetWords, WrittenNames};

/// What starts a line at the top of a file.
const TOP: [&str; 15] = ["uses", "theme", "style", "widget", "page", "anim", "page_transition", "arrangement", "when", "transition", "text_theme", "atlas", "allow", "View", "Panel"];

/// The four slots of a `page_transition`, in the order a file writes them.
const PAGE_SLOTS: [&str; 4] = ["forward_enter", "forward_exit", "back_exit", "back_enter"];

/// What the line of a `page_transition` takes after its name.
const OF_A_PAGE_TRANSITION: [&str; 12] = ["order", "stagger_by", "stagger_max_total", "pressed_item", "pivot_page", "pivot_item", "pivot_depth", "back_side", "every_other_item", "field_of_view", "duration_each", "easing"];

/// What starts a line of a widget's block beside its box.
const IN_WIDGET: [&str; 11] = ["code", "signal", "state", "state_builtin", "keys", "behavior", "arrangement", "anim", "style", "when", "transition"];

/// The states a `when` of a box may name.
const STATES: [&str; 9] = ["hovered", "held", "focused", "selected", "disabled", "focus_within", "opened", "leaf", "menu_opened"];

/// The easings by their plain word, which is the `_out` one.
const EASINGS: [&str; 13] = ["linear", "sine", "quad", "cubic", "quart", "quint", "circle", "expo", "power", "back", "bounce", "elastic", "spring"];

/// The words of a line of an `anim`.
const OF_A_STEP: [&str; 8] = ["from", "to", "duration", "easing", "delay", "offset", "after", "autoreverse"];

/// What an `on:<event>=` may do beside naming a handler, the names each takes,
/// and what it does.
const ACTIONS: [(&str, NameKind, &str); 4] = [("play", NameKind::Anim, "Plays an anim."), ("go", NameKind::Arrangement, "Goes to an arrangement."), ("toggle", NameKind::Arrangement, "Goes to an arrangement, and back at the next press."), ("emit", NameKind::Signal, "Tells the page that uses the widget.")];

/// The words `key=` takes when they are few; none for any other.
fn words_of(key: &str) -> Vec<String> {
    let owned = |words: &[&str]| -> Vec<String> { words.iter().map(|word| word.to_string()).collect() };
    match key {
        "easing" => return EASINGS.iter().flat_map(|easing| [easing.to_string(), format!("{easing}_in"), format!("{easing}_in_out")]).collect(),
        "autoreverse" | "jump" | "wait_for_completion" => return owned(&["true", "false"]),
        "order" => return ItemOrder::WORDS.iter().map(|(word, _)| word.to_string()).chain(["reversed(top_down)".to_string()]).collect(),
        "every_other_item" => return owned(&["mirrored"]),
        "back_side" => return owned(&["hidden", "shown"]),
        "pressed_item" => return owned(&["last", "in_order"]),
        _ => {}
    }
    let Some(key) = PropKey::from_word(key) else { return Vec::new() };
    match key {
        PropKey::Width | PropKey::Height => owned(&["fill", "hug"]),
        PropKey::MaxWidth | PropKey::MaxHeight => owned(&["fill"]),
        PropKey::PaddingLeft | PropKey::PaddingTop | PropKey::PaddingRight | PropKey::PaddingBottom => owned(&["safe"]),
        PropKey::Side => PopupSide::ALL.iter().map(|side| side.word().to_string()).collect(),
        PropKey::Align => PopupAlign::ALL.iter().map(|align| align.word().to_string()).collect(),
        _ if key.is_bool() => owned(&["true", "false"]),
        _ => key.closed_words().map(owned).unwrap_or_default(),
    }
}

/// The names that `key=` takes.
fn names_of(key: &str) -> Option<NameKind> {
    Some(match key {
        "text_theme" => NameKind::TextTheme,
        "anim" => NameKind::Anim,
        "page_transition" => NameKind::PageTransition,
        "seat" | "unused_keys_to" => NameKind::Box,
        _ => return None,
    })
}

/// Whether what `key=` takes is one of a few words or names.
pub(super) fn is_one_of_few(key: &str) -> bool {
    key == "for" || !words_of(key).is_empty() || names_of(key).is_some()
}

/// Whether `key=` takes a color.
fn is_color(key: &str) -> bool {
    last_part(key).is_some_and(crate::compile::is_color_key)
}

/// The property of `key`: of `menu.background` too.
fn last_part(key: &str) -> Option<PropKey> {
    PropKey::from_word(key).or_else(|| PropKey::from_word(key.split_once('.')?.1))
}

/// What `key=` takes, in a word or two.
fn note_of(key: &str) -> String {
    let words: String = words_of(key).join(", ");
    let Some(known) = PropKey::from_word(key) else { return if key == "easing" { "cubic, back_in, …".to_string() } else { words } };
    if known.is_length() || known.is_number() {
        return if words.is_empty() { "a number".to_string() } else { format!("a number, {words}") };
    }
    if !words.is_empty() {
        return words;
    }
    if is_color(key) {
        return "a color".to_string();
    }
    match known {
        PropKey::Text | PropKey::PlaceholderText | PropKey::AccessibilityName => "a text",
        PropKey::Source => "a picture",
        PropKey::Font => "a font",
        PropKey::PageFile => "a page's file",
        PropKey::Stops => "a list of colors",
        PropKey::Url => "an address",
        _ => "",
    }
    .to_string()
}

/// Whether a value that its line writes as `says` fits `key=`.
fn fits(key: &str, says: &str, is_a_color: bool) -> bool {
    let Some(known) = last_part(key) else { return true };
    let is_number: bool = says.starts_with(|first: char| first.is_ascii_digit() || first == '-');
    if is_color(key) {
        return is_a_color;
    }
    if known.is_length() || known.is_number() {
        return is_number;
    }
    match known {
        PropKey::Text | PropKey::PlaceholderText | PropKey::AccessibilityName | PropKey::Url | PropKey::Font => says.starts_with('"'),
        _ => known.closed_words().is_none() && !known.is_bool() && !is_a_color && !is_number,
    }
}

/// The events that a box of `kind` sends.
///
/// Needed beside the compiler's check of each (`check_event_kind`), which says
/// what is wrong with a line and not what fits. The test
/// `every_word_offered_is_taken` holds the two together.
fn events_of(kind: Kind) -> Vec<&'static str> {
    let is_pressed: bool = kind.is_press_surface() && kind != Kind::DropDown;
    let is_typed_in: bool = matches!(kind, Kind::Input | Kind::Document);
    let is_rich: bool = matches!(kind, Kind::Label | Kind::Document);
    let is_passive: bool = matches!(kind, Kind::View | Kind::Panel | Kind::Layers | Kind::Surface | Kind::Image | Kind::Column | Kind::Row | Kind::Flow | Kind::Rectangle | Kind::Circle);
    let has_value: bool = matches!(kind, Kind::Slider | Kind::Check | Kind::Toggle | Kind::Button | Kind::Choice | Kind::DropDown | Kind::List | Kind::Tabs | Kind::Tree | Kind::Splitter);
    let groups: [(bool, &[&'static str]); 16] = [
        (is_pressed || kind.holds_rows(), &["activate", "double_click"]),
        (has_value || is_typed_in, &["change"]),
        (is_typed_in || kind == Kind::Slider, &["edit"]),
        (is_pressed || kind == Kind::Slider, &["press", "release"]),
        (kind == Kind::Button, &["autorepeat"]),
        (matches!(kind, Kind::Tabs | Kind::Tab | Kind::Dock), &["close"]),
        (matches!(kind, Kind::Tabs | Kind::Tab | Kind::Dock), &["reselect"]),
        (kind == Kind::Tabs, &["reorder"]),
        (kind == Kind::Tabs || kind.holds_rows() || matches!(kind, Kind::ListItem | Kind::TreeItem), &["drag_out"]),
        (kind == Kind::Dock, &["pane_from_outside"]),
        (matches!(kind, Kind::Tree | Kind::TreeItem | Kind::Menu), &["open"]),
        (is_rich, &["run_activate", "task_toggle"]),
        (kind == Kind::Document, &["select"]),
        (matches!(kind, Kind::Surface | Kind::Input), &["key"]),
        (is_passive, RAW_POINTER_EVENTS),
        (true, &["show", "hide"]),
    ];
    groups.iter().filter(|(has_them, _)| *has_them).flat_map(|(_, events)| events.iter().copied()).collect()
}

/// What a box of `kind` holds: the words that are written in no other box, or
/// mostly there, and whether any box fits too.
///
/// The test `every_word_offered_is_taken` holds it to what the compiler takes.
fn held_by(kind: Kind) -> (&'static [&'static str], bool) {
    match kind {
        Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient | Kind::Image | Kind::Surface | Kind::Divider | Kind::Splitter | Kind::ChildPage | Kind::CodeLines | Kind::AdBanner | Kind::Run | Kind::Seat | Kind::Gap | Kind::Skip | Kind::Slider | Kind::Input | Kind::MenuItem => (&[], false),
        Kind::Document => (&["template"], false),
        Kind::Label => (&["Run"], false),
        Kind::Choice => (&["Radio"], true),
        Kind::DropDown => (&["Radio", "Divider"], false),
        Kind::Menu => (&["MenuItem", "Divider"], false),
        Kind::List => (&["layout", "template", "empty"], false),
        Kind::Tabs => (&["layout", "template"], false),
        Kind::Tree => (&["TreeItem", "template", "empty"], false),
        Kind::Dock => (&["layout", "template"], false),
        Kind::Grid => (&["row"], false),
        Kind::GridRow => (&["skip"], true),
        Kind::Toolbar | Kind::TitleBar => (&["gap", "Divider"], true),
        Kind::Column | Kind::Row => (&["gap", "Divider", "Splitter"], true),
        _ => (&[], true),
    }
}

/// What a row of a `repeat` in a box of `kind` is; `None`: any box.
fn row_of(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::List => "ListItem",
        Kind::Tree => "TreeItem",
        Kind::Tabs => "Tab",
        Kind::Choice | Kind::DropDown => "Radio",
        Kind::Menu => "MenuItem",
        _ => return None,
    })
}

/// The kinds that go in any box.
fn kinds_anywhere() -> impl Iterator<Item = &'static str> {
    const ELSEWHERE: [Kind; 18] = [Kind::CodeLines, Kind::View, Kind::Divider, Kind::Splitter, Kind::Run, Kind::MenuItem, Kind::Pane, Kind::Radio, Kind::ListItem, Kind::Tab, Kind::TreeItem, Kind::GridRow, Kind::Skip, Kind::Gap, Kind::Slot, Kind::Seat, Kind::Empty, Kind::Repeat];
    KIND_WORDS.iter().filter(|(_, kind)| !ELSEWHERE.contains(kind)).map(|(word, _)| *word)
}

/// Whether a line that starts with `word` makes a box: its first letter is a
/// capital.
fn sort_of_line(word: &str) -> CompletionSort {
    if word.starts_with(|first: char| first.is_ascii_uppercase()) { CompletionSort::Kind } else { CompletionSort::Keyword }
}

/// The rows of `files`, each as a line names it.
pub(super) fn files(files: Vec<String>) -> Vec<Completion> {
    let row = |file: String| Completion { word: file.strip_prefix(RES).unwrap_or(&file).to_string(), text: format!("{file}\""), note: String::new(), explained: Cow::Borrowed(""), sort: CompletionSort::File, leads_on: false };
    files.into_iter().map(row).collect()
}

/// The rows of one list as they are put together, no word twice.
pub(super) struct Rows<'a> {
    names: &'a WrittenNames,
    spot: &'a Spot<'a>,
    text: &'a str,
    list: Vec<Completion>,
}

impl<'a> Rows<'a> {
    /// Every word that fits at `place`, the place of `spot` in `text`.
    pub fn of(names: &'a WrittenNames, spot: &'a Spot<'a>, text: &'a str, place: Place<'_>) -> Vec<Completion> {
        let mut rows: Rows<'a> = Rows { names, spot, text, list: Vec::new() };
        match place {
            Place::LineStart => rows.line_start(),
            Place::PropertyOf { name } => rows.properties_of_box(name),
            Place::Member => rows.members(),
            Place::Value { key } => rows.values(key),
            Place::Argument { call } => rows.arguments(call),
            Place::ItemField { item } => rows.fields_of(item),
            Place::Reference { key } => rows.references(key, ""),
            Place::Style => rows.styles(),
            Place::Condition => rows.conditions(),
            // The program's, not the file's (`files`).
            Place::File { .. } => {}
        }
        rows.list
    }

    fn push(&mut self, row: Completion) {
        if !self.list.iter().any(|listed| listed.word == row.word) {
            self.list.push(row);
        }
    }

    /// A word that is written as the list shows it.
    fn push_word(&mut self, word: &str, note: &str, explained: impl Into<Cow<'static, str>>, sort: CompletionSort) {
        self.push(Completion { word: word.to_string(), text: word.to_string(), note: note.to_string(), explained: explained.into(), sort, leads_on: false });
    }

    /// Words that start a line.
    fn push_lines(&mut self, words: &[&str]) {
        for word in words {
            self.push_word(word, "", explained(WordSort::Line, word), sort_of_line(word));
        }
    }

    /// Properties, each written with its `=`; none that the line has.
    fn push_properties<'w>(&mut self, words: impl IntoIterator<Item = &'w str>) {
        for word in words {
            self.push_property(word, note_of(word), explained(WordSort::Property, word));
        }
    }

    /// What a step of an anim, a `transition` or a `key` says, as properties.
    fn push_steps<'w>(&mut self, words: impl IntoIterator<Item = &'w str>) {
        for word in words {
            self.push_property(word, note_of(word), explained(WordSort::Step, word));
        }
    }

    /// The events of a box of `kind`, as `on:activate=`.
    fn push_events(&mut self, kind: Kind) {
        let is_interactive: bool = self.spot.has_key("interactive");
        for event in events_of(kind) {
            let note: &str = if RAW_POINTER_EVENTS.contains(&event) && !is_interactive { "with interactive=true" } else { "" };
            self.push_property(&format!("on:{event}"), note.to_string(), explained(WordSort::Event, event));
        }
    }

    fn push_property(&mut self, word: &str, note: String, explained: &'static str) {
        if word.is_empty() || self.spot.has_key(word) {
            return;
        }
        let is_event: bool = word.starts_with("on:");
        let leads_on: bool = is_event || is_one_of_few(word) || is_color(word);
        self.push(Completion { word: word.to_string(), text: self.with_equals(word), note, explained: Cow::Borrowed(explained), sort: if is_event { CompletionSort::Event } else { CompletionSort::Property }, leads_on });
    }

    /// `word` with an `=` after it, as a line of a `when` writes it or as any
    /// other does; without, when the text has one there.
    fn with_equals(&self, word: &str) -> String {
        let has_one: bool = self.text.get(self.spot.bytes.end..).is_some_and(|rest| rest.trim_start_matches(' ').starts_with('='));
        match (has_one, self.spot.line().is_empty()) {
            (true, _) => word.to_string(),
            (false, true) => format!("{word} = "),
            (false, false) => format!("{word}="),
        }
    }

    /// The names of `kind` that the caret's line can say.
    fn names(&self, kind: NameKind) -> Vec<&'a Name> {
        self.names.said(kind, self.spot.number)
    }

    fn push_names(&mut self, kind: NameKind) {
        let sort: CompletionSort = if kind == NameKind::Widget { CompletionSort::Kind } else { CompletionSort::Name };
        for name in self.names(kind) {
            let explained: String = self.names.widget(&name.name).filter(|_| kind == NameKind::Widget).map_or(String::new(), |widget| format!("A widget. Its box: {}.", widget.root));
            self.push_word(&name.name, self.names.file_of(name), explained, sort);
        }
    }

    /// gogo's own page transitions (`own_page_transitions`), after the
    /// file's: a page names one with no block and no `uses`. One whose
    /// name a block of the file has is left out: the file's is used.
    fn push_own_page_transitions(&mut self) {
        let written: Vec<&str> = self.names(NameKind::PageTransition).iter().map(|name| name.name.as_str()).collect();
        for own in OWN_PAGE_TRANSITIONS.iter().filter(|own| !written.contains(&own.name)) {
            self.push_word(own.name, "gogo's own", own.says(), CompletionSort::Name);
        }
    }

    /// Every box of the file, with the `.` after which its property comes.
    fn push_boxes(&mut self) {
        for name in self.names(NameKind::Box) {
            self.push(Completion { word: name.name.clone(), text: format!("{}.", name.name), note: name.says.clone(), explained: Cow::Borrowed("A box of this page."), sort: CompletionSort::Name, leads_on: true });
        }
    }

    /// The file's widgets, then gogo's kinds that may be where the line is and
    /// gogo's own widgets.
    fn push_kinds(&mut self) {
        let is_in_rows: bool = self.spot.items().next().is_some();
        let is_in_choice: bool = self.heads().any(|head| head == "choice");
        self.push_names(NameKind::Widget);
        let is_in_title_bar: bool = self.heads().any(|head| head == "TitleBar") || self.is_in_docks_title_bar();
        // A row holds no list of its own, a `choice` no other one. A page has
        // one title bar, written once, and the window's buttons are in it.
        let is_out = |word: &str| {
            (is_in_rows && matches!(word, "List" | "Tree" | "Tabs" | "Dock" | "TitleBar"))
                || (is_in_choice && matches!(word, "Check" | "choice"))
                || (word == "TitleBar" && is_in_title_bar)
                || (word == "WindowButton" && !is_in_title_bar)
        };
        self.push_lines(&kinds_anywhere().filter(|word| !is_out(word)).collect::<Vec<&str>>());
        // One that the file has a widget of its own for is that one.
        self.push_lines(&OWN_WIDGETS.iter().map(|own| own.name).collect::<Vec<&str>>());
    }

    /// Where the lines of a block of code go, for a line in a Document's
    /// `template CodeBlock`, however deep.
    fn push_code_lines(&mut self) {
        let is_code_template = |line: &[Word<'a>]| line.first().is_some_and(|word| word.text == "template") && line.get(1).is_some_and(|word| word.text == "CodeBlock");
        if (0..).map_while(|out| self.spot.block(out)).any(is_code_template) {
            self.push_lines(&["CodeLines"]);
        }
    }

    /// Whether the line is in the block of a Dock's `template TitleBar`: the
    /// title bar of the windows its panes are dragged into.
    fn is_in_docks_title_bar(&self) -> bool {
        let is_title_bar = |line: &[Word<'a>]| line.first().is_some_and(|word| word.text == "template") && line.get(1).is_some_and(|word| word.text == "TitleBar");
        self.spot.block(0).is_some_and(is_title_bar) && self.spot.block_head(1) == Some("Dock")
    }

    /// The first words of the blocks the line is in, the innermost first.
    fn heads(&self) -> impl Iterator<Item = &'a str> {
        let spot: &'a Spot<'a> = self.spot;
        (0..).map_while(|out| spot.block_head(out))
    }

    /// The first word of a line: what the block it is in holds.
    fn line_start(&mut self) {
        let Some(block) = self.spot.block_head(0) else { return self.push_lines(&TOP) };
        match block {
            // The box the `when` is in; at the top of a file, any box.
            "when" => {
                if let Some(wearer) = self.spot.block(1) {
                    self.properties_of_line(wearer);
                }
                self.push_boxes();
            }
            "theme" => {
                self.push_properties(["font", "text_theme", "disabled_opacity"]);
                self.push_kinds();
                self.push_lines(&["View", "Radio", "ListItem", "Tab", "TreeItem", "MenuItem"]);
            }
            "style" => self.push_lines(&["when", "transition"]),
            "anim" | "group" | "each" | "then" | "and" => {
                self.push_lines(&["then", "and", "key"]);
                self.push_boxes();
            }
            "page_transition" => self.push_lines(&PAGE_SLOTS),
            // A slot names no box: its steps move the page, or each item.
            _ if PAGE_SLOTS.contains(&block) => self.push_lines(&["then", "and", "each"]),
            "page" => self.push_lines(&["signal", "backdrop", "View"]),
            "text_theme" => {
                for part in TextPart::ALL.iter().filter(|part| **part != TextPart::Text) {
                    self.push_word(part.word(), "", explained(WordSort::Part, part.word()), CompletionSort::Keyword);
                }
            }
            "atlas" => self.push_lines(&["slice"]),
            // What its line says the panes, the tabs or the rows are in.
            "layout" => match self.spot.block_head(1) {
                Some("Dock") => self.push_lines(&["Pane", "Row", "Column", "Tabs"]),
                Some("Tabs") => self.push_lines(&["Tab", "repeat"]),
                _ => self.push_lines(&["repeat"]),
            },
            "repeat" => {
                let holder: Option<Kind> = self.heads().skip(1).find(|head| *head != "layout").and_then(|head| self.kind_of(head));
                match holder.and_then(row_of) {
                    Some(row) => self.push_lines(&[row]),
                    None => {
                        self.push_kinds();
                        self.push_lines(&["empty"]);
                    }
                }
            }
            "template" => {
                self.push_kinds();
                // A Document's `template` is no box of its own.
                if self.spot.block_head(1) != Some("Document") {
                    self.push_lines(&["when", "transition"]);
                }
                self.push_code_lines();
                // Where the tabs of a pane's window sit in its bar.
                if self.is_in_docks_title_bar() {
                    self.push_lines(&["PaneTabs"]);
                }
            }
            "widget" | "control" => {
                self.push_kinds();
                self.push_lines(&IN_WIDGET);
            }
            _ => {
                let Some(kind) = self.kind_of(block) else { return };
                let (own, holds_any): (&[&str], bool) = held_by(kind);
                self.push_lines(own);
                // Its "…" button's looks, when it has one.
                if kind == Kind::Toolbar && self.spot.block(0).and_then(|line| value_of(line, "overflow")) == Some("more") {
                    self.push_lines(&["template"]);
                }
                if holds_any {
                    self.push_kinds();
                    self.push_code_lines();
                    self.push_lines(&["seat"]);
                    if self.heads().any(|head| matches!(head, "widget" | "control")) {
                        self.push_lines(&["slot"]);
                    }
                }
                // None in the rows of another.
                let takes_rows: bool = holds_any || matches!(kind, Kind::DropDown | Kind::Menu | Kind::List | Kind::Tree);
                if takes_rows && self.spot.items().next().is_none() {
                    self.push_lines(&["repeat"]);
                }
                // These two only hold boxes: they have no looks to change.
                if !matches!(kind, Kind::Choice | Kind::GridRow) {
                    self.push_lines(&["when", "transition", "theme"]);
                }
            }
        }
    }

    /// The kind that a line starting with `word` makes: its own, or that of
    /// the box a widget is.
    fn kind_of(&self, word: &str) -> Option<Kind> {
        let mut word: &str = word;
        // A widget's box may be a widget. Two in each other end here.
        for _ in 0..8 {
            if let Some(kind) = Kind::from_word(word) {
                return Some(kind);
            }
            word = &self.names.widget(word)?.root;
        }
        None
    }

    /// The properties of the box `name`, after `name.`.
    fn properties_of_box(&mut self, name: &str) {
        let kind: Option<Kind> = self.names(NameKind::Box).into_iter().find(|said| said.name == name).and_then(|said| self.kind_of(&said.says));
        if let Some(kind) = kind {
            self.properties_of_kind(kind);
        }
    }

    /// The properties of the box that `line` makes, or that the style it is
    /// may say.
    fn properties_of_line(&mut self, line: &[Word<'_>]) {
        let head: &str = line.first().map_or("", |word| word.text);
        let named: Option<Kind> = self.kind_of(if head == "style" { value_of(line, "for").unwrap_or("") } else { head });
        match named {
            Some(kind) => self.properties_of_kind(kind),
            None if head == "style" => {
                let is_any = |key: PropKey| key != PropKey::DisabledOpacity && KIND_WORDS.iter().any(|(_, kind)| legal(*kind, key));
                self.push_properties(WORDS.iter().filter(|(_, key)| is_any(*key)).map(|(word, _)| *word));
            }
            None => {}
        }
    }

    /// The properties of `kind`: its own, then those that a plain box has too.
    fn properties_of_kind(&mut self, kind: Kind) {
        let of_any: Vec<&str> = kind_words(Kind::Panel);
        self.push_properties(kind_words(kind).into_iter().filter(|word| !of_any.contains(word)));
        self.push_properties(kind_words(kind));
    }

    /// A word of a line after its first: what the line takes.
    fn members(&mut self) {
        let Some(head) = self.spot.head() else { return };
        let block: Option<&str> = self.spot.block_head(0);
        match head {
            "style" => {
                self.push_properties(["for"]);
                self.properties_of_line(self.spot.line());
            }
            "text_theme" => {
                self.push_properties(TextPart::Text.words().iter().map(|key| key.word()));
            }
            "transition" => {
                self.push_steps(["duration", "easing", "anim"]);
                self.push_steps(EASING_PARAM_KEYS.iter().copied());
            }
            "when" => {
                if let Some(wearer) = self.spot.block(0) {
                    self.properties_of_line(wearer);
                }
                self.push_boxes();
            }
            "widget" => self.push_properties(["for"]),
            "layout" => self.push_lines(&["Row", "Column", "Flow", "Tiles"]),
            "key" => self.push_steps(["t", "v", "easing", "jump"]),
            "page_transition" => self.push_steps(OF_A_PAGE_TRANSITION),
            // The page that comes in may wait for one that goes out.
            "forward_exit" | "back_exit" if block == Some("page_transition") => self.push_steps(["wait_for_completion"]),
            _ if matches!(block, Some("anim" | "group" | "each" | "then" | "and")) || block.is_some_and(|block| PAGE_SLOTS.contains(&block)) => self.push_steps(OF_A_STEP),
            _ if block == Some("text_theme") => self.push_properties(TextPart::from_word(head).iter().flat_map(|part| part.words()).map(|key| key.word())),
            _ => self.members_of_box(head),
        }
    }

    /// What the line of a box takes that starts with `head`: a widget's
    /// parameters, the properties of its kind, its events.
    fn members_of_box(&mut self, head: &str) {
        let widget: Option<&WidgetWords> = self.names.widget(head);
        for (param, default) in widget.iter().flat_map(|widget| &widget.params) {
            self.push_property(param, default.clone(), "A parameter of the widget.");
        }
        let Some(kind) = self.kind_of(head) else { return };
        self.properties_of_kind(kind);
        match self.spot.block_head(0) {
            // The line says how every such box looks: no one is pressed.
            Some("theme") => return,
            Some("row") => self.push_properties(GRID_CELL.iter().map(|key| key.word())),
            Some("Tiles") => self.push_properties(TILES_CELL.iter().map(|key| key.word())),
            _ => {}
        }
        match widget {
            Some(widget) => widget.signals.iter().for_each(|signal| self.push_property(&format!("on:{signal}"), String::new(), "A signal of the widget.")),
            None => self.push_events(kind),
        }
    }

    /// What `key=` takes: its own words, the names it goes by, then the
    /// values of the file that fit it and the palette's colors.
    fn values(&mut self, key: &str) {
        if let Some(event) = key.strip_prefix("on:") {
            return self.actions(event);
        }
        if key == "for" {
            self.push_names(NameKind::Widget);
            return self.push_lines(&KIND_WORDS.iter().map(|(word, _)| *word).filter(|word| sort_of_line(word) == CompletionSort::Kind).collect::<Vec<&str>>());
        }
        // `menu.visibility`, in a `when` at the top of a file.
        let own: &str = if PropKey::from_word(key).is_some() { key } else { key.split_once('.').map_or(key, |(_, own)| own) };
        // What the property does: its words are said by it.
        let sort: WordSort = if key == own && matches!(own, "easing" | "autoreverse" | "jump") { WordSort::Step } else { WordSort::Property };
        for word in words_of(own) {
            self.push_word(&word, "", explained(sort, own), CompletionSort::Word);
        }
        match names_of(own) {
            Some(NameKind::Box) => return self.seats(own),
            // A block's name alone: no `$value` stands for one.
            Some(NameKind::PageTransition) => {
                self.push_names(NameKind::PageTransition);
                return self.push_own_page_transitions();
            }
            Some(kind) => self.push_names(kind),
            None => {}
        }
        // `$accent = …` gives a value itself: of any sort.
        let is_given: bool = key.starts_with('$');
        self.references((!is_given).then_some(own), "$");
        if is_given || is_color(own) {
            for (word, color) in self.names.colors().words() {
                self.push_word(word, "", "", CompletionSort::Value { color: Some(color) });
            }
        }
    }

    /// The boxes that `key=`, one of two, names: a `seat` for `seat=`, what
    /// has rows for `unused_keys_to=`.
    fn seats(&mut self, key: &str) {
        for name in self.names(NameKind::Box) {
            let fits: bool = if key == "seat" { name.says == "seat" } else { self.kind_of(&name.says).is_some_and(Kind::holds_rows) };
            if fits {
                self.push_word(&name.name, &name.says, "", CompletionSort::Name);
            }
        }
        if key == "seat" {
            self.push_word("home", "", "Where its own line is.", CompletionSort::Word);
        }
    }

    fn actions(&mut self, event: &str) {
        let only_plays: bool = matches!(event, "show" | "hide");
        for (call, kind, explained) in ACTIONS {
            if (call == "play" || !only_plays) && !self.names(kind).is_empty() {
                self.push(Completion { word: call.to_string(), text: format!("{call}("), note: String::new(), explained: Cow::Borrowed(explained), sort: CompletionSort::Word, leads_on: true });
            }
        }
    }

    /// What `call(` takes, with the `)` after it when the text has none.
    fn arguments(&mut self, call: &str) {
        let Some((_, kind, _)) = ACTIONS.into_iter().find(|(action, _, _)| *action == call) else { return };
        let is_closed: bool = self.text.get(self.spot.bytes.end..).is_some_and(|rest| rest.starts_with(')'));
        let closed = |name: &str| if is_closed { name.to_string() } else { format!("{name})") };
        for name in self.names(kind) {
            self.push(Completion { word: name.name.clone(), text: closed(&name.name), note: self.names.file_of(name).to_string(), explained: Cow::Borrowed(""), sort: CompletionSort::Name, leads_on: false });
        }
        if call == "go" {
            self.push(Completion { word: "base".to_string(), text: closed("base"), note: String::new(), explained: Cow::Borrowed(explained(WordSort::State, "base")), sort: CompletionSort::Word, leads_on: false });
        }
    }

    /// The items of the repeats the line is in, the innermost first, then the
    /// `$values` that fit `key`, or all for none; `sign` before each.
    fn references(&mut self, key: Option<&str>, sign: &str) {
        // Of an item, a field is said: `$task.title`.
        for item in self.spot.items() {
            let word: String = format!("{sign}{item}");
            self.push(Completion { text: format!("{word}."), word, note: String::new(), explained: Cow::Borrowed("A row of the `repeat`."), sort: CompletionSort::Value { color: None }, leads_on: true });
        }
        for name in self.names(NameKind::Value).into_iter().filter(|name| !name.is_item) {
            let color: Option<Color_Straight_Srgb_4xU8_RGBA> = self.names.colors().value(&name.name);
            // A widget's parameter may be of any sort.
            if !name.is_of_lines() && !key.is_none_or(|key| fits(key, &name.says, color.is_some())) {
                continue;
            }
            let file: &str = self.names.file_of(name);
            // A color's value is under the list, its square says most of it.
            let (note, explained): (&str, String) = if color.is_some() && !file.is_empty() { (file, name.says.clone()) } else { (&name.says, String::new()) };
            self.push_word(&format!("{sign}{}", name.name), note, explained, CompletionSort::Value { color });
        }
    }

    /// The fields that the file says of a repeat's item: `title` when a line
    /// has `$task.title`. `item`: `$task`.
    fn fields_of(&mut self, item: &str) {
        for (at, _) in self.text.match_indices(item) {
            let Some(rest) = self.text[at + item.len()..].strip_prefix('.') else { continue };
            let field: &str = rest.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_').next().unwrap_or("");
            // Not the one that is typed.
            if !field.is_empty() && at + item.len() + 1 != self.spot.bytes.start {
                self.push_word(field, "", "", CompletionSort::Name);
            }
        }
    }

    /// The styles the line may wear: those for its kind, then those for any. On
    /// the line of a style or a text theme, the others it may start from.
    fn styles(&mut self) {
        let Some(head) = self.spot.head() else { return };
        if let "style" | "text_theme" = head {
            let own: Option<&str> = self.spot.line().get(1).map(|word| word.text);
            let others: Vec<&Name> = self.names(if head == "style" { NameKind::Style } else { NameKind::TextTheme });
            for other in others.into_iter().filter(|other| own != Some(&*other.name)) {
                self.push_word(&other.name, self.names.file_of(other), "", CompletionSort::Name);
            }
            return;
        }
        let styles: Vec<&Name> = self.names(NameKind::Style);
        let (own, others): (Vec<&Name>, Vec<&Name>) = styles.into_iter().filter(|style| style.says == head || style.says.is_empty()).partition(|style| style.says == head);
        for style in own.into_iter().chain(others) {
            self.push_word(&style.name, self.names.file_of(style), "", CompletionSort::Name);
        }
    }

    fn push_state(&mut self, word: &str) {
        self.push_word(word, "", explained(WordSort::State, word), CompletionSort::Word);
    }

    /// What a `when` and a `transition` go by; then what they say on one line.
    fn conditions(&mut self) {
        let line: &[Word<'_>] = self.spot.line();
        let is_transition: bool = self.spot.head() == Some("transition");
        self.push_names(NameKind::Arrangement);
        if self.spot.block_head(0).is_some() {
            STATES.iter().for_each(|word| self.push_state(word));
        }
        if is_transition {
            ["base", "any"].iter().for_each(|word| self.push_state(word));
        } else {
            SCREEN_ORIENTATIONS.iter().chain(SCREEN_CLASSES).for_each(|word| self.push_state(&format!("screen.{word}")));
        }
        // `when hovered background=$hover`, `transition any -> held duration=0.1`.
        if line.len() > if is_transition { 3 } else { 1 } {
            self.members();
        }
    }
}
