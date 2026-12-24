//! The app template, the game template and Storvald itself in the pane, run by
//! the real Rinko, and changed while they run: the whole road from a saved file
//! to the picture.
//!
//! For a person who works on Rinko: it needs a GPU and a built Rinko
//! (`cargo build --release` in `crates/rinko`, or `STORVALD_RINKO`), and the
//! first run builds the templates' crates, which takes minutes.
//! `live_app_*.png`, `live_game.png` and `live_storvald.png` in
//! `target/pictures` are for the eye.

#[path = "examples.rs"]
mod examples;

use super::*;
use storvald::live_program::find_rinko;
use storvald::live_run::StartedAgain;

pub const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The first run builds hundreds of crates.
pub const TIME_TO_START: Duration = Duration::from_secs(1500);
pub const TIME_TO_CHANGE: Duration = Duration::from_secs(30);

/// A copy of a template, or of Storvald, that uses the TurboDot of this
/// repository, in Storvald's pane.
pub struct LiveTemplate {
    pub drawn: Drawn,
    pub folder: PathBuf,
    name: &'static str,
    /// Keeps the test's own folder.
    _place: Place,
}

impl LiveTemplate {
    /// Runs the template in `templates/<template>` in the pane.
    pub fn run(template: &str, name: &'static str) -> LiveTemplate {
        LiveTemplate::run_in(template_folder(template, name), name)
    }

    /// Runs the project in this folder in the pane.
    fn run_in(folder: PathBuf, name: &'static str) -> LiveTemplate {
        let mut place: Place = Place::new(&format!("live_{name}"), &[]);
        place.folder = folder;
        let rinko: PathBuf = find_rinko(Some(Path::new(REPOSITORY)), None).expect("build it first: cargo build --release in crates/rinko");
        *place.programs.rinko.lock().unwrap() = Some(rinko);
        LiveTemplate::start(place, name)
    }

    /// The same, built by cargo: how it has to look when it runs live.
    fn run_built(template: &str, name: &'static str) -> LiveTemplate {
        let folder: PathBuf = template_folder(template, name);
        LiveTemplate::run_built_in(&folder, &folder.join("target/debug/my-project"), name)
    }

    /// The project in this folder, built by cargo as `program`.
    fn run_built_in(folder: &Path, program: &Path, name: &'static str) -> LiveTemplate {
        let built = Command::new(env!("CARGO")).arg("build").current_dir(folder).env_remove("CARGO_TARGET_DIR").status().expect("cargo starts");
        assert!(built.success(), "`{name}` builds");
        let place: Place = Place::new(&format!("built_{name}"), &[]);
        let rinko: FakeRinko = FakeRinko::on(&place);
        rinko.say(&format!("!runs {}", program.with_extension(std::env::consts::EXE_EXTENSION).display()));
        rinko.say(r#"{"started":{"seconds":2.5}}"#);
        LiveTemplate::start(place, name)
    }

    fn start(place: Place, name: &'static str) -> LiveTemplate {
        // What the program keeps between two runs is this test's.
        let kept: PathBuf = place.data.with_file_name("kept");
        std::fs::create_dir_all(&kept).expect("the folder can be made");
        // Rinko's build folder lies in there else, and each run of the test would
        // build all crates anew.
        let builds_in: PathBuf = std::path::absolute(Path::new(REPOSITORY).join("target/rinko-build")).expect("it is a path");
        // SAFETY: nothing else in this program reads or writes them now: Storvald
        // has not started.
        unsafe {
            std::env::set_var(if cfg!(windows) { "LOCALAPPDATA" } else { "XDG_DATA_HOME" }, &kept);
            std::env::set_var("RINKO_BUILD", builds_in);
        }
        let mut live = LiveTemplate { drawn: Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() }, folder: place.folder.clone(), name, _place: place };
        press_run_live(&mut live.drawn.program);
        live.wait(TIME_TO_START, LiveTemplate::is_up_to_date);
        live
    }

    /// Whether it runs, and with all that is saved. After an earlier run of the
    /// test it starts as that one ended, and the template's own files come in as
    /// a change.
    pub fn is_up_to_date(&self) -> bool {
        let now: String = now(&self.drawn.program);
        now == "Runs" || now.starts_with("Changed in") || now.starts_with("Started again")
    }

