//! What a person does in a day beside edits inside of a file, with the
//! templates in the pane and the real Rinko: new pages, new crates, a
//! `Cargo.toml` with a mistake in it, another branch, Stop and Run live.
//!
//! For a person who works on Rinko, as `templates` is.

use super::templates::{LiveTemplate, REPOSITORY, TIME_TO_CHANGE, TIME_TO_START, last_number};
use super::*;

const SCORE_PAGE: &str = "// The best scores. Its code is `src/score_page.rs`.\nuses \"look.gogo\"\n\nView scorePage background=surface {\n    Column width=fill, height=fill, padding=24, spacing=16 {\n        gap fill\n        Label title text=\"Scores\", font_size=32, halign=center\n        Label best text=\"\", font_color=text_muted, halign=center\n        Button close .Quiet, text=\"Close\", halign=center, on:activate=Closed\n        gap fill\n    }\n}\n";

const SCORE_CODE: &str = r#"//! The best scores. Picture: `ui/score_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::score_page::{Handler, NAMES, PAGE};

pub struct ScorePage;

impl Page<AppState> for ScorePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.best, &format!("Best: {}", host.app.kept.presses));
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Closed => host.nav.back(),
        }
    }
}
"#;

/// Cargo is asked, and builds what is new.
const TIME_TO_ASK: Duration = Duration::from_secs(120);

impl LiveTemplate {
    fn write(&self, file: &str, text: &str) {
        let path: PathBuf = self.folder.join(file);
        std::fs::create_dir_all(path.parent().expect("it is in a folder")).expect("the folder can be made");
        std::fs::write(path, text).expect("the file can be written");
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.folder.join(file)).expect("the file is there")
    }

    fn mistakes(&self) -> Vec<storvald::live_run::Mistake> {
        self.drawn.program.app().live_run(&self.folder).expect("it runs").borrow().said().mistakes.clone()
    }

    /// Frames until the pane shows a mistake at this place, with these words.
    #[track_caller]
    fn wait_for_mistake(&mut self, file: &str, line: u32, words: &str) {
        self.wait(TIME_TO_ASK, |live| live.mistakes().iter().any(|one| one.file.ends_with(file) && one.line == line && one.text.contains(words)));
    }

    #[track_caller]
    fn wait_until_mended(&mut self) {
        self.wait(TIME_TO_ASK, |live| live.mistakes().is_empty() && !shows(&live.drawn.program, LIVE.mistakes));
    }

    /// The program's picture with a star of this color in it.
    #[track_caller]
    fn star(&mut self, name: &str, before: &[[u8; 4]], color: [u8; 3]) -> Vec<[u8; 4]> {
        let has_star = |picture: &[[u8; 4]]| picture.iter().filter(|pixel| pixel.iter().zip(color).all(|(it, wanted)| it.abs_diff(wanted) < 3)).count() > 200;
        let mut shown: Vec<[u8; 4]> = self.picture(name, before);
        if !has_star(&shown) {
            // Its box can be there some frames before it.
            shown = self.picture(name, &shown);
        }
        assert!(has_star(&shown), "{name}: the star is not there");
        shown
    }

    /// Frames until Rinko is done with what changed in `Cargo.toml`.
    #[track_caller]
    fn wait_for_crates(&mut self) {
        let waits = |live: &LiveTemplate| live.drawn.program.app().live_run(&live.folder).is_some_and(|run| run.borrow().said().changes_wait.is_some());
        self.wait(TIME_TO_CHANGE, waits);
        self.wait(TIME_TO_ASK, |live| !waits(live));
    }
}

/// Files of a run before that the template has not.
fn forget(name: &str, files: &[&str]) {
    for file in files {
        _ = std::fs::remove_file(Path::new(REPOSITORY).join("target/live-templates").join(name).join(file));
    }
}

