//! The app template, the game template and Storvald itself in the pane, run by
//! the real Rinko, and changed while they run: the whole road from a saved file
//! to the picture.
//!
//! For a person who works on Rinko: it needs a GPU and a built Rinko
//! (`cargo build --release -p rinko`, or `STORVALD_RINKO`), and the
//! first run builds the templates' crates, which takes minutes.
//! `live_app_*.png`, `live_game.png` and `live_storvald*.png` in
//! `target/pictures` are for the eye.

#[path = "any_project.rs"]
mod any_project;
#[path = "examples.rs"]
mod examples;
#[path = "replay.rs"]
mod replay;

use super::*;
use storvald::keeper_link::{KeeperStart, KeptPrograms};
use storvald::live_program::{RINKO, RinkoPlaces, find_rinko};
use storvald::live_run::StartedAgain;
use storvald::programs::Programs;

pub const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The first run builds hundreds of crates, on GitHub's computers with four cores.
pub const TIME_TO_START: Duration = Duration::from_secs(3600);
pub const TIME_TO_CHANGE: Duration = Duration::from_secs(30);

/// A copy of a template, or of Storvald, that uses the TurboDot of this
/// repository, in Storvald's pane.
pub struct LiveTemplate {
    pub drawn: Drawn,
    pub folder: PathBuf,
    name: &'static str,
    /// The test's own folder, and its Rinko.
    place: Place,
    /// When it was started, and what the pane said last. `None`: it takes changes.
    starts: Option<(Instant, String)>,
}

impl LiveTemplate {
    /// Runs the template in `templates/<template>` in the pane.
    pub fn run(template: &str, name: &'static str) -> LiveTemplate {
        LiveTemplate::run_in(template_folder(template, name), name)
    }

    /// Runs the project in this folder in the pane.
    fn run_in(folder: PathBuf, name: &'static str) -> LiveTemplate {
        let pressed: Instant = Instant::now();
        let mut live: LiveTemplate = LiveTemplate::start(LiveTemplate::with_rinko(folder, name), name, true);
        live.until_it_takes_changes(pressed);
        live
    }