    /// Frames until `is_it`. What was said tells why not.
    #[track_caller]
    pub fn wait(&mut self, limit: Duration, is_it: impl Fn(&LiveTemplate) -> bool) -> Picture {
        let started: Instant = Instant::now();
        loop {
            frame(&mut self.drawn.program);
            let picture: Picture = self.drawn.gpu.draw_program(&mut self.drawn.program).expect("the window is drawn");
            if live_ui(&self.drawn.program).is_some() && is_it(self) {
                return picture;
            }
            let is_over: bool = self.drawn.program.app().live_run(&self.folder).is_some_and(|run| run.borrow().said().stage == Stage::Over);
            assert!(!is_over && started.elapsed() < limit, "it never came: {}", self.said());
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    pub fn said(&self) -> String {
        let run = self.drawn.program.app().live_run(&self.folder).expect("it runs");
        let run = run.borrow();
        format!("{:#?}", run.said())
    }

    pub fn lines(&self) -> Vec<String> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().lines.iter().cloned().collect()
    }

    /// How long the last change took, in milliseconds. No two take the same
    /// time, to the nanosecond.
    pub fn last_change(&self) -> Option<f32> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().change_ms
    }

    pub fn started_again(&self) -> Option<StartedAgain> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().started_again.clone()
    }

    /// Saves `new` in the place of `old` in a file, as an editor would.
    pub fn edit(&self, file: &str, old: &str, new: &str) {
        let path: PathBuf = self.folder.join(file);
        let text: String = std::fs::read_to_string(&path).expect("the file is there");
        assert_eq!(text.matches(old).count(), 1, "`{old}` in {file}");
        std::fs::write(path, text.replace(old, new)).expect("the file can be written");
    }

    /// What an editor does while `text` is typed in a page's file; `None`: it was
    /// given up.
    fn type_in(&mut self, file: &str, text: Option<&str>) {
        let file: PathBuf = self.folder.join(file);
        self.drawn.program.app_mut().note_typed_gogo(&file, text);
    }

    /// `edit`, and frames until the change is in the program. Returns how long
    /// Rinko took, in milliseconds.
    ///
    /// Panics when the program had to start again: it would have lost what it
    /// holds.
    #[track_caller]
    pub fn change(&mut self, file: &str, old: &str, new: &str) -> f32 {
        let before: Option<f32> = self.last_change();
        self.edit(file, old, new);
        self.wait(TIME_TO_CHANGE, |live| live.last_change().is_some_and(|now| Some(now) != before));
        let milliseconds: f32 = self.last_change().expect("waited for");
        assert_eq!(self.started_again(), None, "the program goes on after a change of {file}");
        println!("{}: {file} in {milliseconds:.1} ms", self.name);
        milliseconds
    }

    /// The program's own picture, once it is another than `before` and nothing
    /// moves in it.
    #[track_caller]
    pub fn picture(&mut self, name: &str, before: &[[u8; 4]]) -> Vec<[u8; 4]> {
        let started: Instant = Instant::now();
        loop {
            let picture: Picture = self.wait(TIME_TO_CHANGE, |live| is_at_rest(&live.drawn.program));
            let own: Vec<[u8; 4]> = part_of(&picture, live_rect(&self.drawn.program, LIVE.app));
            let is_another: bool = own != before;
            if is_another || started.elapsed() > TIME_TO_CHANGE {
                picture.save_png(&Path::new(REPOSITORY).join(format!("target/pictures/live_{}_{name}.png", self.name))).expect("the picture is saved");
                assert!(is_another, "{name}: the picture stays as it was: {}", self.said());
                return own;
            }
        }
    }

    /// Presses the program's page this far from its middle.
    pub fn press_near_middle(&mut self, x: f32, y: f32) {
        let middle: PointEpx = live_rect(&self.drawn.program, LIVE.app).center();
        self.press_at(PointEpx { x: middle.x + Epx(x), y: middle.y + Epx(y) });
    }

    fn press_at(&mut self, at: PointEpx) {
        let t: f64 = program_clock();
        self.drawn.program.mouse_moved(at, t, Mods::NONE);
        self.drawn.program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        self.drawn.program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        frame(&mut self.drawn.program);
    }

    /// Into a corner of the program's page, so that no button is under it.
    pub fn move_mouse_away(&mut self) {
        let corner: PointEpx = self.corner();
        self.drawn.program.mouse_moved(corner, program_clock(), Mods::NONE);
        frame(&mut self.drawn.program);
    }

    /// Of the program's page, a little inside.
    fn corner(&self) -> PointEpx {
        let page: RectEpx = live_rect(&self.drawn.program, LIVE.app);
        PointEpx { x: page.x + Epx(4.0), y: page.y + Epx(4.0) }
    }
}