/// Red when a page, a crate or another branch needs the person to press
/// **Run live** again, or the pane does not say what is wrong and where.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn a_day_with_the_app_template() {
    forget("day", &["src/score_page.rs", "ui/score_page.gogo", "Cargo.lock"]);
    let mut app: LiveTemplate = LiveTemplate::run("turbodot-app", "day");
    let start: Vec<[u8; 4]> = app.picture("start", &[]);
    app.press_near_middle(0.0, 43.0);
    let pressed: Vec<[u8; 4]> = app.picture("pressed", &start);
    let branch: Vec<(&str, String)> = ["src/lib.rs", "src/home_page.rs", "ui/home_page.gogo"].map(|file| (file, app.read(file))).into();

    // A new page, and a button that opens it.
    app.write("ui/score_page.gogo", SCORE_PAGE);
    app.write("src/score_page.rs", SCORE_CODE);
    app.edit("src/lib.rs", "pub mod kept;", "pub mod kept;\npub mod score_page;");
    app.edit("ui/home_page.gogo", "            Button press .Main,", "            Button scores text=\"Scores\", halign=center, on:activate=ScoresOpened\n            Button press .Main,");
    app.change("src/home_page.rs", "            Handler::UpdatePressed =>", "            Handler::ScoresOpened => host.nav.go(crate::score_page::ScorePage),\n            Handler::UpdatePressed =>");
    app.wait_until_mended();
    let button: Vec<[u8; 4]> = app.picture("scores_button", &pressed);
    app.press_near_middle(0.0, 18.0);
    let scores: Vec<[u8; 4]> = app.picture("scores", &button);

    // A mistake in the page says where.
    app.edit("ui/score_page.gogo", "font_size=32", "font_sise=32");
    app.wait_for_mistake("ui/score_page.gogo", 7, "font_sise");
    app.edit("ui/score_page.gogo", "font_sise=32", "font_size=48");
    app.wait_until_mended();
    app.picture("scores_larger", &scores);

    // Another branch, and back: the page is open all the time.
    let mine: Vec<(&str, String)> = branch.iter().map(|(file, _)| (*file, app.read(file))).collect();
    branch.iter().for_each(|(file, text)| app.write(file, &text.replace("\"Pressed once\"", "\"Pressed one time\"")));
    std::fs::remove_file(app.folder.join("src/score_page.rs")).expect("it is there");
    app.wait(TIME_TO_CHANGE, |live| live.mistakes().is_empty() && !live.said().contains("Failed"));
    mine.iter().for_each(|(file, text)| app.write(file, text));
    app.write("src/score_page.rs", SCORE_CODE);
    app.change("src/home_page.rs", "\"Pressed once\"", "\"Pressed 1 time\"");
    app.wait_until_mended();
    assert_eq!(app.started_again(), None);
    app.picture("branch_and_back", &scores);

    // A crate more, with a mistake first.
    app.edit("Cargo.toml", "log = \"0.4\"", "itoa = = \"1\"\nlog = \"0.4\"");
    app.wait_for_mistake("Cargo.toml", 10, "extra `=`");
    app.edit("Cargo.toml", "itoa = = \"1\"", "itoa = \"1\"");
    app.wait_for_crates();
    app.wait_until_mended();
    assert!(app.started_again().is_some_and(|again| again.why.contains("it uses `itoa` now")), "{}", app.said());
    app.edit("src/home_page.rs", "\"Pressed 1 time\".to_string()", "format!(\"Pressed {} time\", itoa::Buffer::new().format(1))");
    app.wait(TIME_TO_CHANGE, |live| live.last_change().is_some());
    app.wait_until_mended();

    // Stop, a save, and Run live.
    press(&mut app.drawn.program, LIVE.stop);
    app.write("src/kept.rs", &format!("{}\n// Saved while nothing ran.\n", app.read("src/kept.rs")));
    app.wait(TIME_TO_CHANGE, |live| now(&live.drawn.program) == "App stopped");
    press(&mut app.drawn.program, LIVE.start_again);
    app.wait(TIME_TO_START, |live| live.is_up_to_date() && live.mistakes().is_empty());
}

