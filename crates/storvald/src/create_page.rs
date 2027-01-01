//! The tab "Create" of a project: one field for what to make, and things to
//! start from under it. "Start with Claude" says the field's words in a new chat,
//! which takes the tab's place (`ProjectPage::start_from_create`). Picture:
//! `ui/create_page.gogo`.

use std::ops::Range;
use std::path::PathBuf;

use turbodot::gogo::runtime::DISABLED;
use turbodot::gogo::{ImageKey, Key};
use turbodot::prelude::*;

use crate::AppState;
use crate::new_project::ProjectKind;
use crate::open_tabs::CreateLeft;
use crate::project_page::ProjectPage;
use crate::ui::assets::things;
use crate::ui::create_page::{Handler, NAMES, PAGE};
use crate::zoom_parts;

/// A thing to make, one tile under the field.
struct Thing {
    name: &'static str,
    /// A few of the kinds there are.
    about: &'static str,
    icon: ImageKey,
    /// How the sentence begins that a press writes into the field.
    start: &'static str,
    /// The rest of it: what the person changes.
    example: &'static str,
}

/// What to make for a game. Only what Claude makes well with no tool: a sound or a
/// texture gets its tile with the tool for it (docs/todo-tools.md/TL16).
const GAME_THINGS: [Thing; 4] = [
    Thing { name: "Menu", about: "Main menu, pause, game over", icon: things::MENU, start: "Make a menu: ", example: "a main menu with Play, Settings and Quit, over a slow starry sky" },
    Thing { name: "Level", about: "A cave, a race track, a puzzle", icon: things::LEVEL, start: "Make a level: ", example: "a cave with three lakes, for 2 minutes of play" },
    Thing { name: "Character", about: "A hero, an enemy, a pet", icon: things::CHARACTER, start: "Make a character: ", example: "a small robot that jumps twice and can push boxes" },
    Thing { name: "Effect", about: "Explosions, rain, magic", icon: things::EFFECT, start: "Make an effect: ", example: "an explosion with sparks and a short shake of the screen" },
];

/// What to make for an app.
const APP_THINGS: [Thing; 3] = [
    Thing { name: "Screen", about: "Settings, a list, a sign-in", icon: things::SCREEN, start: "Make a screen: ", example: "settings with a dark mode and the size of text" },
    Thing { name: "Icon", about: "For a button, or for the app", icon: things::ICON, start: "Make an icon: ", example: "a paper plane in two colors, sharp at 16 pixels" },
    Thing { name: "Animation", about: "How a list, a button, a page moves", icon: things::ANIMATION, start: "Make an animation: ", example: "a list whose rows slide in one after another" },
];

/// The two lists of things, each with its title: the one for a project of `kind`
/// first.
fn lists_for(kind: ProjectKind) -> [(&'static str, &'static [Thing]); 2] {
    let (game, app): ((&str, &[Thing]), (&str, &[Thing])) = (("Game", &GAME_THINGS), ("App", &APP_THINGS));
    match kind {
        ProjectKind::Game => [game, app],
        ProjectKind::App => [app, game],
    }
}

/// What the field says after a press on `thing`, when it said `typed` before.
///
/// Needed so words the person wrote are never lost: they stay, and `thing`'s
/// start goes before them. An example nobody changed goes with its thing.
///
/// Returns the letters to select too, which the next key typed replaces: the
/// example, or none.
fn sentence(typed: &str, thing: &Thing) -> (String, Range<usize>) {
    let typed: &str = typed.trim();
    let before: Option<&Thing> = GAME_THINGS.iter().chain(&APP_THINGS).find(|known| typed.starts_with(known.start.trim_end()));
    let own: &str = match before {
        Some(before) => typed[before.start.trim_end().len()..].trim_start(),
        None => typed,
    };
    let start: usize = thing.start.chars().count();
    if own.is_empty() || before.is_some_and(|before| before.example == own) {
        return (format!("{}{}", thing.start, thing.example), start..start + thing.example.chars().count());
    }
    let words: String = format!("{}{own}", thing.start);
    let end: usize = words.chars().count();
    (words, end..end)
}

pub struct CreatePage {
    /// The folder of the project it is of, which may be another one than that
    /// of the page it lies in.
    folder: PathBuf,
    zoom: PageZoom,
    now: CreateLeft,
    is_keyboard_due: bool,
}

impl CreatePage {
    /// The tab of the project in `folder`, as `left`.
    pub fn new(folder: PathBuf, left: CreateLeft, is_keyboard_due: bool) -> CreatePage {
        CreatePage { folder, zoom: PageZoom::new(zoom_parts::AI_SESSIONS), now: left, is_keyboard_due }
    }