/// The pixels of `picture` in `rect`, row by row.
fn part_of(picture: &Picture, rect: RectEpx) -> Vec<[u8; 4]> {
    let (left, top, right, bottom): (u32, u32, u32, u32) = (rect.x.0 as u32, rect.y.0 as u32, rect.right().0 as u32, rect.bottom().0 as u32);
    (top..bottom).flat_map(|y| (left..right).map(move |x| picture.at(x, y))).collect()
}

/// A copy of the template, for the TurboDot of this repository.
fn template_folder(template: &str, name: &str) -> PathBuf {
    let folder: PathBuf = copy_of(&Path::new("templates").join(template), name);
    use_this_repository(&folder.join("Cargo.toml"));
    folder
}

/// A copy of the folder `from` of this repository. Not in the test's folder: what
/// cargo builds there is for the next run too.
fn copy_of(from: &Path, name: &str) -> PathBuf {
    let folder: PathBuf = std::path::absolute(Path::new(REPOSITORY).join("target/live-templates").join(name)).expect("it is a path");
    copy(&Path::new(REPOSITORY).join(from), &folder);
    folder
}

/// Writes each file that differs, and leaves the rest as it is. Not
/// `std::fs::copy`: on Windows the new file gets the old one's time, and a build
/// script that ran since then is not run for it.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the folder can be made");
    for entry in std::fs::read_dir(from).expect("the template is there").flatten() {
        let (from, to): (PathBuf, PathBuf) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to);
            continue;
        }
        let bytes: Vec<u8> = std::fs::read(&from).expect("the file can be read");
        if std::fs::read(&to).ok().as_ref() != Some(&bytes) {
            std::fs::write(&to, bytes).expect("the file can be written");
        }
    }
}

/// TurboDot from this repository, as compiled crates: Rinko makes every `path`
/// crate's code itself otherwise.
fn use_this_repository(manifest: &Path) {
    let text: String = std::fs::read_to_string(manifest).expect("the template has one");
    let turbodot: String = std::path::absolute(Path::new(REPOSITORY).join("crates/turbodot")).expect("it is there").display().to_string().replace('\\', "/");
    let text: String = text.replace("version = \"0.7\"", &format!("path = \"{turbodot}\""));
    assert_eq!(text.matches(&turbodot).count(), 2, "the template names another version now");
    let more: &str = "\n[package.metadata.rinko]\ncompiled = [\"turbodot\", \"gogo-ui\", \"gogo-text\", \"gogo-wgpu\", \"rinko-player\"]\n\n[workspace]\n";
    std::fs::write(manifest, format!("{text}{more}")).expect("the file can be written");
}

