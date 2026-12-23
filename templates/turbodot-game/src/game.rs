//! The rules of the game: stars fall, and the ship catches them. No window, no
//! clock and no drawing, so a test plays it the same every time.

/// How many stars may be missed.
pub const MISSES_LEFT: u32 = 3;

/// How far a star falls in a second, as a part of the field: at the start, and
/// more with each star caught.
const FALL_PER_SEC: f32 = 0.35;
const FASTER_PER_STAR: f32 = 0.01;

/// Between two stars.
const STAR_EVERY_SEC: f32 = 0.9;

/// Where the ship flies, and how wide it catches, as parts of the field.
pub const SHIP_Y: f32 = 0.9;
pub const REACH: f32 = 0.06;

/// A place in the field: 0 to 1 across and down, whatever the window's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub ship_x: f32,
    pub stars: Vec<Star>,
    pub caught: u32,
    pub missed: u32,
    next_star_in_sec: f32,
    /// The last number `next_unit` gave.
    random: u32,
}

impl Game {
    /// `seed`: another one gives other places to the stars. Not 0.
    pub fn new(seed: u32) -> Game {
        Game { ship_x: 0.5, stars: Vec::new(), caught: 0, missed: 0, next_star_in_sec: 0.0, random: seed.max(1) }
    }

    pub fn is_over(&self) -> bool {
        self.missed >= MISSES_LEFT
    }

    /// Flies the ship to `x`.
    pub fn steer(&mut self, x: f32) {
        self.ship_x = x.clamp(0.0, 1.0);
    }

    /// What happens in the next `dt_sec` seconds. Nothing once it is over.
    pub fn step(&mut self, dt_sec: f32) {
        if self.is_over() {
            return;
        }
        self.next_star_in_sec -= dt_sec;
        if self.next_star_in_sec <= 0.0 {
            self.next_star_in_sec += STAR_EVERY_SEC;
            let x: f32 = 0.05 + self.next_unit() * 0.9;
            self.stars.push(Star { x, y: 0.0 });
        }
        let fall: f32 = (FALL_PER_SEC + self.caught as f32 * FASTER_PER_STAR) * dt_sec;
        let ship_x: f32 = self.ship_x;
        let (mut caught, mut missed) = (0, 0);
        self.stars.retain_mut(|star| {
            let was_above: bool = star.y < SHIP_Y;
            star.y += fall;
            let is_caught: bool = was_above && star.y >= SHIP_Y && (star.x - ship_x).abs() <= REACH;
            caught += u32::from(is_caught);
            missed += u32::from(!is_caught && star.y > 1.0);
            !is_caught && star.y <= 1.0
        });
        self.caught += caught;
        self.missed += missed;
    }

    /// The next number of the game's own row, from 0 up to 1 (xorshift).
    ///
    /// Needed in place of the clock's: the same seed plays the same game.
    fn next_unit(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays for `seconds`, the ship under the lowest star when it `follows`.
    fn played(seconds: u32, follows: bool) -> Game {
        let mut game: Game = Game::new(7);
        for _ in 0..seconds * 60 {
            let lowest: Option<f32> = game.stars.iter().filter(|star| star.y < SHIP_Y).max_by(|a, b| a.y.total_cmp(&b.y)).map(|star| star.x);
            if let Some(x) = lowest.filter(|_| follows) {
                game.steer(x);
            }
            game.step(1.0 / 60.0);
        }
        game
    }

    #[test]
    fn a_ship_under_each_star_catches_them_all() {
        let game: Game = played(20, true);
        assert!(game.caught > 15 && game.missed == 0, "{game:?}");
        assert_eq!(game, played(20, true), "the same game each time");
    }

    #[test]
    fn three_missed_end_it() {
        let game: Game = played(30, false);
        assert!(game.is_over() && game.missed >= MISSES_LEFT);
    }
}