/// Red when code that moves, a crate of one's own, or a change in every file at
/// once costs the running game what it holds.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn a_day_with_the_game_template() {
    forget("day_game", &["src/numbers.rs", "src/game/mod.rs", "src/game/star.rs", "rules/src/lib.rs", "Cargo.lock"]);
    let mut game: LiveTemplate = LiveTemplate::run("turbodot-game", "day_game");
    let missed = |live: &LiveTemplate| last_number(&live.lines(), "missed ").unwrap_or_default();
    game.change("src/game.rs", "pub const MISSES_LEFT: u32 = 3;", "pub const MISSES_LEFT: u32 = 100_000;");
    game.change("src/game_page.rs", "            self.show_numbers(host);\n        }\n    }", "            self.show_numbers(host);\n            println!(\"missed {} of\", self.game.missed);\n        }\n    }");
    game.wait(TIME_TO_CHANGE, |live| missed(live) >= 1);

    // A module becomes a folder with a second file: by renaming, then by hand.
    std::fs::create_dir_all(game.folder.join("src/game")).expect("the folder can be made");
    std::fs::rename(game.folder.join("src/game.rs"), game.folder.join("src/game/mod.rs")).expect("it can be renamed");
    let star: &str = "/// One that falls. Both are part of the page: 0.0 to 1.0.\n#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Star {\n    pub x: f32,\n    pub y: f32,\n}\n";
    let rules: String = game.read("src/game/mod.rs");
    let at: usize = rules.find("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Star {").expect("the star is there");
    let end: usize = at + rules[at..].find("}\n").expect("it ends") + 2;
    game.write("src/game/star.rs", star);
    game.write("src/game/mod.rs", &format!("{}mod star;\n\npub use star::Star;\n{}", &rules[..at], &rules[end..]));
    game.wait_until_mended();
    game.change("src/game_page.rs", "println!(\"missed {} of\", self.game.missed);", "println!(\"missed {} stars {}\", self.game.missed, self.game.stars.len());");
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "stars ").is_some());
    let before: u32 = missed(&game);
    assert!(before >= 1 && game.started_again().is_none(), "{}", game.said());

    // A crate of one's own.
    game.write("rules/Cargo.toml", "[package]\nname = \"rules\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    game.write("rules/src/lib.rs", "//! What a star is worth.\n\npub fn points(missed: u32) -> u32 {\n    missed * 10\n}\n");
    game.edit("Cargo.toml", "log = \"0.4\"", "rules = { path = \"rules\" }\nlog = \"0.4\"");
    game.wait_for_crates();
    game.wait_until_mended();
    assert!(game.started_again().is_none() && missed(&game) >= before, "{}", game.said());
    game.change("src/game_page.rs", "println!(\"missed {} stars {}\", self.game.missed, self.game.stars.len());", "println!(\"missed {} points {}\", self.game.missed, rules::points(self.game.missed));");
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "points ").is_some_and(|points| points >= before * 10));
    game.edit("rules/src/lib.rs", "missed * 10", "missed * 1000");
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "points ").is_some_and(|points| points >= before * 1000));

    // A name in every file, then a formatter over all of them.
    for file in ["src/game/mod.rs", "src/game_page.rs"] {
        game.write(file, &game.read(file).replace("MISSES_LEFT", "MOST_MISSED"));
    }
    game.wait_until_mended();
    // WARNING: not `--all`. That formats TurboDot in this repository too.
    let formatted = Command::new("cargo").args(["fmt", "-p", "my-project", "-p", "rules"]).current_dir(&game.folder).status().expect("cargo starts");
    assert!(formatted.success(), "rustfmt reads the source");
    let text: String = game.read("src/game_page.rs");
    let line: usize = text.find("println!(").expect("the line is there");
    game.write("src/game_page.rs", &format!("{}println!(\"formatted {{}}\", self.game.missed);\n            {}", &text[..line], &text[line..]));
    game.wait(TIME_TO_CHANGE, |live| last_number(&live.lines(), "formatted ").is_some_and(|missed| missed >= before));
    assert!(game.mistakes().is_empty() && game.started_again().is_none(), "{}", game.said());
}

/// Red when a page shows the font it had, an empty box in the place of a picture
/// that was just made, or the picture its file had before; or when nothing says
/// that a picture isn't there or can't be read.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn a_new_font_and_a_new_picture_show() {
    forget("day_look", &["assets/star.svg", "assets/moon.png", "assets/Mono.ttf"]);
    let mut app: LiveTemplate = LiveTemplate::run("turbodot-app", "day_look");
    let start: Vec<[u8; 4]> = app.picture("start", &[]);
    let mono: PathBuf = Path::new(REPOSITORY).join("crates/storvald/assets/Roboto Mono Regular.ttf");
    std::fs::copy(mono, app.folder.join("assets/Mono.ttf")).expect("the font can be copied");
    app.edit("ui/look.gogo", "font = \"res://assets/Roboto Regular.ttf\"", "font = \"res://assets/Mono.ttf\"");
    let font: Vec<[u8; 4]> = app.picture("font", &start);
    app.write("assets/star.svg", &star("#FF00AA"));
    app.edit("ui/home_page.gogo", "            Label presses", "            Image star source=\"res://assets/star.svg\", width=64, height=64, halign=center\n            Label presses");
    let pink: Vec<[u8; 4]> = app.star("picture", &font, [0xFF, 0x00, 0xAA]);
    app.write("assets/star.svg", &star("#00FFAA"));
    let green: Vec<[u8; 4]> = app.star("other_picture", &pink, [0x00, 0xFF, 0xAA]);

    // The page is saved before its picture, and the first file is no picture.
    app.edit("ui/home_page.gogo", "res://assets/star.svg", "res://assets/moon.png");
    let line: u32 = app.read("ui/home_page.gogo").lines().position(|line| line.contains("moon.png")).expect("just written") as u32 + 1;
    app.wait_for_mistake("ui/home_page.gogo", line, "`res://assets/moon.png` not found");
    app.write("assets/moon.png", "words");
    app.wait_for_mistake("assets/moon.png", 1, "no picture can be read");
    let moon: PathBuf = Path::new(REPOSITORY).join("crates/turbodot/tests/live_page/moon.png");
    std::fs::copy(moon, app.folder.join("assets/moon.png")).expect("the picture can be copied");
    app.wait_until_mended();
    app.picture("mended_picture", &green);
    assert_eq!(app.started_again(), None);
}

fn star(color: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path fill=\"{color}\" d=\"M12 2l3 7h7l-5.5 5 2 8L12 17l-6.5 5 2-8L2 9h7z\"/></svg>\n")
}
