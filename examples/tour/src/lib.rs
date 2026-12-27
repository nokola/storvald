//! A small program on TurboDot, in pieces: the docs' tour of TurboDot.
//!
//! Needed because the docs teach TurboDot with Rust examples, and an
//! example nobody compiles goes stale without a sound. Every `rust`
//! example in `docs/` that shows a TurboDot program is cut from this
//! file. `cargo test` builds it and runs the tests at its end, and
//! `crates/gogo-ui/tests/docs_examples.rs` checks each example against
//! the text here.
//!
//! The program keeps notes. One module a recipe, each with the page it
//! needs (`ui/<name>.gogo`); `program` puts them together. Examples of
//! gogo with no TurboDot are cut from `docs/examples/host_tour.rs`, but
//! for the ones that use names a build writes: those are in
//! `built_names` here, with a small host of their own.
//!
//! `tour_list.rs` opens the pages in a window, from a list:
//! `cargo run --example tour`.

mod tour_list;
pub use tour_list::run_in_window;

turbodot::built_pages!();

use turbodot::gogo::{KeyId, Locale};
use turbodot::screen::SizeEpx;
use turbodot::{AppHost, Program, Release, StartOptions};

use edit::EditPage;
use home::HomePage;
use toast::ToastPage;

/// Program-wide state. Every page reaches it as `host.app`.
#[derive(Default)]
pub struct AppState {
    pub notes: Vec<String>,
    /// Lines of the drawing the user made, and how many of them the
    /// drawing's file holds.
    pub drawing_lines: u32,
    lines_saved: u32,
    /// Program's clock at the last save, in seconds.
    saved_at_secs: f64,
    /// How often the drawing was written to its file. A test reads it.
    pub saves: u32,
    /// True while an export a page started runs.
    pub is_exporting: bool,
    /// Where the world page's camera looks: turned left to right, and
    /// down to up, in radians.
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    /// True while the device has no network. A test sets it.
    pub is_offline: bool,
    /// Where the person left the bar of the panes page.
    pub panes_layout: turbodot::gogo::SavedLayout,
    /// The layout the person gave the desk page, and the notes they left
    /// open on it.
    pub desk_layout: turbodot::gogo::SavedLayout,
    pub desk_notes: Vec<String>,
    /// What the program keeps for its next start.
    pub settings: kept::Settings,
}

/// Shortest time between two saves of a drawing that keeps changing.
pub const AUTOSAVE_EVERY_SECS: f64 = 5.0;

impl AppState {
    /// Writes the drawing to its file. (The tour counts the write.)
    fn save_drawing(&mut self) {
        self.lines_saved = self.drawing_lines;
        self.saves += 1;
    }

    /// Saves a drawing that changed, `AUTOSAVE_EVERY_SECS` after the
    /// save before at the earliest.
    fn step_autosave(&mut self, now_secs: f64) {
        if self.is_save_owed() && now_secs - self.saved_at_secs >= AUTOSAVE_EVERY_SECS {
            self.saved_at_secs = now_secs;
            self.save_drawing();
        }
    }

    /// True while the drawing has lines no save has.
    fn is_save_owed(&self) -> bool {
        self.lines_saved != self.drawing_lines
    }
}

/// Recipe "Where does work go that is the whole program's, and no
/// page's?".
impl turbodot::App for AppState {
    // The program goes to the background. The phone may end it after
    // this call, with no other.
    fn paused(host: &mut AppHost<'_, AppState>) {
        host.app.save_drawing();
    }

    // Once a frame, before every page's `frame`.
    fn frame(host: &mut AppHost<'_, AppState>, _dt_sec: f32) {
        host.app.step_autosave(host.device.now_secs());
    }

    // At a frame's end, after every page's `frame`. True: frames keep
    // coming with nobody touching the screen. Work a page started for
    // the state in that frame is in the answer too.
    fn needs_frames(host: &AppHost<'_, AppState>) -> bool {
        host.app.is_save_owed() || host.app.is_exporting
    }
}

/// The tour's German texts: a key the list leaves out shows its English.
fn german_texts() -> Locale {
    let pairs: [(KeyId, &str); 3] = [(ui::Key::NotesTitle.id(), "Notizen"), (ui::Key::Settings.id(), "Einstellungen"), (ui::Key::Language.id(), "Sprache")];
    Locale::build(ui::KEYS, &pairs)
}

/// The tour's program on its home page. `saved_pick`: the language the
/// user picked in an earlier run, as the app saved it with its settings.
///
/// Returns why the pages could not show.
pub fn program(saved_pick: Option<String>) -> Result<Program<AppState>, String> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), HomePage)?;
    // The layer that says a line above every page. Added here, once: a
    // page's `loaded` runs again for each page made.
    program.add_layer(ToastPage::default());
    program.restorable::<EditPage, _>();
    // A note's page that the program freed while its tab was hidden
    // comes back with what was typed in it.
    program.restorable::<tabs::NotePage, _>();
    program.set_translations("en", |tag| match tag {
        "de" | "de-DE" | "de-AT" => Some(german_texts()),
        _ => None, // no texts for it: pages show their files' own
    });
    program.set_language(saved_pick.as_deref());
    Ok(program)
}

/// Recipes "How do I show a page inside another page", "How does a page
/// switch the app's language" (the page that hears it), "How do I open a
/// menu beside a button" and "How do I show text in a font the user
/// picks": the home page (`ui/home_page.gogo`).
pub mod home {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::edit::EditPage;
    use crate::help::HelpPage;
    use crate::settings::SettingsPage;
    use crate::toast::ToastPage;
    use crate::ui::home_page::{Handler, NAMES, PAGE};
    use crate::welcome::WelcomePage;

    /// A font the user picked: the bold face of the repository's own.
    pub const DANIEL_TTF: &[u8] = include_bytes!("../../../assets/Fonts/Roboto Bold.ttf");

    #[derive(Default)]
    pub struct HomePage;

    impl HomePage {
        /// How many notes there are, in the language pages show.
        fn count_text(&self, host: &Host<AppState>) -> String {
            let notes: usize = host.app.notes.len();
            match host.language.shown() {
                Some("de") => format!("{notes} Notizen"),
                _ => format!("{notes} notes"),
            }
        }
    }

    impl Page<AppState> for HomePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        /// Once, when the page is made: the splash in its place.
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.nav.set_child_page(NAMES.welcome, WelcomePage);
            // Made now, opened later: that open finds its nodes built.
            host.nav.preload_if_cache_enabled(HelpPage);
        }

        fn show(&mut self, host: &mut Host<AppState>) {
            let count: String = self.count_text(host);
            host.ui.set_text(NAMES.count, &count);
        }

        fn language_changed(&mut self, host: &mut Host<AppState>) {
            let count: String = self.count_text(host); // "2 notes", in the new language
            host.ui.set_text(NAMES.count, &count);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::AddNote => host.nav.go(EditPage::new(host.app.notes.len())),
                Handler::OpenSettings => host.nav.go(SettingsPage),
                // The splash's signal: the home page takes it away.
                Handler::StartPressed => host.nav.remove_child_page(NAMES.welcome),
                // The file shows the menu while this Check is checked.
                Handler::More(_) => {}
                Handler::About => {
                    host.ui.set_checked(NAMES.more, false);
                    host.with_page::<ToastPage>(|toast, host| toast.say(host, "Notes, a TurboDot example"));
                }
                Handler::PickFont => {
                    if let Some(key) = host.fonts.add_face("picked://daniel", DANIEL_TTF) {
                        host.ui.set_font(NAMES.caption, &key);
                    }
                }
            }
        }
    }
}

/// The splash, a child page of the home page (`ui/welcome_page.gogo`).
pub mod welcome {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::welcome_page::{Handler, PAGE, Signal};

    pub struct WelcomePage;

    impl Page<AppState> for WelcomePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                // The page this one sits in hears it, where its file
                // wires the signal.
                Handler::Start => host.emit(Signal::StartPressed),
            }
        }
    }
}

/// A layer above every page that shows one line (`ui/toast_page.gogo`).
pub mod toast {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::toast_page::{Handler, NAMES, PAGE};

    /// How long a line shows.
    pub const TOAST_SEC: f32 = 2.0;

    #[derive(Default)]
    pub struct ToastPage {
        /// Time left for the line that shows. 0: none shows.
        seconds_left: f32,
    }

    impl ToastPage {
        /// Shows `text` for `TOAST_SEC`. Any page:
        /// `host.with_page::<ToastPage>(..)`.
        pub fn say(&mut self, host: &mut Host<AppState>, text: &str) {
            host.ui.set_text(NAMES.message, text);
            host.ui.set_visible(NAMES.plate, true);
            self.seconds_left = TOAST_SEC;
        }
    }

    /// Recipe "When does the program stop drawing frames?".
    impl Page<AppState> for ToastPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        // Once a frame while the page is drawn: counts the line's time
        // down, hides it at 0.
        fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
            if self.seconds_left <= 0.0 {
                return;
            }
            self.seconds_left -= dt_sec;
            if self.seconds_left <= 0.0 {
                host.ui.set_visible(NAMES.plate, false);
            }
        }

        // At a frame's end. True: frames keep coming with nobody
        // touching the screen, here while a line shows.
        fn needs_frames(&self, _app: &AppState) -> bool {
            self.seconds_left > 0.0
        }
    }
}

/// Recipes "How do I bring the user back to the pages they left", "How
/// does a page get a photo from the gallery" and "How does a page read
/// today's date": the page of a new note (`ui/edit_page.gogo`).
pub mod edit {
    use std::path::PathBuf;

    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::edit_page::{Handler, NAMES, PAGE};

    pub struct EditPage {
        /// Note's place in `AppState::notes` once saved.
        index: usize,
        /// What the user had typed, from the page's `restore` until its
        /// `loaded` writes it into the field.
        typed_at_restore: Option<String>,
        /// The photo the user picked for the note, if any.
        pub photo: Option<PathBuf>,
    }

    impl EditPage {
        /// Page for the note that will be number `index` + 1.
        pub fn new(index: usize) -> EditPage {
            EditPage { index, typed_at_restore: None, photo: None }
        }

        /// The page as it was when the phone ended the program.
        fn restored(saved: EditSaved) -> EditPage {
            EditPage { index: saved.index, typed_at_restore: Some(saved.typed), photo: None }
        }
    }

    impl Page<AppState> for EditPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        /// A page that came back shows what the user left on it.
        fn loaded(&mut self, host: &mut Host<AppState>) {
            if let Some(typed) = self.typed_at_restore.take() {
                host.ui.set_text(NAMES.note_text, &typed);
            }
        }

        fn show(&mut self, host: &mut Host<AppState>) {
            let today: LocalDate = host.device.local_date();
            let name: String = format!("note-{}-{:02}-{:02}", today.year, today.month, today.day);
            host.ui.set_text(NAMES.name, &name);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::AddPhoto => host.platform.select_image(), // or capture_camera()
                Handler::NoteText => {} // typing: the field keeps the text
            }
        }

        fn image_picked(&mut self, host: &mut Host<AppState>, image: Option<PickedImage>) {
            let Some(image) = image else { return }; // the user picked none
            host.ui.set_text(NAMES.photo_path, &image.path.display().to_string());
            self.photo = Some(image.path);
        }
    }

    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    pub struct EditSaved {
        index: usize,
        typed: String,
    }

    impl Restorable<AppState> for EditPage {
        type Saved = EditSaved;

        fn save(&self, host: &SaveHost<AppState>) -> EditSaved {
            EditSaved { index: self.index, typed: host.ui.text_of(NAMES.note_text).unwrap_or("").to_string() }
        }

        fn restore(saved: EditSaved, app: &mut AppState) -> Option<EditPage> {
            // `None`: the page cannot come back, and the pages over it neither.
            (saved.index == app.notes.len()).then(|| EditPage::restored(saved))
        }
    }
}

/// Recipe "How does a page switch the app's language?": a row a
/// language (`ui/settings_page.gogo`).
pub mod settings {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::settings_page::{Handler, PAGE};

    pub struct SettingsPage;

    impl Page<AppState> for SettingsPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::German => host.language.set(Some("de")),
                Handler::PhoneLanguage => host.language.set(None), // the device's language
            }
        }
    }
}

/// Recipe "How does a page ask for a folder or a file?": a button that
/// opens the device's folder dialog (`ui/export_page.gogo`).
pub mod export {
    use std::path::PathBuf;

    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::export_page::{Handler, NAMES, PAGE};

    #[derive(Default)]
    pub struct ExportPage {
        pub folder: Option<PathBuf>,
    }

    impl Page<AppState> for ExportPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::PickFolder => host.platform.pick_folder("Export the notes into"),
            }
        }

        fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
            let Some(folder) = folder else { return }; // the dialog was closed with no folder
            host.ui.set_text(NAMES.folder_path, &folder.display().to_string());
            self.folder = Some(folder);
        }
    }
}

/// Recipe "How do I keep settings for the next start?": the settings' file.
pub mod kept {
    use std::path::Path;

    use turbodot::ZoomLevels;

    #[derive(Default, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    pub struct Settings {
        pub is_music_on: bool,
        pub zoom: ZoomLevels,
    }

    impl Settings {
        pub fn read(file: &Path) -> Settings {
            std::fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
        }

        pub fn write(&self, file: &Path) -> std::io::Result<()> {
            turbodot::write_whole(file, serde_json::to_vec_pretty(self)?)
        }
    }
}

/// Recipe "What does my program leave when it crashes?".
pub fn last_crash() -> Option<String> {
    turbodot::take_crash_note(&turbodot::app_data_dir("TurboDot tour"))
}

/// Recipe "When does the program stop drawing frames?": a move that a thread
/// works out (`ui/thinking_page.gogo`).
pub mod thinking {
    use std::sync::mpsc::{self, Receiver};

    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::thinking_page::{Handler, NAMES, PAGE};

    #[derive(Default)]
    pub struct ThinkingPage {
        answer: Option<Receiver<&'static str>>,
    }

    /// (The tour's computer knows one opening.)
    fn best_move() -> &'static str {
        "e4"
    }

    impl Page<AppState> for ThinkingPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Think => {
                    let (to_page, answer) = mpsc::channel();
                    let waker = host.waker();
                    std::thread::spawn(move || {
                        let _ = to_page.send(best_move());
                        waker.wake();
                    });
                    self.answer = Some(answer);
                }
            }
        }

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            if let Some(best) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
                host.ui.set_text(NAMES.computers_move, best);
                self.answer = None;
            }
        }
    }
}

/// Recipe "How do I delete a file so the person can get it back?": a question,
/// then the bin (`ui/delete_page.gogo`).
pub mod delete {
    use std::path::PathBuf;
    use std::sync::mpsc::{self, Receiver};

    use turbodot::prelude::*;
    use turbodot::recycle_bin::{self, NotPut};

    use crate::AppState;
    use crate::ui::delete_page::{Handler, NAMES, PAGE};

    pub struct DeletePage {
        pub level: PathBuf,
        put: Option<Receiver<Result<(), NotPut>>>,
    }

    impl DeletePage {
        pub fn new(level: PathBuf) -> DeletePage {
            DeletePage { level, put: None }
        }
    }

    impl Page<AppState> for DeletePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Delete => {
                    // Where there is no bin, it is gone for good.
                    let words = if recycle_bin::keeps(&self.level) { "Delete it?" } else { "Delete it for good?" };
                    host.ui.set_text(NAMES.words, words);
                    host.ui.set_visible(NAMES.question, true);
                }
                Handler::DeleteYes => {
                    host.ui.set_visible(NAMES.question, false);
                    // A large folder takes seconds, so a thread does it.
                    let (to_page, put) = mpsc::channel();
                    let (level, waker) = (self.level.clone(), host.waker());
                    std::thread::spawn(move || {
                        let _ = to_page.send(recycle_bin::put(&level));
                        waker.wake();
                    });
                    self.put = Some(put);
                }
            }
        }

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            if let Some(put) = self.put.as_ref().and_then(|put| put.try_recv().ok()) {
                // `SaidNo`: to Windows' own question, for a file too large for the bin.
                let problem = if let Err(NotPut::Refused(why)) = put { why } else { String::new() };
                host.ui.set_text(NAMES.problem, &problem);
                self.put = None;
            }
        }
    }
}

/// Recipe "How does a person find words in a text?": Ctrl+F over a text
/// (`ui/find_page.gogo`).
pub mod find {
    use turbodot::gogo::{Key, Mods};
    use turbodot::prelude::*;
    use turbodot::{Back, FindBar, Layout};

    use crate::AppState;
    use crate::text::SAMPLE;
    use crate::ui::find_page::{Handler, NAMES, PAGE};

    pub struct FindPage {
        find: FindBar,
    }

    impl Default for FindPage {
        fn default() -> FindPage {
            FindPage { find: FindBar::new(NAMES.find) }
        }
    }

    impl Page<AppState> for FindPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_markdown(NAMES.notes, SAMPLE);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Find => _ = self.find.handle(host, NAMES.notes, &event),
            }
        }

        fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
            self.find.shortcut(host, NAMES.notes, key, mods)
        }

        fn back(&mut self, host: &mut Host<AppState>) -> Back {
            self.find.back(host, NAMES.notes)
        }

        fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
            self.find.after_layout(host, NAMES.notes);
        }
    }
}

/// Recipe "How does my program update itself?": where its new versions are.
pub fn updates_from() -> Option<Release> {
    /// `cargo turbodot release-key` made it, and its other half.
    const PUBLIC_KEY: [u8; 32] = [0x3d, 0x40, 0x17, 0xc3, 0xe8, 0x43, 0x89, 0x5a, 0x92, 0xb7, 0x0a, 0xa7, 0x4d, 0x1b, 0x7e, 0xbc, 0x9c, 0x98, 0x2c, 0xcf, 0x2e, 0xc4, 0x96, 0x8c, 0xc0, 0xcd, 0x55, 0xf1, 0x2a, 0xf4, 0x66, 0x0c];
    Release::of_build(option_env!("MOON_LANDER_BUILD"), "https://example.com/moon-lander", PUBLIC_KEY)
}

/// Recipe "How does my program update itself?": the page that offers a new
/// version (`ui/update_page.gogo`).
pub mod update {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::update_page::{Handler, NAMES, PAGE};

    #[derive(Default)]
    pub struct UpdatePage;

    impl Page<AppState> for UpdatePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            let new_version = host.updates.ready();
            host.ui.set_visible(NAMES.update, new_version.is_some());
            host.ui.set_visible(NAMES.what_changed, new_version.is_some_and(|new| new.changes.is_some()));
            host.ui.set_visible(NAMES.go_back, host.updates.has_version_before());
            host.ui.set_text(NAMES.problem, host.updates.problem().unwrap_or_default());
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Update => host.updates.install(),
                Handler::GoBack => host.updates.go_back(),
                Handler::WhatChanged(is_open) => {
                    let changes = host.updates.ready().and_then(|new| new.changes.as_deref()).unwrap_or_default();
                    host.ui.set_markdown(NAMES.changes, changes);
                    host.ui.set_visible(NAMES.changes, is_open);
                }
            }
        }
    }
}

/// Recipe "How does my window open where the user left it?": what
/// `tour_list.rs` starts the window with.
pub fn window_options() -> StartOptions {
    StartOptions { remembers_window: true, ..StartOptions::window("TurboDot tour", SizeEpx::new(960.0, 640.0)) }
}

/// Recipe "How does a page hear that a file changed?": a plan's text,
/// read again each time another program saves it (`ui/plan_page.gogo`).
pub mod plan {
    use std::path::PathBuf;

    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::plan_page::{Handler, NAMES, PAGE};

    pub struct PlanPage {
        /// The folder `plan.md` is in.
        pub folder: PathBuf,
    }

    impl PlanPage {
        fn show_plan(&self, host: &mut Host<AppState>) {
            let text: String = std::fs::read_to_string(self.folder.join("plan.md")).unwrap_or_default();
            host.ui.set_text(NAMES.plan, &text);
        }
    }

    impl Page<AppState> for PlanPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.files.watch(&self.folder);
            self.show_plan(host);
        }

        fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
            // The folder itself in the list: look at everything again.
            if changed.contains(&self.folder.join("plan.md")) || changed.contains(&self.folder) {
                self.show_plan(host);
            }
        }

        fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {}
        }
    }
}

/// Recipe "How do I show a progress bar in each row?": downloads, one of
/// which moves on (`ui/downloads_page.gogo`).
pub mod downloads {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::downloads_page::{Handler, NAMES, PAGE};

    /// One row: a file, and how much of it is here.
    fn download(file: &str, percent: i64) -> Item {
        Item::Record(vec![("file".to_string(), ItemValue::Str(file.to_string())), ("percent".to_string(), ItemValue::Int(percent))])
    }

    #[derive(Default)]
    pub struct DownloadsPage {
        song_percent: i64,
    }

    impl Page<AppState> for DownloadsPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_items(NAMES.rows, &[download("song.mp3", 0), download("film.mp4", 80)]).expect("a file and a percent a row");
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::More => {
                    self.song_percent = (self.song_percent + 25).min(100);
                    host.ui.set_item(NAMES.rows, &download("song.mp3", self.song_percent)).expect("a file and a percent");
                }
            }
        }
    }
}

/// Recipe "How do I turn a page in and out, as on Windows Phone?": the
/// nine effects of `ui/turnstile.gogo` (`ui/transitions_page.gogo`), and
/// the page a pick opens (`ui/turned_page.gogo`).
pub mod transitions {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::{transitions_page, turned_page};

    /// The list of effects.
    pub struct TransitionsPage;

    impl Page<AppState> for TransitionsPage {
        const PAGE: &'static BuiltPage = &transitions_page::PAGE;
        type Handler = transitions_page::Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
            use transitions_page::{Handler, PageTransition as Leaves};
            use turned_page::PageTransition as Comes;
            let (leaves, comes, name): (Leaves, Comes, &'static str) = match event.handler {
                Handler::Motion => {
                    // For the whole program: from now on no page moves
                    // as it comes and goes, and one fades only where its
                    // transition writes `opacity`; or every page plays
                    // its file's transition again. Other anims are left
                    // as they are.
                    let was: MotionSettings = host.nav.motion_settings();
                    let is_turned_off: bool = was.page_transitions != MotionSetting::Off;
                    host.nav.set_motion_settings(MotionSettings { page_transitions: if is_turned_off { MotionSetting::Off } else { MotionSetting::On }, ..was });
                    host.ui.set_text(transitions_page::NAMES.motion, if is_turned_off { "Page transitions: off" } else { "Page transitions: on" });
                    return;
                }
                Handler::Turnstile => (Leaves::Turnstile, Comes::Turnstile, "turnstile"),
                Handler::Feather => (Leaves::Feather, Comes::Feather, "feather"),
                Handler::Ripple => (Leaves::Ripple, Comes::Ripple, "ripple"),
                Handler::Swivel => (Leaves::Swivel, Comes::Swivel, "swivel"),
                Handler::Tiles => (Leaves::Tiles, Comes::Tiles, "tiles"),
                Handler::Flap => (Leaves::Flap, Comes::Flap, "flap"),
                Handler::Zipper => (Leaves::Zipper, Comes::Zipper, "zipper"),
                Handler::Domino => (Leaves::Domino, Comes::Domino, "domino"),
                Handler::Continuum => (Leaves::Continuum, Comes::Continuum, "continuum"),
            };
            // This page leaves the way the next one comes, and comes
            // back that way.
            host.ui.set_page_transition(leaves);
            host.nav.go(TurnedPage { transition: comes, name });
        }
    }

    /// What a pick opens: it comes and goes by the transition picked.
    pub struct TurnedPage {
        transition: turned_page::PageTransition,
        pub name: &'static str,
    }

    impl Page<AppState> for TurnedPage {
        const PAGE: &'static BuiltPage = &turned_page::PAGE;
        type Handler = turned_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_page_transition(self.transition);
            host.ui.set_text(turned_page::NAMES.title, self.name);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
            match event.handler {
                turned_page::Handler::GoBack => host.nav.back(),
            }
        }
    }
}

/// Recipe "How do I let people zoom a list or a text with Ctrl and the
/// wheel?": a list of files (`ui/zoom_page.gogo`).
pub mod zoom {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::zoom_page::{Handler, NAMES, PAGE};

    /// A part of the program with a zoom of its own, on every page.
    const FILES: ZoomPart = ZoomPart::new("files");

    pub struct ZoomPage {
        zoom: PageZoom,
    }

    impl Default for ZoomPage {
        fn default() -> ZoomPage {
            ZoomPage { zoom: PageZoom::new(FILES) }
        }
    }

    impl Page<AppState> for ZoomPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn show(&mut self, host: &mut Host<AppState>) {
            host.ui.set_items(NAMES.names, &(1..=100).map(|at| Item::Value(ItemValue::Str(format!("notes_{at}.md")))).collect::<Vec<Item>>()).expect("each name once");
            self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.files]);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::FilesZoomed => host.app.settings.zoom.take(FILES, event.kind, WheelStep::default()),
            };
        }

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.files]);
        }
    }
}

/// Recipe "How do I play music?": a switch that plays the tour's music
/// and stops it (`ui/music_page.gogo`).
pub mod music {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::music_page::{Handler, PAGE};

    /// The tour's music: a second of silence, so the tour makes no noise.
    pub static MENU_MUSIC: Music = Music::new("Menu", include_bytes!("../sounds/menu.wav"));

    pub struct MusicPage;

    impl Page<AppState> for MusicPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Music(true) => host.sound.play_music(MENU_MUSIC),
                Handler::Music(false) => host.sound.stop_music(),
            }
        }
    }
}

/// Recipes "How do I load a level's art behind a loading screen?" and
/// "How do I name a picture in Rust?": a page that loads the forest's
/// pictures (`assets/levels/forest/`, the load group `forest`) and opens
/// the forest once they are there (`ui/forest_loading_page.gogo`,
/// `ui/forest_page.gogo`).
pub mod forest {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui;
    use crate::ui::load_groups::FOREST;

    /// The forest's loading page: how many of its pictures are loaded.
    #[derive(Default)]
    pub struct ForestLoadingPage {
        shown: Option<GroupProgress>,
    }

    impl Page<AppState> for ForestLoadingPage {
        const PAGE: &'static BuiltPage = &ui::forest_loading_page::PAGE;
        type Handler = ui::forest_loading_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.assets.load_group(FOREST);
        }

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            let progress: GroupProgress = host.assets.group_progress(FOREST);
            if self.shown != Some(progress) {
                self.shown = Some(progress);
                host.ui.set_text(ui::forest_loading_page::NAMES.progress, &format!("{} of {} pictures", progress.loaded, progress.total));
            }
        }

        fn group_loaded(&mut self, host: &mut Host<AppState>, _group: LoadGroup) {
            host.nav.go(ForestPage);
        }

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
    }

    /// The forest: its pictures, loaded.
    pub struct ForestPage;

    impl Page<AppState> for ForestPage {
        const PAGE: &'static BuiltPage = &ui::forest_page::PAGE;
        type Handler = ui::forest_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.runtime.set_prop(ui::forest_page::NAMES.badge, prop::SOURCE, ui::assets::icons::STAR);
        }

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
    }
}