    /// Takes the keyboard: the tab was picked. What of the page has it keeps it,
    /// else the field takes it.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        let node: NodeId = host.ui.input.focused().unwrap_or(NAMES.words);
        host.focus(node);
    }

    fn show_things(&self, host: &mut Host<AppState>) {
        let of_thing = |thing: &Thing| Item::Record(vec![("name".to_string(), ItemValue::Str(thing.name.to_string())), ("about".to_string(), ItemValue::Str(thing.about.to_string())), ("icon".to_string(), ItemValue::Picture(thing.icon))]);
        let [(top, top_things), (other, other_things)] = lists_for(self.now.kind);
        host.ui.set_text(NAMES.top_kind, top);
        host.ui.set_text(NAMES.other_kind, other);
        let items_of = |things: &[Thing]| things.iter().map(of_thing).collect::<Vec<Item>>();
        host.ui.set_items(NAMES.top_things, &items_of(top_things)).expect("each thing has a name of its own");
        host.ui.set_items(NAMES.other_things, &items_of(other_things)).expect("each thing has a name of its own");
    }

    /// Follows what the field says now: Start waits for words, what went wrong
    /// before is gone, and the project keeps the words.
    fn follow_words(&mut self, host: &mut Host<AppState>) {
        self.now.words = host.ui.text_of(NAMES.words).unwrap_or_default().to_string();
        host.ui.runtime.set_state(NAMES.start, DISABLED, self.now.words.trim().is_empty());
        host.ui.set_visible(NAMES.trouble, false);
        self.keep(host);
    }

    /// Has the project keep what the tab says, for the next start and for the
    /// next time the tab opens.
    fn keep(&self, host: &mut Host<AppState>) {
        ProjectPage::with_project_page(host, &self.folder, |project, _| project.note_create(&self.now));
    }

    /// Writes the sentence for `thing` into the field, which gets the keyboard,
    /// with the part to change selected.
    fn write_sentence(&mut self, host: &mut Host<AppState>, thing: &Thing) {
        let (words, to_change): (String, Range<usize>) = sentence(&self.now.words, thing);
        host.ui.set_text(NAMES.words, &words);
        host.focus(NAMES.words);
        host.ui.select_letters(to_change);
        host.ui.set_scroll(NAMES.scroll, PointEpx::ZERO);
        self.follow_words(host);
    }

    /// Says the words in a new chat, which takes this tab's place. When there is
    /// none, the tab stays with its words, and says why.
    fn start(&mut self, host: &mut Host<AppState>) {
        let words: &str = self.now.words.trim();
        if words.is_empty() {
            return;
        }
        let mut started: Result<(), String> = Ok(());
        host.with_parent_page(|project: &mut ProjectPage, host| started = project.start_from_create(host, &self.folder, words));
        if let Err(why) = started {
            host.ui.set_text(NAMES.trouble, &why);
            host.ui.set_visible(NAMES.trouble, true);
        }
    }
}

impl Page<AppState> for CreatePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.words, &self.now.words);
        host.ui.runtime.set_state(NAMES.start, DISABLED, self.now.words.trim().is_empty());
        self.show_things(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.all]);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.all]);
        if std::mem::take(&mut self.is_keyboard_due) {
            self.take_keyboard(host);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::WordsTyped => self.follow_words(host),
            Handler::WordsKey => {
                if matches!(event.kind, EventKind::Key { key: Key::Enter, .. }) {
                    self.start(host);
                }
            }
            // The field's `change`: Enter started already, and leaving it starts
            // nothing.
            Handler::Words => {}
            Handler::StartPressed => self.start(host),
            Handler::TopThingPressed(at) => self.write_sentence(host, &lists_for(self.now.kind)[0].1[at]),
            Handler::OtherThingPressed(at) => self.write_sentence(host, &lists_for(self.now.kind)[1].1[at]),
            Handler::PageZoomed => host.app.take_zoom(zoom_parts::AI_SESSIONS, event.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing's sentence comes ready to change, and never at the cost of words
    /// the person wrote.
    #[test]
    fn a_thing_writes_its_sentence_and_keeps_the_persons_words() {
        let [menu, level, ..] = &GAME_THINGS;
        let of_level: &str = "Make a level: a cave with three lakes, for 2 minutes of play";
        for untouched in ["", "  ", "Make a menu:", "Make a menu: a main menu with Play, Settings and Quit, over a slow starry sky", of_level] {
            assert_eq!(sentence(untouched, level), (of_level.to_string(), 14..60), "after {untouched:?}");
        }
        for own in ["a swamp at night", "Make a menu: a swamp at night", "Make a level: a swamp at night "] {
            assert_eq!(sentence(own, level), ("Make a level: a swamp at night".to_string(), 30..30), "after {own:?}");
        }
        assert_eq!(sentence("Make a screen: überall Eis", menu).0, "Make a menu: überall Eis");
    }

    /// Red when two tiles have one name, or one's sentence begins as another's.
    #[test]
    fn each_thing_is_told_apart() {
        let all: Vec<&Thing> = GAME_THINGS.iter().chain(&APP_THINGS).collect();
        for (at, thing) in all.iter().enumerate() {
            assert!(thing.start.ends_with(": ") && !thing.example.is_empty(), "{}", thing.name);
            assert!(all[at + 1..].iter().all(|other| other.name != thing.name && !other.start.starts_with(thing.start) && !thing.start.starts_with(other.start)), "{}", thing.name);
        }
    }
}
