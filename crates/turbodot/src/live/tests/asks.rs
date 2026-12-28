//! `rinko ask`, with no Rinko and no window: the test asks, and does the loop's
//! part.

use std::cell::RefCell;
use std::path::PathBuf;

use gogo_ui::Mods;
use rinko_player::Asked;

use super::*;
use crate::NoHooks;
use crate::android::PlatformEvent;
use crate::hooks::Cx;
use crate::live::ask::{Asks, ForLoop};
use crate::live::hooks::LiveHooks;
use crate::start::tests::{hand_asks, live_loop, take_live_news};
use crate::{FileOnlyPage, PageWithFiles};

const FORM: &str = r#"
View formPage padding=10 {
    Column card width=200, height=hug, spacing=10 {
        Label title text="Note 1", height=20
        Input noteText text="", placeholder_text="What to remember", width=200, height=30
        Check urgent width=200, height=30 { Label text="Urgent" }
        Button save text="Save it", width=60, height=30
        Button drop text="Drop", width=60, height=30, disabled=true
        Label unsaved text="Not saved", visibility=gone
        List noteList width=200, height=60 {
            empty { Label text="No notes yet" }
            repeat notes as $note by $note.key {
                ListItem width=fill, height=40 {
                    Label text=$note.text
                    Button remove text="Remove", width=60, height=20
                }
            }
        }
        Surface sky draw=commands, width=200, height=20
    }
}
"#;

type Answer = Result<String, String>;

/// A program that runs live, and who asks it.
struct Asker {
    program: Program<LiveApp>,
    asks: Asks,
    /// What is asked, and what came back.
    asked: Rc<RefCell<Vec<Asked>>>,
    answers: Rc<RefCell<Vec<(u32, Answer)>>>,
    /// What the loop was asked to draw.
    pictures: Vec<PathBuf>,
    /// The pages move all the time, as a game's do.
    is_a_game: bool,
    /// Where who asks works.
    folder: String,
}

impl Asker {
    fn of(program: Program<LiveApp>) -> Asker {
        let asked: Rc<RefCell<Vec<Asked>>> = Rc::default();
        let answers: Rc<RefCell<Vec<(u32, Answer)>>> = Rc::default();
        let (from, to) = (asked.clone(), answers.clone());
        let asks: Asks = Asks::new(move || from.borrow_mut().pop(), move |number, answer| to.borrow_mut().push((number, answer)));
        Asker { program, asks, asked, answers, pictures: Vec::new(), is_a_game: false, folder: "/games".to_string() }
    }