/// Recipe "How do I open a page with no slow first frame?": a cached
/// page the home page makes ahead (`ui/help_page.gogo`).
pub mod help {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::settings::SettingsPage;
    use crate::ui::help_page::{Handler, NAMES, PAGE};

    pub struct HelpPage;

    impl CachedPage<AppState> for HelpPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;
        // While the page waits unseen and the user rests, the engine
        // shapes its text and loads its pictures.
        const HINT_PRELOAD: bool = true;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::CloseHelp => host.nav.back(),
                // A tap on the words "settings" in the sentence.
                Handler::OpenSettings => host.nav.go(SettingsPage),
                // A tap on the words "guide": its address opens after this
                // handler, unless the handler keeps it closed. With no
                // network the page says so instead.
                Handler::OpenGuide => {
                    if host.app.is_offline {
                        event.prevent_default();
                        host.ui.set_text(NAMES.help_title, "Help: the guide needs a network");
                    }
                }
            }
        }

        // The same words at every open: nothing to take over.
        fn reopened(&mut self, _fresh: HelpPage) {}
    }
}

/// Recipes "How do I show Markdown on a Label", "How do I give Markdown
/// my app's look", "How do I show a long text or a file", "How do I show
/// a reply as it arrives", "How do I let the reader select and quote",
/// "How do I handle a link in Markdown myself" and "How do I let the
/// reader tick a task", and "How do I let a person pick one of many": the
/// text page (`ui/text_page.gogo`).
pub mod text {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::settings::SettingsPage;
    use crate::ui::text_page::{Handler, NAMES, PAGE, TextSize};

    /// A Markdown file with every part a text shows (`ui/text_sample.md`).
    pub const SAMPLE: &str = include_str!("../ui/text_sample.md");

    /// A reply as an AI writes it, a few words at a time.
    pub const REPLY: &str = "## A reply\n\nIt arrives **a few words** at a time. Each piece goes on the end, and only the last block is laid out again.\n\n- a first point\n- a second point\n";

    /// Time between two pieces of a reply.
    pub const PIECE_SEC: f32 = 0.05;

    #[derive(Default)]
    pub struct TextPage {
        /// Part of `REPLY` not shown yet; empty while no reply arrives.
        reply_left: &'static str,
        /// Time until the reply's next piece.
        until_piece_sec: f32,
        /// What the quote Label shows: kept, so a quote fills the room the
        /// last one had.
        quote: String,
    }

    impl TextPage {
        /// Shows the reader's selection on the quote Label as a Markdown
        /// quote, with its marks: a bold word stays bold.
        fn quote_selection(&mut self, host: &mut Host<AppState>) {
            let Some(source) = host.ui.selected_source(NAMES.sample) else {
                host.ui.set_text(NAMES.quoted, "Select words in the text first.");
                return;
            };
            self.quote.clear();
            for line in source.lines() {
                self.quote.push_str("> ");
                self.quote.push_str(line);
                self.quote.push('\n');
            }
            host.ui.set_markdown(NAMES.quoted, &self.quote);
        }
    }

    impl Page<AppState> for TextPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        // The text shows from the page's first frame.
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_markdown(NAMES.sample, SAMPLE);
        }

        // At each open, and when a page above it leaves: the switch shows
        // the program's theme variant, which another page may have turned.
        fn show(&mut self, host: &mut Host<AppState>) {
            host.ui.set_value(NAMES.dark_look, if host.nav.theme_variant() == "dark" { 1.0 } else { 0.0 });
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::ShowSample => {
                    self.reply_left = "";
                    host.ui.set_markdown(NAMES.sample, SAMPLE);
                }
                // The reply starts empty and grows in `frame`.
                Handler::StreamReply => {
                    host.ui.set_markdown(NAMES.sample, "");
                    self.reply_left = REPLY;
                }
                Handler::QuoteSelection => self.quote_selection(host),
                // The switch's new side turns the whole program: every
                // page's colors and text theme, and the pages opened later.
                Handler::DarkChanged(is_dark) => host.nav.set_theme_variant(if is_dark { "dark" } else { "" }),
                // A link whose address names a page of the program opens
                // it here. A web page's opens in the browser.
                Handler::LinkPressed(link) => {
                    if host.ui.link_url(NAMES.sample, link) == Some("tour:settings") {
                        host.nav.go(SettingsPage);
                    }
                }
                // A tap on a task's Check: the text code wrote gets the
                // task's new side, so it says what the reader sees.
                Handler::TaskTicked(task) => {
                    let mut text: String = host.ui.source_of(NAMES.sample).unwrap_or_default().to_string();
                    if task.write_into(&mut text) {
                        host.ui.set_markdown(NAMES.sample, &text);
                    }
                }
                // A row of the drop-down: the sample's letters in its size.
                // The headings keep the size their text theme says.
                Handler::TextSizePicked(size) => {
                    let letters: Epx = match size {
                        TextSize::Small => Epx(13.0),
                        TextSize::Normal => Epx(16.0),
                        TextSize::Large => Epx(20.0),
                    };
                    host.ui.runtime.set_prop(NAMES.sample, prop::FONT_SIZE, letters);
                }
                // A pick of a spacing: the page's file turns the picked
                // Radio's words bold, with no code.
                Handler::Spacing(_) => {}
            }
        }

        // Once a frame while the page is drawn: adds the reply's next
        // piece, up to the next space, every `PIECE_SEC`.
        fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
            if self.reply_left.is_empty() {
                return;
            }
            self.until_piece_sec -= dt_sec;
            if self.until_piece_sec > 0.0 {
                return;
            }
            self.until_piece_sec = PIECE_SEC;
            let end: usize = self.reply_left.find(' ').map_or(self.reply_left.len(), |space| space + 1);
            let (piece, rest) = self.reply_left.split_at(end);
            host.ui.append_markdown(NAMES.sample, piece);
            self.reply_left = rest;
        }

        // Frames keep coming while a reply arrives.
        fn needs_frames(&self, _app: &AppState) -> bool {
            !self.reply_left.is_empty()
        }
    }
}

/// Recipe "Where does work go that is the whole program's" (what each
/// page does itself at a pause): a board of photos
/// (`ui/collage_page.gogo`).
pub mod collage {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::collage_page::{Handler, PAGE};

    #[derive(Default)]
    pub struct CollagePage {
        /// Fingers that are down on the board, by their number.
        pub fingers: Vec<u64>,
    }

    impl Page<AppState> for CollagePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match (event.handler, event.kind) {
                (Handler::Drag, EventKind::Pointer(Phase::Down, sample)) => self.fingers.push(sample.finger),
                (Handler::Drag, EventKind::Pointer(Phase::Up | Phase::Cancel, sample)) => self.fingers.retain(|finger| *finger != sample.finger),
                _ => {}
            }
        }

        // No lift comes for a finger that is down when the program is sent
        // away: one still counted turns the next finger's drag into a pinch.
        fn paused(&mut self, _host: &mut Host<AppState>) {
            self.fingers.clear();
        }
    }
}

/// Recipe "How do I place something from where layout put a node?"
/// (`ui/fit_page.gogo`).
pub mod fit {
    use turbodot::gogo::RectEpx;
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::fit_page::{Handler, NAMES, PAGE};

    #[derive(Default)]
    pub struct FitPage {
        /// The room the picture was last sized for.
        fitted_for: RectEpx,
    }

    impl Page<AppState> for FitPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        fn after_layout(&mut self, host: &mut Host<'_, AppState>, layout: &Layout<'_>) {
            let room: RectEpx = layout.rect(NAMES.room);
            if room != self.fitted_for {
                self.fitted_for = room;
                host.ui.runtime.set_prop(NAMES.picture, prop::WIDTH, room.w.min(room.h));
            }
        }
    }
}

/// Recipe "How does a page read the device's facts?", the screen: a
/// page that shows the screen's size in device pixels
/// (`ui/screen_page.gogo`), written when it loads and at every change
/// of the screen.
pub mod screen_size {
    use std::fmt::Write as _;

    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::screen_page::{Handler, NAMES, PAGE};

    #[derive(Default)]
    pub struct ScreenPage {
        /// The size as text, reused so a change allocates nothing.
        text: String,
    }

    impl ScreenPage {
        fn show_size(&mut self, host: &mut Host<AppState>) {
            let PageUi { page, runtime, .. } = &mut *host.ui;
            // `host.device` is a field apart from `host.ui`: read with
            // the page's nodes held.
            let size_px: WholeSizePx = host.device.screen().size_px;
            self.text.clear();
            let _ = write!(self.text, "{} x {} px", size_px.w, size_px.h);
            runtime.set_text(page, NAMES.size, &self.text);
        }
    }

    impl Page<AppState> for ScreenPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        fn loaded(&mut self, host: &mut Host<'_, AppState>) {
            self.show_size(host);
        }

        fn screen_changed(&mut self, host: &mut Host<'_, AppState>) {
            self.show_size(host);
        }
    }
}

/// Recipe "How do I draw part of a page into a texture?": a node of the
/// page itself (`ui/card_page.gogo`).
pub mod card {
    use turbodot::Tex_Tile_Premul_Srgb_4xU8_RGBA;
    use turbodot::gogo::RectEpx;
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::card_page::{Handler, NAMES, PAGE};

    pub struct CardPage {
        /// True until the card's picture is drawn.
        is_card_wanted: bool,
        /// The card's picture, once drawn.
        pub card: Option<Tex_Tile_Premul_Srgb_4xU8_RGBA>,
    }

    impl Default for CardPage {
        fn default() -> CardPage {
            CardPage { is_card_wanted: true, card: None }
        }
    }

    impl Page<AppState> for CardPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            if !self.is_card_wanted {
                return;
            }
            let Some(layout) = host.ui.layout() else { return };
            self.is_card_wanted = false;
            let card: RectEpx = layout.rect(NAMES.card);
            let place = TexturePlacement {
                px_per_epx: PxPerEpx(3.0),
                origin_epx: card.origin(),
                size_px: (card.size() * PxPerEpx(3.0)).to_whole(),
                turn: None,
            };
            self.card = Some(host.ui.draw_to_texture(gpu, NAMES.card, place));
        }
    }
}

/// Recipe "How do I draw part of a page into a texture?": a page kept
/// off screen (`ui/gallery_page.gogo` keeps `ui/art_page.gogo`).
pub mod gallery {
    use turbodot::Tex_Tile_Premul_Srgb_4xU8_RGBA;
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::gallery_page::{Handler, PAGE};

    const ART: crate::ui::art_page::Names = crate::ui::art_page::NAMES;

    /// The page kept off screen: a picture made of nodes.
    pub struct ArtPage;

    impl Page<AppState> for ArtPage {
        const PAGE: &'static BuiltPage = &crate::ui::art_page::PAGE;
        type Handler = crate::ui::art_page::Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<crate::ui::art_page::Handler>) {}
    }

    pub struct GalleryPage {
        /// The art page, kept off screen from this page's `loaded` on.
        art: Option<OffScreenPage>,
        /// Where the art page's frame goes on its texture: all of the
        /// page, at one texel an epx.
        art_place: TexturePlacement,
        /// The art page's picture, drawn each frame this page is drawn.
        pub art_tile: Option<Tex_Tile_Premul_Srgb_4xU8_RGBA>,
    }

    impl Default for GalleryPage {
        fn default() -> GalleryPage {
            GalleryPage { art: None, art_place: TexturePlacement { px_per_epx: PxPerEpx(1.0), origin_epx: PointEpx::ZERO, size_px: WholeSizePx::new(1024, 960), turn: None }, art_tile: None }
        }
    }

    impl Page<AppState> for GalleryPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        fn loaded(&mut self, host: &mut Host<'_, AppState>) {
            self.art = Some(host.nav.keep_off_screen(ArtPage, SizeEpx::new(1024.0, 960.0)));
        }

        fn before_draw(&mut self, _host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            let Some(tile) = self.art.and_then(|art| gpu.draw_to_texture(art, ART.frame, self.art_place)) else { return };
            self.art_tile = Some(tile);
        }
    }
}

/// Recipes "How do I show tabs?" and "How do I show a page a tab, and
/// keep each as it was left?" (`ui/tabs_page.gogo`, `ui/note_page.gogo`,
/// `ui/overview_page.gogo`).
pub mod tabs {
    use serde::{Deserialize, Serialize};
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::tabs_page::{Handler, NAMES, PAGE, SideTab, Tab};

    const NOTE: crate::ui::note_page::Names = crate::ui::note_page::NAMES;
    const DETAILS: crate::ui::details_page::Names = crate::ui::details_page::NAMES;

    /// What shows under the strip while "All notes" is picked.
    pub struct OverviewPage;

    impl Page<AppState> for OverviewPage {
        const PAGE: &'static BuiltPage = &crate::ui::overview_page::PAGE;
        type Handler = crate::ui::overview_page::Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
    }

    /// A note's page: what shows under the strip while its tab is picked.
    pub struct NotePage {
        title: String,
        /// What the field held, from the page's `restore` until its
        /// `loaded` writes it into the field.
        draft_at_restore: Option<String>,
    }

    impl NotePage {
        pub fn new(title: String) -> NotePage {
            NotePage { title, draft_at_restore: None }
        }
    }

    impl Page<AppState> for NotePage {
        const PAGE: &'static BuiltPage = &crate::ui::note_page::PAGE;
        type Handler = crate::ui::note_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_text(NOTE.heading, &self.title);
            if let Some(draft) = self.draft_at_restore.take() {
                host.ui.set_text(NOTE.draft, &draft);
            }
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
            match event.handler {
                // Typing: the field keeps the text, also while the page's tab
                // is hidden.
                crate::ui::note_page::Handler::Draft => {}
                crate::ui::note_page::Handler::ClearNote => host.ui.set_text(NOTE.draft, ""),
                // As any page opens another. Where it opens, the box this
                // page is in says (`open_pages_inside=true`).
                crate::ui::note_page::Handler::DetailsOpened => {
                    let letters: usize = host.ui.text_of(NOTE.draft).unwrap_or("").chars().count();
                    host.nav.go(DetailsPage { title: self.title.clone(), letters });
                }
            }
        }
    }

    /// What a note's page opens over itself, under the strip.
    pub struct DetailsPage {
        pub title: String,
        /// How many letters the note has.
        pub letters: usize,
    }

    impl Page<AppState> for DetailsPage {
        const PAGE: &'static BuiltPage = &crate::ui::details_page::PAGE;
        type Handler = crate::ui::details_page::Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.ui.set_text(DETAILS.title, &self.title);
            host.ui.set_text(DETAILS.words, &format!("{} letters", self.letters));
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
            match event.handler {
                crate::ui::details_page::Handler::GoBack => host.nav.back(),
            }
        }
    }

    /// What a note's page keeps when the program frees it while its tab
    /// is hidden (memory is short): the page made again shows it.
    #[derive(Serialize, Deserialize)]
    pub struct NoteSaved {
        title: String,
        draft: String,
    }

    impl Restorable<AppState> for NotePage {
        type Saved = NoteSaved;

        fn save(&self, host: &SaveHost<AppState>) -> NoteSaved {
            NoteSaved { title: self.title.clone(), draft: host.ui.text_of(NOTE.draft).unwrap_or("").to_string() }
        }

        fn restore(saved: NoteSaved, _app: &mut AppState) -> Option<NotePage> {
            Some(NotePage { title: saved.title, draft_at_restore: Some(saved.draft) })
        }
    }

    /// A strip with a tab for each note the user has open.
    pub struct TabsPage {
        /// The open notes, in the order of their tabs: each note's id
        /// and its title.
        pub open: Vec<(i64, String)>,
        /// The side tab picked last.
        pub side: SideTab,
    }

    impl TabsPage {
        /// The page with a tab for each of `titles`.
        pub fn new(titles: &[&str]) -> TabsPage {
            TabsPage { open: titles.iter().enumerate().map(|(id, title)| (id as i64, title.to_string())).collect(), side: SideTab::Text }
        }

        /// Hands the strip a tab a note, and writes what the tab picked
        /// now shows under the strip.
        pub fn show_tabs(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|(id, title)| Item::Record(vec![("id".to_string(), ItemValue::Int(*id)), ("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("an id and a title a note");
            let body: String = match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(ItemKey::Int(id))) => self.open.iter().find(|(open, _)| *open == id).map_or(String::new(), |(_, title)| format!("Note: {title}")),
                _ => format!("{} notes are open.", self.open.len()),
            };
            host.ui.set_text(NAMES.body, &body);
            self.show_picked_tabs_page(host);
        }

        /// Shows the picked tab's page in the box under the strip. The
        /// box keeps a page a tab: the page of a tab picked before is
        /// there as it was left, and one never picked is made now.
        fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
            match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(key)) => {
                    let title: String = self.open.iter().find(|(id, _)| ItemKey::Int(*id) == key).map_or(String::new(), |(_, title)| title.clone());
                    // The closure runs only when the box keeps no page
                    // under this key yet.
                    host.nav.show_child_page(NAMES.content, key, move || NotePage::new(title));
                }
                _ => host.nav.show_child_page(NAMES.content, "all", || OverviewPage),
            }
        }
    }

    impl Page<AppState> for TabsPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            self.show_tabs(host);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                // A tap on a tab, Ctrl+Tab: the tab is picked already,
                // the page shows what belongs to it.
                Handler::TabPicked(_) => self.show_tabs(host),
                // A press on the picked tab: back to the tab's first page,
                // from the pages opened over it.
                Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content),
                // A tab's own button, Ctrl+W, the mouse's middle button.
                // No tab closes by itself: the page takes the note out
                // of its list, and the tab before it is picked.
                Handler::TabClosed(Tab::Note(ItemKey::Int(id))) => {
                    self.open.retain(|(open, _)| *open != id);
                    // The tab's page goes with it: its `left`, then freed.
                    host.nav.close_child_page(NAMES.content, id);
                    self.show_tabs(host);
                }
                // "All notes" stays.
                Handler::TabClosed(_) => {}
                // A tab was dragged: the strip's order is the page's list.
                Handler::TabMoved(Tab::Note(ItemKey::Int(id)), place) => {
                    if let Some(from) = self.open.iter().position(|(open, _)| *open == id) {
                        let note: (i64, String) = self.open.remove(from);
                        self.open.insert(place, note);
                        self.show_tabs(host);
                    }
                }
                Handler::TabMoved(..) => {}
                Handler::SidePicked(side) => self.side = side,
            }
        }
    }
}

/// Recipe "How do I show a tree?" (`ui/tree_page.gogo`).
pub mod tree {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::tree_page::{Handler, NAMES, PAGE};

    /// A small project's files, in the order they show with every folder
    /// open: each one's path, and whether it is a folder. A file's level
    /// is how many folders its path names.
    const FILES: &[(&str, bool)] = &[
        ("src", true),
        ("src/main.rs", false),
        ("src/ui", true),
        ("src/ui/home.gogo", false),
        ("src/ui/list.gogo", false),
        ("docs", true),
        ("docs/readme.md", false),
        ("assets", true),
        ("Cargo.toml", false),
    ];

    /// What the folder `assets` holds. The page reads it when the folder
    /// is first opened, as a program reads a folder of a disk.
    const ASSETS: &[&str] = &["assets/icon.png", "assets/theme.mp3"];

    /// One row of the tree: a file or a folder.
    fn row(path: &str, is_folder: bool) -> Item {
        let title: &str = path.rsplit('/').next().unwrap_or(path);
        Item::Record(vec![
            ("path".to_string(), ItemValue::Str(path.to_string())),
            ("title".to_string(), ItemValue::Str(title.to_string())),
            ("level".to_string(), ItemValue::Int(path.matches('/').count() as i64)),
            // A file is a leaf: it does not open, and shows no arrow.
            ("is_file".to_string(), ItemValue::Bool(!is_folder)),
        ])
    }

    /// A tree of files.
    #[derive(Default)]
    pub struct TreePage {
        /// The files of `assets` are among the rows: the folder was
        /// opened once.
        pub is_assets_read: bool,
        /// The file pressed last.
        pub pressed: Option<String>,
    }

    impl TreePage {
        /// Hands the Tree its rows: every file, each folder's own right
        /// after it. The rows that are open stay open: the Tree keeps
        /// them by key.
        fn show_files(&self, host: &mut Host<AppState>) {
            let mut items: Vec<Item> = Vec::new();
            for (path, is_folder) in FILES {
                items.push(row(path, *is_folder));
                if *path == "assets" && self.is_assets_read {
                    items.extend(ASSETS.iter().map(|file| row(file, false)));
                }
            }
            host.ui.set_items(NAMES.rows, &items).expect("a path, a title, a level and a leaf mark a row");
        }
    }

    impl Page<AppState> for TreePage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            self.show_files(host);
            // The tree starts with `src` open.
            host.ui.set_opened(NAMES.files, &ItemKey::from("src"), true);
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                // A folder opened that the page has not read: its files
                // go among the rows, after it. The folder is open
                // already, so they show at once.
                Handler::FolderOpened(ItemKey::Str(path), true) if path == "assets" && !self.is_assets_read => {
                    self.is_assets_read = true;
                    self.show_files(host);
                }
                // Any other folder, and a folder closed: the Tree has
                // shown or folded away its rows already.
                Handler::FolderOpened(..) => {}
                // A tap or Enter on any row, with the row's key.
                Handler::FilePressed(ItemKey::Str(path)) => {
                    host.ui.set_text(NAMES.picked, &path);
                    self.pressed = Some(path);
                }
                Handler::FilePressed(_) => {}
                // Picked in a row's menu, with the key of the row that was
                // clicked, whichever is picked.
                Handler::CopyPath(ItemKey::Str(path)) => host.platform.copy_text(&path),
                Handler::CopyPath(_) => {}
                Handler::CloseFolders(_) => host.ui.set_opened_keys(NAMES.files, &[]),
            }
        }
    }
}

/// Recipe "How does the user make a pane wider, and find it so next time?"
/// (`ui/panes_page.gogo`).
pub mod panes {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::tabs::NotePage;
    use crate::ui::panes_page::{Handler, NAMES, PAGE};

    /// A list of names, a bar, and a note.
    pub struct PanesPage;

    impl Page<AppState> for PanesPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            // Before the first frame: the page opens as it was left.
            host.ui.restore_layout(&host.app.panes_layout);
            host.nav.set_child_page(NAMES.note, NotePage::new("Trip".to_string()));
        }

        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.panes_layout = host.ui.save_layout();
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::ResetLayout => host.ui.reset_layout(),
            }
        }
    }
}

/// Recipe "How does the user arrange the panes of a page?"
/// (`ui/desk_page.gogo`).
pub mod desk {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::tabs::NotePage;
    use crate::ui::desk_page::{DeskPane, Handler, NAMES, PAGE};

    /// A list of notes, the open ones, and a summary.
    #[derive(Default)]
    pub struct DeskPage {
        /// The titles of the open notes.
        pub open: Vec<String>,
    }

    impl DeskPage {
        /// Hands the Dock a pane a note, and each new pane its page.
        fn show_notes(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("a title a note");
            host.ui.set_text(NAMES.count, &format!("{} open", self.open.len()));
            for title in self.open.clone() {
                let key: ItemKey = ItemKey::from(title.as_str());
                let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) else { continue };
                // Made at the first call for this key; the page is there as
                // it was left when its pane moves or its tab is picked.
                host.nav.show_child_page(NAMES.notes.at(pane).paper, key, move || NotePage::new(title));
            }
        }

        /// Opens `title`, or picks its pane when it is open.
        fn open_note(&mut self, host: &mut Host<AppState>, title: &str) {
            if !self.open.iter().any(|open| open == title) {
                self.open.push(title.to_string());
                self.show_notes(host);
            }
            host.ui.pick_tab(NAMES.desk, &DeskPane::Note(title.into()));
        }
    }

    impl Page<AppState> for DeskPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn loaded(&mut self, host: &mut Host<AppState>) {
            // Before the first frame: the page opens as it was left.
            host.ui.restore_layout(&host.app.desk_layout);
            self.open = host.app.desk_notes.clone();
            self.show_notes(host);
        }

        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.desk_layout = host.ui.save_layout();
            host.app.desk_notes = self.open.clone();
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::OpenTrip => self.open_note(host, "Trip"),
                Handler::OpenIdeas => self.open_note(host, "Ideas"),
                Handler::OpenAll => {
                    for title in ["Ideas", "Trip"] {
                        self.open_note(host, title);
                    }
                }
                // A tab's own button, Ctrl+W. No pane closes by itself: the
                // page takes the note out of its list.
                Handler::PaneClosed(DeskPane::Note(key)) => {
                    if let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) {
                        host.nav.close_child_page(NAMES.notes.at(pane).paper, key.clone());
                    }
                    self.open.retain(|title| ItemKey::from(title.as_str()) != key);
                    self.show_notes(host);
                }
                // Written in the file, so it is hidden: it keeps its place.
                Handler::PaneClosed(DeskPane::Summary) => host.ui.set_visible(NAMES.summary, false),
                Handler::PaneClosed(DeskPane::List) => {}
                Handler::ToggleSummary => {
                    let is_hidden: bool = host.ui.is_pane_hidden(NAMES.summary);
                    host.ui.set_visible(NAMES.summary, is_hidden);
                }
                Handler::ResetLayout => host.ui.reset_layout(),
            }
        }
    }
}

/// The code of a widget whose whole body is a Dock (`ui/workbench.gogo`):
/// a list of notes, and the open ones as panes. The page `benches` places
/// two.
pub mod workbench {
    use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};
    use turbodot::prelude::*;

    use crate::ui::{WorkbenchHandler, WorkbenchNames, WorkbenchPane, WorkbenchSignal};

    /// One placed Workbench, with its open notes.
    pub struct Workbench {
        names: WorkbenchNames,
        open: Vec<String>,
    }

    impl Workbench {
        /// Hands the Dock a pane a note.
        fn show(&self, page: &mut Page, rt: &mut Runtime) {
            let items: Vec<Item> = self.open.iter().map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            rt.set_items(page, self.names.notes, &items).expect("a title a note");
        }

        /// Opens `title`, or picks its pane when it is open.
        fn open_note(&mut self, cx: &mut WidgetCx<'_, WorkbenchSignal>, title: &str) {
            if !self.open.iter().any(|open| open == title) {
                self.open.push(title.to_string());
                self.show(cx.page, cx.rt);
                cx.emit(WorkbenchSignal::CountChanged(self.open.len()));
            }
            cx.rt.pick_tab(cx.page, self.names.panes, &WorkbenchPane::Note(title.into()));
        }
    }

    impl Widget for Workbench {
        fn new(names: &WorkbenchNames) -> Workbench {
            Workbench { names: *names, open: Vec::new() }
        }

        fn handle(&mut self, cx: &mut WidgetCx<'_, WorkbenchSignal>, event: WidgetEvent<WorkbenchHandler>) {
            match event.handler {
                WorkbenchHandler::OpenTrip => self.open_note(cx, "Trip"),
                WorkbenchHandler::OpenIdeas => self.open_note(cx, "Ideas"),
                WorkbenchHandler::PaneClosed(WorkbenchPane::Note(key)) => {
                    self.open.retain(|title| ItemKey::from(title.as_str()) != key);
                    self.show(cx.page, cx.rt);
                    cx.emit(WorkbenchSignal::CountChanged(self.open.len()));
                }
                WorkbenchHandler::PaneClosed(WorkbenchPane::List) => {}
            }
        }
    }
}