    /// Until Rinko has read the source of the program, which runs before that.
    fn until_it_takes_changes(&mut self, pressed: Instant) {
        // "App is running" shows for a moment before Rinko says that it has not read the
        // source yet.
        while !self.ask("status").is_ok_and(|status| status.contains("No mistakes.")) {
            assert!(pressed.elapsed() < TIME_TO_START, "{}", self.said());
            // A software adapter draws with the cores that Rinko reads the source with.
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("{}: takes changes after {:.1} s", self.name, pressed.elapsed().as_secs_f32());
        self.starts = None;
    }

    /// The project in `folder`, on a PC with the real Rinko.
    fn with_rinko(folder: PathBuf, name: &str) -> Place {
        let test: String = std::thread::current().name().and_then(|path| path.rsplit("::").next()).unwrap_or_default().to_string();
        let mut place: Place = Place::new(&format!("live_{name}_{test}"), &[]);
        place.folder = folder;
        let rinko: PathBuf = find_rinko(RinkoPlaces { own_sources: Some(Path::new(REPOSITORY)), ..RinkoPlaces::default() }).expect("build it first: cargo build --release -p rinko");
        *place.programs.rinko.lock().unwrap() = Some(rinko);
        place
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
        LiveTemplate::start(place, name, true)
    }

    fn start(place: Place, name: &'static str, has_hot_reload: bool) -> LiveTemplate {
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
            if std::env::var_os("RINKO_BUILD").is_none() {
                std::env::set_var("RINKO_BUILD", builds_in);
            }
        }
        let mut live = LiveTemplate { drawn: Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() }, folder: place.folder.clone(), name, place, starts: Some((Instant::now(), String::new())) };
        live.drawn.program.app_mut().set_hot_reload(&live.folder, has_hot_reload).expect("the settings can be written");
        run_live(&mut live.drawn.program);
        live.wait(TIME_TO_START, LiveTemplate::is_up_to_date);
        live
    }

    /// Whether it runs, and with all that is saved. After an earlier run of the
    /// test it starts as that one ended, and the template's own files come in as
    /// a change.
    pub fn is_up_to_date(&self) -> bool {
        let now: String = now(&self.drawn.program);
        now.starts_with("App is running") || now.starts_with("App updated in") || now.starts_with("App restarted")
    }

    /// What a start spends its time with.
    fn print_step(&mut self) {
        let Some((started, said)) = &mut self.starts else { return };
        let now: String = now(&self.drawn.program);
        if now != *said {
            println!("{}: {:5.1} s {now}", self.name, started.elapsed().as_secs_f32());
            *said = now;
        }
    }

    /// Frames until `is_it`. What was said tells why not.
    #[track_caller]
    pub fn wait(&mut self, limit: Duration, is_it: impl Fn(&LiveTemplate) -> bool) -> Picture {
        let started: Instant = Instant::now();
        loop {
            frame(&mut self.drawn.program);
            self.print_step();
            let is_it: bool = live_ui(&self.drawn.program).is_some() && is_it(self);
            let stage: Option<Stage> = self.drawn.program.app().live_run(&self.folder).map(|run| run.borrow().said().stage.clone());
            // Not while cargo builds the program: a software adapter draws with the
            // cores that cargo needs.
            if is_it || stage == Some(Stage::Runs) {
                match self.drawn.gpu.draw_program(&mut self.drawn.program) {
                    Ok(picture) if is_it => return picture,
                    Ok(_) => {}
                    // A software adapter that cargo leaves no core is too late. The next may not be.
                    Err(why) => println!("{}: {why}", self.name),
                }
            }
            assert!(stage != Some(Stage::Over) && started.elapsed() < limit, "it never came: {}", self.said());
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

    /// Runs `rinko ask` with these words on the program in the pane. Returns its
    /// answer, as an error when not all of it was done.
    fn ask(&mut self, words: &str) -> Result<String, String> {
        let rinko: PathBuf = self.place.programs.rinko.lock().unwrap().clone().expect("the pane runs it");
        let mut asks = Command::new(rinko).args([RINKO, "ask", words]).current_dir(&self.folder).stdout(std::process::Stdio::piped()).spawn().expect("Rinko starts");
        // The program answers in its frames, and Storvald draws them.
        while asks.try_wait().expect("it can be asked").is_none() {
            self.wait(TIME_TO_CHANGE, |_| true);
        }
        let output = asks.wait_with_output().expect("it said something");
        let answer: String = String::from_utf8(output.stdout).expect("letters");
        if output.status.success() { Ok(answer) } else { Err(answer) }
    }

    #[track_caller]
    fn tell(&mut self, words: &str) {
        self.ask(words).unwrap_or_else(|answer| panic!("`{words}`: {answer}"));
    }

    /// `ask`, again and again until the answer has `part` in it.
    #[track_caller]
    fn ask_until(&mut self, words: &str, part: &str) {
        let started: Instant = Instant::now();
        loop {
            let answer: String = self.ask(words).unwrap_or_else(|answer| answer);
            if answer.contains(part) {
                return;
            }
            if started.elapsed() > TIME_TO_CHANGE {
                let page: String = self.ask("page").unwrap_or_else(|answer| answer);
                panic!("no `{part}` in the answer to `{words}`:\n{answer}\nThe page:\n{page}\nWhat was said: {}", self.said());
            }
        }
    }

    /// Where the box `name` of the program's page is in Storvald's window.
    #[track_caller]
    fn rect_of(&mut self, name: &str) -> RectEpx {
        let answer: String = self.ask(&format!("page {name}")).expect("the box is there");
        let number = |text: &str| Epx(text.parse::<f32>().expect("a number"));
        // `newApp Button "New App" 48,253 264x52`
        let (place, size) = answer.lines().next().and_then(|line| line.split(' ').rev().find_map(|word| word.split_once('x')).zip(line.split(' ').rev().find_map(|word| word.split_once(',')))).map(|(size, place)| (place, size)).unwrap_or_else(|| panic!("no place in: {answer}"));
        let page: RectEpx = live_rect(&self.drawn.program, LIVE.app);
        RectEpx { x: page.x + number(place.0), y: page.y + number(place.1), w: number(size.0), h: number(size.1) }
    }

    /// Does `edit`, and frames until `part` of Storvald's window looks different.
    /// Returns how long that took.
    ///
    /// A star that flies over `part` is no change: it has few pixels.
    #[track_caller]
    fn time_to_picture(&mut self, part: RectEpx, edit: impl FnOnce(&mut LiveTemplate)) -> Duration {
        const FEWEST_PIXELS: usize = 100;
        let before: Vec<[u8; 4]> = part_of(&self.wait(TIME_TO_CHANGE, |_| true), part);
        let begun: Instant = Instant::now();
        edit(self);
        loop {
            let now: Vec<[u8; 4]> = part_of(&self.wait(TIME_TO_CHANGE, |_| true), part);
            if before.iter().zip(&now).filter(|(before, now)| before != now).count() > FEWEST_PIXELS {
                return begun.elapsed();
            }
            assert!(begun.elapsed() < TIME_TO_CHANGE, "the picture stays as it was: {}", self.said());
        }
    }

    /// `change`, and says how long the picture took: `part` of Storvald's window.
    #[track_caller]
    fn change_and_look(&mut self, part: RectEpx, file: &str, old: &str, new: &str) {
        let before: Option<f32> = self.last_change();
        let to_picture: Duration = self.time_to_picture(part, |live| live.edit(file, old, new));
        self.wait(TIME_TO_CHANGE, |live| live.last_change() != before);
        assert_eq!(self.started_again(), None, "the program goes on after a change of {file}");
        println!("{}: {file} shows after {:.0} ms, Rinko took {:.0} ms", self.name, to_picture.as_secs_f64() * 1000.0, self.last_change().expect("waited for"));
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
        let at: PointEpx = self.near_middle(x, y);
        self.press_at(at);
    }

    /// Moves the mouse there.
    pub fn point_near_middle(&mut self, x: f32, y: f32) {
        let at: PointEpx = self.near_middle(x, y);
        self.drawn.program.mouse_moved(at, program_clock(), Mods::NONE);
        frame(&mut self.drawn.program);
    }

    fn near_middle(&self, x: f32, y: f32) -> PointEpx {
        let middle: PointEpx = live_rect(&self.drawn.program, LIVE.app).center();
        PointEpx { x: middle.x + Epx(x), y: middle.y + Epx(y) }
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
/// script that ran since then is not run for it. Without what cargo built there.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the folder can be made");
    for entry in std::fs::read_dir(from).expect("the template is there").flatten() {
        let (from, to): (PathBuf, PathBuf) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            if entry.file_name() != "target" {
                copy(&from, &to);
            }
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
    let page: RectEpx = live_rect(&app.drawn.program, LIVE.app);
    app.change_and_look(page, "src/home_page.rs", "format!(\"Pressed {presses} times\")", "format!(\"You pressed {presses} times\")");
    let text: Vec<[u8; 4]> = app.picture("text", &pressed);
    app.change_and_look(page, "ui/home_page.gogo", "text=\"My Project\"", "text=\"My Live Project\"");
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

    // A mistake leaves the app as it is, and its fix goes on.
    app.edit("src/home_page.rs", "host.app.kept.presses = 0;", "host.app.kept.presses = zero;");
    app.wait(TIME_TO_CHANGE, |live| shows(&live.drawn.program, LIVE.mistakes));
    app.change("src/home_page.rs", "host.app.kept.presses = zero;", "host.app.kept.presses = 0;\n                host.app.kept.forgotten += 1;");
    app.wait(TIME_TO_CHANGE, |live| !shows(&live.drawn.program, LIVE.mistakes));

    // A panic leaves the picture, and its fix goes on.
    app.change("src/home_page.rs", "            Handler::Pressed => {", "            Handler::Pressed => {\n                assert!(host.app.kept.presses < 2, \"too often\");");
    app.press_near_middle(0.0, 68.0);
    app.wait(TIME_TO_CHANGE, |live| live.said().contains("too often"));
    let panicked: Vec<[u8; 4]> = app.picture("panic", &field);
    app.change("src/home_page.rs", "                assert!(host.app.kept.presses < 2, \"too often\");\n", "");
    app.move_mouse_away();
    assert!(app.picture("fixed", &panicked) == field, "as before the panic, with its two presses");

    // The new button does what its code says.
    app.press_near_middle(0.0, 18.0);
    let forgotten: Vec<[u8; 4]> = app.picture("forgotten", &field);

    // Pick outlines it, and a click opens its line, in a page that got it while
    // it ran.
    press(&mut app.drawn.program, LIVE.pick);
    app.point_near_middle(0.0, 18.0);
    let as_a_button = |rect: &RectEpx| (Epx(20.0)..Epx(120.0)).contains(&rect.w);
    app.wait(TIME_TO_CHANGE, |app| outline(&app.drawn.program, false).as_ref().is_some_and(as_a_button));
    app.picture("pick", &forgotten);
    app.press_near_middle(0.0, 18.0);
    let page: String = std::fs::read_to_string(app.folder.join("ui/home_page.gogo")).expect("the file is there");
    let line: usize = page.find("Button forget").expect("it was saved");
    app.wait(TIME_TO_CHANGE, |live| caret_in(&live.drawn.program, "ui/home_page.gogo") == Some(SourceByte(line)));

    // The file made the program's pane narrower, and the outline went with the
    // button to its new middle.
    let in_the_middle = |app: &mut LiveTemplate| {
        app.wait(TIME_TO_CHANGE, |app| {
            let width: Epx = live_rect(&app.drawn.program, LIVE.app).w;
            let is_there = |rect: &RectEpx| as_a_button(rect) && (rect.center().x - width / 2.0).abs() < Epx(2.0);
            width < Epx(500.0) && outline(&app.drawn.program, true).as_ref().is_some_and(is_there)
        });
        outline(&app.drawn.program, true).expect("waited for").y
    };
    let forget: Epx = in_the_middle(&mut app);
    app.picture("picked", &forgotten);

    // The caret in the next line outlines the button of that one.
    app.drawn.program.key(Key::Down, Mods::NONE);
    app.wait(TIME_TO_CHANGE, |app| outline(&app.drawn.program, true).is_some_and(|rect| rect.y > forget));
    in_the_middle(&mut app);
}

/// An app can make the loop of its window itself, with a device and hooks of its
/// own. Red when a save changes nothing in such a one, or a panic in it ends it.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn an_app_with_a_window_loop_of_its_own_changes_while_it_runs() {
    let folder: PathBuf = template_folder("turbodot-app", "own_loop");
    let edit = |file: &str, old: &str, new: &str| {
        let text: String = std::fs::read_to_string(folder.join(file)).expect("the file is there");
        assert_eq!(text.matches(old).count(), 1, "`{old}` in {file}");
        std::fs::write(folder.join(file), text.replace(old, new)).expect("the file can be written");
    };
    edit("Cargo.toml", "log = \"0.4\"\n", "log = \"0.4\"\nwinit = \"0.30.13\"\n");
    edit(
        "src/main.rs",
        "    turbodot::start(options, program)\n",
        "    let device = std::sync::Arc::new(turbodot::device::DesktopDevice::new(turbodot::app_data_dir(my_project::TITLE)));
    let event_loop = winit::event_loop::EventLoop::new().map_err(|why| why.to_string())?;
    turbodot::Loop::new(device, options, program, turbodot::NoHooks).run(event_loop);
    Ok(())\n",
    );
    let mut app: LiveTemplate = LiveTemplate::run_in(folder, "own_loop");
    let start: Vec<[u8; 4]> = app.picture("start", &[]);
    app.press_near_middle(0.0, 43.0);
    app.move_mouse_away();
    let pressed: Vec<[u8; 4]> = app.picture("pressed", &start);
    app.change("src/home_page.rs", "\"Pressed once\"", "\"Pressed for the first time\"");
    let changed: Vec<[u8; 4]> = app.picture("changed", &pressed);

    app.change("src/home_page.rs", "            Handler::Pressed => {", "            Handler::Pressed => {\n                assert!(host.app.kept.presses < 1, \"too often\");");
    app.press_near_middle(0.0, 43.0);
    app.wait(TIME_TO_CHANGE, |live| live.said().contains("too often"));
    let panicked: Vec<[u8; 4]> = app.picture("panic", &changed);
    app.change("src/home_page.rs", "                assert!(host.app.kept.presses < 1, \"too often\");\n", "");
    app.move_mouse_away();
    assert!(app.picture("fixed", &panicked) == changed, "as before the panic");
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

/// Red when an app that cargo built is not in the pane, when "Run again" leaves
/// the old code there or loses what the app keeps, or when an app outlives Stop.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_app_template_runs_without_hot_reload() {
    const OLD: &str = "format!(\"Pressed {presses} times\")";
    const NEW: &str = "format!(\"You pressed {presses} times\")";
    let name: &str = "app_without";
    let mut app: LiveTemplate = LiveTemplate::start(LiveTemplate::with_rinko(template_folder("turbodot-app", name), name), name, false);
    let start: Vec<[u8; 4]> = app.picture("start", &[]);
    app.press_near_middle(0.0, 43.0);
    app.press_near_middle(0.0, 43.0);
    app.move_mouse_away();
    let pressed: Vec<[u8; 4]> = app.picture("pressed", &start);
    let save_and_run_again = |app: &mut LiveTemplate, old: &str, new: &str| {
        app.edit("src/home_page.rs", old, new);
        app.drawn.program.files_changed(&[app.folder.join("src/home_page.rs")]);
        app.wait(TIME_TO_CHANGE, |app| shows(&app.drawn.program, LIVE.run_again));
        app.picture("outdated", &start);
        let begun: Instant = Instant::now();
        press(&mut app.drawn.program, LIVE.run_again);
        assert_eq!(now(&app.drawn.program), "Starting your app…");
        println!("the pane says so after {:.0} ms", begun.elapsed().as_secs_f64() * 1000.0);
        app.wait(TIME_TO_START, |app| app.is_up_to_date() && place_of(&app.drawn.program) == Some(GuestPlace::Inside));
        println!("it runs again after {:.1} s", begun.elapsed().as_secs_f32());
    };
    save_and_run_again(&mut app, OLD, NEW);
    app.move_mouse_away();
    app.picture("changed", &pressed);
    save_and_run_again(&mut app, NEW, OLD);
    app.move_mouse_away();
    app.wait(TIME_TO_CHANGE, |app| is_at_rest(&app.drawn.program));
    assert!(app.picture("back", &start) == pressed, "with its two presses");

    press_stop(&mut app.drawn.program);
    app.wait(TIME_TO_CHANGE, |app| now(&app.drawn.program) == "App stopped");
    let built: PathBuf = app.folder.join("target/debug/my-project").with_extension(std::env::consts::EXE_EXTENSION);
    let stopped: Instant = Instant::now();
    // Windows deletes no program that runs.
    while std::fs::remove_file(&built).is_err() {
        assert!(stopped.elapsed() < TIME_TO_CHANGE, "it still runs");
        std::thread::sleep(Duration::from_millis(20));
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
    // The four edits can be in before one more star is missed.
    assert!((before..before + 60).contains(&after), "{after} after {before}");
    let picture: Picture = game.wait(TIME_TO_CHANGE, |_| true);
    picture.save_png(&Path::new(REPOSITORY).join("target/pictures/live_game.png")).expect("the picture is saved");
}

/// A copy of Storvald's crate that is a project of its own.
fn storvald_folder() -> PathBuf {
    let folder: PathBuf = copy_of(Path::new("crates/storvald"), "storvald");
    let crates: String = std::path::absolute(Path::new(REPOSITORY).join("crates")).expect("it is there").display().to_string().replace('\\', "/");
    let manifest: PathBuf = folder.join("Cargo.toml");
    let mut text: String = std::fs::read_to_string(&manifest).expect("the file is there");
    for (old, new) in [("version.workspace = true", "version = \"0.7.0\""), ("edition.workspace = true", "edition = \"2024\""), ("repository.workspace = true\n", ""), ("path = \"../", &format!("path = \"{crates}/")), ("[package.metadata.rinko]", "[workspace]\n\n[package.metadata.rinko]")] {
        assert!(text.contains(old), "`{old}` in Cargo.toml");
        text = text.replace(old, new);
    }
    std::fs::write(manifest, text).expect("the file can be written");
    folder
}

/// A copy of Storvald's crate and of all of this repository that it uses, so that a
/// test can save in each of them. Returns the folder of Storvald's crate.
fn storvald_with_its_crates() -> PathBuf {
    const CRATES: [&str; 9] = ["gogo-edit", "gogo-text", "gogo-ui", "gogo-wgpu", "rinko", "rinko-player", "rinko-talk", "storvald", "turbodot"];
    let folders: [PathBuf; 9] = CRATES.map(|name| copy_of(&Path::new("crates").join(name), &format!("repository-crates/crates/{name}")));
    let folder: &Path = folders[0].ancestors().nth(2).expect("the copy's folder");
    let whole: String = std::fs::read_to_string(Path::new(REPOSITORY).join("Cargo.toml")).expect("the file is there");
    let members: String = format!("members = {:?}", CRATES.map(|name| format!("crates/{name}")));
    let lines: Vec<&str> = whole.lines().filter(|line| !line.starts_with("default-members")).map(|line| if line.starts_with("members") { members.as_str() } else { line }).collect();
    std::fs::write(folder.join("Cargo.toml"), lines.join("\n")).expect("the file can be written");
    std::fs::copy(Path::new(REPOSITORY).join("Cargo.lock"), folder.join("Cargo.lock")).expect("the file can be copied");
    folder.join("crates/storvald")
}

/// Storvald live in Storvald, with a project open in it. The folders of all it
/// works with are the test's.
struct OwnStorvald {
    live: LiveTemplate,
    /// Its data folder.
    data: PathBuf,
    /// The project that is open in it.
    project: PathBuf,
    /// Where its stand-in for `claude` is, and writes what it heard.
    programs: PathBuf,
}

impl OwnStorvald {
    fn run() -> OwnStorvald {
        let folder: PathBuf = storvald_folder();
        // As cargo, which its Rinko asks for the place.
        let target: PathBuf = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| folder.join("target"), PathBuf::from);
        OwnStorvald::run_in(folder, &target)
    }

    /// Runs the Storvald whose crate is in this folder. `target`: where cargo builds
    /// it.
    fn run_in(folder: PathBuf, target: &Path) -> OwnStorvald {
        let place: PathBuf = std::path::absolute(Path::new(env!("CARGO_TARGET_TMPDIR")).join("live_storvald")).expect("it is a path");
        let (data, project, claude, programs): (PathBuf, PathBuf, PathBuf, PathBuf) = (target.join("rinko/player/storvald/data"), place.join("Moon"), place.join("claude"), place.join("programs"));
        // Of the last run of this test.
        for old in [&data, &place] {
            let _ = std::fs::remove_dir_all(old);
        }
        for new in [&data, &project.join(".git"), &claude, &programs] {
            std::fs::create_dir_all(new).expect("the folder can be made");
        }
        storvald::sessions::make_session(&project, "2026-12-18-2214", "Moon base", "begun-in-a-terminal").expect("the folder can be made");
        let project_as_json: String = format!("{:?}", project.display().to_string());
        std::fs::write(data.join("tabs.json"), format!(r#"{{"picked":null,"projects":[{{"folder":{project_as_json}}}]}}"#)).expect("the file can be written");
        std::fs::copy(built("fake_claude"), programs.join(format!("claude{}", std::env::consts::EXE_SUFFIX))).expect("the file can be copied");
        let path = std::env::join_paths([programs.clone()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).expect("folders of a path");
        // SAFETY: as in `LiveTemplate::start`.
        unsafe {
            std::env::set_var("PATH", path);
            std::env::set_var("CLAUDE_CONFIG_DIR", claude);
        }
        OwnStorvald { live: LiveTemplate::run_in(folder, "storvald"), data, project, programs }
    }

    /// Red when the live one writes over the open tabs, the settings or the keeper
    /// of the Storvald that is in use, or of the one whose pane it is in.
    #[track_caller]
    fn check_folders(&self) {
        assert!(self.data.join("tabs.json").is_file(), "its own folder");
        assert!(!turbodot::app_data_dir(storvald::TITLE).exists(), "the folder of the one in use");
        let words: String = self.project.file_name().expect("it has a name").to_string_lossy().into_owned();
        for file in std::fs::read_dir(&self.live.place.data).expect("the folder is there").flatten() {
            let text: String = std::fs::read_to_string(file.path()).unwrap_or_default();
            assert!(file.file_name() != storvald::keeper::FILE_NAME && !text.contains(&words), "{}: {text}", file.path().display());
        }
    }
}

/// A function its window's hooks did not have is called after the save, a text
/// of its Rust changes, one of a page, and a picture.
///
/// Red when `turbodot::start_with_hooks` does not run live, when the live one has
/// the data folder of the Storvald in use, or when one of them does not show.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn storvald_itself_changes_while_it_runs() {
    let mut own: OwnStorvald = OwnStorvald::run();
    let live: &mut LiveTemplate = &mut own.live;
    let (mark, open, app): (RectEpx, RectEpx, RectEpx) = (live.rect_of("mark"), live.rect_of("openExisting"), live.rect_of("newApp"));
    live.change_and_look(mark, "icon/storvald.svg", "\"#FFFFFF\" fill-rule", "\"#FF0000\" fill-rule");
    live.change_and_look(open, "src/home_page.rs", "        HomePage::show_needed(host);\n    }\n\n    fn handle", "        HomePage::show_needed(host);\n        host.ui.set_text(NAMES.open_existing, \"Open Live\");\n    }\n\n    fn handle");
    live.change_and_look(open, "src/home_page.rs", "\"Open Live\"", "\"Open Again\"");
    live.change_and_look(app, "ui/home_page.gogo", "text=\"New App\"", "text=\"New Live App\"");
    let page: String = std::fs::read_to_string(live.folder.join("ui/home_page.gogo")).expect("the file is there");
    let typed: Duration = live.time_to_picture(app, |live| live.type_in("ui/home_page.gogo", Some(&page.replace("New Live App", "Typed App"))));
    println!("storvald: a typed page shows after {} ms", typed.as_millis());
    live.time_to_picture(app, |live| live.type_in("ui/home_page.gogo", None));
    live.change("src/lib.rs", "    /// Once the window shows: nothing of it slows the start down.", "    fn after_program_input(&mut self, cx: &mut turbodot::hooks::Cx<'_, AppState>) {\n        println!(\"the hooks hear the input on {} pages\", cx.program.depth());\n    }\n\n    /// Once the window shows: nothing of it slows the start down.");
    live.press_near_middle(0.0, 0.0);
    live.wait(TIME_TO_CHANGE, |live| live.lines().iter().any(|line| line.starts_with("the hooks hear the input on ")));
    let picture: Picture = live.wait(TIME_TO_CHANGE, |_| true);
    picture.save_png(&Path::new(REPOSITORY).join("target/pictures/live_storvald.png")).expect("the picture is saved");
    own.check_folders();
}

/// A save in a crate that cargo compiled for Storvald. It starts again once for that,
/// with the same project open, and shows the next save there while it runs.
///
/// Red when it comes back without its files, or starts again for each save.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn storvald_itself_shows_saves_in_gogo() {
    const ACCESS: &str = "../gogo-ui/src/access.rs";
    let folder: PathBuf = storvald_with_its_crates();
    let target: PathBuf = folder.ancestors().nth(2).expect("the copy's folder").join("target");
    // Then cargo compiles all crates at the start, also after an earlier run of this
    // test, which saved in one.
    let _ = std::fs::remove_dir_all(target.join("rinko/player"));
    let mut own: OwnStorvald = OwnStorvald::run_in(folder, &target);
    let live: &mut LiveTemplate = &mut own.live;
    live.ask_until("page", "Moon");

    let saved: Instant = Instant::now();
    live.edit(ACCESS, "\"{:indent$}{:?}\", \"\", node.role", "\"{:indent$}a {:?}\", \"\", node.role");
    while !live.ask("page newApp").is_ok_and(|answer| answer.contains("a Button")) {
        assert!(saved.elapsed() < TIME_TO_START, "{}", live.said());
    }
    println!("storvald: the first save in gogo-ui shows after {:.1} s", saved.elapsed().as_secs_f32());
    assert!(live.started_again().is_some_and(|restarted| restarted.why.contains("`gogo-ui`")), "{}", live.said());
    live.ask_until("page", "Moon");

    let saved: Instant = Instant::now();
    live.edit(ACCESS, "{:indent$}a {:?}", "{:indent$}the {:?}");
    live.ask_until("page newApp", "the Button");
    println!("storvald: the next one shows after {} ms", saved.elapsed().as_millis());
    assert_eq!(live.started_again(), None, "it goes on");
    own.check_folders();
}

impl Drop for OwnStorvald {
    /// Ends its keeper, and the programs in it: they would go on for a minute,
    /// and the next run of this test could not put its files in their place.
    fn drop(&mut self) {
        let programs: KeptPrograms = KeptPrograms::new(&self.data, KeeperStart::None);
        // Connects to the keeper, when there is one.
        programs.kept();
        programs.leave(true);
    }
}

/// The live one has a keeper of its own, which runs a chat and a terminal in it.
/// Both go on while its code changes, and when it starts again. The chat's page
/// shows while its program still starts.
///
/// Red when a live program cannot start itself again: its file alone has none of
/// the project's code. Or when its programs end with its window.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn storvald_itself_runs_a_chat_and_a_terminal() {
    let mut own: OwnStorvald = OwnStorvald::run();
    let live: &mut LiveTemplate = &mut own.live;
    live.tell("press Moon");
    let pressed: Instant = Instant::now();
    live.tell("press + New session");
    live.ask_until("page prompt", "Message Claude");
    println!("storvald: the first chat shows after {} ms", pressed.elapsed().as_millis());
    live.tell("type Hello, press send");
    live.ask_until("page talk", "1: I heard Hello.");
    println!("storvald: and answers after {} ms", pressed.elapsed().as_millis());

    let pressed: Instant = Instant::now();
    live.tell(r#"press "Earlier, 1", press Moon base"#);
    live.ask_until("page grid", "has the keyboard");
    println!("storvald: a terminal shows after {} ms", pressed.elapsed().as_millis());
    let heard: PathBuf = own.programs.join("heard.txt");
    let has_heard = |words: &str| std::fs::read_to_string(&heard).is_ok_and(|line| line == words);
    live.tell("type Go on, key Enter");
    live.wait(TIME_TO_CHANGE, |_| has_heard("Go on"));

    live.change("src/chat_page.rs", "chat.say(Message { words, pictures", "chat.say(Message { words: format!(\"{words} live\"), pictures");
    live.tell(r#"press "New session, idle""#);
    live.ask_until("page prompt", "Message Claude");
    live.tell("press prompt, type Again, press send");
    live.ask_until("page talk", "2: I heard Again live.");

    // The programs are the same: the chat's counts on.
    live.tell("start again");
    live.ask_until("page talk", "2: I heard Again live.");
    live.tell("press prompt, type More, press send");
    live.ask_until("page talk", "3: I heard More live.");
    live.tell(r#"press "Moon base, starting""#);
    live.ask_until("page grid", "has the keyboard");
    live.tell("type Once more, key Enter");
    live.wait(TIME_TO_CHANGE, |_| has_heard("Once more"));
    // It says so there when it does not find the pane, and opens a window.
    let log: String = std::fs::read_to_string(own.data.join("log.txt")).unwrap_or_default();
    assert!(!log.contains("TURBODOT_INSIDE"), "{log}");
    live.wait(TIME_TO_CHANGE, |_| true).save_png(&Path::new(REPOSITORY).join("target/pictures/live_storvald_chat.png")).expect("the picture is saved");
    own.check_folders();
}
