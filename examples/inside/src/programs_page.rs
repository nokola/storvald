//! The page: a list of programs, and the one that runs.
//! Picture: `ui/programs_page.gogo`.

use std::path::PathBuf;
use std::process::Command;

use turbodot::inside::{GuestBox, GuestPlace};
use turbodot::prelude::*;

use crate::ui::programs_page::{Handler, NAMES, PAGE};

/// The programs of the list: a name, and the file as cargo names it.
pub const PROGRAMS: [(&str, &str); 2] = [("Notes", "notes"), ("World", "turbodot-example-world")];

pub struct ProgramsPage {
    app: GuestBox,
    /// Where the program was in the last frame.
    place: Option<GuestPlace>,
}

impl ProgramsPage {
    pub fn new() -> ProgramsPage {
        ProgramsPage { app: GuestBox::new(NAMES.app), place: None }
    }

    /// Starts the program in the file `name` in place of the one that runs.
    fn open(&mut self, host: &mut Host, name: &str) {
        let started: Result<(), String> = match built_program(name) {
            Some(file) => self.app.start(Command::new(file), host.waker()),
            None => Err("Build it first: cargo build -p turbodot-example-notes -p turbodot-example-world".to_string()),
        };
        self.place = None;
        if let Err(why) = started {
            host.ui.set_text(NAMES.news, &why);
        }
    }

    /// Says where the program is, when that changed.
    fn tell_place(&mut self, host: &mut Host) {
        let place: Option<GuestPlace> = self.app.guest().map(|guest| guest.place());
        if place == self.place {
            return;
        }
        self.place = place;
        let news: String = match place {
            Some(GuestPlace::Starting) => "Starting".to_string(),
            Some(GuestPlace::Waiting) => "Starting again".to_string(),
            Some(GuestPlace::Ended { exit_code: Some(code) }) => format!("Ended with code {code}"),
            Some(GuestPlace::Ended { exit_code: None }) => "Ended".to_string(),
            Some(GuestPlace::Inside | GuestPlace::InOwnWindow) | None => String::new(),
        };
        host.ui.set_text(NAMES.news, &news);
        let is_in_own_window: bool = place == Some(GuestPlace::InOwnWindow);
        host.ui.set_text(NAMES.own_window, if is_in_own_window { "Back inside" } else { "Own window" });
    }
}

impl Page for ProgramsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host) {
        let row = |(name, file): (&str, &str)| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string())), ("file".to_string(), ItemValue::Str(file.to_string()))]);
        host.ui.set_items(NAMES.programs, &PROGRAMS.map(row)).expect("each program has a file of its own");
        host.ui.set_selected(NAMES.program_list, &[ItemKey::Str(PROGRAMS[0].1.to_string())]).expect("the first program has a row");
        self.open(host, PROGRAMS[0].1);
    }

    fn handle(&mut self, host: &mut Host, event: PageEvent<Handler>) {
        match event.handler {
            Handler::App => self.app.handle(event.kind),
            Handler::OpenProgram(ItemKey::Str(file)) => self.open(host, &file),
            Handler::OpenProgram(ItemKey::Int(_)) => {}
            Handler::OwnWindow => {
                let Some(guest) = self.app.guest_mut() else { return };
                match guest.place() {
                    GuestPlace::InOwnWindow => guest.attach(),
                    _ => guest.detach(),
                }
            }
        }
    }

    fn frame(&mut self, host: &mut Host, _dt_sec: f32) {
        self.tell_place(host);
    }

    fn before_draw(&mut self, host: &mut Host, gpu: &mut PageGpu) {
        self.app.before_draw(host, gpu);
    }
}