/// Two workbenches behind the tabs of a widget with no code
/// (`ui/benches_page.gogo`).
pub mod benches {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::SectionsTab;
    use crate::ui::benches_page::{Handler, NAMES, PAGE, Widgets};

    /// How many notes are open at work and at home.
    #[derive(Default)]
    pub struct BenchesPage {
        widgets: Widgets,
        pub counts: (usize, usize),
    }

    impl BenchesPage {
        fn show_counts(&self, host: &mut Host<AppState>) {
            host.ui.set_text(NAMES.counts, &format!("Work: {}, home: {}", self.counts.0, self.counts.1));
        }
    }

    impl Page<AppState> for BenchesPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                // The signal of `Sections` carries the tab, for it comes
                // from its `Tabs`.
                Handler::SectionPicked(tab) => {
                    host.ui.set_visible(NAMES.work.root, tab == SectionsTab::Work);
                    host.ui.set_visible(NAMES.home.root, tab == SectionsTab::Home);
                }
                Handler::WorkCounted(count) => {
                    self.counts.0 = count;
                    self.show_counts(host);
                }
                Handler::HomeCounted(count) => {
                    self.counts.1 = count;
                    self.show_counts(host);
                }
            }
        }
    }
}

/// A widget with code in a Tree's rows (`ui/tree_counts_page.gogo`):
/// each row holds a `CustomStepperWithInt32` of its own, and the page
/// hears each step with the row's key.
pub mod tree_counts {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::tree_counts_page::{Handler, NAMES, PAGE, Widgets};

    /// The rows: each one's path, and whether it is a folder.
    const FILES: &[(&str, bool)] = &[("docs", true), ("docs/plan.md", false), ("docs/art.md", false), ("readme.md", false)];

    /// A tree of files, a number to step on each row.
    #[derive(Default)]
    pub struct TreeCountsPage {
        /// The page's widgets with code, made by the build: one stepper
        /// a row.
        widgets: Widgets,
        /// Each step the page heard, in order: the row's key, and the
        /// row's new number.
        pub steps_heard: Vec<(String, i32)>,
    }

    impl Page<AppState> for TreeCountsPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }

        fn loaded(&mut self, host: &mut Host<AppState>) {
            let items: Vec<Item> = FILES
                .iter()
                .map(|(path, is_folder)| {
                    Item::Record(vec![
                        ("path".to_string(), ItemValue::Str(path.to_string())),
                        ("title".to_string(), ItemValue::Str(path.rsplit('/').next().unwrap_or(path).to_string())),
                        ("level".to_string(), ItemValue::Int(path.matches('/').count() as i64)),
                        ("is_file".to_string(), ItemValue::Bool(!is_folder)),
                    ])
                })
                .collect();
            host.ui.set_items(NAMES.rows, &items).expect("a path, a title, a level and a leaf mark a row");
        }

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                // A stepper of a row stepped: the row's key first, as
                // every handler of a Tree's row has it, then the number
                // the stepper's signal carries.
                Handler::CopiesChanged(ItemKey::Str(path), copies) => {
                    host.ui.set_text(NAMES.heard, &format!("{path}: {copies}"));
                    self.steps_heard.push((path, copies));
                }
                Handler::CopiesChanged(..) => {}
            }
        }
    }
}

/// One triangle over all of clip space, in one color: what the tour's
/// pages draw with GPU calls of their own.
const TRIANGLE_SHADER: &str = "
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x: f32 = f32(i32(index & 1u) * 4 - 1);
    let y: f32 = f32(i32(index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.5, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.8, 0.4, 0.2, 1.0);
}
";

/// Formats of the pass that draws the pages: its color target's, and
/// its depth buffer's when it has one.
type PassFormats = (turbodot::wgpu::TextureFormat, Option<turbodot::wgpu::TextureFormat>);

/// Recipe "How do I draw 3D, or with a shader of my own, inside a
/// page?" (`ui/shop_page.gogo`).
pub mod shop {
    use turbodot::prelude::*;
    use turbodot::{SurfacePlace, wgpu};

    use crate::ui::shop_page::{Handler, PAGE};
    use crate::{AppState, PassFormats};

    #[derive(Default)]
    pub struct ShopPage {
        /// The model's pipeline, with the formats of the pass it was made
        /// for.
        pipeline: Option<(PassFormats, wgpu::RenderPipeline)>,
    }

    impl Page<AppState> for ShopPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}

        /// Each frame before the pages are drawn: makes the pipeline for
        /// the formats the pass has. A window and a picture of the
        /// program may have two.
        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            let Some(format) = host.ui.target_format() else { return };
            let made_for: PassFormats = (format, host.ui.depth_format());
            if self.pipeline.as_ref().is_some_and(|(have, _)| *have == made_for) {
                return;
            }
            let module: wgpu::ShaderModule = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("model"), source: wgpu::ShaderSource::Wgsl(crate::TRIANGLE_SHADER.into()) });
            let pipeline: wgpu::RenderPipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("model"),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                // The tour's world page says `depth=true`, so every pass of
                // the program has a depth buffer and this pipeline names
                // its format. The model leaves depth alone.
                depth_stencil: host.ui.depth_format().map(|format| wgpu::DepthStencilState {
                    format,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                multiview_mask: None,
                cache: None,
            });
            self.pipeline = Some((made_for, pipeline));
        }

        fn draw_surface_gpu(&self, _app: &AppState, _surface: GpuSurface, pass: &mut wgpu::RenderPass<'_>, place: &SurfacePlace) {
            let Some((made_for, pipeline)) = &self.pipeline else { return };
            if *made_for != (place.target_format, place.depth_format) {
                return;
            }
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Recipes "A 3D world needs a depth buffer" and "How do I turn a camera
/// with the mouse" (`ui/world_page.gogo`).
pub mod world {
    use turbodot::prelude::*;
    use turbodot::{SurfacePlace, wgpu};

    use crate::ui::world_page::{Handler, NAMES, PAGE};
    use crate::{AppState, PassFormats};

    /// How far the camera turns for one count of a captured mouse.
    pub const TURN_RAD_PER_COUNT: f32 = 0.005;
    /// A free drag of this many epx turns as one count of a captured mouse.
    pub const DRAG_EPX_PER_COUNT: Epx = Epx(1.0);

    #[derive(Default)]
    pub struct WorldPage {
        /// The world's pipeline, with the formats of the pass it was made
        /// for.
        pipeline: Option<(PassFormats, wgpu::RenderPipeline)>,
    }

    impl Page<AppState> for WorldPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::Turn => match event.kind {
                    EventKind::Hover(HoverPhase::Over, sample) | EventKind::Pointer(Phase::Move, sample) => {
                        // A captured mouse moves in its own counts, a free
                        // pointer in epx: the other of the two is zero.
                        host.app.yaw_rad += (sample.mouse_counts.0 + sample.step.x / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
                        host.app.pitch_rad += (sample.mouse_counts.1 + sample.step.y / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
                    }
                    _ => {}
                },
                Handler::Look => {
                    host.ui.set_capture_mouse(NAMES.world, true);
                }
            }
        }

        /// Each frame before the pages are drawn: makes the pipeline for
        /// the formats the pass has.
        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            let Some(format) = host.ui.target_format() else { return };
            let made_for: PassFormats = (format, host.ui.depth_format());
            if self.pipeline.as_ref().is_some_and(|(have, _)| *have == made_for) {
                return;
            }
            let module: wgpu::ShaderModule = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("world"), source: wgpu::ShaderSource::Wgsl(crate::TRIANGLE_SHADER.into()) });
            let pipeline: wgpu::RenderPipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("world"),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: host.ui.depth_format().map(|format| wgpu::DepthStencilState {
                    format,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                multiview_mask: None,
                cache: None,
            });
            self.pipeline = Some((made_for, pipeline));
        }

        fn draw_surface_gpu(&self, _app: &AppState, _surface: GpuSurface, pass: &mut wgpu::RenderPass<'_>, place: &SurfacePlace) {
            let Some((made_for, pipeline)) = &self.pipeline else { return };
            if *made_for != (place.target_format, place.depth_format) {
                return;
            }
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Recipe "How do I show another program inside mine?" (`ui/app_page.gogo`).
pub mod app_inside {
    use std::path::PathBuf;
    use std::process::Command;

    use turbodot::inside::{GuestBox, GuestPlace};
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::app_page::{Handler, NAMES, PAGE};

    pub struct AppPage {
        /// The program's file.
        file: PathBuf,
        app: GuestBox,
    }

    impl AppPage {
        pub fn new(file: PathBuf) -> AppPage {
            AppPage { file, app: GuestBox::new(NAMES.app) }
        }
    }

    impl Page<AppState> for AppPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn show(&mut self, host: &mut Host<AppState>) {
            if let Err(why) = self.app.start(Command::new(&self.file), host.waker()) {
                host.ui.set_text(NAMES.news, &why);
            }
        }

        fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::App => self.app.handle(event.kind),
                Handler::OwnWindow => {
                    if let Some(app) = self.app.guest_mut() {
                        app.detach(); // `attach` brings it back
                    }
                }
            }
        }

        fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
            if let Some(GuestPlace::Ended { exit_code }) = self.app.guest().map(|app| app.place()) {
                host.ui.set_text(NAMES.news, &format!("Ended: {exit_code:?}"));
            }
        }

        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            self.app.before_draw(host, gpu);
        }
    }
}

/// Recipe "How do I do something when a flip has landed?": the code of
/// widget `Drawer` (`ui/drawer.gogo`), and a page that places one
/// (`ui/drawer_page.gogo`).
pub mod drawer {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::drawer_page::{Handler, PAGE, Widgets};
    use crate::ui::{DrawerArrangement, DrawerHandler, DrawerNames, DrawerSignal};

    /// One placed Drawer.
    pub struct Drawer {
        names: DrawerNames,
    }

    impl Widget for Drawer {
        fn new(names: &DrawerNames) -> Drawer {
            Drawer { names: *names }
        }

        fn handle(&mut self, cx: &mut WidgetCx<'_, DrawerSignal>, event: WidgetEvent<DrawerHandler>) {
            match event.handler {
                DrawerHandler::FlipTapped => {
                    if cx.rt.arrangement_in(&self.names) == DrawerArrangement::Base {
                        cx.rt.set_visible(cx.page, self.names.note, true);
                    }
                    cx.rt.toggle_in(&self.names, DrawerArrangement::Open);
                }
                DrawerHandler::PoseSettled(DrawerArrangement::Base) => {
                    cx.rt.set_visible(cx.page, self.names.note, false);
                    cx.emit(DrawerSignal::Closed);
                }
                DrawerHandler::PoseSettled(DrawerArrangement::Open) => {}
            }
        }
    }

    #[derive(Default)]
    pub struct DrawerPage {
        /// The page's widgets with code, made by the build.
        widgets: Widgets,
        /// How often the page heard its drawer close.
        pub closes_heard: u32,
    }

    impl Page<AppState> for DrawerPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }

        fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::DrawerClosed => self.closes_heard += 1,
            }
        }
    }
}

/// The reference's "Widgets with code": the code of widget
/// `CustomStepperWithInt32` (`ui/custom_stepper_with_int32.gogo`). Page
/// `counter` places one.
pub mod custom_stepper_with_int32 {
    use std::fmt::Write as _;

    use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};

    /// One placed CustomStepperWithInt32: its number, and the text the
    /// number shows as.
    pub struct CustomStepperWithInt32 {
        names: CustomStepperWithInt32Names,
        value: i32,
        /// The number as text, reused so a step allocates nothing.
        text: String,
    }

    impl CustomStepperWithInt32 {
        /// Writes the number into the widget's label.
        fn show(&mut self, page: &mut Page, rt: &mut Runtime) {
            self.text.clear();
            let _ = write!(self.text, "{}", self.value);
            rt.set_text(page, self.names.value, &self.text);
        }
    }

    use crate::ui::{
        CustomStepperWithInt32Handler, CustomStepperWithInt32Names,
        CustomStepperWithInt32Signal,
    };

    impl Widget for CustomStepperWithInt32 {
        fn new(names: &CustomStepperWithInt32Names) -> CustomStepperWithInt32 {
            CustomStepperWithInt32 { names: *names, value: 0, text: String::with_capacity(12) }
        }

        fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
            self.show(page, rt);
        }

        fn handle(&mut self, cx: &mut WidgetCx<'_, CustomStepperWithInt32Signal>, event: WidgetEvent<CustomStepperWithInt32Handler>) {
            let step: i32 = match event.handler {
                CustomStepperWithInt32Handler::StepDown => -1,
                CustomStepperWithInt32Handler::StepUp => 1,
            };
            self.value += step;
            self.show(cx.page, cx.rt);
            cx.emit(CustomStepperWithInt32Signal::Changed(self.value));
        }
    }
}

/// The reference's "Widgets with code", the page's side: a page that
/// places a `CustomStepperWithInt32` (`ui/counter_page.gogo`) and hears
/// each step with the number.
pub mod counter {
    use turbodot::prelude::*;

    use crate::AppState;
    use crate::ui::counter_page::{Handler, PAGE, Widgets};

    #[derive(Default)]
    pub struct CounterPage {
        /// The page's widgets with code, made by the build.
        widgets: Widgets,
        /// Each number the page heard from its stepper, in order.
        pub counts_heard: Vec<i32>,
    }

    impl Page<AppState> for CounterPage {
        const PAGE: &'static BuiltPage = &PAGE;
        type Handler = Handler;

        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }

        fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
            match event.handler {
                Handler::CountChanged(count) => self.counts_heard.push(count),
            }
        }
    }
}