/// Each edit shows in the running app, which keeps how often its button was
/// pressed.
///
/// Red when any part of the road is broken: Rinko, the player, TurboDot's
/// `live`, `inside`, the pane.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_app_template_changes_while_it_runs() {
    let mut app: LiveTemplate = LiveTemplate::run("turbodot-app", "app");
    let start: Vec<[u8; 4]> = app.picture("start", &[]);
    app.press_near_middle(0.0, 43.0);
    app.press_near_middle(0.0, 43.0);
    let pressed: Vec<[u8; 4]> = app.picture("pressed", &start);

    // A text in Rust, then one in a page.
    app.change("src/home_page.rs", "format!(\"Pressed {presses} times\")", "format!(\"You pressed {presses} times\")");
    let text: Vec<[u8; 4]> = app.picture("text", &pressed);
    app.change("ui/home_page.gogo", "text=\"My Project\"", "text=\"My Live Project\"");
    let title: Vec<[u8; 4]> = app.picture("title", &text);

    // A page shows what is typed before anybody saves it. Half a line leaves it.
    let page: String = std::fs::read_to_string(app.folder.join("ui/home_page.gogo")).expect("the file is there");
    app.type_in("ui/home_page.gogo", Some(&page.replace("My Live Project", "My Typed Project")));
    let typed: Vec<[u8; 4]> = app.picture("typed", &title);
    app.type_in("ui/home_page.gogo", Some(&page.replace("\"My Live Project\"", "\"My")));
    app.type_in("ui/home_page.gogo", None);
    assert!(app.picture("typed_and_given_up", &typed) == title);

    // A new button in the page, then its code.
    app.change("ui/home_page.gogo", "            Button press .Main,", "            Button forget text=\"Forget\", halign=center, on:activate=Forgotten\n            Button press .Main,");
    let button: Vec<[u8; 4]> = app.picture("button", &title);
    app.change("src/home_page.rs", "            Handler::UpdatePressed =>", "            Handler::Forgotten => {\n                host.app.kept.presses = 0;\n                HomePage::show_presses(host);\n            }\n            Handler::UpdatePressed =>");

    // A new value the app keeps, with the presses there still.
    app.change("src/kept.rs", "    pub presses: u32,", "    pub presses: u32,\n    pub forgotten: u32,");
    app.change("src/home_page.rs", "format!(\"You pressed {presses} times\")", "format!(\"You pressed {presses} times and forgot {} times\", host.app.kept.forgotten)");
    let field: Vec<[u8; 4]> = app.picture("field", &button);

    // A mistake leaves the app as it is, and its mend goes on.
    app.edit("src/home_page.rs", "host.app.kept.presses = 0;", "host.app.kept.presses = zero;");
    app.wait(TIME_TO_CHANGE, |live| shows(&live.drawn.program, LIVE.mistakes));
    app.change("src/home_page.rs", "host.app.kept.presses = zero;", "host.app.kept.presses = 0;\n                host.app.kept.forgotten += 1;");
    app.wait(TIME_TO_CHANGE, |live| !shows(&live.drawn.program, LIVE.mistakes));

    // A panic leaves the picture, and its mend goes on.
    app.change("src/home_page.rs", "            Handler::Pressed => {", "            Handler::Pressed => {\n                assert!(host.app.kept.presses < 2, \"too often\");");
    app.press_near_middle(0.0, 68.0);
    app.wait(TIME_TO_CHANGE, |live| live.said().contains("too often"));
    let panicked: Vec<[u8; 4]> = app.picture("panic", &field);
    app.change("src/home_page.rs", "                assert!(host.app.kept.presses < 2, \"too often\");\n", "");
    app.move_mouse_away();
    assert!(app.picture("mended", &panicked) == field, "as before the panic, with its two presses");

    // The new button does what its code says.
    app.press_near_middle(0.0, 18.0);
    app.picture("forgotten", &field);
}

/// Red when live code computes, lays out or hands on anything else than what
/// rustc makes of the same source.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_app_template_looks_live_as_it_does_built() {
    let pictures = |mut app: LiveTemplate| {
        let start: Vec<[u8; 4]> = app.picture("start", &[]);
        app.press_near_middle(0.0, 43.0);
        let once: Vec<[u8; 4]> = app.picture("once", &start);
        app.press_near_middle(0.0, 43.0);
        [app.picture("twice", &once), once, start]
    };
    let built = pictures(LiveTemplate::run_built("turbodot-app", "app"));
    let live = pictures(LiveTemplate::run("turbodot-app", "app"));
    for (index, name) in ["pressed twice", "pressed once", "at the start"].iter().enumerate() {
        assert!(built[index] == live[index], "{name}: {} pixels differ", built[index].iter().zip(&live[index]).filter(|(a, b)| a != b).count());
    }
}

/// The number after `word` in the last line that has it.
pub fn last_number(lines: &[String], word: &str) -> Option<u32> {
    lines.iter().rev().find_map(|line| line.split_once(word)?.1.split_whitespace().next()?.parse().ok())
}

