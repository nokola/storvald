//! What gogo's own `FindBar` does: it looks for words in a Document, lights
//! every place of them and goes from one to the next.
//!
//! The page writes `FindBar find visibility=gone, on:asked=Find`, keeps a
//! `FindBar`, and hands it what it hears.
//!
//! The Document is named at each call: a page's one bar may look in the text
//! that shows, of two.

use std::ops::Range;

use gogo_ui::input::{EventKind, Key, Mods};
use gogo_ui::own_widgets::FindBarNames;
use gogo_ui::{NodeId, SourceByte};

use crate::{Back, Host, PageEvent};

/// A find bar, closed until `open`.
#[derive(Debug)]
pub struct FindBar {
    names: FindBarNames,
    says: fn(FindCount) -> String,
    search: Option<Search>,
}

/// How many places have the words, for the bar to say (`FindBar::saying`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindCount {
    /// The one that is selected, from 1. `None`: none of them is.
    pub at: Option<usize>,
    pub places: usize,
}

/// What a press or a key in the bar did (`FindBar::handle`), for a page that
/// has something to add.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindBarEvent {
    /// Other words were typed, and looked for.
    Typed,
    /// It went to another place.
    Moved,
    /// The button for more was pressed (`FindBar::say_more`). The bar did
    /// nothing.
    MorePressed,
    /// It closed.
    Closed,
}

/// What an open find bar looks for, and where that is.
#[derive(Debug, Default)]
struct Search {
    /// The words typed; empty when none.
    words: String,
    /// Where they are in the text, in order.
    places: Vec<Range<SourceByte>>,
    /// The place selected, among `places`.
    at: Option<usize>,
    /// The bar showed in this frame: its field takes the keyboard after the
    /// layout that shows it (`Host::focus`).
    is_focus_due: bool,
    /// They are to be looked for again.
    due: Option<Look>,
}

/// What a look for the words does with the first place found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// Selects the first one from the selection's start on, else from the view's
    /// top, else the first of all.
    Goes,
    /// Nothing: the person types in the text, or reads another page.
    Stays,
}

impl FindBar {
    pub fn new(names: FindBarNames) -> FindBar {
        FindBar { names, says: count_in_english, search: None }
    }

    /// The same bar, which says how many places there are as `says` does: in
    /// the language of the program. Unless given, "2 of 5" and "No results".
    pub fn saying(self, says: fn(FindCount) -> String) -> FindBar {
        FindBar { says, ..self }
    }