/// Examples that use names a build writes, for gogo with a host of one's
/// own: the build's `Handler` in a loop over events (`ui/menu.gogo`,
/// `ui/changes_page.gogo`), a theme color by name (`ui/chart_page.gogo`),
/// and one widget instance's arrangement and anim
/// (`ui/switches_page.gogo`, `ui/lamps_page.gogo`).
///
/// Needed here because this crate is the docs' one program with a build
/// step: `docs/examples/host_tour.rs` compiles its pages while it runs,
/// and gets no generated names. No TurboDot in this module: `Hosted`
/// shows a page of the build the way that file's host does.
pub mod built_names {
    use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw, EventKind, EventList, Finish, FixedAdvance, Input, KeptFrame, NodeId, Orientation, Page, Phase, PointEpx, RectEpx, Runtime, ScreenClass, SizeEpx, StaticPage, Touch};

    use crate::ui;

    /// Screen `Hosted` lays its page out for, in epx.
    const SCREEN_EPX: SizeEpx = SizeEpx::new(360.0, 640.0);

    /// One page of the build on screen: the page, its state, and the
    /// last frame.
    pub struct Hosted {
        pub page: Page,
        /// Everything that changes while the page lives.
        pub rt: Runtime,
        /// Turns raw touches into events.
        input: Input,
        /// Where every node sat in the last frame, and how it looked.
        pub kept: KeptFrame,
        draws: Vec<Draw>,
    }

    impl Hosted {
        /// `built`: a page the build wrote, `ui::<file>::PAGE`.
        pub fn new(built: &StaticPage) -> Hosted {
            let page: Page = Page::from_static(built);
            let rt: Runtime = Runtime::new(&page);
            let mut hosted: Hosted = Hosted { page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new() };
            hosted.rt.set_screen(&hosted.page, Orientation::from_view(SCREEN_EPX), ScreenClass::from_view(SCREEN_EPX));
            hosted.frame(0.0);
            hosted
        }

        /// One frame, `dt` seconds after the last.
        pub fn frame(&mut self, dt: f32) {
            self.rt.tick(&mut self.page, dt);
            if self.kept.is_laid_out() {
                self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt);
            }
            // `FixedAdvance` measures text as if every letter had one
            // width: no font is needed.
            self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::at(PointEpx::ZERO, SCREEN_EPX), &FixedAdvance, &mut self.draws, None);
        }

        /// A finger down and up at the middle of `node`, at `t` seconds.
        ///
        /// Returns the events of both touches.
        pub fn tap(&mut self, node: NodeId, t: f64) -> EventList {
            let r: RectEpx = self.kept.rects()[node.index()];
            let at: PointEpx = r.center();
            let mut events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase: Phase::Down, at, t, id: 1, ..Touch::PLAIN });
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase: Phase::Up, at, t: t + 0.05, id: 1, ..Touch::PLAIN }));
            events
        }
    }

    /// Recipe "How do I handle a button press?": the events of the menu
    /// (`ui/menu.gogo`), matched on the `Handler` the build wrote for it.
    ///
    /// Returns how often the events started the game, and how often they
    /// quit it.
    pub fn menu_presses(page: &Page, events: EventList) -> (u32, u32) {
        let (mut starts, mut quits): (u32, u32) = (0, 0);
        let mut start_game = || starts += 1;
        let mut quit = || quits += 1;
        // Generated for menu.gogo, which holds `Button startButton` and
        // `on:activate=QuitPressed`:
        //     pub enum Handler { QuitPressed, StartButton }
        use ui::menu::Handler;

        for ev in events {
            let Some(handler) = page.handler_name(&ev).and_then(Handler::from_name) else { continue };
            match (handler, ev.kind) {
                (Handler::StartButton, EventKind::Activate) => start_game(),
                (Handler::QuitPressed, EventKind::Activate) => quit(),
                _ => {}
            }
        }
        (starts, quits)
    }

    /// Same recipe, a widget's signals: the events of the page with a
    /// Prompt (`ui/changes_page.gogo`), matched on the handlers the line
    /// that places the Prompt names.
    ///
    /// Returns how often the events kept the changes, and how often they
    /// dropped them.
    pub fn prompt_answers(page: &Page, events: EventList) -> (u32, u32) {
        use ui::changes_page::Handler;

        let (mut kept, mut dropped): (u32, u32) = (0, 0);
        let mut keep_changes = || kept += 1;
        let mut drop_changes = || dropped += 1;
        for ev in events {
            let Some(handler) = page.handler_name(&ev).and_then(Handler::from_name) else { continue };
            match (handler, ev.kind) {
                (Handler::KeepChanges, EventKind::Activate) => keep_changes(),
                (Handler::DropChanges, EventKind::Activate) => drop_changes(),
                _ => {}
            }
        }
        (kept, dropped)
    }

    /// Recipe "How do I define theme colors and use them?": the color
    /// the chart's code draws its line in (`ui/chart_page.gogo`), as the
    /// theme that is on says it.
    // `&page` as a host that owns its `Page` writes it: COOKBOOK.md cuts
    // this line.
    #[allow(clippy::needless_borrow)]
    pub fn chart_line_color(page: &Page, rt: &Runtime) -> Color_Straight_Srgb_4xU8_RGBA {
        use ui::chart_page::Theme;

        let accent: Option<Color_Straight_Srgb_4xU8_RGBA> = rt.theme_color(&page, Theme::Accent); // the page's generated `enum Theme`
        accent.expect("chart_page.gogo writes `$accent` as a color")
    }

    /// The reference's "Arrangements inside a widget": code moves each
    /// switch of `ui/switches_page.gogo` by its own name, and reads where
    /// one is.
    ///
    /// Returns true when `adjustSwitch` is in neither arrangement after
    /// the calls.
    pub fn flip_switches(rt: &mut Runtime) -> bool {
        use ui::OptionSwitchArrangement;
        use ui::switches_page::NAMES;

        rt.go_in(&NAMES.restore_switch, OptionSwitchArrangement::Second);
        rt.toggle_in(&NAMES.adjust_switch, OptionSwitchArrangement::First);
        // `Base`: in neither arrangement, the body as its file writes it.
        let is_adjust_as_written: bool = rt.arrangement_in(&NAMES.adjust_switch) == OptionSwitchArrangement::Base;
        is_adjust_as_written
    }

    /// The reference's "Playing", an anim of a widget: code dims the hall
    /// lamp of `ui/lamps_page.gogo`, and stops the desk lamp's copy of
    /// the anim when that one plays.
    // `&page` as a host that owns its `Page` writes it: REFERENCE.md cuts
    // these lines.
    #[allow(clippy::needless_borrow)]
    pub fn dim_hall_lamp(page: &Page, rt: &mut Runtime) {
        use ui::LampAnim;
        use ui::lamps_page::NAMES;

        rt.play_in(&page, &NAMES.hall_lamp, LampAnim::Dim, Finish::Nothing);
        if rt.is_playing_in(&page, &NAMES.desk_lamp, LampAnim::Dim) {
            rt.stop_in(&page, &NAMES.desk_lamp, LampAnim::Dim, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use turbodot::gogo::{Buttons, Color_Straight_Srgb_4xU8_RGBA, EventList, Key, Mods, RectEpx, Touch};
    use turbodot::prelude::*;
    use turbodot::screen::{EdgesEpx, Screen, SizeEpx};
    use turbodot::{FixedDeviceFacts, PlatformAsk, Program, SavedPages};

    use super::*;
    use crate::app_inside::AppPage;
    use crate::built_names::{Hosted, chart_line_color, dim_hall_lamp, flip_switches, menu_presses, prompt_answers};
    use crate::card::CardPage;
    use crate::collage::CollagePage;
    use crate::counter::CounterPage;
    use crate::drawer::DrawerPage;
    use crate::edit::EditPage;
    use crate::fit::FitPage;
    use crate::screen_size::ScreenPage;
    use crate::gallery::GalleryPage;
    use crate::help::HelpPage;
    use crate::shop::ShopPage;
    use crate::benches::BenchesPage;
    use crate::desk::DeskPage;
    use crate::panes::PanesPage;
    use crate::tabs::TabsPage;
    use crate::tree::TreePage;
    use crate::tree_counts::TreeCountsPage;
    use crate::text::{REPLY, SAMPLE, TextPage};
    use crate::toast::ToastPage;
    use crate::welcome::WelcomePage;
    use crate::ui::{LampAnim, LampNames, OptionSwitchArrangement, OptionSwitchNames};
    use crate::world::{TURN_RAD_PER_COUNT, WorldPage};
    use crate::zoom::ZoomPage;

    const HOME: ui::home_page::Names = ui::home_page::NAMES;
    const WELCOME: ui::welcome_page::Names = ui::welcome_page::NAMES;
    const TOAST: ui::toast_page::Names = ui::toast_page::NAMES;
    const EDIT: ui::edit_page::Names = ui::edit_page::NAMES;
    const SETTINGS: ui::settings_page::Names = ui::settings_page::NAMES;
    const COLLAGE: ui::collage_page::Names = ui::collage_page::NAMES;
    const FIT: ui::fit_page::Names = ui::fit_page::NAMES;
    const SCREEN: ui::screen_page::Names = ui::screen_page::NAMES;
    const WORLD: ui::world_page::Names = ui::world_page::NAMES;
    const DRAWER: ui::drawer_page::Names = ui::drawer_page::NAMES;
    const COUNTER: ui::counter_page::Names = ui::counter_page::NAMES;
    const MENU: ui::menu::Names = ui::menu::NAMES;
    const CHANGES: ui::changes_page::Names = ui::changes_page::NAMES;
    const SWITCHES: ui::switches_page::Names = ui::switches_page::NAMES;
    const LAMPS: ui::lamps_page::Names = ui::lamps_page::NAMES;
    const TABS: ui::tabs_page::Names = ui::tabs_page::NAMES;
    const NOTE: ui::note_page::Names = ui::note_page::NAMES;
    const DETAILS: ui::details_page::Names = ui::details_page::NAMES;
    const PANES: ui::panes_page::Names = ui::panes_page::NAMES;
    const DESK: ui::desk_page::Names = ui::desk_page::NAMES;
    const BENCHES: ui::benches_page::Names = ui::benches_page::NAMES;
    const TREE: ui::tree_page::Names = ui::tree_page::NAMES;
    const COUNTS: ui::tree_counts_page::Names = ui::tree_counts_page::NAMES;

    /// Size the tests lay pages out for, in epx.
    const SIZE_EPX: SizeEpx = SizeEpx::new(480.0, 640.0);

    /// One frame, `dt` seconds after the last.
    fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
        program.frame(SIZE_EPX, dt)
    }

    /// Frames until no page is on its way in or out.
    fn let_the_slides_end(program: &mut Program<AppState>) {
        for _ in 0..60 {
            frame(program, 0.016);
            if !program.is_page_arriving_or_leaving() {
                return;
            }
        }
        panic!("a page is still on its way after a second");
    }

    /// The tour's program after its first frame, with no language picked.
    fn started() -> Program<AppState> {
        let mut program: Program<AppState> = program(None).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program
    }

    /// The tour's program on its tabs page, with a tab for each of
    /// three notes.
    fn on_the_tabs_page() -> Program<AppState> {
        let mut program: Program<AppState> = started();
        program.go(TabsPage::new(&["Shopping", "Ideas", "Trip"]));
        let_the_slides_end(&mut program);
        program
    }

    /// A page with another program in it says why that one does not start, and
    /// takes a press on its box all the same.
    #[test]
    fn a_page_says_why_the_program_in_it_does_not_start() {
        const APP: ui::app_page::Names = ui::app_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(AppPage::new("no such program".into()));
        let_the_slides_end(&mut program);
        assert!(program.ui().text_of(APP.news).is_some_and(|news| news.starts_with("no such program: ")));
        let app: PointEpx = program.ui().layout().expect("laid out").rect(APP.app).center();
        assert!(program.mouse_button(Buttons::PRIMARY, true, app, 1.0, Mods::NONE));
        program.tap(APP.own_window, 2.0);
        frame(&mut program, 0.016);
        assert!(program.page::<AppPage>().is_some());
    }

    /// The bar of the panes page is taken over the edge of the note beside
    /// it, which is a page of its own; the note keeps the rest of its
    /// presses. The bar stands where it was left when the page opens again,
    /// and a tap on "Reset layout" puts it back.
    #[test]
    fn the_bar_between_two_panes_stays_where_it_was_left() {
        let names = |program: &Program<AppState>| program.ui().layout().expect("laid out").rect(PANES.names).w;
        let mut program: Program<AppState> = started();
        program.go(PanesPage);
        let_the_slides_end(&mut program);
        assert_eq!(names(&program), Epx(160.0));
        let at = |x: f32| PointEpx { x: Epx(x), y: Epx(300.0) };
        // 163: the note's page starts at 161.
        program.mouse_moved(at(163.0), 1.0, Mods::NONE);
        assert_eq!(program.mouse_cursor(), turbodot::gogo::MouseCursor::ResizeColumn);
        program.mouse_button(Buttons::PRIMARY, true, at(163.0), 1.1, Mods::NONE);
        program.mouse_moved(at(223.0), 1.2, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(names(&program), Epx(220.0));
        // Past the largest the names may be, over the note.
        program.mouse_moved(at(400.0), 1.3, Mods::NONE);
        frame(&mut program, 0.016);
        program.mouse_button(Buttons::PRIMARY, false, at(400.0), 1.4, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(names(&program), Epx(300.0));
        assert_eq!(program.child_page_ui(PANES.note).expect("the note's page").layout().expect("laid out").rect(NodeId::new(0)).x, Epx(301.0));
        program.mouse_moved(at(340.0), 1.5, Mods::NONE);
        assert_eq!(program.mouse_cursor(), turbodot::gogo::MouseCursor::Arrow);
        program.mouse_button(Buttons::PRIMARY, true, at(340.0), 1.6, Mods::NONE);
        program.mouse_moved(at(300.0), 1.7, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at(300.0), 1.8, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(names(&program), Epx(300.0), "a press on the note is the note's");

        assert!(program.back());
        let_the_slides_end(&mut program);
        assert!(!program.app().panes_layout.is_empty());
        program.go(PanesPage);
        frame(&mut program, 0.0);
        assert_eq!(names(&program), Epx(300.0), "in its first frame");
        let_the_slides_end(&mut program);
        program.tap(PANES.reset, 3.0);
        frame(&mut program, 0.016);
        assert_eq!(names(&program), Epx(160.0));
    }

    /// The open notes of the desk page are panes, each with a page of its
    /// own that keeps what was typed while its tab is not picked. The
    /// layout and the notes are there when the page opens again, in its
    /// first frame.
    #[test]
    fn the_desk_opens_as_it_was_left() {
        use crate::ui::desk_page::DeskPane;
        let paper = |program: &Program<AppState>, title: &str| -> NodeId { DESK.notes.at(program.ui().row_for_key(DESK.desk, &ItemKey::from(title)).expect("a pane")).paper };
        let mut program: Program<AppState> = started();
        program.go(DeskPage::default());
        let_the_slides_end(&mut program);
        program.tap(DESK.trip, 1.0);
        frame(&mut program, 0.016);
        program.tap(DESK.ideas, 2.0);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().picked_tab(DESK.desk), Some(DeskPane::Note("Ideas".into())));
        let width = |program: &Program<AppState>, title: &str| -> Epx { program.ui().layout().expect("laid out").rect(paper(program, title)).w };
        // 480 wide: 140 and 120 at the sides, and two bars.
        assert_eq!(width(&program, "Ideas"), Epx(218.0));
        assert_eq!(width(&program, "Trip"), Epx(0.0), "behind its tab");
        let heading = |program: &Program<AppState>, title: &str| -> String { program.child_page_ui(paper(program, title)).expect("the note's page").text_of(NOTE.heading).unwrap_or("").to_string() };
        assert_eq!((heading(&program, "Ideas").as_str(), heading(&program, "Trip").as_str()), ("Ideas", "Trip"));
        // The first bar, 20 to the left.
        let at = |x: f32| PointEpx { x: Epx(x), y: Epx(300.0) };
        program.mouse_button(Buttons::PRIMARY, true, at(140.0), 3.0, Mods::NONE);
        program.mouse_moved(at(120.0), 3.1, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at(120.0), 3.2, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(width(&program, "Ideas"), Epx(238.0));

        assert!(program.back());
        let_the_slides_end(&mut program);
        program.go(DeskPage::default());
        frame(&mut program, 0.0);
        assert_eq!(width(&program, "Ideas"), Epx(238.0), "in its first frame");
        assert_eq!(heading(&program, "Ideas"), "Ideas");
        let_the_slides_end(&mut program);
        program.tap(DESK.reset, 5.0);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().layout().expect("laid out").rect(DESK.list).w, Epx(140.0));
        // A press in a note's own page makes its pane the one in use.
        program.tap(DESK.list, 6.0);
        assert_eq!(program.ui().picked_tab(DESK.desk), Some(DeskPane::List));
        let note: RectEpx = program.ui().layout().expect("laid out").rect(paper(&program, "Trip"));
        program.touch(Phase::Down, note.center(), 7.0);
        program.touch(Phase::Up, note.center(), 7.1);
        assert_eq!(program.ui().picked_tab(DESK.desk), Some(DeskPane::Note("Trip".into())));
        // Ctrl+W on a note asks to close it, and the page does.
        assert!(program.with_page::<DeskPage>(|_, host| assert!(host.ui.pick_tab(DESK.desk, &DeskPane::Note("Ideas".into())))));
        program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
        frame(&mut program, 0.016);
        assert!(program.with_page::<DeskPage>(|page, _| assert_eq!(page.open, ["Trip"])));
        assert_eq!(width(&program, "Trip"), Epx(218.0));
    }

    /// The summary's close button hides its pane, and the notes get its
    /// room; the list's button shows it again where it was. A desk left with
    /// it hidden opens so, in its first frame.
    #[test]
    fn the_summary_hides_and_comes_back() {
        let mut program: Program<AppState> = started();
        program.go(DeskPage::default());
        let_the_slides_end(&mut program);
        program.tap(DESK.trip, 1.0);
        frame(&mut program, 0.016);
        let rect = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
        let paper = |program: &Program<AppState>| -> RectEpx { rect(program, DESK.notes.at(program.ui().row_for_key(DESK.desk, &ItemKey::from("Trip")).expect("a pane")).paper) };
        let summary: RectEpx = rect(&program, DESK.summary);
        assert_eq!((summary.w, paper(&program).w), (Epx(120.0), Epx(218.0)));
        // Its tab is the 120 over it; the button is after the title.
        let mut at = PointEpx { x: summary.x + Epx(12.0), y: summary.y / 2.0 };
        for _ in 0..24 {
            program.touch(Phase::Down, at, 2.0);
            program.touch(Phase::Up, at, 2.1);
            frame(&mut program, 0.016);
            at.x += Epx(4.0);
            if program.ui().is_pane_hidden(DESK.summary) {
                break;
            }
        }
        assert!(program.ui().is_pane_hidden(DESK.summary));
        assert_eq!(paper(&program).w, Epx(339.0), "to the window's edge, with no bar");

        assert!(program.back());
        let_the_slides_end(&mut program);
        program.go(DeskPage::default());
        frame(&mut program, 0.0);
        assert_eq!(paper(&program).w, Epx(339.0), "in its first frame");
        let_the_slides_end(&mut program);
        program.tap(DESK.toggle, 5.0);
        frame(&mut program, 0.016);
        assert_eq!(rect(&program, DESK.summary), summary);
        program.tap(DESK.toggle, 6.0);
        frame(&mut program, 0.016);
        assert!(program.ui().is_pane_hidden(DESK.summary));
    }

    /// Each workbench keeps its own notes and its own layout: its code hears
    /// its panes, the page hears the counts, and the tab that was picked in
    /// the widget that holds the strip.
    #[test]
    fn two_workbenches_keep_their_own_panes() {
        use crate::ui::{SectionsTab, WorkbenchPane};
        let mut program: Program<AppState> = started();
        program.go(BenchesPage::default());
        let_the_slides_end(&mut program);
        let rect = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
        let counts = |program: &mut Program<AppState>| -> (usize, usize) {
            let mut counts: (usize, usize) = (0, 0);
            assert!(program.with_page::<BenchesPage>(|page, _| counts = page.counts));
            counts
        };
        program.tap(BENCHES.work.trip, 1.0);
        frame(&mut program, 0.016);
        program.tap(BENCHES.work.ideas, 2.0);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().picked_tab(BENCHES.work.panes), Some(WorkbenchPane::Note("Ideas".into())));
        assert_eq!((counts(&mut program), program.ui().text_of(BENCHES.counts)), ((2, 0), Some("Work: 2, home: 0")));
        assert_eq!(rect(&program, BENCHES.home.root).w, Epx(0.0));
        // The other tab of the strip.
        program.tap(BENCHES.sections.home, 3.0);
        frame(&mut program, 0.016);
        assert_eq!(program.ui().picked_tab(BENCHES.sections.tabs), Some(SectionsTab::Home));
        assert_eq!((rect(&program, BENCHES.work.root).w, rect(&program, BENCHES.home.root).w), (Epx(0.0), Epx(480.0)));
        assert_eq!(program.ui().picked_tab(BENCHES.home.panes), Some(WorkbenchPane::List), "its own panes");
        program.tap(BENCHES.home.trip, 4.0);
        frame(&mut program, 0.016);
        assert_eq!(counts(&mut program), (2, 1));
        // Ctrl+W asks the code of the one that shows to close its pane.
        program.key(Key::Char('w'), Mods { ctrl: true, ..Mods::NONE });
        frame(&mut program, 0.016);
        assert_eq!(counts(&mut program), (2, 0));
        // Each is saved under its own name.
        assert!(program.with_page::<BenchesPage>(|_, host| host.ui.set_visible(BENCHES.home.list, false)));
        assert!(program.with_page::<BenchesPage>(|_, host| assert_eq!(host.ui.save_layout().parts.keys().collect::<Vec<_>>(), ["home", "work"])));
    }

    /// What the tabs page shows under its strip.
    fn tabs_body(program: &mut Program<AppState>) -> String {
        let mut text: String = String::new();
        assert!(program.with_page::<TabsPage>(|_, host| text = host.ui.text_of(TABS.body).unwrap_or("").to_string()));
        text
    }

    /// The tab picked on the tabs page's strip.
    fn picked_tab(program: &mut Program<AppState>) -> Option<ui::tabs_page::Tab> {
        let mut picked: Option<ui::tabs_page::Tab> = None;
        assert!(program.with_page::<TabsPage>(|_, host| picked = host.ui.picked_tab(TABS.tabs)));
        picked
    }

    /// Press and lift near the left end of the tab at `place` of the
    /// strip's notes, clear of the tab's close button.
    fn tap_note_tab(program: &mut Program<AppState>, place: usize, t: f64) {
        let mut at: PointEpx = PointEpx::ZERO;
        assert!(program.with_page::<TabsPage>(|_, host| {
            let row: NodeId = host.ui.rows(TABS.notes)[place];
            let rect: RectEpx = host.ui.layout().expect("a frame").rect(row);
            at = PointEpx { x: rect.x + Epx(10.0), y: rect.y + rect.h / 2.0 };
        }));
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
        frame(program, 0.016);
    }

    /// A tab dragged to another place tells the page which tab and where to;
    /// the page moves the note in its list, and the strip shows it in the
    /// next frame. "All notes", written in the file, stays the first.
    #[test]
    fn a_dragged_tab_gets_the_place_it_was_dropped_at() {
        let mut program: Program<AppState> = on_the_tabs_page();
        tap_note_tab(&mut program, 2, 1.0);
        let order = |program: &mut Program<AppState>| -> Vec<i64> {
            let mut ids: Vec<i64> = Vec::new();
            assert!(program.with_page::<TabsPage>(|page, _| ids = page.open.iter().map(|(id, _)| *id).collect()));
            ids
        };
        let tab = |program: &Program<AppState>, place: usize| -> RectEpx { program.ui().layout().expect("laid out").rect(program.ui().rows(TABS.notes)[place]) };
        assert_eq!(order(&mut program), [0, 1, 2]);
        for (from, to, want) in [(2, 0, [2, 0, 1]), (0, 1, [0, 2, 1]), (1, 1, [0, 2, 1])] {
            let (from, to): (RectEpx, RectEpx) = (tab(&program, from), tab(&program, to));
            let end = PointEpx { x: if from.x < to.x { to.right() - Epx(2.0) } else { to.x + Epx(2.0) }, y: to.center().y };
            program.touch(Phase::Down, PointEpx { x: from.x + Epx(10.0), y: from.center().y }, 2.0);
            program.touch(Phase::Move, end, 2.1);
            frame(&mut program, 0.016);
            program.touch(Phase::Up, end, 2.2);
            frame(&mut program, 0.016);
            assert_eq!(order(&mut program), want);
            assert!(tab(&program, 0).x < tab(&program, 1).x && tab(&program, 1).x < tab(&program, 2).x);
            assert_eq!(picked_tab(&mut program), Some(ui::tabs_page::Tab::Note(ItemKey::Int(2))), "the pick stays with its note");
        }
        // The written tab does not drag.
        let all: RectEpx = program.ui().layout().expect("laid out").rect(TABS.all);
        program.touch(Phase::Down, all.center(), 3.0);
        program.touch(Phase::Move, tab(&program, 2).center(), 3.1);
        frame(&mut program, 0.016);
        program.touch(Phase::Up, tab(&program, 2).center(), 3.2);
        assert_eq!(order(&mut program), [0, 2, 1]);
    }

    /// The mark of a pane that is dragged is drawn over the pages in the
    /// other panes, and goes with the lift. Leaves a picture at
    /// `target/pictures/desk_drag.png`, for a look by eye.
    ///
    /// Red when a child page is drawn over the mark: the person drags and
    /// sees nothing.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_mark_of_a_dragged_pane_lies_over_the_pages() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
        std::fs::create_dir_all(pictures).expect("a folder for the pictures");
        let mut program: Program<AppState> = started();
        program.go(DeskPage::default());
        let_the_slides_end(&mut program);
        program.tap(DESK.trip, 1.0);
        frame(&mut program, 0.016);
        let seen = |program: &mut Program<AppState>| -> [u8; 4] { gpu.draw_program(program).expect("the page is drawn").at(250, 500) };
        let untinted: [u8; 4] = seen(&mut program);
        let summary: RectEpx = program.ui().layout().expect("laid out").rect(DESK.summary);
        program.touch(Phase::Down, PointEpx { x: summary.x + Epx(12.0), y: summary.y - Epx(8.0) }, 2.0);
        program.touch(Phase::Move, PointEpx { x: Epx(250.0), y: Epx(500.0) }, 2.1);
        frame(&mut program, 0.016);
        gpu.draw_program(&mut program).expect("the page is drawn").save_png(&std::path::Path::new(pictures).join("desk_drag.png")).expect("the picture is saved");
        let tinted: [u8; 4] = seen(&mut program);
        assert!((0..3).any(|channel| tinted[channel].abs_diff(untinted[channel]) > 16), "{untinted:?} {tinted:?}");
        program.touch(Phase::Cancel, PointEpx { x: Epx(250.0), y: Epx(500.0) }, 2.2);
        frame(&mut program, 0.016);
        assert_eq!(seen(&mut program), untinted);
    }

    /// Escape puts a pane that is dragged back and leaves the page open.
    #[test]
    fn escape_ends_the_drag_of_a_pane() {
        let mut program: Program<AppState> = started();
        program.go(DeskPage::default());
        let_the_slides_end(&mut program);
        program.tap(DESK.trip, 1.0);
        frame(&mut program, 0.016);
        let layout = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
        let summary: RectEpx = layout(&program, DESK.summary);
        let tab = PointEpx { x: summary.x + Epx(12.0), y: summary.y - Epx(8.0) };
        let drag = |program: &mut Program<AppState>, t: f64| {
            program.touch(Phase::Down, tab, t);
            program.touch(Phase::Move, PointEpx { x: Epx(250.0), y: Epx(400.0) }, t + 0.1);
            frame(program, 0.016);
        };
        drag(&mut program, 2.0);
        assert!(program.back());
        program.touch(Phase::Up, PointEpx { x: Epx(250.0), y: Epx(400.0) }, 2.2);
        frame(&mut program, 0.016);
        assert!(program.with_page::<DeskPage>(|_, _| ()), "the page is still there");
        assert_eq!(layout(&program, DESK.summary), summary);
        // The same drag with a lift moves it, and the page saves it.
        drag(&mut program, 3.0);
        program.touch(Phase::Up, PointEpx { x: Epx(250.0), y: Epx(400.0) }, 3.2);
        frame(&mut program, 0.016);
        assert!(layout(&program, DESK.summary).x < summary.x);
        assert!(program.back());
        assert!(!program.app().desk_layout.is_empty());
    }

    /// A tap on a tab picks it, and the page's handler gets WHICH tab:
    /// the written one as its own variant, a note's with the note's id.
    ///
    /// Red when a build's `Handler` carries no tab, when the engine makes
    /// no handler for a `Tabs`' change, or when a tap picks no tab.
    #[test]
    fn a_tap_on_a_tab_tells_the_page_which_tab() {
        use ui::tabs_page::Tab;
        let mut program: Program<AppState> = on_the_tabs_page();
        assert_eq!(picked_tab(&mut program), Some(Tab::All), "the first written tab at the start");
        assert_eq!(tabs_body(&mut program), "3 notes are open.");
        tap_note_tab(&mut program, 1, 1.0);
        assert_eq!(picked_tab(&mut program), Some(Tab::Note(ItemKey::Int(1))));
        assert_eq!(tabs_body(&mut program), "Note: Ideas");
        program.tap(TABS.all, 2.0);
        frame(&mut program, 0.016);
        assert_eq!(tabs_body(&mut program), "3 notes are open.");
        // The side tabs have an enum of their own, with no key to hold.
        program.tap(TABS.photos, 3.0);
        let mut side: Option<ui::tabs_page::SideTab> = None;
        assert!(program.with_page::<TabsPage>(|page, _| side = Some(page.side)));
        assert_eq!(side, Some(ui::tabs_page::SideTab::Photos));
    }

    /// Ctrl+Tab picks the next tab and Ctrl+W asks the page to close the
    /// picked one; the page takes the note out, and the tab before it is
    /// picked. The tab's own button asks the same handler.
    ///
    /// Red when the engine hands a `Tabs` no key, when a close request
    /// reaches no handler, or when the pick does not move off a tab
    /// whose item is gone.
    #[test]
    fn the_keys_of_a_tabs_reach_the_pages_handlers() {
        use ui::tabs_page::Tab;
        let mut program: Program<AppState> = on_the_tabs_page();
        program.key(Key::Tab, Mods::CTRL);
        program.key(Key::Tab, Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(tabs_body(&mut program), "Note: Ideas");
        program.key(Key::Char('w'), Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(picked_tab(&mut program), Some(Tab::Note(ItemKey::Int(0))), "the tab before the closed one");
        assert_eq!(tabs_body(&mut program), "Note: Shopping");
        let mut open: Vec<i64> = Vec::new();
        assert!(program.with_page::<TabsPage>(|page, _| open = page.open.iter().map(|(id, _)| *id).collect()));
        assert_eq!(open, vec![0, 2]);
        // Ctrl+W on the written tab: the page keeps it.
        program.key(Key::Tab, Mods { shift: true, ctrl: true, alt: false });
        frame(&mut program, 0.016);
        assert_eq!(picked_tab(&mut program), Some(Tab::All));
        program.key(Key::Char('w'), Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(picked_tab(&mut program), Some(Tab::All));
        // The close button of the last note's tab: a tab that is not
        // picked closes, and the pick stays.
        let mut close: Option<NodeId> = None;
        assert!(program.with_page::<TabsPage>(|_, host| {
            let row: NodeId = host.ui.rows(TABS.notes)[1];
            close = host.ui.page.descendants(row).find(|node| host.ui.page.nodes[node.index()].kind == turbodot::gogo::Kind::Button);
        }));
        program.tap(close.expect("a close button in the tab"), 5.0);
        frame(&mut program, 0.016);
        assert!(program.with_page::<TabsPage>(|page, _| open = page.open.iter().map(|(id, _)| *id).collect()));
        assert_eq!(open, vec![0]);
        assert_eq!(picked_tab(&mut program), Some(Tab::All));
        assert_eq!(tabs_body(&mut program), "1 notes are open.");
    }

    /// The page shown in the tabs page's box, by its heading, and what
    /// its field holds. `None` while the box shows no note's page.
    fn shown_note(program: &Program<AppState>) -> Option<(String, String)> {
        let ui: &PageUi = program.child_page_ui(TABS.content)?;
        program.child_page::<crate::tabs::NotePage>(TABS.content)?;
        Some((ui.text_of(NOTE.heading).unwrap_or("").to_string(), ui.text_of(NOTE.draft).unwrap_or("").to_string()))
    }

    /// Press and lift at the middle of `node` of the page shown in the
    /// tabs page's box.
    fn tap_in_tabs_content(program: &mut Program<AppState>, node: NodeId, t: f64) {
        let at: PointEpx = program.child_page_ui(TABS.content).expect("a page in the box").layout().expect("a frame").rect(node).center();
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
        frame(program, 0.016);
    }

    /// A tab's page is kept while another tab shows: what was typed in
    /// its field and where its paper was scrolled to are there when the
    /// tab is picked again; a closed tab's page is gone.
    ///
    /// Red when a box makes its page again at each pick, or when a
    /// closed tab's page is found again under its key.
    #[test]
    fn a_tabs_page_is_as_it_was_left_when_its_tab_is_picked_again() {
        let mut program: Program<AppState> = on_the_tabs_page();
        assert!(program.child_page::<crate::tabs::OverviewPage>(TABS.content).is_some(), "the first tab's page");
        tap_note_tab(&mut program, 1, 1.0);
        assert_eq!(shown_note(&program), Some(("Ideas".to_string(), String::new())));
        tap_in_tabs_content(&mut program, NOTE.draft, 2.0);
        program.paste("a kite with two lines");
        assert!(program.with_child_page::<crate::tabs::NotePage>(TABS.content, |_, host| host.ui.set_scroll(NOTE.paper, PointEpx { x: Epx(0.0), y: Epx(300.0) })));
        frame(&mut program, 0.016);
        // Another note's tab, then back.
        tap_note_tab(&mut program, 2, 3.0);
        assert_eq!(shown_note(&program), Some(("Trip".to_string(), String::new())));
        tap_note_tab(&mut program, 1, 4.0);
        assert_eq!(shown_note(&program), Some(("Ideas".to_string(), "a kite with two lines".to_string())), "what was typed is there");
        assert_eq!(program.child_page_ui(TABS.content).unwrap().scroll_of(NOTE.paper).y, Epx(300.0), "and the paper is where it was left");
        // The written tab's page is of another type, in the same box.
        program.tap(TABS.all, 5.0);
        frame(&mut program, 0.016);
        assert!(program.child_page::<crate::tabs::OverviewPage>(TABS.content).is_some());
        assert_eq!(shown_note(&program), None);
        // Close the tab of "Ideas" (Ctrl+W on it): its page is freed, and
        // a note opened under the same id later starts empty.
        tap_note_tab(&mut program, 1, 6.0);
        program.key(Key::Char('w'), Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(shown_note(&program), Some(("Shopping".to_string(), String::new())), "the tab before the closed one, with its own page");
        assert!(program.with_page::<TabsPage>(|page, host| {
            page.open.push((1, "Ideas again".to_string()));
            host.ui.pick_tab(TABS.tabs, &ui::tabs_page::Tab::Note(ItemKey::Int(1)));
            page.show_tabs(host);
        }));
        frame(&mut program, 0.016);
        assert_eq!(shown_note(&program), Some(("Ideas again".to_string(), String::new())));
    }

    /// Ctrl+Tab and Ctrl+W reach the strip while a field of the picked
    /// tab's page has the keyboard: the next tab is picked, the tab
    /// closes, and the field gets no letter.
    ///
    /// Red when a key goes to the page with the keyboard alone: the tab
    /// keys worked until the user clicked into a text, then stopped.
    #[test]
    fn the_tab_keys_work_while_a_field_of_a_tabs_page_has_the_keyboard() {
        use ui::tabs_page::Tab;
        let mut program: Program<AppState> = on_the_tabs_page();
        tap_note_tab(&mut program, 0, 1.0);
        tap_in_tabs_content(&mut program, NOTE.draft, 2.0);
        program.paste("milk");
        program.key(Key::Tab, Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(picked_tab(&mut program), Some(Tab::Note(ItemKey::Int(1))), "the next tab, with the caret in the first tab's field");
        // Back to the first note: its field kept the text, and let go
        // of the caret when its page went asleep.
        program.key(Key::Tab, Mods { shift: true, ctrl: true, alt: false });
        frame(&mut program, 0.016);
        assert_eq!(shown_note(&program), Some(("Shopping".to_string(), "milk".to_string())));
        tap_in_tabs_content(&mut program, NOTE.draft, 3.0);
        program.key(Key::Char('w'), Mods::CTRL);
        frame(&mut program, 0.016);
        let mut open: Vec<i64> = Vec::new();
        assert!(program.with_page::<TabsPage>(|page, _| open = page.open.iter().map(|(id, _)| *id).collect()));
        assert_eq!(open, vec![1, 2], "the tab closed, and no `w` was typed");
        assert_eq!(picked_tab(&mut program), Some(Tab::All));
    }

    /// When memory is short the program frees the pages of the tabs
    /// that do not show; a note's page comes back with what was typed
    /// in it, through its `Restorable`.
    ///
    /// Red when a page asleep is kept when memory is short, or comes
    /// back empty.
    #[test]
    fn a_page_asleep_freed_when_memory_is_short_comes_back_as_saved() {
        let mut program: Program<AppState> = on_the_tabs_page();
        tap_note_tab(&mut program, 1, 1.0);
        tap_in_tabs_content(&mut program, NOTE.draft, 2.0);
        program.paste("a kite with two lines");
        tap_note_tab(&mut program, 2, 3.0);
        let live_before: usize = program.live_page_count();
        program.memory_low();
        frame(&mut program, 0.016);
        assert_eq!(program.live_page_count(), live_before - 3, "the overview's page and the page of Ideas are freed, with the help page made ahead (a cached page); the one that shows stays");
        assert_eq!(shown_note(&program), Some(("Trip".to_string(), String::new())));
        tap_note_tab(&mut program, 1, 4.0);
        assert_eq!(shown_note(&program), Some(("Ideas".to_string(), "a kite with two lines".to_string())), "made again from what it saved");
        // The overview's page is not listed (`Program::restorable`): its
        // closure makes it again.
        program.tap(TABS.all, 5.0);
        frame(&mut program, 0.016);
        assert!(program.child_page::<crate::tabs::OverviewPage>(TABS.content).is_some());
    }

    /// The title of the note whose details the box under the strip shows.
    fn shown_details(program: &Program<AppState>) -> Option<String> {
        program.child_page::<crate::tabs::DetailsPage>(TABS.content).map(|details| details.title.clone())
    }

    /// The tour's program on its tabs page, with "Details" of the note
    /// "Ideas" open and in place.
    fn on_the_details_of_ideas() -> Program<AppState> {
        let mut program: Program<AppState> = on_the_tabs_page();
        tap_note_tab(&mut program, 1, 1.0);
        tap_in_tabs_content(&mut program, NOTE.draft, 2.0);
        program.paste("a kite");
        tap_in_tabs_content(&mut program, NOTE.details, 3.0);
        assert!(program.is_page_arriving_or_leaving(), "it slides in");
        let_the_slides_end(&mut program);
        program
    }

    /// A page opened from a tab's page opens inside the box under the strip
    /// (`open_pages_inside=true`): the strip stays in reach, back returns to
    /// the tab's page as it was left, and the tab keeps the opened page while
    /// another tab shows.
    ///
    /// Red when the page covers the strip, back leaves more than that page,
    /// or a tab picked again has lost it.
    #[test]
    fn a_page_opened_in_a_tab_stays_under_the_strip() {
        let mut program: Program<AppState> = on_the_details_of_ideas();
        let depth: usize = program.depth();
        assert!(program.page::<TabsPage>().is_some(), "the page with the strip is on screen still");
        assert_eq!(shown_details(&program), Some("Ideas".to_string()));
        assert_eq!(program.child_page_ui(TABS.content).expect("the details").text_of(DETAILS.words), Some("6 letters"));
        let (strip, page): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(TABS.tabs), program.child_page_ui(TABS.content).expect("the details").layout().expect("laid out").rect(NodeId::new(0)));
        assert!(page.y >= strip.bottom() && page.bottom() == program.size().h, "{page:?} is all the room under the strip {strip:?}");

        // Another tab: its own page. This one again: the details, as left.
        tap_note_tab(&mut program, 2, 4.0);
        assert_eq!(shown_note(&program), Some(("Trip".to_string(), String::new())));
        tap_note_tab(&mut program, 1, 5.0);
        assert_eq!(shown_details(&program), Some("Ideas".to_string()), "the press that picks the tab opens nothing and closes nothing");
        assert!(!program.is_page_arriving_or_leaving(), "it is in place");

        // Its Back button, then the back key after it is opened again.
        tap_in_tabs_content(&mut program, DETAILS.back, 6.0);
        assert_eq!(shown_note(&program), Some(("Ideas".to_string(), "a kite".to_string())), "the note, while the details slide out");
        let_the_slides_end(&mut program);
        tap_in_tabs_content(&mut program, NOTE.details, 7.0);
        let_the_slides_end(&mut program);
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert_eq!((shown_note(&program), program.depth()), (Some(("Ideas".to_string(), "a kite".to_string())), depth));

        // Nothing is open in the box: back is the strip's page's.
        assert!(program.back());
        assert_eq!(program.depth(), depth - 1);
    }

    /// A press on the picked tab goes back to the tab's first page from every
    /// page opened over it; a closed tab's go with it.
    ///
    /// Red when the press does nothing, stops halfway, or a page nobody can
    /// reach stays alive.
    #[test]
    fn a_press_on_the_picked_tab_goes_back_to_its_first_page() {
        let mut program: Program<AppState> = on_the_tabs_page();
        tap_note_tab(&mut program, 1, 1.0);
        let live: usize = program.live_page_count();
        for title in ["one", "two", "three"] {
            // From the page that shows, as a button of it does.
            let opens = |host: &mut Host<AppState>| host.nav.go(crate::tabs::DetailsPage { title: title.to_string(), letters: 0 });
            assert!(program.with_child_page::<crate::tabs::NotePage>(TABS.content, |_, host| opens(host)) || program.with_child_page::<crate::tabs::DetailsPage>(TABS.content, |_, host| opens(host)));
            let_the_slides_end(&mut program);
            assert_eq!(shown_details(&program), Some(title.to_string()));
        }
        assert_eq!(program.live_page_count(), live + 3);
        tap_note_tab(&mut program, 1, 2.0);
        assert!(shown_note(&program).is_some(), "the note, at one press");
        let_the_slides_end(&mut program);
        assert_eq!(program.live_page_count(), live);
        tap_note_tab(&mut program, 1, 3.0);
        assert!(shown_note(&program).is_some() && !program.is_page_arriving_or_leaving(), "nothing is open: the press changes nothing");

        tap_in_tabs_content(&mut program, NOTE.details, 4.0);
        program.key(Key::Char('w'), Mods::CTRL);
        frame(&mut program, 0.016);
        assert_eq!(shown_note(&program), Some(("Shopping".to_string(), String::new())), "closed while the details slid in");
        assert_eq!(program.live_page_count(), live, "the closed tab's two pages are gone, and Shopping's is made");
    }

    /// A question a page asks (`PageKind::Overlay`) covers the window, from a
    /// page in a box that keeps the pages opened there too.
    #[test]
    fn a_question_from_a_page_in_a_box_covers_the_window() {
        struct Question;
        impl Page<AppState> for Question {
            const PAGE: &'static BuiltPage = &ui::overview_page::PAGE;
            const KIND: turbodot::PageKind = turbodot::PageKind::Overlay;
            type Handler = ui::overview_page::Handler;
            fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
        }
        let mut program: Program<AppState> = on_the_details_of_ideas();
        assert!(program.with_child_page::<crate::tabs::DetailsPage>(TABS.content, |_, host| host.nav.go(Question)));
        frame(&mut program, 0.016);
        assert!(program.page::<Question>().is_some(), "over the whole window");
        assert!(program.back());
        assert_eq!(shown_details(&program), Some("Ideas".to_string()));
    }

    /// `continuum`: the button that was pressed stays lit, above its
    /// page, while the other items turn away. Then it flies to the next
    /// page's title, which carries the same `page_shared_as=` label,
    /// and fades as the title grows out of it. Back does the same the
    /// other way.
    ///
    /// Red when the button turns away with the rest, when the page that
    /// leaves at Back is gone before its title has flown, or when a box
    /// stays above its page after the flight.
    #[test]
    fn the_pressed_item_flies_to_the_next_pages_title() {
        use crate::transitions::{TransitionsPage, TurnedPage};
        const PICKS: crate::ui::transitions_page::Names = crate::ui::transitions_page::NAMES;
        const TURNED: crate::ui::turned_page::Names = crate::ui::turned_page::NAMES;
        /// How many draw commands the live page `P` draws above every page.
        fn drawn_above<P: 'static>(program: &mut Program<AppState>) -> usize {
            let mut count: usize = 0;
            program.with_page::<P>(|_, host| count = host.ui.top_draws.len());
            count
        }
        /// Where anims have `node` of the live page `P`: how far to the
        /// right and down, how large, how solid.
        fn pose<P: 'static>(program: &mut Program<AppState>, node: turbodot::gogo::NodeId) -> (f32, f32, f32, f32) {
            let mut pose: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);
            program.with_page::<P>(|_, host| {
                let motion = &host.ui.runtime.motion[node];
                pose = (motion.translate.x.0, motion.translate.y.0, motion.scale[0], motion.opacity);
            });
            pose
        }
        fn let_the_turn_end(program: &mut Program<AppState>) {
            for _ in 0..200 {
                frame(program, 0.016);
                if !program.is_page_arriving_or_leaving() {
                    return;
                }
            }
            panic!("a page is still on its way after three seconds");
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), TransitionsPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let_the_turn_end(&mut program);
        assert_eq!(drawn_above::<TransitionsPage>(&mut program), 0, "at rest nothing is above the page");

        // Forward: the list turns away, the button stays.
        program.tap(PICKS.continuum, 1.0);
        frame(&mut program, 0.2);
        assert!(program.is_drawn::<TransitionsPage>() && !program.is_drawn::<TurnedPage>(), "the list goes first");
        assert!(drawn_above::<TransitionsPage>(&mut program) > 0, "the pressed button is drawn above its page");
        assert_eq!(pose::<TransitionsPage>(&mut program, PICKS.continuum), (0.0, 0.0, 1.0, 1.0), "where it was, lit, not turned");
        // Late in the exit, when the last item of the list turns away:
        // the button is no item of it.
        frame(&mut program, 0.25);
        assert!(program.is_drawn::<TransitionsPage>() && !program.is_drawn::<TurnedPage>(), "the list is still on its way out");
        assert_eq!(pose::<TransitionsPage>(&mut program, PICKS.continuum), (0.0, 0.0, 1.0, 1.0), "still lit");
        let mut turns_above: usize = 0;
        program.with_page::<TransitionsPage>(|_, host| turns_above = host.ui.top_draws.iter().filter(|draw| matches!(draw, turbodot::gogo::Draw::TurnPush { .. })).count());
        assert_eq!(turns_above, 0, "and flat");
        // The exit ends, the next page comes: its title starts at the
        // button, and the button flies to the title.
        for _ in 0..40 {
            frame(&mut program, 0.016);
            if program.is_drawn::<TurnedPage>() {
                break;
            }
        }
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let title: (f32, f32, f32, f32) = pose::<TurnedPage>(&mut program, TURNED.title);
        assert!(title.1 > 0.0 && title.3 < 1.0, "the title comes up from the button's place, still clear: {title:?}");
        let button: (f32, f32, f32, f32) = pose::<TransitionsPage>(&mut program, PICKS.continuum);
        assert!(button.1 < 0.0 && button.3 < 1.0, "the button goes up to the title's place, and fades: {button:?}");
        assert!(drawn_above::<TurnedPage>(&mut program) > 0 && drawn_above::<TransitionsPage>(&mut program) > 0, "both above both pages");
        let_the_turn_end(&mut program);
        assert_eq!(pose::<TurnedPage>(&mut program, TURNED.title), (0.0, 0.0, 1.0, 1.0), "the title is in place, solid");
        assert_eq!(drawn_above::<TurnedPage>(&mut program), 0, "and a box of its page again");

        // Back: the title is held, then flies down into the button.
        assert!(program.back());
        frame(&mut program, 0.2);
        assert!(program.is_drawn::<TurnedPage>() && drawn_above::<TurnedPage>(&mut program) > 0, "the title stays lit while its page turns away");
        for _ in 0..40 {
            frame(&mut program, 0.016);
            if program.is_drawn::<TransitionsPage>() {
                break;
            }
        }
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        assert!(program.is_drawn::<TurnedPage>(), "the page that leaves lives until its title has flown");
        let button: (f32, f32, f32, f32) = pose::<TransitionsPage>(&mut program, PICKS.continuum);
        assert!(button.1 < 0.0 && button.3 < 1.0, "the button comes down from the title's place: {button:?}");
        for _ in 0..200 {
            frame(&mut program, 0.016);
        }
        assert!(program.page::<TurnedPage>().is_none() && !program.is_page_arriving_or_leaving(), "then it is gone");
        assert_eq!(pose::<TransitionsPage>(&mut program, PICKS.continuum), (0.0, 0.0, 1.0, 1.0), "the button is in place, solid");
        assert_eq!(drawn_above::<TransitionsPage>(&mut program), 0);
    }

    /// A pick on the transitions page turns that page's items away, then
    /// the next page's items in, by the block the pick names. Back turns
    /// both back.
    ///
    /// Red when a page's code cannot name the block it comes and goes by,
    /// or the page that opens shows before the other one is gone.
    #[test]
    fn a_picked_transition_turns_both_pages() {
        use crate::transitions::{TransitionsPage, TurnedPage};
        const PICKS: crate::ui::transitions_page::Names = crate::ui::transitions_page::NAMES;
        /// How many boxes of the live page `P` are drawn turned in 3D.
        fn turned_boxes<P: 'static>(program: &mut Program<AppState>) -> usize {
            let mut count: usize = 0;
            program.with_page::<P>(|_, host| count = host.ui.draws.iter().filter(|draw| matches!(draw, turbodot::gogo::Draw::TurnPush { .. })).count());
            count
        }
        /// Frames until no page is on its way: a turn of many items takes
        /// longer than a slide.
        fn let_the_turn_end(program: &mut Program<AppState>) {
            for _ in 0..200 {
                frame(program, 0.016);
                if !program.is_page_arriving_or_leaving() {
                    return;
                }
            }
            panic!("a page is still on its way after three seconds");
        }
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), TransitionsPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let_the_turn_end(&mut program);
        assert_eq!(turned_boxes::<TransitionsPage>(&mut program), 0, "flat at rest");

        program.tap(PICKS.tiles, 1.0);
        frame(&mut program, 0.1);
        assert!(program.is_drawn::<TransitionsPage>() && !program.is_drawn::<TurnedPage>(), "the list goes first: the page that opens waits for it");
        assert!(turned_boxes::<TransitionsPage>(&mut program) > 0, "its items turn away");
        let_the_turn_end(&mut program);
        assert_eq!(program.page::<TurnedPage>().map(|page| page.name), Some("tiles"), "the page is the one the pick names");
        assert_eq!(turned_boxes::<TurnedPage>(&mut program), 0, "in place, flat");

        assert!(program.back());
        frame(&mut program, 0.1);
        assert!(turned_boxes::<TurnedPage>(&mut program) > 0 && !program.is_drawn::<TransitionsPage>(), "the opened page turns away first");
        let_the_turn_end(&mut program);
        assert!(program.page::<TransitionsPage>().is_some());
        assert_eq!(turned_boxes::<TransitionsPage>(&mut program), 0, "the list is back, flat");

        // With page transitions off no box turns: the items of the page
        // that opens fade in as `tiles` writes it, all at once, while
        // those of the list fade out. No page waits for the other.
        program.tap(PICKS.motion, 2.0);
        frame(&mut program, 0.016);
        program.tap(PICKS.tiles, 3.0);
        frame(&mut program, 0.01);
        assert!(program.is_drawn::<TurnedPage>() && program.is_page_arriving_or_leaving(), "the page that opens is drawn at once, on its way in");
        assert_eq!((turned_boxes::<TransitionsPage>(&mut program), turned_boxes::<TurnedPage>(&mut program)), (0, 0), "no box turns");
        frame(&mut program, 0.05);
        assert!(!program.is_page_arriving_or_leaving(), "over after the 0.03 s that `tiles` fades an item in, with no item after another");
        assert!(program.back());
        frame(&mut program, 0.01);
        assert_eq!(turned_boxes::<TurnedPage>(&mut program), 0, "it fades out, flat");
        let_the_turn_end(&mut program);

        // Each of the nine effects is a block both pages know.
        program.tap(PICKS.motion, 4.0);
        frame(&mut program, 0.016);
        for (pick, name) in [(PICKS.zipper, "zipper"), (PICKS.domino, "domino")] {
            program.tap(pick, 5.0);
            frame(&mut program, 0.1);
            assert!(turned_boxes::<TransitionsPage>(&mut program) > 0, "{name}: the list's items turn away");
            let_the_turn_end(&mut program);
            assert_eq!(program.page::<TurnedPage>().map(|page| page.name), Some(name));
            assert!(program.back());
            let_the_turn_end(&mut program);
        }
    }

    /// A page under one opened in its box hears `covered` as it opens, gets no
    /// frame once it is in place, and hears `show` as it leaves. When memory
    /// is short it stays, as a page under another in the window does; a tab
    /// that does not show gives back its opened pages, and comes back on its
    /// own page.
    ///
    /// Red when a page nobody sees keeps the program drawing, or is freed
    /// under the one that goes back to it.
    #[test]
    fn a_page_under_an_opened_one_rests_and_is_kept() {
        let mut program: Program<AppState> = with_a_probe_in_the_tabs_box();
        take_probe_calls();
        assert!(program.with_child_page::<Probe>(TABS.content, |_, host| host.nav.go(crate::tabs::DetailsPage { title: "over".to_string(), letters: 0 })));
        assert_eq!(take_probe_calls(), vec!["covered"]);
        frame(&mut program, 0.016);
        assert_eq!(take_probe_calls(), vec!["frame"], "it shows beside the page that slides in");
        let_the_slides_end(&mut program);
        take_probe_calls();
        let asks_for_frames: bool = frame(&mut program, 0.016);
        assert_eq!((take_probe_calls(), asks_for_frames), (Vec::new(), false), "hidden: no frame, and none asked for");
        program.memory_low();
        assert!(!take_probe_calls().contains(&"left"), "the page to go back to is kept");
        assert!(program.back());
        assert_eq!(take_probe_calls(), vec!["show"]);
        let_the_slides_end(&mut program);
        assert!(program.child_page::<Probe>(TABS.content).is_some());

        let mut program: Program<AppState> = on_the_details_of_ideas();
        tap_note_tab(&mut program, 2, 8.0);
        program.memory_low();
        frame(&mut program, 0.016);
        tap_note_tab(&mut program, 1, 9.0);
        assert_eq!(shown_note(&program), Some(("Ideas".to_string(), "a kite".to_string())), "its own page, from what it saved");
    }

    /// `replace` in a box: the page that shows gives its place to another, and
    /// back goes to the page under both, or, in place of a tab's own page, the
    /// tab keeps the new one.
    #[test]
    fn a_page_in_a_box_gives_its_place_to_another() {
        let mut program: Program<AppState> = on_the_details_of_ideas();
        let other = || crate::tabs::DetailsPage { title: "other".to_string(), letters: 0 };
        assert!(program.with_child_page::<crate::tabs::DetailsPage>(TABS.content, |_, host| host.nav.replace(other())));
        assert_eq!(shown_details(&program), Some("other".to_string()));
        let_the_slides_end(&mut program);
        assert!(program.back());
        assert!(shown_note(&program).is_some());
        let_the_slides_end(&mut program);

        assert!(program.with_child_page::<crate::tabs::NotePage>(TABS.content, |_, host| host.nav.replace(other())));
        let_the_slides_end(&mut program);
        tap_note_tab(&mut program, 2, 8.0);
        tap_note_tab(&mut program, 1, 9.0);
        assert_eq!(shown_details(&program), Some("other".to_string()), "the tab's own page now");
    }

    /// A cached page opened in a box, then in the window, fills each.
    ///
    /// Red when it keeps the box's rectangle, or its place in the box.
    #[test]
    fn a_cached_page_opens_in_a_box_and_in_the_window() {
        let mut program: Program<AppState> = on_the_tabs_page();
        let fills = |ui: &PageUi| ui.layout().expect("laid out").rect(NodeId::new(0));
        for _ in 0..2 {
            assert!(program.with_page::<TabsPage>(|_, host| host.nav.open_inside(TABS.content, HelpPage)));
            frame(&mut program, 0.016);
            assert!(program.child_page::<HelpPage>(TABS.content).is_some());
            let (box_of, help): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(TABS.content), fills(program.child_page_ui(TABS.content).expect("the help page")));
            assert_eq!((help.x, help.y, help.w, help.h), (box_of.x, box_of.y, box_of.w, box_of.h));
            assert!(program.back());
            assert!(program.child_page::<crate::tabs::OverviewPage>(TABS.content).is_some());
            program.go(HelpPage);
            frame(&mut program, 0.016);
            assert_eq!(fills(program.ui()), RectEpx::at(PointEpx::ZERO, program.size()));
            assert!(program.back());
            frame(&mut program, 0.016);
        }
        assert_eq!(program.cached_page_count(), 1, "one help page, made once");
    }

    thread_local! {
        /// The calls a `Probe` page got on this test's thread, in order.
        static PROBE_CALLS: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// The calls a `Probe` got since the last ask.
    fn take_probe_calls() -> Vec<&'static str> {
        PROBE_CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
    }

    /// A page that writes down its calls, and says it needs frames all
    /// the time (as a page with a starfield does).
    struct Probe;

    impl Probe {
        fn note(call: &'static str) {
            PROBE_CALLS.with(|calls| calls.borrow_mut().push(call));
        }
    }

    impl Page<AppState> for Probe {
        const PAGE: &'static BuiltPage = &ui::overview_page::PAGE;
        type Handler = ui::overview_page::Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}

        fn show(&mut self, _host: &mut Host<AppState>) {
            Probe::note("show");
        }

        fn covered(&mut self, _host: &mut Host<AppState>) {
            Probe::note("covered");
        }

        fn left(&mut self, _host: &mut Host<AppState>) {
            Probe::note("left");
        }

        fn paused(&mut self, _host: &mut Host<AppState>) {
            Probe::note("paused");
        }

        fn frame(&mut self, _host: &mut Host<AppState>, _dt_sec: f32) {
            Probe::note("frame");
        }

        fn needs_frames(&self, _app: &AppState) -> bool {
            true
        }
    }

    /// The tour's program on its tabs page with a `Probe` in the box
    /// under the strip, kept under the key "probe", after a few frames.
    fn with_a_probe_in_the_tabs_box() -> Program<AppState> {
        let mut program: Program<AppState> = on_the_tabs_page();
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "probe", || Probe)));
        for _ in 0..3 {
            frame(&mut program, 0.016);
        }
        program
    }

    /// A page its box keeps asleep gets no `frame` and keeps no frames
    /// coming; it hears `covered` as it goes asleep, `show` as it wakes,
    /// what every live page hears in between, and `left` when its tab
    /// closes.
    ///
    /// Red when a hidden tab's page runs each frame: ten hidden tabs
    /// were ten pages laid out a frame, and one with a starfield kept
    /// the program drawing.
    #[test]
    fn a_page_asleep_gets_no_frame_and_asks_for_none() {
        let mut program: Program<AppState> = with_a_probe_in_the_tabs_box();
        let awake: Vec<&'static str> = take_probe_calls();
        assert_eq!(awake.first(), Some(&"show"));
        assert!(awake.contains(&"frame"), "a shown page runs each frame: {awake:?}");
        assert!(frame(&mut program, 0.016), "and it asks for the next frame");
        take_probe_calls();
        // Another page in the box: the probe goes asleep.
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "all", || crate::tabs::OverviewPage)));
        assert_eq!(take_probe_calls(), vec!["covered"]);
        let mut asks_for_frames: bool = false;
        for _ in 0..10 {
            asks_for_frames = frame(&mut program, 0.016);
        }
        assert_eq!(take_probe_calls(), Vec::<&str>::new(), "no call in ten frames");
        assert!(!asks_for_frames, "and the program asks for no frame");
        // It is still a live page.
        program.paused();
        assert_eq!(take_probe_calls(), vec!["paused"]);
        // Picked again: `show`, and its frames are back.
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "probe", || Probe)));
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let woken: Vec<&'static str> = take_probe_calls();
        assert_eq!(woken.first(), Some(&"show"), "the same page wakes: {woken:?}");
        assert!(woken.contains(&"frame"));
        assert!(program.child_page::<Probe>(TABS.content).is_some());
        // Closed while asleep: `left`, with no `show` before it.
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "all", || crate::tabs::OverviewPage)));
        take_probe_calls();
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.close_child_page(TABS.content, "probe")));
        assert_eq!(take_probe_calls(), vec!["left"]);
    }

    /// A child page whose box the file hides gets no `frame` and keeps
    /// no frames coming; it hears `covered` when the box stops being
    /// drawn and `show` when it is drawn again.
    ///
    /// Red when `frame` runs for every child page with no look at its
    /// box: a dialog made ahead in a hidden box kept the program
    /// drawing.
    #[test]
    fn a_child_page_in_a_hidden_box_gets_no_frame() {
        let mut program: Program<AppState> = with_a_probe_in_the_tabs_box();
        take_probe_calls();
        assert!(program.with_page::<TabsPage>(|_, host| host.ui.set_visible(TABS.content, false)));
        // The frame the box hides in: the page is told there.
        frame(&mut program, 0.016);
        let at_hide: Vec<&'static str> = take_probe_calls();
        assert_eq!(at_hide.last(), Some(&"covered"), "{at_hide:?}");
        let mut asks_for_frames: bool = true;
        for _ in 0..10 {
            asks_for_frames = frame(&mut program, 0.016);
        }
        assert_eq!(take_probe_calls(), Vec::<&str>::new(), "no call in ten frames");
        assert!(!asks_for_frames, "and the program asks for no frame");
        assert!(program.child_page::<Probe>(TABS.content).is_some(), "it is still the box's page");
        assert!(program.with_page::<TabsPage>(|_, host| host.ui.set_visible(TABS.content, true)));
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let shown: Vec<&'static str> = take_probe_calls();
        assert_eq!(shown.first(), Some(&"show"), "{shown:?}");
        assert!(shown.contains(&"frame"));
    }

    /// A page with a button to focus, shown as a child page.
    struct ButtonProbe;

    impl Page<AppState> for ButtonProbe {
        const PAGE: &'static BuiltPage = &ui::help_page::PAGE;
        type Handler = ui::help_page::Handler;

        fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
    }

    /// A child page whose box the file hides lets go of the keyboard, a
    /// button's focus too, not only a field's caret: nobody sees it, so
    /// no key reaches it.
    ///
    /// Red when it keeps a button's focus: in Storvald, Ctrl+F after
    /// another tab was picked went to the hidden tab's file, whose find
    /// bar opened.
    #[test]
    fn a_child_page_in_a_hidden_box_lets_go_of_the_keyboard() {
        let mut program: Program<AppState> = on_the_tabs_page();
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "button", || ButtonProbe)));
        for _ in 0..3 {
            frame(&mut program, 0.016);
        }
        let focused = |program: &mut Program<AppState>| -> Option<NodeId> {
            let mut focused: Option<NodeId> = None;
            assert!(program.with_child_page::<ButtonProbe>(TABS.content, |_, host| focused = host.ui.input.focused()));
            focused
        };
        assert!(program.with_child_page::<ButtonProbe>(TABS.content, |_, host| host.focus(ui::help_page::NAMES.close_help)));
        assert_eq!(focused(&mut program), Some(ui::help_page::NAMES.close_help), "the button has the keyboard");
        assert!(program.with_page::<TabsPage>(|_, host| host.ui.set_visible(TABS.content, false)));
        frame(&mut program, 0.016);
        assert_eq!(focused(&mut program), None, "a page nobody sees holds no focus");
    }

    /// A page that gives a page in one of its boxes the keyboard lets go of
    /// it: one node has it, and it is not the caller's.
    ///
    /// Red when the caller keeps it: in Storvald, a press in a file's text
    /// left the field for a name in the side pane open, with two carets.
    #[test]
    fn a_page_that_hands_the_keyboard_on_lets_go_of_it() {
        let mut program: Program<AppState> = on_the_tabs_page();
        assert!(program.with_page::<TabsPage>(|_, host| host.nav.show_child_page(TABS.content, "button", || ButtonProbe)));
        for _ in 0..3 {
            frame(&mut program, 0.016);
        }
        assert!(program.with_page::<TabsPage>(|_, host| {
            host.focus(TABS.all);
            // A call that takes nothing leaves it where it is.
            assert!(host.with_child_page(TABS.content, |_: &mut ButtonProbe, _| ()));
            assert_eq!(host.ui.input.focused(), Some(TABS.all));
            assert!(host.with_child_page(TABS.content, |_: &mut ButtonProbe, host| {
                host.focus(ui::help_page::NAMES.close_help);
                assert_eq!(host.ui.input.focused(), Some(ui::help_page::NAMES.close_help));
            }));
            assert_eq!(host.ui.input.focused(), None);
            // It can take it back.
            host.focus(TABS.all);
            assert_eq!(host.ui.input.focused(), Some(TABS.all));
            assert!(host.with_child_page(TABS.content, |_: &mut ButtonProbe, host| assert_eq!(host.ui.input.focused(), None)));
            assert_eq!(host.ui.input.focused(), Some(TABS.all), "it took it before the call, not in it");
        }));
    }

    /// The mouse wheel over a strip with more tabs than fit pans the
    /// strip sideways; over the body beside it, nothing of the strip
    /// moves.
    ///
    /// Red when the wheel pans every box up and down only: the last tabs
    /// of a strip were reached by dragging the strip alone.
    #[test]
    fn the_wheel_pans_a_strip_of_tabs_sideways() {
        let mut program: Program<AppState> = started();
        let titles: Vec<String> = (0..40).map(|n| format!("Note number {n}")).collect();
        program.go(TabsPage::new(&titles.iter().map(String::as_str).collect::<Vec<&str>>()));
        let_the_slides_end(&mut program);
        let strip_offset = |program: &mut Program<AppState>| -> PointEpx {
            let mut offset: PointEpx = PointEpx::ZERO;
            assert!(program.with_page::<TabsPage>(|_, host| offset = host.ui.scroll_of(TABS.tabs.node())));
            offset
        };
        let mut strip: RectEpx = RectEpx::default();
        assert!(program.with_page::<TabsPage>(|_, host| strip = host.ui.layout().expect("a frame").rect(TABS.tabs.node())));
        let over_strip: PointEpx = PointEpx { x: strip.x + Epx(200.0), y: strip.y + strip.h / 2.0 };
        assert_eq!(strip_offset(&mut program), PointEpx::ZERO);
        assert!(program.wheel(over_strip, -2.0, Mods::NONE), "the strip takes the turn");
        frame(&mut program, 0.016);
        let panned: PointEpx = strip_offset(&mut program);
        assert!(panned.x > Epx(0.0) && panned.y == Epx(0.0), "sideways, toward the last tabs: {panned:?}");
        // Back past the start: the strip stops at its first tab.
        program.wheel(over_strip, 50.0, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(strip_offset(&mut program), PointEpx::ZERO);
        // A turn over the body: no tab moves.
        program.wheel(PointEpx { x: strip.x + Epx(300.0), y: strip.y + strip.h + Epx(200.0) }, -2.0, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(strip_offset(&mut program), PointEpx::ZERO);
    }

    /// The help page is made by the home page's `loaded`, ahead of its
    /// first open; that open, and the one after a back, show that same
    /// page.
    #[test]
    fn the_help_page_is_made_ahead_and_opens_as_that_page() {
        let mut program: Program<AppState> = started();
        assert_eq!(program.cached_page_count(), 1, "made ahead, and nobody sees it");
        assert!(!program.is_drawn::<HelpPage>());
        for open in 0..2 {
            program.go(HelpPage);
            let_the_slides_end(&mut program);
            assert!(program.is_drawn::<HelpPage>(), "open {open}");
            assert!(program.back());
            let_the_slides_end(&mut program);
            assert_eq!(program.cached_page_count(), 1, "kept after open {open}: no second page is made");
        }
    }

    /// The help page's text is a sentence with marks (`text=rich"""…"""`):
    /// its letters show, the marks read and not shown.
    ///
    /// Red when the program's frame road builds no sentence, or a page
    /// a build emits loses its sentences.
    #[test]
    fn the_help_page_shows_its_sentence() {
        let mut program: Program<AppState> = started();
        program.go(HelpPage);
        let_the_slides_end(&mut program);
        let mut text: String = String::new();
        assert!(program.with_page::<HelpPage>(|_, host| text = host.ui.text_of(ui::help_page::NAMES.help_body).unwrap_or("").to_string()));
        assert_eq!(text, "Add a note with the first button. Pick a language in the settings. Read the guide on the web.");
    }

    /// A tap on a link in the help page's sentence: "settings" opens the
    /// settings page by its handler, "guide" asks the device to open its
    /// address, with no handler in code.
    ///
    /// Red when a `Run` takes no press in a program, or a `url=` press
    /// reaches no device.
    #[test]
    fn a_link_in_the_help_pages_sentence_opens_a_page_or_an_address() {
        const HELP: ui::help_page::Names = ui::help_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(HelpPage);
        let_the_slides_end(&mut program);
        program.tap(HELP.guide, 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::OpenUrl { url: "https://example.com/guide".to_string() }));
        assert!(program.is_drawn::<HelpPage>(), "the address opens outside the program");
        program.tap(HELP.settings, 3.0);
        let_the_slides_end(&mut program);
        assert!(program.is_drawn::<crate::settings::SettingsPage>());
    }

    /// A tap on "guide" runs its handler, then opens its address; with no
    /// network the handler keeps the address closed and says so.
    ///
    /// Red when the handler of a `Run` with `url=` is not run, or
    /// `prevent_default` leaves the address to open.
    #[test]
    fn a_link_with_a_handler_opens_its_address_unless_the_handler_keeps_it_closed() {
        const HELP: ui::help_page::Names = ui::help_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(HelpPage);
        let_the_slides_end(&mut program);
        program.app_mut().is_offline = true;
        program.tap(HELP.guide, 2.0);
        assert_eq!(program.take_platform_ask(), None, "no network: the address stays closed");
        assert!(program.with_page::<HelpPage>(|_, host| assert_eq!(host.ui.text_of(HELP.help_title), Some("Help: the guide needs a network"))));
        program.app_mut().is_offline = false;
        program.tap(HELP.guide, 3.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::OpenUrl { url: "https://example.com/guide".to_string() }));
    }

    /// Code writes a rich text in the format of the help page's `style
    /// Link`: the format the page's sentence gives its link.
    ///
    /// Red when a build emits no `TextStyle`, or the format loses a word.
    #[test]
    fn code_writes_a_rich_text_in_the_format_of_a_style() {
        let mut program: Program<AppState> = started();
        program.go(HelpPage);
        let_the_slides_end(&mut program);
        let mut words: Vec<(String, TextFormat)> = Vec::new();
        assert!(program.with_page::<HelpPage>(|_, host| {
            let link: TextFormat = TextFormat::of_style(ui::help_page::TextStyle::Link);
            let mut text: RichText = RichText::new();
            text.push("Read the ");
            text.push_with("guide", &link);
            host.ui.set_rich(ui::help_page::NAMES.help_title, text.as_rich_str());
            let shown: RichStr<'_> = host.ui.rich_of(ui::help_page::NAMES.help_title).expect("a rich text");
            words = shown.spans().map(|(bytes, format)| (shown.text()[bytes].to_string(), shown.format(format).clone())).collect();
        }));
        // The page holds the style's words beside the style it follows.
        let link: TextFormat = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x8AB4F8)), is_underlined: true, ..TextFormat::of_style(ui::help_page::TextStyle::Link) };
        assert_eq!(words, vec![("Read the ".to_string(), TextFormat::PLAIN), ("guide".to_string(), link)]);
    }

    const TEXT: ui::text_page::Names = ui::text_page::NAMES;

    /// The text page open, its first frames drawn.
    fn on_the_text_page() -> Program<AppState> {
        let mut program: Program<AppState> = started();
        program.go(TextPage::default());
        let_the_slides_end(&mut program);
        program
    }

    /// Ctrl+A on the text page's Document: its whole text selected.
    fn select_the_whole_text(program: &mut Program<AppState>) {
        program.tap(TEXT.sample, 2.0);
        program.key(Key::Char('a'), Mods::CTRL);
        frame(program, 0.016);
    }

    /// The text page shows its sample at its first frame: the Document
    /// holds the Markdown as written, and the reader's copy is its words,
    /// with no marks.
    ///
    /// Red when the page's `loaded` writes no text, or the Document shows
    /// its marks.
    #[test]
    fn the_text_page_shows_its_sample() {
        let mut program: Program<AppState> = on_the_text_page();
        select_the_whole_text(&mut program);
        assert!(program.with_page::<TextPage>(|_, host| {
            assert_eq!(host.ui.source_of(TEXT.sample), Some(SAMPLE));
            let words: String = host.ui.selected_words(TEXT.sample).expect("Ctrl+A selects the whole text");
            assert!(words.starts_with("Text in Markdown\n\nA bold word, an italic one, a line through, and code in a line."), "{words}");
            assert!(!words.contains("**") && !words.contains("~~"), "a copy has no marks: {words}");
        }));
    }

    /// A tap on the text page's drop-down opens its list over the page, and a
    /// tap on a row writes the sample's letters in that size.
    ///
    /// Red when the list does not open, its row is not under the finger, or
    /// the pick reaches the page as another size.
    #[test]
    fn a_row_of_the_text_pages_drop_down_sizes_the_letters() {
        let mut program: Program<AppState> = on_the_text_page();
        program.tap(TEXT.text_size, 2.0);
        frame(&mut program, 0.016);
        assert!(program.with_page::<TextPage>(|_, host| assert!(host.ui.runtime.is_menu_open())));
        program.tap(TEXT.large, 3.0);
        frame(&mut program, 0.016);
        assert!(program.with_page::<TextPage>(|_, host| {
            assert!(!host.ui.runtime.is_menu_open());
            assert_eq!(host.ui.runtime.resolved().font_size(&host.ui.page, TEXT.sample), Some(Epx(20.0)));
        }));
    }

    /// A reply arrives on the text page a word at a time, then stops
    /// asking for frames.
    ///
    /// Red when `append_markdown` loses a piece, or the page asks for
    /// frames after the reply is whole.
    #[test]
    fn a_reply_arrives_on_the_text_page_a_word_at_a_time() {
        let mut program: Program<AppState> = on_the_text_page();
        program.tap(TEXT.stream_reply, 2.0);
        let mut frames: u32 = 0;
        let mut shown: String = String::new();
        while frames < 1000 {
            frame(&mut program, 0.016);
            frames += 1;
            assert!(program.with_page::<TextPage>(|_, host| shown = host.ui.source_of(TEXT.sample).unwrap_or("").to_string()));
            assert!(REPLY.starts_with(&shown), "each frame shows the reply's start: {shown:?}");
            if shown == REPLY {
                break;
            }
        }
        assert_eq!(shown, REPLY, "the whole reply arrives");
        assert!(frames > 20, "a piece at a time, not whole: {frames} frames");
        assert!(!frame(&mut program, 0.016), "no more frames asked once the reply is whole");
    }

    /// "Quote the selection" shows the reader's selection on a Label as a
    /// Markdown quote, its marks kept.
    ///
    /// Red when `selected_source` loses the marks, or a Label shows no
    /// Markdown code writes.
    #[test]
    fn the_text_page_quotes_the_selection_with_its_marks() {
        let mut program: Program<AppState> = on_the_text_page();
        select_the_whole_text(&mut program);
        program.tap(TEXT.quote_selection, 3.0);
        frame(&mut program, 0.016);
        let quote: String = SAMPLE.lines().map(|line| format!("> {line}\n")).collect();
        assert!(program.with_page::<TextPage>(|_, host| {
            assert_eq!(host.ui.source_of(TEXT.quoted), Some(quote.as_str()));
            let shown: &str = host.ui.text_of(TEXT.quoted).expect("the quote shows");
            assert!(shown.contains("Text in Markdown") && !shown.contains("**"), "the quote reads as Markdown: {shown}");
        }));
    }

    /// Whether the text page's quote shows italic: Reader's quote is,
    /// Night's (the dark variant's text theme) is not. Writes a quote
    /// first and draws a frame.
    fn quote_is_italic(program: &mut Program<AppState>) -> bool {
        assert!(program.with_page::<TextPage>(|_, host| host.ui.set_markdown(TEXT.quoted, "> quoted words")));
        frame(program, 0.016);
        let mut is_italic: Option<bool> = None;
        assert!(program.with_page::<TextPage>(|_, host| {
            let shown: RichStr<'_> = host.ui.rich_of(TEXT.quoted).expect("a rich text");
            is_italic = shown.spans().find(|(bytes, _)| shown.text()[bytes.clone()].contains("words")).map(|(_, format)| shown.format(format).is_italic);
        }));
        is_italic.expect("the quote's words show")
    }

    /// The dark switch turns the text page dark, and the dark variant's
    /// text theme (`Night`) gives a quote its upright look.
    ///
    /// Red when a page's theme variant picks no text theme of its own.
    #[test]
    fn the_dark_switch_picks_the_dark_text_theme() {
        let mut program: Program<AppState> = on_the_text_page();
        assert!(quote_is_italic(&mut program), "Reader's quote is italic");
        program.tap(TEXT.dark_look, 2.0);
        let_the_slides_end(&mut program);
        frame(&mut program, 0.5);
        assert!(!quote_is_italic(&mut program), "Night's quote is upright");
    }

    /// The dark switch turns the whole program: a text page opened after
    /// it starts dark, its switch on; the program's variant written from
    /// outside turns a page that did not ask; a page that picked its own
    /// keeps it.
    ///
    /// Red when a page's ask reaches no other page, a page made later
    /// starts in the files' defaults, or the program's variant passes
    /// over a page's own.
    #[test]
    fn the_dark_switch_turns_the_whole_program_dark() {
        let mut program: Program<AppState> = on_the_text_page();
        program.tap(TEXT.dark_look, 2.0);
        let_the_slides_end(&mut program);
        assert_eq!(program.theme_variant(), "dark");
        assert!(program.back());
        let_the_slides_end(&mut program);
        program.go(TextPage::default());
        let_the_slides_end(&mut program);
        assert!(!quote_is_italic(&mut program), "a page made later starts dark");
        assert!(program.with_page::<TextPage>(|_, host| assert!(host.ui.is_checked(TEXT.dark_look), "its switch shows the program's variant")));
        program.set_theme_variant("");
        assert!(quote_is_italic(&mut program), "a live page follows the program");
        assert!(program.with_page::<TextPage>(|_, host| host.ui.set_theme_variant("dark")));
        program.set_theme_variant("");
        program.set_theme_variant("dark");
        program.set_theme_variant("");
        assert!(!quote_is_italic(&mut program), "a page's own variant stays");
    }

    /// Code on the text page shows in Roboto Mono, the text theme's
    /// `code font=`, whose letters are all one width.
    ///
    /// Red when the text theme's code font is not read, or the page's
    /// file names another.
    #[test]
    fn code_on_the_text_page_shows_in_a_font_of_one_width() {
        let mut program: Program<AppState> = on_the_text_page();
        assert!(program.with_page::<TextPage>(|_, host| host.ui.set_markdown(TEXT.quoted, "Run `cargo test` now.")));
        frame(&mut program, 0.016);
        let mut font: Option<String> = None;
        assert!(program.with_page::<TextPage>(|_, host| {
            let shown: RichStr<'_> = host.ui.rich_of(TEXT.quoted).expect("a rich text");
            font = shown.spans().find(|(bytes, _)| &shown.text()[bytes.clone()] == "cargo test").and_then(|(_, format)| shown.format(format).font.as_ref().map(|font| font.as_str().to_string()));
        }));
        assert_eq!(font.as_deref(), Some("res://../../assets/Fonts/Roboto Mono Regular.ttf"));
    }

    /// The text page drawn light and dark, its plate in gogo's `surface`
    /// color of each. Leaves pictures at `target/pictures/text_page.png`,
    /// `text_page_dark.png`, `text_page_sizes.png` (its drop-down open) and
    /// `text_page_end.png` (its table and its picture), for a look by eye.
    ///
    /// Red when the dark variant leaves the page's plate light, the page
    /// draws nothing, or a picture the build holds that only a text names
    /// is never uploaded.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_text_page_is_drawn_light_and_dark() {
        const WINDOW_EPX: SizeEpx = SizeEpx::new(960.0, 640.0);
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
        std::fs::create_dir_all(pictures).expect("a folder for the pictures");
        let mut program: Program<AppState> = on_the_text_page();
        for (file, plate) in [("text_page.png", [0xFB, 0xFA, 0xF7, 255]), ("text_page_dark.png", [0x1E, 0x1F, 0x22, 255])] {
            program.frame(WINDOW_EPX, 0.016);
            let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
            picture.save_png(&std::path::Path::new(pictures).join(file)).expect("the picture is saved");
            assert_eq!(picture.at(4, 4), plate, "{file}: the page's plate");
            program.tap(TEXT.dark_look, 2.0);
            let_the_slides_end(&mut program);
            program.frame(WINDOW_EPX, 0.5);
        }
        program.tap(TEXT.text_size, 10.0);
        for _ in 0..2 {
            program.frame(WINDOW_EPX, 0.016);
        }
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        picture.save_png(&std::path::Path::new(pictures).join("text_page_sizes.png")).expect("the picture is saved");
        program.close_menu();
        // The sample's end, light again: its table and its picture.
        assert!(program.with_page::<TextPage>(|_, host| host.ui.set_scroll(TEXT.sample, PointEpx::new(0.0, 100_000.0))));
        for _ in 0..3 {
            program.frame(WINDOW_EPX, 0.016);
        }
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        picture.save_png(&std::path::Path::new(pictures).join("text_page_end.png")).expect("the picture is saved");
        // The picture the build holds shows: its sun's pale yellow is in
        // no other part of the page.
        const SUN: [u8; 4] = [255, 236, 180, 255];
        let is_sun_shown: bool = (0..640).any(|y| (0..960).any(|x| picture.at(x, y) == SUN));
        assert!(is_sun_shown, "the sample's picture is drawn");
    }

    /// A task's box stands on its line of words the same way on each
    /// line, on a screen of 1, 1.25 and 1.5 pixels an epx: its bottom the
    /// same count of pixels under the letters' feet, two at most, and its
    /// top the same count above them.
    ///
    /// Red when the box hangs at the middle of the small letters (three
    /// pixels under the line at 1.25 pixels an epx), or when a renderer
    /// rounds the box apart from its line's letters: it then sits a pixel
    /// lower on one line than on the next.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_tasks_box_stands_on_its_line_the_same_on_each_line() {
        const WINDOW_EPX: SizeEpx = SizeEpx::new(960.0, 640.0);
        const PLATE: [u8; 4] = [0xFB, 0xFA, 0xF7, 255];
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        // The Document scrolled by parts of a pixel too: its blocks then
        // start between pixels.
        for (scale, scroll) in [(1.0_f32, 0.0_f32), (1.25, 0.0), (1.5, 0.0), (1.0, 3.3), (1.25, 3.3), (1.25, 7.7), (1.5, 7.7)] {
            let mut program: Program<AppState> = on_the_text_page();
            program.set_px_per_epx(PxPerEpx(scale));
            program.frame(WINDOW_EPX, 0.016);
            assert!(program.with_page::<TextPage>(|_, host| host.ui.set_scroll(TEXT.sample, PointEpx::new(0.0, scroll))));
            for _ in 0..3 {
                program.frame(WINDOW_EPX, 0.016);
            }
            let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
            let mut boxes: Vec<RectEpx> = Vec::new();
            assert!(program.with_page::<TextPage>(|_, host| {
                for task in 0..2 {
                    let check: NodeId = host.ui.runtime.task_check(TEXT.sample, task).expect("the task's Check shows");
                    boxes.push(host.ui.layout().expect("laid out").rect(check));
                }
            }));
            let is_ink = |x: u32, y: u32| -> bool { picture.at(x, y).iter().zip(&PLATE).any(|(here, plate)| here.abs_diff(*plate) > 96) };
            // The first and the last row with ink in it, between two
            // columns and two rows, all in epx.
            let ink_rows = |left: Epx, right: Epx, top: Epx, bottom: Epx| -> (i64, i64) {
                let (left, right, top, bottom): (u32, u32, u32, u32) = ((left.0 * scale) as u32, (right.0 * scale) as u32, (top.0 * scale) as u32, (bottom.0 * scale) as u32);
                let rows: Vec<u32> = (top..bottom).filter(|&y| (left..right).any(|x| is_ink(x, y))).collect();
                (i64::from(*rows.first().expect("ink")), i64::from(*rows.last().expect("ink")))
            };
            let mut stands: Vec<(i64, i64)> = Vec::new();
            for rect in &boxes {
                let (top, bottom): (Epx, Epx) = (rect.y - Epx(3.0), rect.bottom() + Epx(3.0));
                let (box_top, box_bottom): (i64, i64) = ink_rows(rect.x - Epx(1.0), rect.right() + Epx(1.0), top, bottom);
                // The words after the box: none of their letters goes
                // under the line.
                let (_, feet): (i64, i64) = ink_rows(rect.right() + Epx(4.0), rect.right() + Epx(60.0), top, bottom);
                stands.push((box_bottom - feet, feet - box_top));
            }
            assert_eq!(stands[0], stands[1], "scale {scale}, scrolled {scroll}: each box's bottom under its letters' feet and its top above them, in pixels");
            assert!((0..=2).contains(&stands[0].0), "scale {scale}, scrolled {scroll}: the box's bottom is {} pixels under the letters' feet", stands[0].0);
        }
    }

    /// A tap on a task's Check on the text page ticks the task in the
    /// text the Document shows, and its Check stays checked.
    ///
    /// Red when the page's handler does not hear the tap, or writes the
    /// tick into no text.
    #[test]
    fn a_tapped_task_on_the_text_page_is_ticked_in_its_text() {
        let mut program: Program<AppState> = on_the_text_page();
        program.tap_task(TEXT.sample, 1, 2.0);
        frame(&mut program, 0.016);
        assert!(program.with_page::<TextPage>(|_, host| {
            let text: &str = host.ui.source_of(TEXT.sample).expect("the sample");
            assert!(text.contains("- [x] a task done\n- [x] a task to do\n"), "{text}");
            let check: NodeId = host.ui.runtime.task_check(TEXT.sample, 1).expect("the task's Check shows");
            assert!(host.ui.is_checked(check), "the Check shows checked");
        }));
    }

    /// A picked Radio's words turn bold, in the bold of Sora's own file,
    /// and no Radio moves or grows: each keeps the room of its words in
    /// bold while they are regular.
    ///
    /// Red when a Radio is as wide as the words it shows now: the picked
    /// one grows by its wider bold letters and pushes the next one right.
    #[test]
    fn a_picked_choice_turns_bold_and_moves_no_choice() {
        let mut program: Program<AppState> = on_the_text_page();
        let fonts_and_rects = |program: &mut Program<AppState>| {
            let mut seen: Vec<(String, RectEpx)> = Vec::new();
            assert!(program.with_page::<TextPage>(|_, host| {
                for radio in [TEXT.compact, TEXT.cozy, TEXT.roomy] {
                    let font: String = host.ui.runtime.resolved().font(&host.ui.page, radio).map(|font| host.ui.page.str(font).to_string()).unwrap_or_default();
                    seen.push((font, host.ui.layout().expect("laid out").rect(radio)));
                }
            }));
            seen
        };
        const SORA: &str = "res://../../assets/Fonts/Sora Variable.ttf";
        let before: Vec<(String, RectEpx)> = fonts_and_rects(&mut program);
        assert_eq!(before.iter().map(|(font, _)| font.as_str()).collect::<Vec<_>>(), [SORA, "res://../../assets/Fonts/Sora Variable.ttf#bold", SORA], "the file picks the middle one");
        program.tap(TEXT.compact, 2.0);
        frame(&mut program, 0.016);
        let after: Vec<(String, RectEpx)> = fonts_and_rects(&mut program);
        assert_eq!(after.iter().map(|(font, _)| font.as_str()).collect::<Vec<_>>(), ["res://../../assets/Fonts/Sora Variable.ttf#bold", SORA, SORA], "the tapped one is the bold one");
        assert_eq!(after.iter().map(|(_, rect)| *rect).collect::<Vec<_>>(), before.iter().map(|(_, rect)| *rect).collect::<Vec<_>>(), "no Radio moved or grew");
    }

    /// A press on the text's link to the settings opens the settings
    /// page in code, and asks the device to open no address.
    ///
    /// Red when a Document's `on:run_activate=` handler is not run, or
    /// `prevent_default` leaves the address to open.
    #[test]
    fn a_link_in_the_text_opens_a_page_of_the_program() {
        let mut program: Program<AppState> = on_the_text_page();
        program.tap_link(TEXT.sample, LinkId(0), 2.0);
        let_the_slides_end(&mut program);
        assert!(program.is_drawn::<crate::settings::SettingsPage>());
        assert_eq!(program.take_platform_ask(), None, "the handler kept the address closed");
    }

    /// Each link of the text page has a line under its words, and the
    /// mouse shows the system's hand over a link and its arrow off it.
    ///
    /// Red when the page's text theme takes the links' underline away, or
    /// the mouse keeps the arrow over a link's words.
    #[test]
    fn the_text_pages_links_are_underlined_and_show_the_hand() {
        use turbodot::gogo::{Draw, MouseCursor, Tap};
        let mut program: Program<AppState> = on_the_text_page();
        let mut over_a_link: Option<PointEpx> = None;
        assert!(program.with_page::<TextPage>(|_, host| {
            let mut links: usize = 0;
            for draw in &host.ui.draws {
                let Draw::RichText { rich, .. } = draw else { continue };
                for format in host.ui.page.rich(*rich).formats().iter().filter(|format| matches!(format.tap, Some(Tap::Link(_) | Tap::Run(_)))) {
                    links += 1;
                    assert!(format.is_underlined, "a link's words are underlined: {format:?}");
                }
            }
            assert!(links >= 3, "the cookbook's link and the sample's two: {links}");
            let place = host.ui.kept.frame().look().tap_places.iter().find(|place| matches!(place.tap, Some(Tap::Link(_)))).expect("a link's words in the sample");
            let text: RectEpx = host.ui.layout().expect("laid out").rect(place.label);
            over_a_link = Some(PointEpx::new((text.x + place.rect.x + place.rect.w / 2.0).0, (text.y + place.rect.y + place.rect.h / 2.0).0));
        }));
        let over_a_link: PointEpx = over_a_link.expect("the page is there");
        assert_eq!(program.mouse_cursor(), MouseCursor::Arrow, "before the mouse came");
        program.hover(over_a_link);
        assert_eq!(program.mouse_cursor(), MouseCursor::Hand, "over a link's words");
        // The page's edge, where no words are.
        program.hover(PointEpx::new(4.0, 4.0));
        assert_eq!(program.mouse_cursor(), MouseCursor::Arrow, "off the link");
        program.hover(over_a_link);
        program.unhover();
        assert_eq!(program.mouse_cursor(), MouseCursor::Arrow, "the mouse left the window");
    }

    /// A tap on the words of a link code wrote with an address opens it,
    /// with no handler in code.
    ///
    /// Red when TurboDot opens no address for a link code wrote, or a tap
    /// finds no place for its words.
    #[test]
    fn a_link_code_wrote_opens_its_address() {
        const HELP: ui::help_page::Names = ui::help_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(HelpPage);
        let_the_slides_end(&mut program);
        assert!(program.with_page::<HelpPage>(|_, host| {
            let mut text: RichText = RichText::new();
            text.push("Help: read the ");
            text.push_link_to("notes", LinkId(0), "https://example.com/notes", &TextFormat::of_style(ui::help_page::TextStyle::Link));
            host.ui.set_rich(HELP.help_title, text.as_rich_str());
        }));
        frame(&mut program, 0.016);
        program.tap_link(HELP.help_title, LinkId(0), 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::OpenUrl { url: "https://example.com/notes".to_string() }));
    }

    /// A tap on the splash's button, and the frame in which the home page
    /// hears its signal.
    fn press_start(program: &mut Program<AppState>) {
        let start: RectEpx = program.child_page_ui(HOME.welcome).expect("the splash is set").layout().expect("laid out").rect(WELCOME.start);
        let at: PointEpx = start.center();
        assert!(program.touch(Phase::Down, at, 0.5));
        program.touch(Phase::Up, at, 0.55);
        frame(program, 0.016);
    }

    /// The home page's text of a node, whichever page is on top.
    fn home_text(program: &mut Program<AppState>, node: NodeId) -> String {
        let mut text: String = String::new();
        assert!(program.with_page::<HomePage>(|_, host| text = host.ui.text_of(node).unwrap_or("").to_string()));
        text
    }

    #[test]
    fn the_state_saves_at_a_pause_and_asks_for_frames_while_it_has_work() {
        let mut program: Program<AppState> = started();
        let_the_slides_end(&mut program);
        assert!(!frame(&mut program, 0.016), "nothing to save: no frame is asked for");

        // A drawing that changed is saved once it is five seconds old.
        program.app_mut().drawing_lines = 3;
        assert!(frame(&mut program, 1.0), "a save is owed: frames keep coming");
        assert_eq!(program.app().saves, 0);
        assert!(!frame(&mut program, AUTOSAVE_EVERY_SECS as f32), "saved in this frame");
        assert_eq!(program.app().saves, 1);

        // The phone sends the program away: saved at once.
        program.app_mut().drawing_lines = 4;
        program.paused();
        assert_eq!(program.app().saves, 2);

        // Work a page started for the state is asked about at the frame's end.
        program.app_mut().is_exporting = true;
        assert!(frame(&mut program, 0.016));
        program.app_mut().is_exporting = false;
        assert!(!frame(&mut program, 0.016));
    }

    #[test]
    fn each_page_does_its_own_part_at_a_pause() {
        let mut program: Program<AppState> = started();
        program.go(CollagePage::default());
        let_the_slides_end(&mut program);
        let board: RectEpx = program.ui().layout().expect("laid out").rect(COLLAGE.board);
        program.pointer(Touch { phase: Phase::Down, at: PointEpx { x: board.x + Epx(50.0), y: board.y + Epx(50.0) }, t: 1.0, id: 1, ..Touch::PLAIN });
        assert_eq!(program.page::<CollagePage>().expect("on screen").fingers, [1]);
        program.paused();
        assert!(program.page::<CollagePage>().expect("on screen").fingers.is_empty(), "no lift comes after a pause");
    }

    #[test]
    fn the_edit_page_comes_back_with_what_the_user_typed() {
        let mut program: Program<AppState> = started();
        press_start(&mut program);
        program.tap(HOME.add_note, 2.0);
        let_the_slides_end(&mut program);
        assert!(program.with_page::<EditPage>(|_, host| host.ui.set_text(EDIT.note_text, "Buy milk")));
        let saved: SavedPages = program.save_pages();

        // A start after the phone ended the program.
        let mut again: Program<AppState> = super::program(None).expect("the pages can be shown");
        assert_eq!(again.restore_pages(&saved), 1, "the edit page is listed (`restorable`)");
        frame(&mut again, 0.0);
        assert!(again.page::<EditPage>().is_some(), "on screen at the first frame");
        assert_eq!(again.ui().text_of(EDIT.note_text), Some("Buy milk"));

        // A note saved meanwhile: the page would be another note's, and stays away.
        let mut changed: Program<AppState> = super::program(None).expect("the pages can be shown");
        changed.app_mut().notes.push("Other".to_string());
        assert_eq!(changed.restore_pages(&saved), 0);
    }

    #[test]
    fn a_page_gets_the_photo_it_asked_the_gallery_for() {
        let mut program: Program<AppState> = started();
        press_start(&mut program);
        program.tap(HOME.add_note, 1.5);
        let_the_slides_end(&mut program);
        program.tap(EDIT.add_photo, 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SelectImage));
        program.image_picked(Some(PickedImage { path: "pick.jpg".into(), rotation_degrees: 0 }));
        assert_eq!(program.page::<EditPage>().expect("on screen").photo.as_deref(), Some(std::path::Path::new("pick.jpg")));
        assert_eq!(program.ui().text_of(EDIT.photo_path), Some("pick.jpg"));
    }

    #[test]
    fn a_page_gets_the_folder_it_asked_the_device_for() {
        const EXPORT: ui::export_page::Names = ui::export_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(crate::export::ExportPage::default());
        let_the_slides_end(&mut program);
        program.tap(EXPORT.pick_folder, 2.0);
        assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: "Export the notes into".to_string() }));
        program.folder_picked(Some("exports".into()));
        assert_eq!(program.ui().text_of(EXPORT.folder_path), Some("exports"));
        assert_eq!(program.page::<crate::export::ExportPage>().expect("on screen").folder.as_deref(), Some(std::path::Path::new("exports")));
    }

    /// A page that asked to hear of a folder shows a file's new words
    /// when the host says the file changed, and nothing for another file.
    #[test]
    fn a_page_hears_that_a_file_changed() {
        use crate::plan::PlanPage;
        use turbodot::FilesAsk;
        const PLAN: ui::plan_page::Names = ui::plan_page::NAMES;
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_tour_plan_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        std::fs::write(folder.join("plan.md"), "Build a boat").expect("the plan is written");
        let mut program: Program<AppState> = started();
        program.go(PlanPage { folder: folder.clone() });
        let_the_slides_end(&mut program);
        assert_eq!(program.take_files_ask(), Some(FilesAsk::Watch(folder.clone())));
        assert_eq!(program.ui().text_of(PLAN.plan), Some("Build a boat"));

        std::fs::write(folder.join("plan.md"), "Build a ship").expect("the plan is saved");
        program.files_changed(&[folder.join("other.md")]);
        assert_eq!(program.ui().text_of(PLAN.plan), Some("Build a boat"), "another file changed");
        program.files_changed(&[folder.join("plan.md")]);
        assert_eq!(program.ui().text_of(PLAN.plan), Some("Build a ship"));

        // The page is gone: so is its ask.
        program.back();
        let_the_slides_end(&mut program);
        assert_eq!(program.take_files_ask(), Some(FilesAsk::StopWatching(folder.clone())));
        assert!(!program.files_changed(&[folder.join("plan.md")]), "no page hears it");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A thread's answer shows in the next frame.
    #[test]
    fn a_page_shows_what_its_thread_found() {
        const THINKING: ui::thinking_page::Names = ui::thinking_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(crate::thinking::ThinkingPage::default());
        let_the_slides_end(&mut program);
        program.tap(THINKING.think, 1.0);
        let started: std::time::Instant = std::time::Instant::now();
        while program.ui().text_of(THINKING.computers_move) != Some("e4") {
            assert!(started.elapsed().as_secs() < 10, "the answer never shows");
            std::thread::sleep(std::time::Duration::from_millis(1));
            frame(&mut program, 0.016);
        }
    }

    /// Ctrl+F opens the bar with its field ready to type in; the words typed
    /// are found, the keys and the buttons go from one place to the next, and
    /// Esc gives the text the keyboard back.
    #[test]
    fn ctrl_f_finds_words_in_a_text() {
        const FIND: ui::find_page::Names = ui::find_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(crate::find::FindPage::default());
        let_the_slides_end(&mut program);
        let count = |program: &mut Program<AppState>| -> String {
            frame(program, 0.016);
            frame(program, 0.016);
            program.ui().text_of(FIND.find.count).unwrap_or_default().to_string()
        };
        assert_eq!(program.ui().layout().expect("laid out").rect(FIND.find.root).h, Epx::ZERO);
        program.key(Key::Char('f'), Mods::CTRL);
        assert_eq!(count(&mut program), "");
        "the".chars().for_each(|letter| program.key(Key::Char(letter), Mods::NONE));
        let first: String = count(&mut program);
        let all: usize = first.strip_prefix("1 of ").unwrap_or_else(|| panic!("{first:?} {:?}", program.ui().text_of(FIND.find.text))).parse().expect("a count");
        assert!(all > 2, "{first}");
        program.key(Key::Enter, Mods::NONE);
        assert_eq!(count(&mut program), format!("2 of {all}"));
        program.key(Key::F(3), Mods::SHIFT);
        program.tap(FIND.find.back, 1.0);
        assert_eq!(count(&mut program), format!("{all} of {all}"), "round at the first");
        program.tap(FIND.find.next, 2.0);
        assert_eq!(count(&mut program), first);
        assert!(program.with_page::<crate::find::FindPage>(|_, host| assert!(host.ui.selected_words(FIND.notes).is_some_and(|words| words.eq_ignore_ascii_case("the")))));
        program.back();
        assert_eq!(count(&mut program), "");
        assert_eq!(program.ui().layout().expect("laid out").rect(FIND.find.root).h, Epx::ZERO, "Esc closes the bar, not the page");
        program.key(Key::Char('f'), Mods::CTRL);
        assert_eq!(count(&mut program), first, "the selected words are looked for");
        program.tap(FIND.find.close, 3.0);
        assert_eq!(count(&mut program), "");
    }

    /// The page offers a version once it waits, says what changed, and asks for
    /// the swap; a test sees the ask, and nothing is swapped.
    #[test]
    fn a_new_version_is_offered() {
        use turbodot::{NewVersion, UpdatesAsk};
        const UPDATE: ui::update_page::Names = ui::update_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(crate::update::UpdatePage);
        let_the_slides_end(&mut program);
        let shows = |program: &mut Program<AppState>, node: turbodot::gogo::NodeId| -> bool {
            frame(program, 0.016);
            frame(program, 0.016);
            program.ui().layout().expect("laid out").rect(node).h > Epx::ZERO
        };
        assert!(!shows(&mut program, UPDATE.update) && !shows(&mut program, UPDATE.go_back));
        program.set_new_version(Some(NewVersion { version: "0.7.0".to_string(), build: 7, changes: Some("## 0.7.0\n\n- A moon.".to_string()) }));
        program.set_has_version_before(true);
        assert!(shows(&mut program, UPDATE.update) && shows(&mut program, UPDATE.what_changed) && shows(&mut program, UPDATE.go_back));
        program.tap(UPDATE.what_changed, 1.0);
        assert!(shows(&mut program, UPDATE.changes));
        program.tap(UPDATE.update, 2.0);
        assert_eq!((program.take_updates_ask(), program.take_updates_ask()), (Some(UpdatesAsk::Install), None));
        program.set_update_problem("the disk is full".to_string());
        frame(&mut program, 0.016);
        assert_eq!(program.ui().text_of(UPDATE.problem), Some("the disk is full"));
        program.tap(UPDATE.go_back, 3.0);
        assert_eq!(program.take_updates_ask(), Some(UpdatesAsk::GoBack));
    }

    /// The question says whether the file can be got back. The test goes no
    /// further: the bin is that of the PC it runs on.
    #[test]
    fn a_delete_asks_first() {
        const DELETE: ui::delete_page::Names = ui::delete_page::NAMES;
        let mut program: Program<AppState> = started();
        let level: std::path::PathBuf = std::env::temp_dir().join("moon.level");
        program.go(crate::delete::DeletePage::new(level.clone()));
        let_the_slides_end(&mut program);
        program.tap(DELETE.delete, 1.0);
        let words: &str = if turbodot::recycle_bin::keeps(&level) { "Delete it?" } else { "Delete it for good?" };
        frame(&mut program, 0.016);
        assert_eq!(program.ui().text_of(DELETE.words), Some(words));
        assert!(program.ui().layout().expect("laid out").rect(DELETE.yes).h > Epx::ZERO, "with its button");
    }

    /// Each row's bar is as long as its item says, and one item handed
    /// again moves its own bar there.
    #[test]
    fn a_row_shows_its_own_progress() {
        use crate::downloads::DownloadsPage;
        const DOWNLOADS: ui::downloads_page::Names = ui::downloads_page::NAMES;
        /// How much of each row's track is full, in percent.
        fn full(program: &mut Program<AppState>) -> Vec<f32> {
            let mut out: Vec<f32> = Vec::new();
            assert!(program.with_page::<DownloadsPage>(|_, host| {
                for row in host.ui.rows(DOWNLOADS.rows) {
                    let layout = host.ui.layout().expect("a frame");
                    let (track, done): (RectEpx, RectEpx) = (layout.rect(DOWNLOADS.rows.at(row).bar.track), layout.rect(DOWNLOADS.rows.at(row).bar.done));
                    out.push((done.w.0 / track.w.0 * 100.0).round());
                }
            }));
            out
        }
        let mut program: Program<AppState> = started();
        program.go(DownloadsPage::default());
        let_the_slides_end(&mut program);
        assert_eq!(full(&mut program), [0.0, 80.0]);
        program.tap(DOWNLOADS.more, 2.0);
        for _ in 0..40 {
            frame(&mut program, 0.016);
        }
        assert_eq!(full(&mut program), [25.0, 80.0]);
    }

    #[test]
    fn a_switch_plays_the_music_and_stops_it() {
        use crate::music::{MENU_MUSIC, MusicPage};
        const MUSIC: ui::music_page::Names = ui::music_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(MusicPage);
        let_the_slides_end(&mut program);
        program.tap(MUSIC.music, 2.0);
        assert_eq!(program.music(), Some(MENU_MUSIC));
        program.tap(MUSIC.music, 3.0);
        assert_eq!(program.music(), None);
        assert_eq!(program.take_sound_ask(), Some(turbodot::SoundAsk::PlayMusic(MENU_MUSIC)));
        assert_eq!(program.take_sound_ask(), Some(turbodot::SoundAsk::StopMusic));
        assert_eq!(MENU_MUSIC.check_playable(), Ok(()), "a file this build plays");
    }

    /// Recipe "How do I load a level's art behind a loading screen?": the
    /// loading page asks for the forest, whose two pictures are on no GPU
    /// yet: frames keep coming, and the page says none is loaded. The
    /// build names the group, and each of its pictures loads as its
    /// `assets.toml` says.
    #[test]
    fn the_loading_page_asks_for_the_forest() {
        use crate::forest::ForestLoadingPage;
        const LOADING: ui::forest_loading_page::Names = ui::forest_loading_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(ForestLoadingPage::default());
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().text_of(LOADING.progress), Some("0 of 2 pictures"));
        assert!(program.is_loading_pictures(), "frames come while the forest loads");
        assert_eq!(ui::PICTURE_LOADS.groups, ["forest"]);
        let lazy: Vec<&str> = ui::PICTURE_LOADS.pictures.iter().filter(|(_, load)| load.loading == turbodot::gogo::prop::Loading::Lazy).map(|(path, _)| *path).collect();
        assert_eq!(lazy, ["res://assets/levels/forest/sky.png"], "the folder's own `assets.toml`");
    }

    /// Recipe "How do I play an SVG that moves (a spinner)?": the loading
    /// page's spinner plays the motion in its SVG from the moment the page
    /// shows, on the SVG's own clock, and keeps frames coming.
    ///
    /// Red when the build's import drops the SVG's motion, when the page's
    /// runtime is not told how long the picture plays, or when `on:show`
    /// does not start the anim.
    #[test]
    fn the_loading_pages_spinner_plays() {
        use crate::forest::ForestLoadingPage;
        use turbodot::gogo::{PropKey, Value};
        const LOADING: ui::forest_loading_page::Names = ui::forest_loading_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(ForestLoadingPage::default());
        let_the_slides_end(&mut program);
        let seconds = |program: &Program<AppState>| -> f32 {
            match program.ui().runtime.resolved().prop(&program.ui().page, LOADING.spinner, PropKey::PictureTime) {
                Some(Value::VNum(seconds)) => seconds,
                other => panic!("the spinner has no time: {other:?}"),
            }
        };
        let before: f32 = seconds(&program);
        assert!(frame(&mut program, 0.25), "the spinner asks for the next frame");
        assert!((seconds(&program) - before - 0.25).abs() < 1e-3, "a quarter of a second on: {} after {before}", seconds(&program));
    }

    /// Recipes "How do I load a level's art behind a loading screen?" and
    /// "How do I name a picture in Rust?": once a GPU has the forest's
    /// pictures, the loading page opens the forest, whose badge shows the
    /// star its code names.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_forest_opens_once_its_pictures_are_loaded() {
        use crate::forest::{ForestLoadingPage, ForestPage};
        const FOREST: ui::forest_page::Names = ui::forest_page::NAMES;
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = started();
        program.go(ForestLoadingPage::default());
        let deadline: std::time::Instant = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while program.page::<ForestPage>().is_none() {
            assert!(std::time::Instant::now() < deadline, "the forest never opened");
            frame(&mut program, 0.016);
            let _ = gpu.draw_program(&mut program);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let_the_slides_end(&mut program);
        let forest = program.ui();
        let badge: Option<turbodot::gogo::ImageKey> = forest.kept.look().get(&forest.page, FOREST.badge, prop::SOURCE);
        assert_eq!(badge, Some(ui::assets::icons::STAR));
    }

    #[test]
    fn a_page_names_a_note_by_the_devices_date() {
        let mut program: Program<AppState> = started();
        program.set_device(Arc::new(FixedDeviceFacts {
            local_date: LocalDate { year: 2031, month: 1, day: 2 },
            ..FixedDeviceFacts::default()
        }));
        program.go(EditPage::new(0));
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().text_of(EDIT.name), Some("note-2031-01-02"));
    }

    #[test]
    fn a_page_switches_the_language_and_the_home_page_writes_its_count_again() {
        let mut program: Program<AppState> = started();
        program.app_mut().notes.push("Buy milk".to_string());
        press_start(&mut program);
        program.tap(HOME.open_settings, 2.0);
        let_the_slides_end(&mut program);
        assert_eq!(program.shown_language(), None, "the files' own texts");

        program.tap(SETTINGS.german, 3.0);
        assert_eq!((program.language(), program.shown_language()), (Some("de"), Some("de")));
        assert_eq!(home_text(&mut program, HOME.count), "1 Notizen", "written again in `language_changed`");

        program.tap(SETTINGS.phone_language, 4.0);
        assert_eq!((program.language(), program.shown_language()), (None, None), "the fixed device says no language");
        assert_eq!(home_text(&mut program, HOME.count), "1 notes");

        // A pick saved in an earlier run shows from the start.
        let mut picked: Program<AppState> = super::program(Some("de-AT".to_string())).expect("the pages can be shown");
        frame(&mut picked, 0.0);
        assert_eq!(picked.shown_language(), Some("de-AT"));
        assert_eq!(home_text(&mut picked, HOME.count), "0 notes", "the tour's count follows `de` alone");
    }

    #[test]
    fn the_splash_is_a_child_page_until_its_start_is_pressed() {
        let mut program: Program<AppState> = started();
        assert!(program.is_drawn::<WelcomePage>(), "set in the home page's `loaded`");
        press_start(&mut program);
        assert!(!program.is_drawn::<WelcomePage>(), "the home page heard `start_pressed` and took it away");
    }

    #[test]
    fn the_menus_line_says_a_toast_and_closes_the_menu() {
        let mut program: Program<AppState> = started();
        press_start(&mut program);
        program.tap(HOME.more, 2.0);
        frame(&mut program, 0.016);
        assert!(program.ui().is_checked(HOME.more));
        program.tap(HOME.about, 3.0);
        assert!(!program.ui().is_checked(HOME.more), "unchecked: the file hides the menu");
        let mut said: String = String::new();
        assert!(program.with_page::<ToastPage>(|_, host| said = host.ui.text_of(TOAST.message).unwrap_or("").to_string()));
        assert_eq!(said, "Notes, a TurboDot example");
    }

    /// The toast keeps frames coming while its line shows, hides the
    /// line when its time is up, and asks for no frame after.
    #[test]
    fn the_toast_keeps_frames_coming_only_while_its_line_shows() {
        let mut program: Program<AppState> = started();
        press_start(&mut program);
        let_the_slides_end(&mut program);
        for _ in 0..30 {
            frame(&mut program, 0.016);
        }
        assert!(!frame(&mut program, 0.016), "a still page: no frame is asked for");
        assert!(program.with_page::<ToastPage>(|toast, host| toast.say(host, "Saved")));
        let shows = |program: &Program<AppState>| -> bool { let plate: RectEpx = program.layer_ui::<ToastPage>().expect("the toast").layout().expect("laid out").rect(TOAST.plate); plate.w > Epx(0.0) && plate.h > Epx(0.0) };
        assert!(frame(&mut program, 0.5), "the line shows: the toast needs frames");
        assert!(shows(&program));
        assert!(frame(&mut program, 1.0));
        assert!(!frame(&mut program, 0.6) || !shows(&program), "its time is up");
        assert!(!shows(&program), "the line is hidden");
        for _ in 0..30 {
            frame(&mut program, 0.016);
        }
        assert!(!frame(&mut program, 0.016), "and the toast asks for no frame");
    }

    #[test]
    fn a_tap_shows_the_title_in_a_font_added_while_the_program_runs() {
        let mut program: Program<AppState> = started();
        press_start(&mut program);
        // A long title: the bold face is wider by more than a rounding.
        program.ui_mut().set_text(HOME.caption, "Notes of every kind, in one row");
        frame(&mut program, 0.016);
        let width_before: Epx = program.ui().layout().expect("laid out").rect(HOME.caption).w;
        program.tap(HOME.pick_font, 2.0);
        frame(&mut program, 0.016);
        let mut has_face: bool = false;
        assert!(program.with_page::<HomePage>(|_, host| has_face = host.fonts.face_key("picked://daniel").is_some()));
        assert!(has_face, "the page's code added the face");
        let width: Epx = program.ui().layout().expect("laid out").rect(HOME.caption).w;
        assert!(width > width_before + Epx(1.0), "the title is laid out in the bold face in the frame of the tap: {width_before} then {width}");
    }

    #[test]
    fn a_picture_is_sized_from_where_layout_put_its_room() {
        let mut program: Program<AppState> = started();
        program.go(FitPage::default());
        let_the_slides_end(&mut program);
        frame(&mut program, 0.016);
        let room: RectEpx = program.ui().layout().expect("laid out").rect(FIT.room);
        assert_eq!((room.w, room.h), (SIZE_EPX.w - Epx(40.0), SIZE_EPX.h - Epx(40.0)));
        assert_eq!(program.ui().layout().expect("laid out").rect(FIT.picture).w, room.w.min(room.h));
    }

    #[test]
    fn a_page_writes_the_screens_size_when_it_loads_and_at_each_change() {
        let mut program: Program<AppState> = started();
        program.go(ScreenPage::default());
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().text_of(SCREEN.size), Some("480 x 640 px"), "`loaded`");
        // As a loop does when the phone turns: the new screen, then the call.
        let lying: Screen = Screen::of_view(SizeEpx { w: Epx(640.0), h: Epx(480.0) }, PxPerEpx(1.0), EdgesEpx::default());
        program.set_screen(&lying, EdgesEpx::default());
        program.screen_changed();
        assert_eq!(program.ui().text_of(SCREEN.size), Some("640 x 480 px"), "`screen_changed`");
    }

    #[test]
    fn a_drag_and_a_captured_mouse_turn_the_camera() {
        let mut program: Program<AppState> = started();
        program.go(WorldPage::default());
        let_the_slides_end(&mut program);
        let world: RectEpx = program.ui().layout().expect("laid out").rect(WORLD.world);
        let at: PointEpx = PointEpx { x: world.x + Epx(100.0), y: world.y + Epx(100.0) };
        program.pointer(Touch { phase: Phase::Down, at, t: 1.0, id: 1, ..Touch::PLAIN });
        let dragged: PointEpx = PointEpx { x: at.x + Epx(20.0), y: at.y };
        program.pointer(Touch { phase: Phase::Move, at: dragged, t: 1.1, id: 1, ..Touch::PLAIN });
        program.pointer(Touch { phase: Phase::Up, at: dragged, t: 1.2, id: 1, ..Touch::PLAIN });
        assert!((program.app().yaw_rad - 20.0 * TURN_RAD_PER_COUNT).abs() < 1e-6, "a drag of 20 epx: {}", program.app().yaw_rad);

        // The page's code writes `capture_mouse=`: the mouse is the
        // world's from the next frame on, and its counts turn the camera.
        program.tap(WORLD.look, 2.0);
        frame(&mut program, 0.016);
        assert!(program.is_mouse_captured());
        let yaw_before: f32 = program.app().yaw_rad;
        assert!(program.captured_mouse_moved(10.0, 0.0, 2.5, Mods::NONE));
        assert!((program.app().yaw_rad - yaw_before - 10.0 * TURN_RAD_PER_COUNT).abs() < 1e-6);
    }

    #[test]
    fn the_page_hears_its_drawer_close_when_the_strip_has_landed() {
        let mut program: Program<AppState> = started();
        program.go(DrawerPage::default());
        let_the_slides_end(&mut program);
        let strip_height = |program: &Program<AppState>| -> Epx { program.ui().layout().expect("laid out").rect(DRAWER.drawer.strip).h };
        program.tap(DRAWER.drawer.flip, 1.0);
        for _ in 0..20 {
            frame(&mut program, 0.016);
        }
        assert_eq!(strip_height(&program), Epx(80.0), "open");
        assert_eq!(program.page::<DrawerPage>().expect("on screen").closes_heard, 0);
        program.tap(DRAWER.drawer.flip, 2.0);
        for _ in 0..20 {
            frame(&mut program, 0.016);
        }
        assert_eq!(strip_height(&program), Epx(20.0), "closed");
        assert_eq!(program.page::<DrawerPage>().expect("on screen").closes_heard, 1);
    }

    #[test]
    fn the_page_hears_each_step_of_its_stepper_with_the_number() {
        let mut program: Program<AppState> = started();
        program.go(CounterPage::default());
        let_the_slides_end(&mut program);
        assert_eq!(program.ui().text_of(COUNTER.count.value), Some("0"), "the stepper's code wrote its number when the page was made");
        program.tap(COUNTER.count.plus, 1.0);
        program.tap(COUNTER.count.plus, 2.0);
        program.tap(COUNTER.count.minus, 3.0);
        assert_eq!(program.page::<CounterPage>().expect("on screen").counts_heard, [1, 2, 1], "`Handler::CountChanged` with the stepper's number");
        assert_eq!(program.ui().text_of(COUNTER.count.value), Some("1"), "the stepper's code wrote its label");
    }

    #[test]
    fn a_host_of_ones_own_matches_events_on_the_handler_the_build_wrote() {
        let mut host: Hosted = Hosted::new(&ui::menu::PAGE);
        let events: EventList = host.tap(MENU.start_button, 1.0);
        assert_eq!(menu_presses(&host.page, events), (1, 0), "no `on:activate=`: the handler is the button's own name");
        let events: EventList = host.tap(MENU.quit_button, 2.0);
        assert_eq!(menu_presses(&host.page, events), (0, 1), "`on:activate=QuitPressed`");
    }

    #[test]
    fn a_widgets_signal_comes_as_the_handler_its_placement_names() {
        let mut host: Hosted = Hosted::new(&ui::changes_page::PAGE);
        let events: EventList = host.tap(CHANGES.ask.keep, 1.0);
        assert_eq!(prompt_answers(&host.page, events), (1, 0), "`on:kept=KeepChanges`");
        let events: EventList = host.tap(CHANGES.ask.drop, 2.0);
        assert_eq!(prompt_answers(&host.page, events), (0, 1), "`on:dropped=DropChanges`");
    }

    #[test]
    fn code_reads_a_theme_color_by_name_as_the_theme_that_is_on_says_it() {
        let mut host: Hosted = Hosted::new(&ui::chart_page::PAGE);
        assert_eq!(chart_line_color(&host.page, &host.rt), Color_Straight_Srgb_4xU8_RGBA([0xE5, 0x14, 0x00, 0xFF]));
        host.rt.set_theme_variant(&host.page, "dark");
        assert_eq!(chart_line_color(&host.page, &host.rt), Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8A, 0x70, 0xFF]), "`theme dark` writes another");
    }

    #[test]
    fn code_moves_each_switch_by_its_own_name() {
        let mut host: Hosted = Hosted::new(&ui::switches_page::PAGE);
        // How far under its switch's top a tile sits.
        let tile_y = |host: &Hosted, switch: OptionSwitchNames, tile: NodeId| -> Epx { host.kept.rects()[tile.index()].y - host.kept.rects()[switch.root.index()].y };
        assert_eq!(host.rt.arrangement_in(&SWITCHES.restore_switch), OptionSwitchArrangement::Base, "no arrangement on: the body as written");

        assert!(!flip_switches(&mut host.rt), "`adjustSwitch` was toggled into `first`");
        assert_eq!(host.rt.arrangement_in(&SWITCHES.restore_switch), OptionSwitchArrangement::Second);
        assert_eq!(host.rt.arrangement_in(&SWITCHES.adjust_switch), OptionSwitchArrangement::First);
        for _ in 0..40 {
            host.frame(0.016);
        }
        assert_eq!(tile_y(&host, SWITCHES.restore_switch, SWITCHES.restore_switch.one), Epx(60.0), "`when second`");
        assert_eq!(tile_y(&host, SWITCHES.restore_switch, SWITCHES.restore_switch.other), Epx(0.0));
        assert_eq!(tile_y(&host, SWITCHES.adjust_switch, SWITCHES.adjust_switch.other), Epx(-60.0), "`when first`, on the other switch alone");
        assert_eq!(tile_y(&host, SWITCHES.adjust_switch, SWITCHES.adjust_switch.one), Epx(0.0));

        // Again: `go_in` keeps a switch that is there, `toggle_in` brings one back.
        assert!(flip_switches(&mut host.rt), "`adjustSwitch` was toggled back");
        assert_eq!(host.rt.arrangement_in(&SWITCHES.restore_switch), OptionSwitchArrangement::Second);
        assert_eq!(host.rt.arrangement_in(&SWITCHES.adjust_switch), OptionSwitchArrangement::Base);
    }

    #[test]
    fn code_plays_and_stops_one_lamps_copy_of_the_widgets_anim() {
        let mut host: Hosted = Hosted::new(&ui::lamps_page::PAGE);
        let is_dimming = |host: &Hosted, lamp: LampNames| -> bool { host.rt.is_playing_in(&host.page, &lamp, LampAnim::Dim) };
        let bulb_opacity = |host: &Hosted, lamp: LampNames| -> f32 { host.kept.look().get(&host.page, lamp.bulb, prop::OPACITY).unwrap_or(1.0) };

        // A tap on the desk lamp plays its copy, and no other.
        host.tap(LAMPS.desk_lamp.root, 1.0);
        assert!(is_dimming(&host, LAMPS.desk_lamp));
        assert!(!is_dimming(&host, LAMPS.hall_lamp));
        host.frame(0.15);
        assert!(bulb_opacity(&host, LAMPS.desk_lamp) < 1.0, "half way");
        assert_eq!(bulb_opacity(&host, LAMPS.hall_lamp), 1.0);

        dim_hall_lamp(&host.page, &mut host.rt);
        assert!(is_dimming(&host, LAMPS.hall_lamp), "played from code");
        assert!(!is_dimming(&host, LAMPS.desk_lamp), "stopped from code");
        host.frame(0.5);
        assert!(!is_dimming(&host, LAMPS.hall_lamp), "the anim lasts 0.3 s");
        assert_eq!(bulb_opacity(&host, LAMPS.hall_lamp), 0.0, "dimmed");
        assert_eq!(bulb_opacity(&host, LAMPS.desk_lamp), 1.0, "`true`: back to what the file says");
    }

    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn pages_draw_into_textures_and_with_gpu_calls_of_their_own() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = started();

        // A node of the page itself, at three texels an epx.
        program.go(CardPage::default());
        let_the_slides_end(&mut program);
        gpu.draw_program(&mut program).expect("the pages are drawn");
        let card: RectEpx = program.ui().layout().expect("laid out").rect(ui::card_page::NAMES.card);
        let tile = program.page::<CardPage>().expect("on screen").card.as_ref().expect("drawn in `before_draw`");
        assert_eq!((tile.width(), tile.height()), ((card.w * PxPerEpx(3.0)).round().0 as u32, (card.h * PxPerEpx(3.0)).round().0 as u32));

        // A page kept off screen.
        program.go(GalleryPage::default());
        let_the_slides_end(&mut program);
        gpu.draw_program(&mut program).expect("the pages are drawn");
        let tile = program.page::<GalleryPage>().expect("on screen").art_tile.as_ref().expect("the kept page was laid out, so it was drawn");
        assert_eq!((tile.width(), tile.height()), (1024, 960));

        // GPU calls of the page's own, without and with a depth buffer:
        // the triangle's color shows inside the Surface.
        const TRIANGLE: [u8; 4] = [204, 102, 51, 255];
        program.go(ShopPage::default());
        let_the_slides_end(&mut program);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        let model: RectEpx = program.ui().layout().expect("laid out").rect(ui::shop_page::NAMES.model);
        assert_eq!(picture.at((model.x + model.w / 2.0).0 as u32, (model.y + model.h / 2.0).0 as u32), TRIANGLE, "the model, in its Surface");
        program.go(WorldPage::default());
        let_the_slides_end(&mut program);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
        assert_eq!(picture.at(20, (SIZE_EPX.h / 2.0).0 as u32), TRIANGLE, "the world, under the page's nodes");
    }

    /// The tour's program on its tree page.
    fn on_the_tree_page() -> Program<AppState> {
        let mut program: Program<AppState> = started();
        program.go(TreePage::default());
        let_the_slides_end(&mut program);
        program
    }

    /// The paths of the tree page's rows that show, top to bottom: a
    /// row folded away has no height.
    fn shown_files(program: &mut Program<AppState>) -> Vec<String> {
        let mut shown: Vec<(f32, String)> = Vec::new();
        assert!(program.with_page::<TreePage>(|_, host| {
            for row in host.ui.rows(TREE.rows) {
                let rect: RectEpx = host.ui.layout().expect("a frame").rect(row);
                if let (true, Some(ItemKey::Str(path))) = (rect.h > Epx(0.0), host.ui.row_key(row)) {
                    shown.push((rect.y.0, path.clone()));
                }
            }
        }));
        shown.sort_by(|a, b| a.0.total_cmp(&b.0));
        shown.into_iter().map(|(_, path)| path).collect()
    }

    /// Press and lift at the right end of the tree page's row for
    /// `path`.
    fn tap_file(program: &mut Program<AppState>, path: &str, t: f64) {
        let mut at: Option<PointEpx> = None;
        assert!(program.with_page::<TreePage>(|_, host| {
            let row: Option<NodeId> = host.ui.rows(TREE.rows).into_iter().find(|row| host.ui.row_key(*row) == Some(&ItemKey::from(path)));
            let rect: RectEpx = host.ui.layout().expect("a frame").rect(row.expect("a row for the path"));
            at = Some(PointEpx { x: rect.x + rect.w - Epx(10.0), y: rect.y + rect.h / 2.0 });
        }));
        let at: PointEpx = at.expect("the row's place");
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
        frame(program, 0.016);
    }

    /// A tap on a folder opens it and a second one closes it; the page's
    /// handlers get WHICH row by its key, and a file's press its path.
    ///
    /// Red when a build's `Handler` carries no key for a Tree's row, when
    /// the engine makes no handler for one, or when a tap opens nothing.
    #[test]
    fn a_tap_opens_a_folder_and_tells_the_page_which_row() {
        let mut program: Program<AppState> = on_the_tree_page();
        assert_eq!(shown_files(&mut program), ["src", "src/main.rs", "src/ui", "docs", "assets", "Cargo.toml"], "`src` starts open, `src/ui` closed");
        tap_file(&mut program, "src/ui", 1.0);
        assert_eq!(shown_files(&mut program), ["src", "src/main.rs", "src/ui", "src/ui/home.gogo", "src/ui/list.gogo", "docs", "assets", "Cargo.toml"]);
        tap_file(&mut program, "src/ui/home.gogo", 2.0);
        let mut pressed: Option<String> = None;
        let mut shown: String = String::new();
        assert!(program.with_page::<TreePage>(|page, host| {
            pressed = page.pressed.clone();
            shown = host.ui.text_of(TREE.picked).unwrap_or("").to_string();
        }));
        assert_eq!(pressed.as_deref(), Some("src/ui/home.gogo"), "the press came with the row's key");
        assert_eq!(shown, "src/ui/home.gogo");
        // Closing `src` folds away every row under it, `src/ui`'s too.
        tap_file(&mut program, "src", 3.0);
        assert_eq!(shown_files(&mut program), ["src", "docs", "assets", "Cargo.toml"]);
        let mut open: Vec<ItemKey> = Vec::new();
        assert!(program.with_page::<TreePage>(|_, host| open = host.ui.opened_keys(TREE.files).to_vec()));
        assert_eq!(open, [ItemKey::from("src/ui")], "`src/ui` is still open, for when `src` opens again");
    }

    /// A folder the page has not read shows its files the first time it
    /// is opened: the page hears `on:open=` and hands the rows again.
    ///
    /// Red when opening a row with no rows under it raises no event, or
    /// when the rows handed after do not show under the open folder.
    #[test]
    fn a_folder_is_read_when_it_is_first_opened() {
        let mut program: Program<AppState> = on_the_tree_page();
        assert!(!shown_files(&mut program).iter().any(|path| path.starts_with("assets/")));
        tap_file(&mut program, "assets", 1.0);
        frame(&mut program, 0.016);
        let shown: Vec<String> = shown_files(&mut program);
        assert!(shown.ends_with(&["assets".to_string(), "assets/icon.png".to_string(), "assets/theme.mp3".to_string(), "Cargo.toml".to_string()]), "{shown:?}");
        let mut is_read: bool = false;
        assert!(program.with_page::<TreePage>(|page, _| is_read = page.is_assets_read));
        assert!(is_read);
    }

    /// The keyboard walks the tree: Tab lands on the first row, Left
    /// closes it, Right opens it and then goes inside, Enter presses.
    ///
    /// Red when a Tree's row does not take the side arrows, or when a
    /// key's open raises no `on:open=`.
    #[test]
    fn the_keyboard_opens_and_closes_a_folder() {
        let mut program: Program<AppState> = on_the_tree_page();
        program.key(Key::Tab, Mods::NONE);
        frame(&mut program, 0.016);
        program.key(Key::Left, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(shown_files(&mut program), ["src", "docs", "assets", "Cargo.toml"], "Left closed `src`");
        program.key(Key::Right, Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(shown_files(&mut program).len(), 6, "Right opened it again");
        program.key(Key::Right, Mods::NONE);
        frame(&mut program, 0.016);
        program.key(Key::Enter, Mods::NONE);
        frame(&mut program, 0.016);
        let mut pressed: Option<String> = None;
        assert!(program.with_page::<TreePage>(|page, _| pressed = page.pressed.clone()));
        assert_eq!(pressed.as_deref(), Some("src/main.rs"), "Right on the open folder went to its first row, and Enter pressed it");
    }

    /// Press and lift on the plus button of the stepper in the row of
    /// the tree-with-steppers page that has key `path`.
    fn step_up(program: &mut Program<AppState>, path: &str, t: f64) {
        let mut at: Option<PointEpx> = None;
        assert!(program.with_page::<TreeCountsPage>(|_, host| {
            let row: NodeId = host.ui.rows(COUNTS.rows).into_iter().find(|row| host.ui.row_key(*row) == Some(&ItemKey::from(path))).expect("a row for the path");
            at = Some(host.ui.layout().expect("a frame").rect(COUNTS.rows.at(row).copies.plus).center());
        }));
        let at: PointEpx = at.expect("the button's place");
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
        frame(program, 0.016);
    }

    /// A widget with code in a Tree's row tells the page WHICH row: its
    /// signal's handler carries the row's key first, then the signal's
    /// value. Each row's stepper keeps a number of its own, and a row
    /// keeps its number when a folder above it closes and opens.
    ///
    /// Red when the build refuses a widget with code in a Tree's row,
    /// when its handler carries the row's place or no row at all, or
    /// when a press in the row opens the folder instead.
    #[test]
    fn a_stepper_in_a_trees_row_tells_the_page_the_rows_key() {
        let mut program: Program<AppState> = started();
        program.go(TreeCountsPage::default());
        let_the_slides_end(&mut program);
        step_up(&mut program, "readme.md", 1.0);
        step_up(&mut program, "readme.md", 2.0);
        // `docs` is closed: its tap opens it, and its own stepper's
        // button steps without closing it.
        let mut at: Option<PointEpx> = None;
        assert!(program.with_page::<TreeCountsPage>(|_, host| {
            let row: NodeId = host.ui.rows(COUNTS.rows).into_iter().find(|row| host.ui.row_key(*row) == Some(&ItemKey::from("docs"))).expect("the folder's row");
            let rect: RectEpx = host.ui.layout().expect("a frame").rect(row);
            at = Some(PointEpx { x: rect.x + rect.w - Epx(10.0), y: rect.y + rect.h / 2.0 });
        }));
        let at: PointEpx = at.expect("the row's place");
        program.touch(Phase::Down, at, 3.0);
        program.touch(Phase::Up, at, 3.05);
        frame(&mut program, 0.016);
        step_up(&mut program, "docs/art.md", 4.0);
        step_up(&mut program, "docs", 5.0);
        let mut heard: Vec<(String, i32)> = Vec::new();
        let mut shown: String = String::new();
        let mut open: Vec<ItemKey> = Vec::new();
        assert!(program.with_page::<TreeCountsPage>(|page, host| {
            heard = page.steps_heard.clone();
            shown = host.ui.text_of(COUNTS.heard).unwrap_or("").to_string();
            open = host.ui.opened_keys(COUNTS.files).to_vec();
        }));
        assert_eq!(heard, [("readme.md".to_string(), 1), ("readme.md".to_string(), 2), ("docs/art.md".to_string(), 1), ("docs".to_string(), 1)]);
        assert_eq!(shown, "docs: 1");
        assert_eq!(open, [ItemKey::from("docs")], "a press on the stepper's button is the button's, not the row's");
    }

    /// A right click at `at`, and a frame.
    fn right_click(program: &mut Program<AppState>, at: PointEpx, t: f64) {
        program.mouse_button(Buttons::SECONDARY, true, at, t, Mods::NONE);
        program.mouse_button(Buttons::SECONDARY, false, at, t + 0.05, Mods::NONE);
        frame(program, 0.016);
    }

    /// The middle of the tree page's row for `path`.
    fn middle_of_file(program: &mut Program<AppState>, path: &str) -> PointEpx {
        let mut at: Option<PointEpx> = None;
        assert!(program.with_page::<TreePage>(|_, host| at = host.ui.row_for_key(TREE.files, &ItemKey::from(path)).map(|row| host.ui.layout().expect("a frame").rect(row).center())));
        at.expect("the row's place")
    }

    /// A right click on a file's row opens its menu, and what is picked there
    /// is about that file, not the picked one. The item's keys are about the
    /// picked one.
    #[test]
    fn a_right_click_on_a_file_opens_its_menu() {
        let mut program: Program<AppState> = on_the_tree_page();
        tap_file(&mut program, "src/main.rs", 1.0);
        let copied = |path: &str| Some(turbodot::PlatformAsk::CopyText { text: path.to_string() });
        let file: PointEpx = middle_of_file(&mut program, "Cargo.toml");
        right_click(&mut program, file, 2.0);
        program.tap(TREE.copy_path, 3.0);
        assert_eq!(program.take_platform_ask(), copied("Cargo.toml"));
        frame(&mut program, 0.016);
        program.key(Key::Char('C'), Mods { ctrl: true, shift: true, ..Mods::NONE });
        assert_eq!(program.take_platform_ask(), copied("src/main.rs"));
        assert!(shown_files(&mut program).contains(&"src/main.rs".to_string()));
        right_click(&mut program, file, 4.0);
        program.tap(TREE.close_folders, 5.0);
        frame(&mut program, 0.016);
        assert_eq!(shown_files(&mut program), ["src", "docs", "assets", "Cargo.toml"]);
    }

    /// The desk with the note "Ideas" open at the right of its list.
    fn on_the_desk() -> Program<AppState> {
        let mut program: Program<AppState> = started();
        program.go(DeskPage::default());
        let_the_slides_end(&mut program);
        program.tap(DESK.ideas, 1.0);
        frame(&mut program, 0.016);
        program
    }

    /// The box of the desk the open note's page is in.
    fn note_box(program: &Program<AppState>) -> NodeId {
        DESK.notes.at(program.ui().row_for_key(DESK.desk, &ItemKey::from("Ideas")).expect("a pane")).paper
    }

    /// Whether the desk's own menu is open, and the note's.
    fn menus_open(program: &Program<AppState>) -> (bool, bool) {
        (program.ui().runtime.is_menu_open(), program.child_page_ui(note_box(program)).expect("the note's page").runtime.is_menu_open())
    }

    /// Red when a menu of one page leaves a press, a key or the wheel to a
    /// page drawn over it, or when two pages have one open at once.
    #[test]
    fn an_open_menu_is_asked_before_every_page() {
        let mut program: Program<AppState> = on_the_desk();
        let of_desk = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
        let note: RectEpx = of_desk(&program, note_box(&program));
        let in_note = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.child_page_ui(note_box(program)).expect("the note's page").layout().expect("laid out").rect(node) };
        let draft = |program: &Program<AppState>| -> String { program.child_page_ui(note_box(program)).expect("the note's page").text_of(NOTE.draft).unwrap_or("").to_string() };
        // The keyboard is in the note's field.
        let field: PointEpx = in_note(&program, NOTE.draft).center();
        program.touch(Phase::Down, field, 2.0);
        program.touch(Phase::Up, field, 2.05);
        program.key(Key::Char('a'), Mods::NONE);
        frame(&mut program, 0.016);
        assert_eq!(draft(&program), "a");

        // Opened at the list's right edge, over the note's page.
        let edge: PointEpx = PointEpx { x: note.x - Epx(6.0), y: Epx(400.0) };
        right_click(&mut program, edge, 3.0);
        assert_eq!(menus_open(&program), (true, false));
        let item: RectEpx = of_desk(&program, DESK.reset_from_menu);
        assert!(item.right() > note.x + Epx(20.0), "{item:?} lies over {note:?}");
        // Keys are the menu's, and the wheel turns nothing.
        program.key(Key::Char('b'), Mods::NONE);
        assert_eq!(draft(&program), "a");
        let paper: PointEpx = in_note(&program, NOTE.paper).center();
        assert!(program.wheel(paper, -3.0, Mods::NONE));
        frame(&mut program, 0.016);
        assert_eq!(program.child_page_ui(note_box(&program)).expect("the note's page").runtime.scroll_of(NOTE.paper), PointEpx::ZERO);
        // The part of the item that lies over the note's page is the item's.
        let over_note: PointEpx = PointEpx { x: note.x + Epx(10.0), y: of_desk(&program, DESK.open_all).center().y };
        program.mouse_button(Buttons::PRIMARY, true, over_note, 4.0, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, over_note, 4.05, Mods::NONE);
        frame(&mut program, 0.016);
        assert!(program.with_page::<DeskPage>(|page, _| assert_eq!(page.open, ["Ideas", "Trip"])));
        assert_eq!(menus_open(&program), (false, false));

        // A press beside it, in the note's page: it closes the menu, and the
        // field there does not lose or gain a thing.
        assert!(program.with_page::<DeskPage>(|_, host| assert!(host.ui.pick_tab(DESK.desk, &crate::ui::desk_page::DeskPane::Note("Ideas".into())))));
        frame(&mut program, 0.016);
        right_click(&mut program, edge, 5.0);
        assert_eq!(menus_open(&program), (true, false));
        program.touch(Phase::Down, paper, 6.0);
        program.touch(Phase::Move, paper - PointEpx::new(0.0, 60.0), 6.02);
        program.touch(Phase::Up, paper - PointEpx::new(0.0, 60.0), 6.05);
        frame(&mut program, 0.016);
        assert_eq!(menus_open(&program), (false, false));
        assert_eq!(program.child_page_ui(note_box(&program)).expect("the note's page").runtime.scroll_of(NOTE.paper), PointEpx::ZERO, "the drag moved nothing");

        // A right click in the note opens the note's, in place of the desk's.
        right_click(&mut program, edge, 7.0);
        let heading: PointEpx = in_note(&program, NOTE.heading).center();
        right_click(&mut program, heading, 8.0);
        assert_eq!(menus_open(&program), (false, true));
        right_click(&mut program, edge, 9.0);
        assert_eq!(menus_open(&program), (true, false));

        // Back closes it, and the page stays.
        assert!(program.back());
        assert_eq!(menus_open(&program), (false, false));
        assert!(program.with_page::<DeskPage>(|_, _| ()));
    }

    /// Red when the frames stop while a finger lies still: the menu would come
    /// at the next thing that moves.
    #[test]
    fn a_finger_held_still_opens_the_menu_with_no_other_input() {
        let mut program: Program<AppState> = on_the_tree_page();
        for _ in 0..10 {
            frame(&mut program, 0.016);
        }
        let file: PointEpx = middle_of_file(&mut program, "Cargo.toml");
        program.touch_finger(Phase::Down, file, 2.0, 7);
        let mut frames: u32 = 0;
        while frame(&mut program, 0.016) && !program.ui().runtime.is_menu_open() {
            frames += 1;
        }
        assert!(program.ui().runtime.is_menu_open() && (25..40).contains(&frames), "half a second: {frames} frames");
        program.touch_finger(Phase::Up, file, 2.7, 7);
        frame(&mut program, 0.016);
        assert!(program.ui().runtime.is_menu_open(), "the lift is no tap");
        program.tap(TREE.copy_path, 3.0);
        assert_eq!(program.take_platform_ask(), Some(turbodot::PlatformAsk::CopyText { text: "Cargo.toml".to_string() }));
    }

    #[test]
    fn a_menu_closes_when_the_window_or_the_page_is_left() {
        let mut program: Program<AppState> = on_the_desk();
        let at: PointEpx = PointEpx::new(60.0, 400.0);
        right_click(&mut program, at, 2.0);
        program.set_window_focused(false);
        assert_eq!(menus_open(&program), (false, false));
        program.set_window_focused(true);
        frame(&mut program, 0.016);
        right_click(&mut program, at, 3.0);
        let has_one = |program: &Program<AppState>| program.ui().runtime.is_menu_open();
        assert!(has_one(&program));
        program.go(ToastPage::default());
        assert!(program.back());
        let_the_slides_end(&mut program);
        assert!(!has_one(&program));
    }

    /// While a menu is open the mouse lights its items, and no button of any
    /// page.
    #[test]
    fn the_mouse_lights_nothing_beside_an_open_menu() {
        let mut program: Program<AppState> = on_the_desk();
        let trip: PointEpx = program.ui().layout().expect("laid out").rect(DESK.trip).center();
        let is_lit = |program: &Program<AppState>| program.ui().runtime.has(DESK.trip, turbodot::gogo::runtime::HOVERED);
        // The field of the note's page, which is drawn over the desk's.
        let field: PointEpx = program.child_page_ui(note_box(&program)).expect("the note's page").layout().expect("laid out").rect(NOTE.draft).center();
        let is_field_lit = |program: &Program<AppState>| program.child_page_ui(note_box(program)).expect("the note's page").runtime.has(NOTE.draft, turbodot::gogo::runtime::HOVERED);
        program.hover(trip);
        assert!(is_lit(&program));
        program.hover(field);
        assert!(is_field_lit(&program));
        right_click(&mut program, PointEpx::new(60.0, 400.0), 2.0);
        for at in [trip, field] {
            program.hover(at);
            assert!(!is_lit(&program) && !is_field_lit(&program));
        }
        let item: PointEpx = program.ui().layout().expect("laid out").rect(DESK.open_all).center();
        program.hover(item);
        assert!(program.ui().runtime.has(DESK.open_all, turbodot::gogo::runtime::FOCUSED));
    }

    /// Ctrl and the wheel over the list make it larger, its rows too, and
    /// Ctrl+0 brings the size its file writes back. The page opens again as it
    /// was left.
    #[test]
    fn a_list_zooms_with_the_wheel() {
        const ZOOM: ui::zoom_page::Names = ui::zoom_page::NAMES;
        let mut program: Program<AppState> = started();
        program.go(ZoomPage::default());
        let_the_slides_end(&mut program);
        let row_height = |program: &mut Program<AppState>| -> f32 {
            for _ in 0..20 {
                frame(program, 0.016);
            }
            let mut height: f32 = 0.0;
            program.with_page::<ZoomPage>(|_, host| {
                let row = host.ui.rows(ZOOM.names)[0];
                height = host.ui.layout().expect("laid out").rect(ZOOM.names.at(row).root).h.0;
            });
            height
        };
        assert_eq!(row_height(&mut program), 24.0);
        let on_the_list: PointEpx = PointEpx::new(100.0, 200.0);
        assert!(program.wheel(on_the_list, 1.0, Mods::CTRL));
        assert!((row_height(&mut program) - 24.96).abs() < 0.01, "a notch higher");
        program.wheel(PointEpx::new(400.0, 200.0), 1.0, Mods::CTRL);
        assert!((row_height(&mut program) - 24.96).abs() < 0.01, "beside the list nothing zooms");
        program.back();
        let_the_slides_end(&mut program);
        program.go(ZoomPage::default());
        let_the_slides_end(&mut program);
        assert!((row_height(&mut program) - 24.96).abs() < 0.01, "as it was left");
        let file: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_tour_settings_{}.json", std::process::id()));
        program.app().settings.write(&file).expect("the settings are written");
        assert_eq!(crate::kept::Settings::read(&file).zoom, program.app().settings.zoom, "for the next start too");
        let _ = std::fs::remove_file(&file);
        program.hover(on_the_list);
        program.key(Key::Char('0'), Mods::CTRL);
        assert_eq!(row_height(&mut program), 24.0);
    }
}
