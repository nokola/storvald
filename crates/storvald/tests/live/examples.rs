//! Programs that look the same live as built by cargo, to the pixel, whatever a
//! person does in them: both hear the same keys, and after each group of them
//! their pictures are compared.
//!
//! Red when live code computes, lays out or hands on anything else than what
//! rustc makes of the same source. The two pictures that differ are in
//! `target/pictures`: `built_<name>_<step>.png` and `live_<name>_<step>.png`.

use std::cell::Cell;

use super::*;

/// A program that still moves after so many moves without end. A game of the
/// game template takes 280, and no page of the tour more than 80. Not in
/// seconds: a busy PC draws fewer frames in each.
const FRAMES_TO_REST: u32 = 2_000;

/// What a program shows after a step. `None`: it moves without end.
type Shown = Option<Vec<[u8; 4]>>;

impl LiveTemplate {
    /// Presses the keys of each step, and takes a picture once the program has
    /// shown all it did for them. The first one is of the start.
    fn play(mut self, steps: &[Vec<Key>]) -> Vec<Shown> {
        self.move_mouse_away();
        let first: Shown = self.picture_at_rest(0);
        // So that the page has the keyboard.
        self.press_at(self.corner());
        let rest = steps.iter().enumerate().map(|(index, keys)| {
            for key in keys {
                self.drawn.program.key(*key, Mods::NONE);
                frame(&mut self.drawn.program);
            }
            self.picture_at_rest(index + 1)
        });
        [first].into_iter().chain(rest.collect::<Vec<Shown>>()).collect()
    }

    fn picture_at_rest(&mut self, step: usize) -> Shown {
        let frames: Cell<u32> = Cell::new(0);
        let picture: Picture = self.wait(TIME_TO_START, |live| {
            frames.update(|count| count + 1);
            is_at_rest(&live.drawn.program) || frames.get() == FRAMES_TO_REST
        });
        picture.save_png(&Path::new(REPOSITORY).join(format!("target/pictures/{}_{step}.png", self.name))).expect("the picture is saved");
        is_at_rest(&self.drawn.program).then(|| part_of(&picture, live_rect(&self.drawn.program, LIVE.app)))
    }
}

/// Says which steps show something else, and what was done there.
#[track_caller]
fn assert_same(built: &[Shown], live: &[Shown], steps: &[Vec<Key>]) {
    let differ = |(index, (built, live)): (usize, (&Shown, &Shown))| match (built, live) {
        (Some(built), Some(live)) if built != live => Some(format!("step {index}: {} pixels", built.iter().zip(live).filter(|(built, live)| built != live).count())),
        (None, Some(_)) | (Some(_), None) => Some(format!("step {index}: one of the two moves without end")),
        _ => None,
    };
    let all: Vec<String> = built.iter().zip(live).enumerate().filter_map(differ).collect();
    assert!(all.is_empty(), "{all:#?}\nthe steps: {steps:?}");
    let (resting, different): (usize, usize) = (built.iter().flatten().count(), different(built));
    println!("{} pictures, {different} of them different: all {resting} that rest are the same", built.len());
}

/// How many different pictures there are. Few of them: the keys did nothing.
fn different(shown: &[Shown]) -> usize {
    shown.iter().flatten().collect::<std::collections::HashSet<_>>().len()
}

/// What stands in for this repository around the copies of its examples.
const AROUND: &str = "target/live-templates/repository";

/// A copy of one of this repository's examples, with what it takes from around
/// it.
///
/// Needed because Storvald writes a `.gitignore` into a project it opens.
fn example_folder(name: &str) -> PathBuf {
    copy_of(Path::new("assets/Fonts"), "repository/assets/Fonts");
    let folder: PathBuf = copy_of(&Path::new("examples").join(name), &format!("repository/examples/{name}"));
    let read = |file: &str| std::fs::read_to_string(Path::new(REPOSITORY).join(file)).expect("the file is there");
    let write = |file: &str, text: String| std::fs::write(Path::new(REPOSITORY).join(AROUND).join(file), text).expect("the file can be written");
    let crates: String = std::path::absolute(Path::new(REPOSITORY).join("crates")).expect("it is there").display().to_string().replace('\\', "/");
    let manifest: String = format!("examples/{name}/Cargo.toml");
    write(&manifest, read(&manifest).replace("\"../../crates/", &format!("\"{crates}/")));
    let of_all: String = read("Cargo.toml");
    let members: &str = of_all.lines().find(|line| line.starts_with("members = ")).expect("the repository is a workspace");
    // It names folders that are not in the copy.
    let built_first: &str = of_all.lines().find(|line| line.starts_with("default-members = ")).unwrap_or_default();
    write("Cargo.toml", of_all.replace(members, &format!("members = [\"examples/{name}\"]")).replace(built_first, ""));
    write("Cargo.lock", read("Cargo.lock"));
    folder
}

