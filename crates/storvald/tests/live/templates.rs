//! The app and the game template in the pane, run by the real Rinko, and
//! changed while they run: the whole road from a saved file to the picture.
//!
//! For a person who works on Rinko: it needs a GPU and a built Rinko
//! (`cargo build --release` in `crates/rinko`, or `STORVALD_RINKO`), and the
//! first run builds the templates' crates, which takes minutes.
//! `target/pictures/live_app_*.png` and `live_game_*.png` are for the eye.

use super::*;
use storvald::live_program::find_rinko;
use storvald::live_run::Change;

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The first run builds hundreds of crates.
const TIME_TO_START: Duration = Duration::from_secs(1500);
const TIME_TO_CHANGE: Duration = Duration::from_secs(30);

/// A copy of a template that uses the TurboDot of this repository, in
/// Storvald's pane.
struct LiveTemplate {
    drawn: Drawn,
    folder: PathBuf,
    name: &'static str,
    /// Keeps the test's own folder.
    _place: Place,
}

impl LiveTemplate {
    /// Runs the template in `templates/<template>` in the pane.
    fn run(template: &str, name: &'static str) -> LiveTemplate {
        let mut place: Place = Place::new(&format!("live_{name}"), &[]);
        // Not in the test's folder: what cargo builds there is for the next run
        // too.
        place.folder = Path::new(REPOSITORY).join("target/live-templates").join(name);
        copy(&Path::new(REPOSITORY).join("templates").join(template), &place.folder);
        use_this_repository(&place.folder.join("Cargo.toml"));
        let rinko: PathBuf = find_rinko(Some(Path::new(REPOSITORY))).expect("build it first: cargo build --release in crates/rinko");
        *place.programs.rinko.lock().unwrap() = Some(rinko);
        // What the program keeps between two runs is this test's.
        let kept: PathBuf = place.data.with_file_name("kept");
        std::fs::create_dir_all(&kept).expect("the folder can be made");
        // SAFETY: nothing else in this program reads or writes it now: Storvald
        // has not started.
        unsafe { std::env::set_var(if cfg!(windows) { "LOCALAPPDATA" } else { "XDG_DATA_HOME" }, &kept) };
        let mut live = LiveTemplate { drawn: Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() }, folder: place.folder.clone(), name, _place: place };
        press_run_live(&mut live.drawn.program);
        live.wait(TIME_TO_START, |live| now(&live.drawn.program) == "Runs");
        live
    }

    /// Frames until `is_it`. What was said tells why not.
    #[track_caller]
    fn wait(&mut self, limit: Duration, is_it: impl Fn(&LiveTemplate) -> bool) -> Picture {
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

    fn said(&self) -> String {
        let run = self.drawn.program.app().live_run(&self.folder).expect("it runs");
        let run = run.borrow();
        format!("{:#?}", run.said())
    }

    fn lines(&self) -> Vec<String> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().lines.iter().cloned().collect()
    }

    /// No two take the same time, to the nanosecond.
    fn last_change(&self) -> Option<Change> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().change.clone()
    }

    /// Saves `new` in the place of `old` in a file, as an editor would.
    fn edit(&self, file: &str, old: &str, new: &str) {
        let path: PathBuf = self.folder.join(file);
        let text: String = std::fs::read_to_string(&path).expect("the file is there");
        assert_eq!(text.matches(old).count(), 1, "`{old}` in {file}");
        std::fs::write(path, text.replace(old, new)).expect("the file can be written");
    }

    /// `edit`, and frames until the change is in the program. Returns how long
    /// Rinko took, in milliseconds.
    ///
    /// Panics when the program had to start again: it would have lost what it
    /// holds.
    #[track_caller]
    fn change(&mut self, file: &str, old: &str, new: &str) -> f32 {
        let before: Option<Change> = self.last_change();
        self.edit(file, old, new);
        self.wait(TIME_TO_CHANGE, |live| live.last_change().is_some_and(|now| Some(&now) != before.as_ref()));
        let change: Change = self.last_change().expect("waited for");
        assert_eq!(change.started_again_for, Vec::<String>::new(), "the program goes on after a change of {file}");
        println!("{}: {file} in {:.1} ms", self.name, change.milliseconds);
        change.milliseconds
    }

    /// The program's own picture, once it has drawn all it was sent.
    fn picture(&mut self, name: &str) -> Vec<[u8; 4]> {
        let picture: Picture = self.wait(TIME_TO_CHANGE, |live| is_at_rest(&live.drawn.program));
        picture.save_png(&Path::new(REPOSITORY).join(format!("target/pictures/live_{}_{name}.png", self.name))).expect("the picture is saved");
        part_of(&picture, live_rect(&self.drawn.program, LIVE.app))
    }

    /// Presses the program's page this far from its middle.
    fn press_near_middle(&mut self, x: f32, y: f32) {
        let middle: PointEpx = live_rect(&self.drawn.program, LIVE.app).center();
        let at = PointEpx { x: middle.x + Epx(x), y: middle.y + Epx(y) };
        let t: f64 = program_clock();
        self.drawn.program.mouse_moved(at, t, Mods::NONE);
        self.drawn.program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        self.drawn.program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        frame(&mut self.drawn.program);
    }
}