/// The game goes on through each edit: what was missed stays missed.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_game_template_changes_while_it_runs() {
    let mut game: LiveTemplate = LiveTemplate::run("turbodot-game", "game");
    // A rule: without it three missed stars end the game.
    game.change("src/game.rs", "pub const MISSES_LEFT: u32 = 3;", "pub const MISSES_LEFT: u32 = 100_000;");
    game.change("src/game_page.rs", "            self.show_numbers(host);\n        }\n    }", "            self.show_numbers(host);\n            println!(\"missed {} stars {}\", self.game.missed, self.game.stars.len());\n        }\n    }");
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "missed ").is_some_and(|missed| missed >= 2));
    let before: u32 = last_number(&game.lines(), "missed ").expect("waited for");
    // A value more in the running game.
    game.edit("src/game.rs", "    pub missed: u32,", "    pub missed: u32,\n    /// Stars that came so far.\n    pub came: u32,");
    game.change("src/game.rs", "caught: 0, missed: 0,", "caught: 0, missed: 0, came: 0,");
    game.change("src/game.rs", "            self.stars.push(", "            self.came += 1;\n            self.stars.push(");
    game.change("src/game_page.rs", "println!(\"missed {} stars {}\", self.game.missed, self.game.stars.len());", "println!(\"missed {} came {}\", self.game.missed, self.game.came);");
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "came ").is_some_and(|came| came >= 1));
    let after: u32 = last_number(&game.lines(), "missed ").expect("waited for");
    assert!(after > before && after < before + 60, "{after} after {before}");
    let picture: Picture = game.wait(TIME_TO_CHANGE, |_| true);
    picture.save_png(&Path::new(REPOSITORY).join("target/pictures/live_game.png")).expect("the picture is saved");
}

/// A copy of Storvald's crate that is a project of its own.
fn storvald_folder() -> PathBuf {
    let folder: PathBuf = copy_of(Path::new("crates/storvald"), "storvald");
    let turbodot: String = std::path::absolute(Path::new(REPOSITORY).join("crates/turbodot")).expect("it is there").display().to_string().replace('\\', "/");
    let manifest: PathBuf = folder.join("Cargo.toml");
    let mut text: String = std::fs::read_to_string(&manifest).expect("the file is there");
    for (old, new) in [("version.workspace = true", "version = \"0.7.0\""), ("edition.workspace = true", "edition = \"2024\""), ("repository.workspace = true\n", ""), ("path = \"../turbodot\"", &format!("path = \"{turbodot}\"")), ("[package.metadata.rinko]", "[workspace]\n\n[package.metadata.rinko]")] {
        assert!(text.contains(old), "`{old}` in Cargo.toml");
        text = text.replace(old, new);
    }
    std::fs::write(manifest, text).expect("the file can be written");
    folder
}

/// Storvald runs live in Storvald: a function its window's hooks did not have is
/// called after the save, and a page changes. Its files are apart from those of
/// the Storvald in use.
///
/// Red when `turbodot::start_with_hooks` does not run live, or when the live one
/// writes over the open tabs of the person who works on it.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn storvald_itself_changes_while_it_runs() {
    let folder: PathBuf = storvald_folder();
    let own_data: PathBuf = folder.join("target/rinko/player/storvald/data");
    // Of the last run of this test.
    let _ = std::fs::remove_dir_all(&own_data);
    let mut storvald: LiveTemplate = LiveTemplate::run_in(folder, "storvald");
    storvald.wait(TIME_TO_CHANGE, |_| own_data.is_dir());
    assert!(!turbodot::app_data_dir(storvald::TITLE).exists(), "not in the folder of the one in use");
    storvald.change("src/lib.rs", "    /// Once the window shows: nothing of it slows the start down.", "    fn after_program_input(&mut self, cx: &mut turbodot::hooks::Cx<'_, AppState>) {\n        println!(\"the hooks hear the input on {} pages\", cx.program.depth());\n    }\n\n    /// Once the window shows: nothing of it slows the start down.");
    storvald.press_near_middle(0.0, 0.0);
    storvald.wait(TIME_TO_CHANGE, |live| live.lines().iter().any(|line| line.starts_with("the hooks hear the input on ")));
    storvald.change("ui/home_page.gogo", "text=\"New Game\"", "text=\"New Live Game\"");
    // The stars of its first page never rest.
    let picture: Picture = storvald.wait(TIME_TO_CHANGE, |_| true);
    picture.save_png(&Path::new(REPOSITORY).join("target/pictures/live_storvald.png")).expect("the picture is saved");
}
