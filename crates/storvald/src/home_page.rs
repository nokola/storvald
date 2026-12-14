//! Storvald's first page, "Home": a menu at the left, the recent projects
//! at the right, and stars flying at the reader behind both. Picture:
//! `ui/home_page.gogo`.

use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw};
use turbodot::prelude::*;

use crate::AppState;
use crate::skills_page::SkillsPage;
use crate::ui::home_page::{Handler, NAMES, PAGE};

/// How many stars the page draws.
pub const STAR_COUNT: usize = 520;

/// How far a star comes toward the reader in a second, as a part of the
/// way from the far end to the reader.
const APPROACH_PER_SEC: f32 = 0.16;

/// Depth at which a star has passed the reader and starts again far off.
const NEAREST_DEPTH: f32 = 0.05;

/// What the page says under its menu when a folder button is pressed.
///
/// Needed because the three buttons are in the menu before Storvald can
/// make or open a folder: a button that did nothing would look broken.
pub const FOLDERS_NOTE: &str = "Storvald cannot make or open a project's folder yet. That is its next step.";

/// What the page says under its menu while the music switch is on.
pub const MUSIC_NOTE: &str = "Storvald has no music yet. The switch keeps its side.";

/// One star. `x` and `y`: its place across and down, -1 to 1 from the
/// middle of a screen that is far away. `depth`: 1 far away, near 0 at
/// the reader.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Star {
    x: f32,
    y: f32,
    depth: f32,
}

/// Home page: its stars, and the side of its music switch.
pub struct HomePage {
    stars: Vec<Star>,
    /// Last number the page's own row of numbers gave (`next_unit`).
    random: u32,
    /// Side of the music switch.
    pub is_music_on: bool,
}

impl Default for HomePage {
    /// Page with its stars spread over every depth, the same at each
    /// start: a test and a picture of the page find each star where the
    /// run before had it.
    fn default() -> HomePage {
        let mut page: HomePage = HomePage { stars: Vec::with_capacity(STAR_COUNT), random: 0x9E37_79B9, is_music_on: false };
        for _ in 0..STAR_COUNT {
            let depth: f32 = NEAREST_DEPTH + page.next_unit() * (1.0 - NEAREST_DEPTH);
            let star: Star = page.new_star(depth);
            page.stars.push(star);
        }
        page
    }
}

impl HomePage {
    /// Next number of the page's own row, from 0 up to 1.
    ///
    /// Needed in place of a crate of random numbers: the stars need
    /// numbers that look scattered, the same at every start, and
    /// nothing more (xorshift, 32 bits).
    fn next_unit(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Star at `depth`, at a place of its own.
    fn new_star(&mut self, depth: f32) -> Star {
        Star { x: self.next_unit() * 2.0 - 1.0, y: self.next_unit() * 2.0 - 1.0, depth }
    }

    /// Brings every star `dt_sec` seconds nearer. A star that passed the
    /// reader starts again far away, at a new place.
    fn fly(&mut self, dt_sec: f32) {
        for at in 0..self.stars.len() {
            let depth: f32 = self.stars[at].depth - APPROACH_PER_SEC * dt_sec;
            self.stars[at] = if depth < NEAREST_DEPTH { self.new_star(1.0) } else { Star { depth, ..self.stars[at] } };
        }
    }

    /// Where the stars are: across, down and depth of each. For a test.
    pub fn star_places(&self) -> Vec<(f32, f32, f32)> {
        self.stars.iter().map(|star| (star.x, star.y, star.depth)).collect()
    }
}

impl Page<AppState> for HomePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.note, "");
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::NewGame | Handler::NewApp | Handler::OpenExisting => host.ui.set_text(NAMES.note, FOLDERS_NOTE),
            Handler::SystemSkills => host.nav.go(SkillsPage::default()),
            Handler::MusicChanged(is_on) => {
                self.is_music_on = is_on;
                host.ui.set_text(NAMES.note, if is_on { MUSIC_NOTE } else { "" });
            }
            // No project can be opened yet, so the list has no row.
            Handler::OpenRecent(_) => {}
        }
    }

    /// Moves the stars and asks for them to be drawn again. TurboDot
    /// calls it only while the page is drawn: under a page that covers
    /// the window the stars stand still.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.fly(dt_sec);
        host.ui.surface_changed(NAMES.stars);
    }

    /// Stars move all the time the page is drawn. TurboDot asks only
    /// then.
    fn needs_frames(&self, _app: &AppState) -> bool {
        true
    }

    /// One dot a star, where a camera looking at the middle of the
    /// Surface sees it: a star's place divided by its depth, so a near
    /// star is far from the middle, bigger and brighter.
    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands) {
        let (width, height): (f32, f32) = (out.width().0, out.height().0);
        let reach: f32 = width.max(height) * 0.5;
        for star in &self.stars {
            let (x, y): (f32, f32) = (width * 0.5 + star.x / star.depth * reach, height * 0.5 + star.y / star.depth * reach);
            if x < 0.0 || y < 0.0 || x > width || y > height {
                continue;
            }
            let nearness: f32 = 1.0 - star.depth;
            let size: f32 = 1.2 + nearness * nearness * 4.3;
            let alpha: u8 = (95.0 + nearness * 160.0) as u8;
            out.draw(Draw::Circle {
                rect: RectEpx::new(x - size * 0.5, y - size * 0.5, size, size),
                color: Color_Straight_Srgb_4xU8_RGBA([0xDC, 0xE6, 0xFF, alpha]),
                border: Epx(0.0),
                border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT,
            });
        }
    }
}