/// The pixels of `picture` in `rect`, row by row.
fn part_of(picture: &Picture, rect: RectEpx) -> Vec<[u8; 4]> {
    let (left, top, right, bottom): (u32, u32, u32, u32) = (rect.x.0 as u32, rect.y.0 as u32, rect.right().0 as u32, rect.bottom().0 as u32);
    (top..bottom).flat_map(|y| (left..right).map(move |x| picture.at(x, y))).collect()
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the folder can be made");
    for entry in std::fs::read_dir(from).expect("the template is there").flatten() {
        let (from, to): (PathBuf, PathBuf) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to);
        } else if std::fs::read(&from).ok() != std::fs::read(&to).ok() {
            std::fs::copy(&from, &to).expect("the file can be copied");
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
    let start: Vec<[u8; 4]> = app.picture("start");
    app.press_near_middle(0.0, 43.0);
    app.press_near_middle(0.0, 43.0);
    let pressed: Vec<[u8; 4]> = app.picture("pressed");
    assert!(pressed != start, "the button answers");

    // A text in Rust.
    app.change("src/home_page.rs", "format!(\"Pressed {presses} times\")", "format!(\"You pressed {presses} times\")");
    let text: Vec<[u8; 4]> = app.picture("text");
    assert!(text != pressed);

    // A text in a page.
    app.change("ui/home_page.gogo", "text=\"My Project\"", "text=\"My Live Project\"");
    let title: Vec<[u8; 4]> = app.picture("title");
    assert!(title != text);

    // A new button in the page, then its code.
    app.change("ui/home_page.gogo", "            Button press .Main,", "            Button forget text=\"Forget\", halign=center, on:activate=Forgotten\n            Button press .Main,");
    app.picture("button");
    app.change("src/home_page.rs", "            Handler::UpdatePressed =>", "            Handler::Forgotten => {\n                host.app.kept.presses = 0;\n                HomePage::show_presses(host);\n            }\n            Handler::UpdatePressed =>");

    // A new value the app keeps, with the presses there still.
    app.change("src/kept.rs", "    pub presses: u32,", "    pub presses: u32,\n    #[serde(default)]\n    pub forgotten: u32,");
    app.change("src/home_page.rs", "format!(\"You pressed {presses} times\")", "format!(\"You pressed {presses} times and forgot {} times\", host.app.kept.forgotten)");
    let two_presses: Vec<[u8; 4]> = app.picture("field");

    // A mistake leaves it as it is, and its mend goes on.
    app.edit("src/home_page.rs", "host.app.kept.presses = 0;", "host.app.kept.presses = zero;");
    app.wait(TIME_TO_CHANGE, |live| shows(&live.drawn.program, LIVE.mistakes));
    app.picture("mistake");
    app.change("src/home_page.rs", "host.app.kept.presses = zero;", "host.app.kept.presses = 0;\n                host.app.kept.forgotten += 1;");
    app.wait(TIME_TO_CHANGE, |live| !shows(&live.drawn.program, LIVE.mistakes));
    assert!(app.picture("mended") == two_presses);

    // A panic leaves the picture, and its mend goes on.
    app.change("src/home_page.rs", "            Handler::Pressed => {", "            Handler::Pressed => {\n                assert!(host.app.kept.presses < 2, \"too often\");");
    app.press_near_middle(0.0, 60.0);
    app.wait(TIME_TO_CHANGE, |live| live.said().contains("too often"));
    app.picture("panic");
    app.change("src/home_page.rs", "                assert!(host.app.kept.presses < 2, \"too often\");\n", "");
    assert!(app.picture("after_panic") == two_presses);
}

/// The number after `word` in the last line that has it.
fn last_number(lines: &[String], word: &str) -> Option<u32> {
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
