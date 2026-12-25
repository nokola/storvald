//! Any project live in the pane, with no window on the screen: for a person who
//! wants to know whether a program runs under Rinko, how it looks and how fast it
//! is.
//!
//! ```sh
//! TRY_PROJECT=C:/copies/painter TRY_PROGRAM=painter \\
//!     TRY_STEPS="press startButton;;drag -200,-150 200,100" \\
//!     TRY_EDITS="src/main.rs|old words|new words" \\
//!     cargo test -p storvald --test live -- any_project --include-ignored --nocapture
//! ```
//!
//! Steps and edits are done in turn, `;;` between two of them. Pictures:
//! `target/pictures/any_*.png`.
//!
//! WARNING: an edit changes the project's files. Give it a copy.

use storvald::live_program::{LiveProgram, LivePrograms};
use storvald::settings::Settings;

use super::*;

/// How long a drag takes: long enough to count the pictures in it.
const DRAG_TIME: Duration = Duration::from_secs(2);

/// Frames after a step, so that what it did shows.
const FRAMES_AFTER_STEP: u32 = 40;

fn list_in(variable: &str) -> Vec<String> {
    let text: String = std::env::var(variable).unwrap_or_default();
    text.split(";;").filter(|one| !one.is_empty()).map(str::to_string).collect()
}

impl LiveTemplate {
    fn frames(&mut self, count: u32) {
        (0..count).for_each(|_| _ = self.wait(TIME_TO_CHANGE, |_| true));
    }

    fn tell_and_save(&mut self, step: &str) {
        let picture: Picture = self.wait(TIME_TO_CHANGE, |_| true);
        picture.save_png(&Path::new(REPOSITORY).join(format!("target/pictures/any_{step}.png"))).expect("the picture is saved");
        println!("{step}: {}", now(&self.drawn.program));
        println!("{}", self.ask("status").unwrap_or_else(|why| why));
    }

    fn picture_count(&self) -> u64 {
        let run = self.drawn.program.app().live_run(&self.folder).expect("it runs");
        run.borrow().app.guest().map_or(0, |guest| guest.picture_count())
    }

    /// From one place to another, as far from the middle of the program's page.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let at = |live: &LiveTemplate, share: f32| live.near_middle(from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
        let first: PointEpx = at(self, 0.0);
        self.drawn.program.mouse_moved(first, program_clock(), Mods::NONE);
        self.drawn.program.mouse_button(Buttons::PRIMARY, true, first, program_clock(), Mods::NONE);
        let (began, before): (Instant, u64) = (Instant::now(), self.picture_count());
        while began.elapsed() < DRAG_TIME {
            let on_the_way: PointEpx = at(self, began.elapsed().as_secs_f32() / DRAG_TIME.as_secs_f32());
            self.drawn.program.mouse_moved(on_the_way, program_clock(), Mods::NONE);
            self.frames(1);
        }
        let last: PointEpx = at(self, 1.0);
        self.drawn.program.mouse_button(Buttons::PRIMARY, false, last, program_clock(), Mods::NONE);
        println!("the program drew {} pictures a second", (self.picture_count() - before) / DRAG_TIME.as_secs());
    }

    fn do_step(&mut self, step: &str) {
        println!("{step}");
        let numbers: Vec<f32> = step.split([' ', ',']).filter_map(|word| word.parse().ok()).collect();
        match numbers.as_slice() {
            [from_x, from_y, to_x, to_y] if step.starts_with("drag ") => self.drag((*from_x, *from_y), (*to_x, *to_y)),
            _ => println!("{}", self.ask(step).unwrap_or_else(|why| why)),
        }
        self.frames(FRAMES_AFTER_STEP);
    }
}

#[test]
#[ignore = "for a person who tries a project: see the words at the top"]
fn any_project_runs_live() {
    let place: Place = LiveTemplate::with_rinko(std::env::var_os("TRY_PROJECT").expect("TRY_PROJECT names its folder").into(), "any");
    let programs: LivePrograms = LivePrograms::of(&place.folder);
    println!("programs: {:?}", programs.labels(&place.folder));
    if let Ok(name) = std::env::var("TRY_PROGRAM") {
        let picked: &LiveProgram = programs.all.iter().find(|program| program.name == name).expect("TRY_PROGRAM is one of them");
        let mut settings: Settings = Settings::default();
        settings.pick_program(&place.folder, picked.clone());
        settings.write(&place.data.join("settings.json")).expect("the settings can be written");
    }
    let pressed: Instant = Instant::now();
    let mut live: LiveTemplate = LiveTemplate::start(place, "any", true);
    println!("runs after {:.1} s", pressed.elapsed().as_secs_f32());
    live.tell_and_save("start");
    for step in list_in("TRY_STEPS") {
        live.do_step(&step);
    }
    live.tell_and_save("steps");
    live.until_it_takes_changes(pressed);
    for edit in list_in("TRY_EDITS") {
        let [file, old, new] = edit.split('|').collect::<Vec<&str>>().try_into().expect("a file, the old words and the new ones");
        live.change(file, old, new);
    }
    live.tell_and_save("edits");
    live.lines().iter().rev().take(20).rev().for_each(|line| println!("{line}"));
}