    /// The form, with three made-up notes.
    fn on_the_form() -> Asker {
        let compiled = gogo_ui::compile(FORM, &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let no_folders: [&std::path::Path; 0] = [];
        let page: FileOnlyPage = FileOnlyPage::with_files(PageWithFiles::read(compiled, &no_folders)).with_sample_rows(3);
        let program: Program<AppState> = Program::new(&ui::BUILT, AppState { presses: 0, drops: Rc::default() }, page).expect("the form can be shown");
        set_functions(Some(AppFunctions::of::<AppState>()));
        let_code_run();
        let mut asker: Asker = Asker::of(live_program(program));
        frame(&mut asker.program);
        asker
    }

    /// Asks, and draws frames until the answer is there. Returns it.
    fn ask(&mut self, words: &[&str]) -> Answer {
        self.asked.borrow_mut().push(Asked { number: 7, words: words.iter().map(|word| word.to_string()).collect(), folder: self.folder.clone() });
        for _ in 0..1000 {
            let is_moving: bool = frame(&mut self.program) || self.is_a_game;
            if self.asks.is_busy(&mut self.program) {
                match self.asks.go_on(&mut self.program, is_moving, true) {
                    Some(ForLoop::Key(key, mods)) => self.program.key(key, mods),
                    Some(ForLoop::Text(text)) => _ = self.program.end_compose(&text),
                    Some(ForLoop::Picture(file)) => {
                        self.pictures.push(file);
                        self.asks.picture_saved(Ok((480, 800)));
                    }
                    Some(ForLoop::Pressed) | None => {}
                }
            }
            if let Some((number, answer)) = self.answers.borrow_mut().pop() {
                assert_eq!(number, 7);
                return answer;
            }
            if self.is_a_game {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        panic!("no answer to {words:?}");
    }

    fn told(&mut self, words: &[&str]) -> String {
        self.ask(words).unwrap_or_else(|why| panic!("{words:?}: {why}"))
    }

    fn refused(&mut self, words: &[&str]) -> String {
        self.ask(words).expect_err("it can't be done")
    }
}

/// Each box that says something, with its name, what it says and where it is,
/// under the named ones it is in.
#[test]
fn a_page_is_told_in_short_lines() {
    let mut asker = Asker::on_the_form();
    let page: String = asker.told(&["page"]);
    let lines: Vec<&str> = page.lines().collect();
    assert_eq!(
        lines[..8],
        [
            "formPage Page 0,0 480x800",
            " card 10,10 200x280",
            // A drawing says nothing, and is there: a game is one.
            "  sky 10,270 200x20",
            "  title Text \"Note 1\" 10,10 200x20",
            "  noteText Field \"Note 1\" \"\" 10,40 200x30",
            "  urgent Check \"Urgent\" off 10,80 200x30",
            "  save Button \"Save it\" 10,120 60x30",
            "  drop Button \"Drop\" disabled 10,160 60x30",
        ],
        "{page}"
    );
    assert!(lines[8].starts_with("  noteList ") && page.contains("\n    notes/1/remove Button \"Remove\" 10,240 60x20\n"), "{page}");
    assert!(!page.contains("unsaved"), "it does not show: {page}");
    assert_eq!(asker.told(&["page", "save"]), "save Button \"Save it\" 10,120 60x30");
}

/// A press, letters and a key do what the person's do, and the next look at the
/// page shows it.
#[test]
fn a_press_and_letters_reach_the_page() {
    let mut asker = Asker::on_the_form();
    assert_eq!(asker.told(&["press", "urgent"]), "Pressed urgent.");
    assert!(asker.told(&["page", "urgent"]).starts_with("urgent Check \"Urgent\" on "));
    assert_eq!(asker.refused(&["type", "Milk"]), "Nothing here takes letters now. Press a field first.");
    asker.told(&["press", "noteText"]);
    assert_eq!(asker.told(&["type", "Milk,", "eggs"]), "Typed \"Milk, eggs\".");
    assert_eq!(asker.told(&["key", "backspace"]), "Pressed backspace.");
    let field: String = asker.told(&["page", "noteText"]);
    assert!(field.contains("\"Milk, egg\"") && field.ends_with(" has the keyboard"), "{field}");
    // By the words on it, and by its place.
    asker.told(&["press", "urgent"]);
    asker.told(&["press", "URGENT"]);
    assert!(asker.told(&["page", "urgent"]).contains(" on "));
    asker.told(&["press", "20,95"]);
    assert!(asker.told(&["page", "urgent"]).contains(" off "));
}

/// What can't be done says why, with what there is instead.
#[test]
fn what_cannot_be_done_says_why() {
    let mut asker = Asker::on_the_form();
    assert_eq!(asker.refused(&["press", "send"]), "Nothing here is called `send`. There is sky, noteText, urgent, save, drop, \"Text 1\", notes/0/remove, \"Text 2\", notes/1/remove, \"Text 3\", notes/2/remove.");
    assert_eq!(asker.told(&["press", "sky"]), "Pressed sky.");
    assert_eq!(asker.refused(&["press", "drop"]), "`drop` is disabled.");
    assert_eq!(asker.refused(&["press", "unsaved"]), "`unsaved` is on the page and does not show.");
    assert_eq!(asker.refused(&["press", "remove"]), "3 boxes are called `remove`: notes/0/remove, notes/1/remove, notes/2/remove.");
    assert_eq!(asker.told(&["press", "notes/2/remove"]), "Pressed notes/2/remove.");
    assert!(asker.refused(&["dance"]).starts_with("`dance` is nothing this program knows. There is `page`"));
    assert!(asker.refused(&["key", "Enterr"]).starts_with("`Enterr` is no key."));
    assert!(asker.refused(&["key", "Win+S"]).starts_with("`Win` is no key that is held"));
    assert_eq!(asker.refused(&["picture", "look.jpg"]), "`picture look.jpg`: name a .png file.");
}

/// A picture goes to a place from the folder of who asked.
#[test]
fn a_picture_goes_where_the_asker_is() {
    let mut asker = Asker::on_the_form();
    assert_eq!(asker.told(&["picture", "target/look.png"]), "target/look.png (480x800)");
    assert_eq!(asker.pictures, [PathBuf::from("/games").join("target/look.png")]);
}

/// A dialog that opens.
struct Opens;

impl Code for Opens {
    type Handler = Pressed;
    fn handle(_caught: &mut u32, host: &mut Host<'_, AppState>, _handler: Pressed) {
        host.nav.go(GamePage::<Dialog>::NEW);
    }
}

/// A press that opens a page says so once it is there. A drawing, which a
/// reader can't press, hears a click.
#[test]
fn a_press_says_which_page_it_opened() {
    let (program, _) = started::<Opens>();
    let mut asker = Asker::of(program);
    let name: String = asker.program.ui().page.str(asker.program.ui().page.nodes[NAMES.grid.index()].name).to_string();
    let said: String = asker.told(&["press", &name]);
    assert!(said.starts_with(&format!("Pressed {name}. Now on ")), "{said}");
}

/// A game never rests: a press is answered all the same, and a look right away.
#[test]
fn a_program_that_always_moves_answers() {
    let mut asker = Asker::on_the_form();
    asker.is_a_game = true;
    asker.told(&["page"]);
    let begun = std::time::Instant::now();
    asker.told(&["press", "urgent"]);
    assert!((400..2000).contains(&begun.elapsed().as_millis()), "{:?}", begun.elapsed());
    let begun = std::time::Instant::now();
    asker.told(&["page"]);
    assert!(begun.elapsed().as_millis() < 300, "{:?}", begun.elapsed());
}

/// Hooks that make each frame longer than frames keep coming after an input.
struct TakesLong;

impl Hooks<AppState> for TakesLong {
    type GpuStart = NoHooks;

    fn gpu_start(&mut self) -> NoHooks {
        NoHooks
    }

    fn platform_events(&mut self, _cx: &mut Cx<'_, AppState>, _events: &[PlatformEvent]) {
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

/// The loop draws on until it has answered, however long a frame takes.
///
/// Red when it draws on for a while only: on a busy PC the letters were typed,
/// then the program slept, and who asked heard that it does not answer.
#[test]
fn the_loop_sleeps_once_it_has_answered() {
    let Asker { program, asks, asked, answers, .. } = Asker::of(started::<Opens>().0);
    let mut app = live_loop(program, LiveHooks::of::<AppState, TakesLong>(TakesLong));
    hand_asks(&mut app, asks);
    while !app.debug_is_waiting() {
        app.debug_redraw();
    }
    asked.borrow_mut().push(Asked { number: 7, words: ["key", "F5"].map(str::to_string).to_vec(), folder: "/games".to_string() });
    app.debug_redraw();
    while answers.borrow().is_empty() {
        assert!(!app.debug_is_waiting(), "nothing would wake it");
        app.debug_redraw();
    }
    assert_eq!(answers.take(), [(7, Ok("Pressed F5.".to_string()))]);
}

/// A question for a place is answered while the program sleeps, and it sleeps on.
///
/// Red when it draws a frame for one: Storvald asks again where the boxes are for
/// each new picture, so the program drew without end with the mouse at rest.
#[test]
fn a_question_for_a_place_draws_no_frame() {
    let Asker { program, asks, asked, answers, .. } = Asker::of(started::<Opens>().0);
    let mut app = live_loop(program, LiveHooks::of::<AppState, NoHooks>(NoHooks));
    hand_asks(&mut app, asks);
    while !app.debug_is_waiting() {
        app.debug_redraw();
    }
    let mut needs_frame = |words: &[&str]| {
        asked.borrow_mut().push(Asked { number: 7, words: words.iter().map(|word| word.to_string()).collect(), folder: "/games".to_string() });
        take_live_news(&mut app)
    };
    assert!(!needs_frame(&["at", "10,10"]) && !needs_frame(&["at", "here"]));
    assert_eq!(answers.take().len(), 2);
    assert!(needs_frame(&["key", "F5"]));
}

/// While the project's code is stopped by a panic, the page can be read, with
/// the box that says why, and a press says that nothing hears it.
#[test]
fn code_that_panicked_is_not_pressed() {
    let (program, _) = started::<Panics<1>>();
    let mut asker = Asker::of(program);
    let name: String = asker.program.ui().page.str(asker.program.ui().page.nodes[NAMES.grid.index()].name).to_string();
    asker.told(&["press", &name]);
    assert!(asker.told(&["page"]).contains("no star number"), "the box over the page is told too");
    assert!(asker.refused(&["press", &name]).contains("until your next change"));
    asker.program.key(gogo_ui::Key::Enter, Mods::NONE);
}

/// `at` a place names the line that places a widget first, then the others
/// there, from the top box down. `at` a line tells where its boxes are. While the
/// file has a mistake, the page shows an older text.
#[test]
fn a_place_is_told_with_the_lines_that_wrote_it() {
    let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_at_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("ui")).expect("the folder can be made");
    let save = |file: &str, text: &str| std::fs::write(folder.join("ui").join(file), text).expect("the file can be written");
    let own: &str = include_str!("../../../tests/loop_page/loop_test_page.gogo");
    let line_of = |text: &str, words: &str| text.lines().position(|line| line.contains(words)).expect("the text has it") + 1;
    let with_tile: String = format!("uses \"parts.gogo\"\n{}", own.replace("        gap 120\n", "        Tile first width=200, height=60\n        Tile second width=200, height=40\n"));
    save("parts.gogo", "widget Tile {\n    Row {\n        Button go text=\"Go\", width=80, height=40\n    }\n}\n");
    save("loop_test_page.gogo", &with_tile);

    let (mut program, _) = started::<Panics<1>>();
    program.follow_page_files_in(&folder.join("ui"));
    let mut asker: Asker = Asker::of(program);
    asker.folder = folder.display().to_string();
    (0..3).for_each(|_| _ = frame(&mut asker.program));

    let placed: String = format!("ui/loop_test_page.gogo:{} Row first 8,8 200x60", line_of(&with_tile, "Tile first"));
    let at_button: String = asker.told(&["at", "20,20"]);
    let lines: Vec<&str> = at_button.lines().collect();
    assert_eq!(lines[..3], [placed.as_str(), "ui/parts.gogo:3 Button first/go 8,8 80x40, 1 of 2", "ui/parts.gogo:2 Row first 8,8 200x60, 1 of 2"], "{at_button}");
    assert_eq!(asker.told(&["at", "150,20"]).lines().next(), Some(placed.as_str()), "the widget, where its row is empty");
    let field: String = asker.told(&["at", "20,130"]);
    assert_eq!(field.lines().next(), Some(format!("ui/loop_test_page.gogo:{} Input field 8,124 320x40", line_of(&with_tile, "Input field")).as_str()), "{field}");
    assert_eq!(asker.refused(&["at", "here"]), "`at here`: name a place, as `at 120,300`, or a line, as `at ui/menu.gogo:12`.");
    assert_eq!(asker.refused(&["at", "9000,20"]), "Nothing is at 9000,20.");
    assert_eq!(asker.told(&["at", "ui/parts.gogo:3"]), "ui/parts.gogo:3 Button first/go 8,8 80x40, 1 of 2\nui/parts.gogo:3 Button second/go 8,76 80x40, 2 of 2");
    let first: String = format!("ui/loop_test_page.gogo:{}", line_of(&with_tile, "Tile first"));
    assert_eq!(asker.told(&["at", &first]), placed);
    assert_eq!(asker.refused(&["at", "ui/parts.gogo:9"]), "Line 9 of `ui/parts.gogo` makes no box of an open page.");
    asker.program.set_px_per_epx(gogo_ui::PxPerEpx(1.5));
    (0..3).for_each(|_| _ = frame(&mut asker.program));
    let in_pixels: String = asker.told(&["at", "30,195", "px"]);
    assert_eq!(in_pixels.lines().next(), Some(format!("ui/loop_test_page.gogo:{} Input field 12,186 480x60 px", line_of(&with_tile, "Input field")).as_str()), "{in_pixels}");
    assert_eq!(asker.refused(&["at", "9000,20px"]), "Nothing is at 9000,20 px.");
    assert_eq!(asker.told(&["at", &first, "px"]), format!("{first} Row first 12,12 300x90 px"));
    asker.program.set_px_per_epx(gogo_ui::PxPerEpx(1.0));
    (0..3).for_each(|_| _ = frame(&mut asker.program));

    save("loop_test_page.gogo", &with_tile.replace("        Tile first", "\n\n        Til first"));
    assert_eq!(asker.told(&["at", "20,20"]), at_button, "the lines of the text the page shows");
    assert_eq!(asker.refused(&["at", &first]), "The app shows an older text of its pages: a file of theirs has a mistake now.");
    let mut asker: Asker = Asker::of(asker.program);
    assert_eq!(asker.told(&["at", "20,20"]), "Button first/go 8,8 80x40", "nobody read that text while it was in the file");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The page of a layer with nothing to show: all it has but its outermost boxes
/// is gone.
struct ShowsNothing;

impl Code for ShowsNothing {
    type Handler = Pressed;
    fn loaded(_caught: &mut u32, host: &mut Host<'_, AppState>) {
        for node in [NAMES.field, NAMES.lazy_picture, NAMES.second_field, NAMES.notes, NAMES.words] {
            host.ui.set_visible(node, false);
        }
        host.ui.set_visible(NAMES.grid, false);
    }
}

/// Red when a layer whose empty outermost box covers the window is told before
/// the box of the page under it: Storvald's Pick outlines the whole window, and
/// no box of the page.
#[test]
fn a_layer_that_shows_nothing_at_a_place_is_told_after_the_page_under_it() {
    let (mut program, _) = started::<Panics<1>>();
    as_the_projects(&mut program).add_layer(GamePage::<ShowsNothing>::NEW);
    program.follow_page_files_unless_followed();
    let mut asker: Asker = Asker::of(program);
    asker.folder = ui::BUILT.folder.to_string();
    (0..3).for_each(|_| _ = frame(&mut asker.program));

    let own: &str = include_str!("../../../tests/loop_page/loop_test_page.gogo");
    let line_of = |words: &str| own.lines().position(|line| line.contains(words)).expect("the page has it") + 1;
    let at_field: String = asker.told(&["at", "20,150"]);
    let lines: Vec<&str> = at_field.lines().collect();
    assert_eq!(lines.first(), Some(&format!("loop_test_page.gogo:{} Input field 8,136 320x40", line_of("Input field")).as_str()), "{at_field}");
    let outermost: String = format!("loop_test_page.gogo:{} View loopTestPage ", line_of("View loopTestPage"));
    assert_eq!(lines.iter().filter(|line| line.starts_with(&outermost)).count(), 2, "the layer's boxes are told too: {at_field}");
}

/// Red when a program whose code asks for no page files (`Program::new` alone)
/// names no line for a box after the loop's first look at Rinko's news: Storvald's
/// Pick outlines no box of such a program and opens no line.
#[test]
fn a_program_that_asked_for_no_page_files_names_lines() {
    let mut asker: Asker = Asker::of(started::<Panics<1>>().0);
    asker.folder = ui::BUILT.folder.to_string();
    assert_eq!(asker.told(&["at", "20,150"]).lines().next(), Some("Input field 8,136 320x40"), "its code follows no file");
    asker.program.follow_page_files_unless_followed();
    (0..3).for_each(|_| _ = frame(&mut asker.program));

    let own: &str = include_str!("../../../tests/loop_page/loop_test_page.gogo");
    let line: usize = own.lines().position(|line| line.contains("Input field")).expect("the page has the field") + 1;
    assert_eq!(asker.told(&["at", "20,150"]).lines().next(), Some(format!("loop_test_page.gogo:{line} Input field 8,136 320x40").as_str()));
}