/// The file of the program `name`, built with this one: in this program's
/// folder, or one above it for a test.
pub fn built_program(name: &str) -> Option<PathBuf> {
    let file: String = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let this: PathBuf = std::env::current_exe().ok()?;
    this.ancestors().skip(1).map(|folder| folder.join(&file)).find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use turbodot::gogo::{Buttons, Key, Mods, PointEpx, PointPx, PxPerEpx, RectEpx, SizeEpx, WholeSizePx};
    use turbodot::inside::Guest;
    use turbodot::{Gpu, Picture, Program};

    use super::*;

    const WINDOW: SizeEpx = SizeEpx::new(1000.0, 640.0);
    const PX_PER_EPX: PxPerEpx = PxPerEpx(1.25);

    /// The longest the notes program may take to start or to draw.
    const LIMIT: Duration = Duration::from_secs(30);

    /// The page, in this process, in a window of `WINDOW`'s size.
    fn programs() -> Program<()> {
        let mut outer: Program<()> = Program::new(&crate::ui::BUILT, (), ProgramsPage::new()).expect("the page can be shown");
        outer.set_px_per_epx(PX_PER_EPX);
        outer
    }

    /// Draws `outer` frame by frame until `is_done`.
    ///
    /// Returns its last picture.
    fn picture_once(gpu: &Gpu, outer: &mut Program<()>, what: &str, is_done: impl Fn(&Program<()>, &Guest) -> bool) -> Picture {
        let start: Instant = Instant::now();
        loop {
            let needs_frames: bool = outer.frame(WINDOW, 1.0 / 60.0);
            let picture: Picture = gpu.draw_program(outer).expect("a picture");
            let guest: &Guest = outer.page::<ProgramsPage>().and_then(|page| page.app.guest()).expect("a program was started");
            if is_done(outer, guest) && !needs_frames {
                return picture;
            }
            assert!(start.elapsed() < LIMIT, "{what}: not within {LIMIT:?}, it is {:?}", guest.place());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn box_of<A: turbodot::App>(program: &Program<A>, name: &str) -> RectEpx {
        program.ui().layout().expect("laid out").rect(program.ui().node(name))
    }

    /// The part of `picture` that `size` pixels from `at` cover.
    fn part_of(picture: &Picture, at: PointPx, size: WholeSizePx) -> Vec<u8> {
        let (left, top): (usize, usize) = (at.x.0.round() as usize, at.y.0.round() as usize);
        let row = |row: usize| ((top + row) * picture.width as usize + left) * 4;
        (0..size.h as usize).flat_map(|line| picture.pixels.Bytes[row(line)..row(line) + size.w as usize * 4].to_vec()).collect()
    }

    /// The notes program in the box looks as it does by itself at that size:
    /// at the start, after a press on its button through this page, and after
    /// the resize bar was dragged. `WGPU_BACKEND=dx12` has both programs draw
    /// into the same textures; elsewhere the picture comes through memory.
    #[test]
    #[ignore = "needs a GPU adapter, and the two programs built: run with --ignored"]
    fn the_program_in_the_box_looks_as_it_does_by_itself() {
        let gpu: Gpu = Gpu::new().expect("a GPU adapter");
        let mut outer: Program<()> = programs();
        let mut notes: Program<turbodot_example_notes::AppState> = turbodot_example_notes::program().expect("its pages can be shown");
        notes.add_symbol_font();
        notes.set_px_per_epx(PX_PER_EPX);

        let check = |outer: &mut Program<()>, notes: &mut Program<turbodot_example_notes::AppState>, what: &str| {
            let picture: Picture = picture_once(&gpu, outer, what, |_, guest| guest.is_at_rest());
            let place: RectEpx = box_of(outer, "app");
            let size: WholeSizePx = WholeSizePx::new((place.w.0 * PX_PER_EPX.0).round() as u32, (place.h.0 * PX_PER_EPX.0).round() as u32);
            while notes.frame(size.to_size_px() / PX_PER_EPX, 1.0 / 60.0) {}
            let by_itself: Picture = gpu.draw_program(notes).expect("a picture");
            assert_eq!((by_itself.width, by_itself.height), (size.w, size.h), "{what}");
            let shown: Vec<u8> = part_of(&picture, PointEpx { x: place.x, y: place.y } * PX_PER_EPX, size);
            let differing: usize = shown.as_chunks::<4>().0.iter().zip(by_itself.pixels.Bytes.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
            if differing > 0 {
                let file: PathBuf = std::env::current_exe().unwrap().with_file_name("the_program_in_the_box.png");
                picture.save_png(&file).unwrap();
                panic!("{what}: {differing} pixels differ (the page is in {})", file.display());
            }
        };
        check(&mut outer, &mut notes, "at the start");

        let button: PointEpx = box_of(&notes, "addNote").center();
        let place: RectEpx = box_of(&outer, "app");
        let on_page: PointEpx = PointEpx { x: place.x + button.x, y: place.y + button.y };
        press(&mut outer, on_page, on_page);
        press(&mut notes, button, button);
        check(&mut outer, &mut notes, "after a press on Add");

        // Typed with an input method. The OS is told where the caret is.
        let field: PointEpx = box_of(&notes, "noteText").center();
        press(&mut outer, PointEpx { x: place.x + field.x, y: place.y + field.y }, PointEpx { x: place.x + field.x, y: place.y + field.y });
        press(&mut notes, field, field);
        check(&mut outer, &mut notes, "after a press on the field");
        assert!(outer.compose("´") && notes.compose("´"));
        check(&mut outer, &mut notes, "a letter being composed");
        let (caret, in_notes): (RectEpx, RectEpx) = (outer.caret_box().expect("a caret"), notes.caret_box().expect("a caret"));
        assert!((caret.x - place.x - in_notes.x).0.abs() < 0.5 && (caret.y - place.y - in_notes.y).0.abs() < 0.5, "{caret:?}, by itself {in_notes:?}");
        assert!(outer.end_compose("é") && notes.end_compose("é"));
        check(&mut outer, &mut notes, "the letter");

        let bar: PointEpx = box_of(&outer, "bar").center();
        press(&mut outer, bar, PointEpx::new(bar.x.0 + 80.0, bar.y.0));
        notes.unhover();
        check(&mut outer, &mut notes, "after the bar was dragged");
        assert!(box_of(&outer, "app").x.0 > place.x.0 + 70.0, "the bar moved");
    }

    /// A press on the second row runs that program in place of the first. It
    /// draws by itself (a cube that spins, with a depth buffer), and holds the
    /// mouse from "Look around" until Escape.
    #[test]
    #[ignore = "needs a GPU adapter, and the two programs built: run with --ignored"]
    fn the_program_of_the_row_pressed_runs_and_can_hold_the_mouse() {
        let gpu: Gpu = Gpu::new().expect("a GPU adapter");
        let mut outer: Program<()> = programs();
        let is_shown = |_: &Program<()>, guest: &Guest| guest.picture().is_some();
        picture_once(&gpu, &mut outer, "the first program", is_shown);
        let list: RectEpx = box_of(&outer, "programList");
        let second_row: PointEpx = PointEpx::new(list.center().x.0, list.y.0 + 50.0);
        press(&mut outer, second_row, second_row);
        outer.frame(WINDOW, 1.0 / 60.0);

        let first: Picture = picture_once(&gpu, &mut outer, "the second program", is_shown);
        let start: Instant = Instant::now();
        while picture_once(&gpu, &mut outer, "its next picture", is_shown) == first {
            assert!(start.elapsed() < LIMIT, "the cube does not spin");
        }

        // The left one of the two buttons in the middle, under the title.
        let place: RectEpx = box_of(&outer, "app");
        let look_around: PointEpx = PointEpx::new(place.center().x.0 - 30.0, place.y.0 + 74.0);
        press(&mut outer, look_around, look_around);
        picture_once(&gpu, &mut outer, "the mouse is held", |outer, _| outer.is_mouse_captured());
        assert!(outer.captured_mouse_moved(12.0, 0.0, 2.0, Mods::NONE), "the page hears of the move");
        outer.key(Key::Escape, Mods::NONE);
        picture_once(&gpu, &mut outer, "the mouse is free", |outer, _| !outer.is_mouse_captured());
    }

    /// Presses the mouse at `from` and lifts it at `to`.
    fn press<A: turbodot::App>(program: &mut Program<A>, from: PointEpx, to: PointEpx) {
        program.mouse_moved(from, 1.0, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, true, from, 1.0, Mods::NONE);
        program.mouse_moved(to, 1.1, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, to, 1.1, Mods::NONE);
    }
}
