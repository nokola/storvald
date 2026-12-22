//! The find bar (Ctrl+F) over a Document: a file's text, the docs under a page.
//! `ui/find_bar.gogo` draws it; the page that places it hands on what its
//! signals say.
//!
//! The Document is named at each call, for a file's bar looks in one of two:
//! the file as it reads, or as it is written.

use std::ops::Range;

use turbodot::gogo::{Key, Mods, SourceByte};
use turbodot::prelude::*;

use crate::AppState;
use crate::ui::FindBarNames;

/// A find bar, closed until `open`.
#[derive(Debug)]
pub struct FindBar {
    names: FindBarNames,
    search: Option<Search>,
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
        FindBar { names, search: None }
    }

    pub fn is_open(&self) -> bool {
        self.search.is_some()
    }

    /// Shows the bar, with the words selected in `doc` in its field when they
    /// are on one line, and looks for its words.
    pub fn open(&mut self, host: &mut Host<AppState>, doc: NodeId) {
        if let Some(words) = host.ui.selected_words(doc).filter(|words| !words.is_empty() && !words.contains('\n')) {
            host.ui.set_text(self.names.text, &words);
        }
        host.ui.set_visible(self.names.root, true);
        self.search.get_or_insert_with(Search::default).is_focus_due = true;
        self.typed(host, doc);
    }

    /// Hides the bar and the places it lit in `doc`. Returns whether it was
    /// open.
    pub fn close(&mut self, host: &mut Host<AppState>, doc: NodeId) -> bool {
        if self.search.take().is_none() {
            return false;
        }
        host.ui.runtime.highlight_places(doc, &[]);
        host.ui.set_visible(self.names.root, false);
        host.ui.set_text(self.names.count, "");
        true
    }

    /// Looks for the words the field holds now, and goes to the first place.
    pub fn typed(&mut self, host: &mut Host<AppState>, doc: NodeId) {
        let Some(search) = &mut self.search else { return };
        search.words = host.ui.text_of(self.names.text).unwrap_or_default().to_string();
        self.look(host, doc, Look::Goes);
    }

    /// A key in the field.
    pub fn key(&mut self, host: &mut Host<AppState>, doc: NodeId, key: Key, mods: Mods) {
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
    pub fn look_in(&mut self, host: &mut Host<AppState>, doc: NodeId) {
        self.look(host, doc, Look::Goes);
    }

    /// Looks for the words again, when the text changed since.
    pub fn look_again(&mut self, host: &mut Host<AppState>, doc: NodeId) {
        if let Some(look) = self.search.as_ref().and_then(|search| search.due) {
            self.look(host, doc, look);
        }
    }

    /// What is left for after a layout: the field takes the keyboard, its words
    /// selected, so a key typed takes their place; and a text that showed for
    /// the first time is looked in.
    pub fn after_layout(&mut self, host: &mut Host<AppState>, doc: NodeId) {
        self.look_again(host, doc);
        if self.search.as_mut().is_some_and(|search| std::mem::take(&mut search.is_focus_due)) {
            host.focus(self.names.text);
            host.ui.input.select_all(&host.ui.page, &mut host.ui.runtime);
        }
    }

    /// Goes to the next place of the words, or the one before (`is_back`), round
    /// at the ends. With none of them selected (the person typed, or pressed
    /// elsewhere), it goes from where they are.
    pub fn step(&mut self, host: &mut Host<AppState>, doc: NodeId, is_back: bool) {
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
    pub fn go_from(&mut self, host: &mut Host<AppState>, doc: NodeId, from: SourceByte) {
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

    /// Shows the button that says where else the words are; hides it for "".
    pub fn say_more(&self, host: &mut Host<AppState>, words: &str) {
        if !words.is_empty() {
            host.ui.set_text(self.names.more, words);
        }
        host.ui.set_visible(self.names.more, !words.is_empty());
    }

    /// Says `words` where the bar says how many places there are.
    pub fn say(&self, host: &mut Host<AppState>, words: &str) {
        host.ui.set_text(self.names.count, words);
    }

    fn look(&mut self, host: &mut Host<AppState>, doc: NodeId, look: Look) {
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

    fn go_to_first_from(&mut self, host: &mut Host<AppState>, doc: NodeId, from: SourceByte) {
        let Some(search) = &mut self.search else { return };
        search.at = (!search.places.is_empty()).then(|| search.places.iter().position(|place| place.start >= from).unwrap_or(0));
        self.show_found(host, doc);
    }

    /// Finds every place of the words in the text as it is now, and lights them.
    ///
    /// Returns false for a text that did not show yet.
    fn light(&mut self, host: &mut Host<AppState>, doc: NodeId) -> bool {
        let Some(search) = &mut self.search else { return false };
        let Some(places) = host.ui.find_words(doc, &search.words) else { return false };
        host.ui.runtime.highlight_places(doc, &places);
        search.places = places;
        search.due = None;
        true
    }

    /// Selects the place found and says which of how many it is.
    fn show_found(&self, host: &mut Host<AppState>, doc: NodeId) {
        self.show_count(host);
        if let Some(found) = self.found() {
            host.ui.runtime.select_places(doc, found);
        }
    }

    /// Says which of how many places is selected: "2 of 5", "5 results" when
    /// none is, "No results".
    fn show_count(&self, host: &mut Host<AppState>) {
        let Some(search) = &self.search else { return };
        let count: String = match (search.at, search.places.len()) {
            _ if search.words.is_empty() => String::new(),
            (_, 0) => "No results".to_string(),
            (Some(at), count) => format!("{} of {count}", at + 1),
            (None, 1) => "1 result".to_string(),
            (None, count) => format!("{count} results"),
        };
        self.say(host, &count);
    }
}

/// Where the person is in the text of `doc`: where the selection starts, else
/// what shows at the top of the view.
fn place_in_use(host: &Host<AppState>, doc: NodeId) -> SourceByte {
    host.ui.runtime.selection_start(doc).or_else(|| host.ui.place_at_top(doc)).unwrap_or_default()
}
