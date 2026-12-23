//! The page the game is played on. Picture: `ui/game_page.gogo`. The rules are
//! in `game`; this draws them and hears the player.

use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, CommandSurface, Draw, HoverPhase};
use turbodot::prelude::*;

use crate::game::{Game, MISSES_LEFT, REACH, SHIP_Y};
use crate::ui::game_page::{Handler, NAMES, PAGE};
use crate::{AppState, updates};

const STAR_SIZE: f32 = 14.0;
const STAR_COLOR: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFD76A);
const SHIP_COLOR: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x5B8CFF);

pub struct GamePage {
    pub game: Game,
    /// How many games were begun: each has other places for its stars.
    games: u32,
}

impl Default for GamePage {
    fn default() -> GamePage {
        GamePage { game: Game::new(1), games: 1 }
    }
}

impl GamePage {
    /// Writes the numbers over the field, and says when the game is over.
    fn show_numbers(&self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.caught, &format!("Caught {}", self.game.caught));
        host.ui.set_text(NAMES.missed, &format!("Missed {} of {MISSES_LEFT}", self.game.missed));
        host.ui.set_text(NAMES.best, &format!("Best {}", host.app.kept.best));
        host.ui.set_visible(NAMES.over, self.game.is_over());
    }
}

impl Page<AppState> for GamePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host<AppState>) {
        self.show_numbers(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        updates::show(host, NAMES.update_line);
        let before: (u32, u32) = (self.game.caught, self.game.missed);
        // A window that was hidden for a while goes on where it was.
        self.game.step(dt_sec.min(0.1));
        host.ui.surface_changed(NAMES.field);
        if before != (self.game.caught, self.game.missed) {
            host.app.kept.best = host.app.kept.best.max(self.game.caught);
            self.show_numbers(host);
        }
    }

    /// Frames are drawn only while something moves.
    fn needs_frames(&self, _app: &AppState) -> bool {
        !self.game.is_over()
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match (event.handler, event.kind) {
            // The mouse with no button down, and a finger.
            (Handler::Steered, EventKind::Hover(HoverPhase::Over, sample) | EventKind::Pointer(_, sample)) => {
                let width: Epx = host.ui.layout().map_or(Epx(0.0), |layout| layout.rect(NAMES.field).w);
                if width > Epx(0.0) {
                    self.game.steer(sample.at.x / width);
                }
            }
            (Handler::Steered, _) => {}
            (Handler::PlayAgain, _) => {
                self.games += 1;
                self.game = Game::new(self.games);
                self.show_numbers(host);
            }
            (Handler::UpdatePressed, _) => host.updates.install(),
            (Handler::ChangesToggled(is_open), _) => updates::show_changes(host, NAMES.update_line, is_open),
        }
    }

    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands) {
        let (width, height): (f32, f32) = (out.width().0, out.height().0);
        let mut circle = |x: f32, y: f32, size: f32, color: Color_Straight_Srgb_4xU8_RGBA| {
            out.draw(Draw::Circle { rect: RectEpx::new(x - size * 0.5, y - size * 0.5, size, size), color, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        };
        for star in &self.game.stars {
            circle(star.x * width, star.y * height, STAR_SIZE, STAR_COLOR);
        }
        let ship: f32 = REACH * 2.0 * width;
        out.draw(Draw::Quad { rect: RectEpx::new(self.game.ship_x * width - ship * 0.5, SHIP_Y * height, ship, 10.0), color: SHIP_COLOR, corner: Epx(5.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
    }
}