    /// What a page's `on:asked=` handler of the bar hands on: words typed, a
    /// key in the field, a press on a button. A press on the cross closes the
    /// bar and gives `doc` the keyboard.
    ///
    /// Returns what it was.
    pub fn handle<A: 'static, H>(&mut self, host: &mut Host<'_, A>, doc: NodeId, event: &PageEvent<'_, H>) -> FindBarEvent {
        match event.kind {
            EventKind::Key { key, mods } => self.key(host, doc, key, mods),
            EventKind::Activate if event.node == self.names.more => return FindBarEvent::MorePressed,
            EventKind::Activate if event.node == self.names.close => {
                self.leave(host, doc);
                return FindBarEvent::Closed;
            }
            EventKind::Activate => self.step(host, doc, event.node == self.names.back),
            _ => {
                self.typed(host, doc);
                return FindBarEvent::Typed;
            }
        }
        FindBarEvent::Moved
    }

    /// Ctrl+F opens the bar over `doc`. F3 goes to the next place while it is
    /// open, Shift+F3 to the one before. For `Page::shortcut`.
    ///
    /// Returns whether the key was one of these.
    pub fn shortcut<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, key: Key, mods: Mods) -> bool {
        match key {
            Key::Char('f' | 'F') if mods == Mods::CTRL => self.open(host, doc),
            Key::F(3) if self.is_open() && matches!(mods, Mods::NONE | Mods::SHIFT) => self.step(host, doc, mods.shift),
            _ => return false,
        }
        true
    }

    /// Esc closes an open bar and gives `doc` the keyboard. For `Page::back`.
    pub fn back<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) -> Back {
        if self.leave(host, doc) { Back::Stay } else { Back::Leave }
    }

    /// Closes the bar and gives `doc` the keyboard. Returns whether it was
    /// open.
    pub fn leave<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) -> bool {
        let was_open: bool = self.close(host, doc);
        if was_open {
            host.focus(doc);
        }
        was_open
    }

    pub fn is_open(&self) -> bool {
        self.search.is_some()
    }

    /// Shows the bar, with the words selected in `doc` in its field when they
    /// are on one line, and looks for its words.
    pub fn open<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) {
        if let Some(words) = selected_on_one_line(host, doc) {
            host.ui.set_text(self.names.text, &words);
        }
        host.ui.set_visible(self.names.root, true);
        self.search.get_or_insert_with(Search::default).is_focus_due = true;
        self.typed(host, doc);
    }

    /// Hides the bar and the places it lit in `doc`. Returns whether it was
    /// open.
    pub fn close<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) -> bool {
        if self.search.take().is_none() {
            return false;
        }
        host.ui.runtime.highlight_places(doc, &[]);
        host.ui.set_visible(self.names.root, false);
        host.ui.set_text(self.names.count, "");
        true
    }

    /// Looks for the words the field holds now, and goes to the first place.
    fn typed<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) {
        let Some(search) = &mut self.search else { return };
        search.words = host.ui.text_of(self.names.text).unwrap_or_default().to_string();
        self.look(host, doc, Look::Goes);
    }

    /// A key in the field: Enter and Down go to the next place, Shift+Enter
    /// and Up to the one before.
    fn key<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, key: Key, mods: Mods) {
        match key {
            Key::Enter => self.step(host, doc, mods.shift),
            Key::Down => self.step(host, doc, false),
            Key::Up => self.step(host, doc, true),
            _ => {}
        }
    }

    /// The text changed under the bar: its places are found again
    /// (`look_again`), and the selection and the view stay.
    pub fn text_changed(&mut self) {
        if let Some(search) = &mut self.search {
            search.due = Some(Look::Stays);
        }
    }

    /// Looks for the words in `doc`, whose text is another one now, and goes to
    /// the first place.
    pub fn look_in<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) {
        self.look(host, doc, Look::Goes);
    }

    /// Looks for the words again, when the text changed since.
    pub fn look_again<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) {
        if let Some(look) = self.search.as_ref().and_then(|search| search.due) {
            self.look(host, doc, look);
        }
    }

    /// What is left for after a layout: the field takes the keyboard, its words
    /// selected, so a key typed takes their place; and a text that showed for
    /// the first time is looked in. For `Page::after_layout`.
    pub fn after_layout<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) {
        self.look_again(host, doc);
        if self.search.as_mut().is_some_and(|search| std::mem::take(&mut search.is_focus_due)) {
            host.focus(self.names.text);
            host.ui.select_all();
        }
    }

    /// Goes to the next place of the words, or the one before (`is_back`), round
    /// at the ends. With none of them selected (the person typed, or pressed
    /// elsewhere), it goes from where they are.
    pub fn step<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, is_back: bool) {
        self.look_again(host, doc);
        let from: SourceByte = place_in_use(host, doc);
        let Some(search) = self.search.as_mut() else { return };
        let count: usize = search.places.len();
        if count == 0 {
            return;
        }
        let after: usize = search.places.partition_point(|place| place.start < from);
        search.at = Some(match (search.at, is_back) {
            (None, false) => after % count,
            (None, true) => (after + count - 1) % count,
            (Some(at), false) => (at + 1) % count,
            (Some(at), true) => (at + count - 1) % count,
        });
        self.show_found(host, doc);
    }

    /// Goes to the first place from `from` on, else the first of all, in the
    /// text as it is now.
    pub fn go_from<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, from: SourceByte) {
        if self.light(host, doc) {
            self.go_to_first_from(host, doc, from);
        }
    }

    /// The place selected by the bar.
    pub fn found(&self) -> Option<Range<SourceByte>> {
        let search: &Search = self.search.as_ref()?;
        Some(search.places[search.at?].clone())
    }

    /// Every place found.
    pub fn places(&self) -> &[Range<SourceByte>] {
        self.search.as_ref().map_or(&[], |search| &search.places)
    }

    /// The words looked for; "" with none, and in a closed bar.
    pub fn words(&self) -> &str {
        self.search.as_ref().map_or("", |search| &search.words)
    }

    /// Whether the person is in the bar: its field or one of its buttons has the
    /// keyboard, or the field gets it after the next layout.
    ///
    /// Needed by a page where Ctrl+F, pressed again, looks in more than the bar's
    /// text: from that text, the same key leads back into the bar.
    pub fn has_keyboard<A: 'static>(&self, host: &Host<'_, A>) -> bool {
        self.search.as_ref().is_some_and(|search| search.is_focus_due || host.ui.input.focused().is_some_and(|node| host.ui.page.is_under(node, self.names.root)))
    }

    /// The words to go on with in another search: those in the bar while it has
    /// the keyboard, else those selected in `doc`, when they are on one line.
    ///
    /// Returns "" when there are none.
    pub fn words_in_use<A: 'static>(&self, host: &Host<'_, A>, doc: NodeId) -> String {
        if self.has_keyboard(host) { self.words().to_string() } else { selected_on_one_line(host, doc).unwrap_or_default() }
    }

    /// Shows the button that says where else the words are; hides it for "".
    pub fn say_more<A: 'static>(&self, host: &mut Host<'_, A>, words: &str) {
        if !words.is_empty() {
            host.ui.set_text(self.names.more, words);
        }
        host.ui.set_visible(self.names.more, !words.is_empty());
    }

    /// Says `words` where the bar says how many places there are.
    pub fn say<A: 'static>(&self, host: &mut Host<'_, A>, words: &str) {
        host.ui.set_text(self.names.count, words);
    }

    fn look<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, look: Look) {
        let Some(search) = &mut self.search else { return };
        search.due = Some(look);
        // A text that did not show yet: after its layout (`after_layout`).
        if !self.light(host, doc) {
            return;
        }
        if look == Look::Goes {
            let from: SourceByte = place_in_use(host, doc);
            self.go_to_first_from(host, doc, from);
            return;
        }
        let selected: Option<Range<SourceByte>> = host.ui.selected_places(doc);
        let Some(search) = &mut self.search else { return };
        search.at = selected.and_then(|selected| search.places.binary_search_by_key(&selected.start, |place| place.start).ok());
        self.show_count(host);
    }

    fn go_to_first_from<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId, from: SourceByte) {
        let Some(search) = &mut self.search else { return };
        search.at = (!search.places.is_empty()).then(|| search.places.iter().position(|place| place.start >= from).unwrap_or(0));
        self.show_found(host, doc);
    }

    /// Finds every place of the words in the text as it is now, and lights them.
    ///
    /// Returns false for a text that did not show yet.
    fn light<A: 'static>(&mut self, host: &mut Host<'_, A>, doc: NodeId) -> bool {
        let Some(search) = &mut self.search else { return false };
        let Some(places) = host.ui.find_words(doc, &search.words) else { return false };
        host.ui.runtime.highlight_places(doc, &places);
        search.places = places;
        search.due = None;
        true
    }

    /// Selects the place found and says which of how many it is.
    fn show_found<A: 'static>(&self, host: &mut Host<'_, A>, doc: NodeId) {
        self.show_count(host);
        if let Some(found) = self.found() {
            host.ui.runtime.select_places(doc, found);
        }
    }

    /// Says which of how many places is selected.
    fn show_count<A: 'static>(&self, host: &mut Host<'_, A>) {
        let Some(search) = &self.search else { return };
        let count: String = if search.words.is_empty() { String::new() } else { (self.says)(FindCount { at: search.at.map(|at| at + 1), places: search.places.len() }) };
        self.say(host, &count);
    }
}

/// "2 of 5", "5 results" when none is selected, "No results".
fn count_in_english(count: FindCount) -> String {
    match (count.at, count.places) {
        (_, 0) => "No results".to_string(),
        (Some(at), places) => format!("{at} of {places}"),
        (None, 1) => "1 result".to_string(),
        (None, places) => format!("{places} results"),
    }
}

/// The words selected in `doc`. `None`: none are, or they go over a line's end,
/// which a field of one line cannot hold.
fn selected_on_one_line<A: 'static>(host: &Host<'_, A>, doc: NodeId) -> Option<String> {
    host.ui.selected_words(doc).filter(|words| !words.is_empty() && !words.contains('\n'))
}

/// Where the person is in the text of `doc`: where the selection starts, else
/// what shows at the top of the view.
fn place_in_use<A: 'static>(host: &Host<'_, A>, doc: NodeId) -> SourceByte {
    host.ui.runtime.selection_start(doc).or_else(|| host.ui.place_at_top(doc)).unwrap_or_default()
}
