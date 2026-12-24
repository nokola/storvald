//! Programs that look the same live as built by cargo, to the pixel, whatever a
//! person does in them: both hear the same keys, and after each group of them
//! their pictures are compared.
//!
//! Red when live code computes, lays out or hands on anything else than what
//! rustc makes of the same source. The two pictures that differ are in
//! `target/pictures`: `built_<name>_<step>.png` and `live_<name>_<step>.png`.

use super::*;

/// A program that still moves by then moves without end. Two games of the game
/// template take 6 seconds each.
const TIME_TO_REST: Duration = Duration::from_secs(30);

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
        let started: Instant = Instant::now();
        let picture: Picture = self.wait(TIME_TO_REST * 2, |live| is_at_rest(&live.drawn.program) || started.elapsed() > TIME_TO_REST);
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
    let folder: PathBuf = std::path::absolute(Path::new(REPOSITORY).join("examples/tour")).expect("it is a path");
    let program: PathBuf = folder.with_file_name("../target/debug/turbodot-example-tour");
    let built: Vec<Shown> = LiveTemplate::run_built_in(&folder, &program, "built_tour").play(&steps);
    assert!(different(&built) > PAGES, "only {} different pictures", different(&built));
    let live: Vec<Shown> = LiveTemplate::run_in(folder, "live_tour").play(&steps);
    assert_same(&built, &live, &steps);
}

/// Notes are written, and gone back from, on each page that a key opens.
#[test]
#[ignore = "needs a GPU adapter, a built Rinko, and minutes at its first run"]
fn the_notes_example_looks_live_as_it_does_built() {
    let typed = |words: &str| words.chars().map(Key::Char).collect::<Vec<Key>>();
    let next: Vec<Key> = vec![Key::Tab, Key::Enter];
    let steps: Vec<Vec<Key>> = (0..6).flat_map(|_| [next.clone(), vec![Key::Tab], typed("Milk, 日本 é"), next.clone(), next.clone(), vec![Key::Escape, Key::Escape]]).collect();
    let folder: PathBuf = std::path::absolute(Path::new(REPOSITORY).join("examples/notes")).expect("it is a path");
    let program: PathBuf = folder.with_file_name("../target/debug/notes");
    let built: Vec<Shown> = LiveTemplate::run_built_in(&folder, &program, "built_notes").play(&steps);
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