/// The program cargo makes of an example's copy.
fn example_program(name: &str) -> PathBuf {
    std::path::absolute(Path::new(REPOSITORY).join(AROUND).join("target/debug").join(name)).expect("it is a path")
}

/// Every page of the tour, opened from its list, with the first things on it
/// used.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn every_page_of_the_tour_looks_live_as_it_does_built() {
    const PAGES: usize = 23;
    // The list keeps the keyboard on the button pressed last. The first Tab on
    // each page goes to its first control.
    let on_page = [vec![Key::Tab, Key::Enter], vec![Key::Tab, Key::Enter], vec![Key::Down, Key::Right, Key::Enter], vec![Key::Tab, Key::Tab, Key::Char('x'), Key::Enter], vec![Key::Escape; 4]];
    let steps: Vec<Vec<Key>> = std::iter::repeat_n(on_page, PAGES).flatten().collect();
    let folder: PathBuf = example_folder("tour");
    let built: Vec<Shown> = LiveTemplate::run_built_in(&folder, &example_program("turbodot-example-tour"), "built_tour").play(&steps);
    assert!(different(&built) > PAGES, "only {} different pictures", different(&built));
    let live: Vec<Shown> = LiveTemplate::run_in(folder, "live_tour").play(&steps);
    assert_same(&built, &live, &steps);
}

/// Red when a program whose code asks for no page files, as the tour's does
/// (`Program::new` alone), tells no box of a line of its page: Pick outlines no
/// box in it and opens no line.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_tour_tells_the_boxes_of_a_line() {
    let folder: PathBuf = example_folder("tour");
    let list: String = std::fs::read_to_string(folder.join("ui/tour_list_page.gogo")).expect("the file is there");
    let line: usize = list.lines().position(|line| line.starts_with("View tourListPage")).expect("the list's outermost box") + 1;
    let mut live: LiveTemplate = LiveTemplate::run_in(folder, "live_tour_lines");
    let boxes: Result<String, String> = live.ask(&format!("at ui/tour_list_page.gogo:{line}"));
    assert!(boxes.as_ref().is_ok_and(|boxes| boxes.contains("View tourListPage")), "{boxes:?}");
}

/// Notes are written, and gone back from, on each page that a key opens.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_notes_example_looks_live_as_it_does_built() {
    let typed = |words: &str| words.chars().map(Key::Char).collect::<Vec<Key>>();
    let next: Vec<Key> = vec![Key::Tab, Key::Enter];
    let steps: Vec<Vec<Key>> = (0..6).flat_map(|_| [next.clone(), vec![Key::Tab], typed("Milk, 日本 é"), next.clone(), next.clone(), vec![Key::Escape, Key::Escape]]).collect();
    let folder: PathBuf = example_folder("notes");
    let built: Vec<Shown> = LiveTemplate::run_built_in(&folder, &example_program("notes"), "built_notes").play(&steps);
    let live: Vec<Shown> = LiveTemplate::run_in(folder, "live_notes").play(&steps);
    assert_same(&built, &live, &steps);
}

/// Two whole games, each step of them as long as the other: the stars fall by
/// the game's own row of numbers.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_game_template_plays_live_as_it_does_built() {
    let steps: Vec<Vec<Key>> = vec![vec![Key::Tab, Key::Enter]];
    let folder: PathBuf = template_folder("turbodot-game", "game_steps");
    let page: PathBuf = folder.join("src/game_page.rs");
    let text: String = std::fs::read_to_string(&page).expect("the file is there");
    assert_eq!(text.matches("dt_sec.min(0.1)").count(), 1);
    std::fs::write(&page, text.replace("dt_sec.min(0.1)", "(1.0 + dt_sec * 0.0) / 60.0")).expect("the file can be written");
    let built: Vec<Shown> = LiveTemplate::run_built_in(&folder, &folder.join("target/debug/my-project"), "built_game").play(&steps);
    let live: Vec<Shown> = LiveTemplate::run_in(folder, "live_game").play(&steps);
    assert_eq!(different(&built), 2, "two games, and each of them ends");
    assert_same(&built, &live, &steps);
}
