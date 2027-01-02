//! Small animations that play under a chat while Claude works, each with
//! words that show beside it, and which of them shows now.
//!
//! Needed so a person who waits for Claude sees that it works, with
//! another picture every few seconds.
//!
//! The SVGs are in `assets/claude_anim/`, named by the build
//! (`ui::assets::claude_anim`). `AT_WORK` and `COMPACTING` are
//! `manifest.json` of that folder, written out: the program reads no
//! manifest. One more of the folder, `needs-you.svg`, plays beside what
//! Claude asks (`ui/chat_page.gogo`).

use turbodot::gogo::ImageKey;
use turbodot::gogo::outlines::motion::Seconds;

use crate::ui::assets::claude_anim;

/// Shortest time an animation shows before another takes its place.
///
/// Needed because some run for about a second: shown for one or two
/// runs, the picture would change before a person saw what it is.
const MIN_SHOWN_SECONDS: Seconds = Seconds(6.0);

/// An animation that runs at least this long shows for one run, a
/// shorter one for two.
const ONE_RUN_FROM_SECONDS: Seconds = Seconds(20.0);

/// One animation: an SVG that moves, and words that show beside it.
#[derive(Debug, PartialEq)]
pub struct ClaudeAnim {
    pub picture: ImageKey,
    /// Shows beside the picture while Claude thinks.
    pub caption: &'static str,
    /// How long the picture takes to play once. One that repeats shows
    /// the same again after this time.
    pub run: Seconds,
}

impl ClaudeAnim {
    /// How long it shows before another takes its place.
    ///
    /// Whole runs, so a picture never changes in the middle of one: two
    /// of a run under `ONE_RUN_FROM_SECONDS`, else one, and more of a
    /// short run until they fill `MIN_SHOWN_SECONDS`.
    pub fn shown_for(&self) -> Seconds {
        let runs: f32 = if self.run < ONE_RUN_FROM_SECONDS { 2.0 } else { 1.0 };
        // Less a thousandth: 6 s of a 0.6 s run are 10 runs, and `f32`
        // makes them 10.000001.
        let runs_that_fill_min: f32 = (MIN_SHOWN_SECONDS.0 / self.run.0 - 0.001).ceil();
        Seconds(self.run.0 * runs.max(runs_that_fill_min))
    }
}

/// Whether `hour` (0 to 23) is late at night: from 23:00 until 5:00.
fn is_late_at_night(hour: i8) -> bool {
    !(5..23).contains(&hour)
}

/// Whether it is late at night by this PC's clock.
fn is_late_by_clock() -> bool {
    is_late_at_night(jiff::ZonedDateTime::now().hour())
}

/// What an animation shows for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimFor {
    /// Claude's turn goes on: one of `AT_WORK`, or late at night of
    /// `LATE_AT_NIGHT` too, and another once that one was shown for its time.
    Work,
    /// Claude compacts the conversation: one of `COMPACTING`, the same
    /// one until that is over.
    Compacting,
}

/// An animation that shows, and how long it still does.
struct Showing {
    shows_for: AnimFor,
    anim: &'static ClaudeAnim,
    left: Seconds,
}

/// Which animation shows under a chat now.
///
/// Needed apart from the chat's page so that which one shows, and for
/// how long, is checked with no page.
pub struct ShownAnim {
    /// Never 0: `next_random` gives 0 for ever after a 0.
    random: u32,
    /// Whether it is late at night, asked each time an animation is picked.
    is_late: fn() -> bool,
    now: Option<Showing>,
}

impl ShownAnim {
    /// With `seed`, the same animations show in the same order for as long as
    /// `is_late` gives the same answer.
    pub fn new(seed: u32, is_late: fn() -> bool) -> ShownAnim {
        ShownAnim { random: seed | 1, is_late, now: None }
    }

    /// Seeded by the OS's random numbers: each chat's page shows other
    /// animations, and so does each start of Storvald.
    pub fn seeded_by_os() -> ShownAnim {
        use std::hash::{BuildHasher, Hasher};
        // Each `RandomState` is seeded by the OS's random numbers.
        ShownAnim::new(std::collections::hash_map::RandomState::new().build_hasher().finish() as u32, is_late_by_clock)
    }

    /// The animation that shows. `None` while Claude does nothing an
    /// animation shows for.
    pub fn anim(&self) -> Option<&'static ClaudeAnim> {
        self.now.as_ref().map(|now| now.anim)
    }

    /// Takes in what Claude does now: `shows_for`, or `None` for nothing
    /// an animation shows for. Work that goes on keeps its animation.
    ///
    /// Returns whether `anim` is another one than before the call.
    pub fn show_for(&mut self, shows_for: Option<AnimFor>) -> bool {
        if self.now.as_ref().map(|now| now.shows_for) == shows_for {
            return false;
        }
        self.now = shows_for.map(|shows_for| self.pick(shows_for, None));
        true
    }

    /// A frame `passed` after the one before, in which the animation
    /// showed. One of `AnimFor::Work` that was shown for its time gives way to
    /// another one. One of `COMPACTING` stays.
    ///
    /// Gotcha: a frame in which the page hides the animation (beside a
    /// tool's line) is not to be counted: call for the others only.
    ///
    /// Returns whether `anim` is another one than before the call.
    pub fn advance(&mut self, passed: Seconds) -> bool {
        let Some(now) = &mut self.now else { return false };
        if now.shows_for == AnimFor::Compacting {
            return false;
        }
        now.left.0 -= passed.0;
        if now.left.0 > 0.0 {
            return false;
        }
        let before: &'static ClaudeAnim = now.anim;
        self.now = Some(self.pick(AnimFor::Work, Some(before)));
        true
    }

    /// Picks one of the animations for `shows_for` at random, never
    /// `before`: the same one twice in a row reads as no change.
    fn pick(&mut self, shows_for: AnimFor, before: Option<&'static ClaudeAnim>) -> Showing {
        let (anims, more): (&'static [ClaudeAnim], &'static [ClaudeAnim]) = match shows_for {
            AnimFor::Work if (self.is_late)() => (AT_WORK, LATE_AT_NIGHT),
            AnimFor::Work => (AT_WORK, &[]),
            AnimFor::Compacting => (COMPACTING, &[]),
        };
        let count: usize = anims.len() + more.len();
        let anim_at = |at: usize| -> &'static ClaudeAnim { anims.get(at).unwrap_or_else(|| &more[at - anims.len()]) };
        let at: usize = self.next_random() as usize % count;
        let mut anim: &'static ClaudeAnim = anim_at(at);
        if before.is_some_and(|before| before.picture == anim.picture) {
            anim = anim_at((at + 1) % count);
        }
        Showing { shows_for, anim, left: anim.shown_for() }
    }

    /// The next of a row of numbers that looks random (xorshift).
    ///
    /// Needed in place of a crate of random numbers: which animation
    /// shows needs no more.
    fn next_random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random >> 8
    }
}

/// The animations that show while Claude thinks or writes:
/// every one of the manifest but `LATE_AT_NIGHT`, those of its group
/// "Compacting" and the three that play once. Of those, `needs-you` plays beside what
/// Claude asks, and `finished` and `failed` have no file.
pub static AT_WORK: &[ClaudeAnim] = &[
    ClaudeAnim { picture: claude_anim::BEACH, caption: "Soaking up the context…", run: Seconds(2.9) },
    ClaudeAnim { picture: claude_anim::JUGGLING, caption: "Juggling options…", run: Seconds(2.0) },
    ClaudeAnim { picture: claude_anim::FISHING, caption: "Fishing for the cause…", run: Seconds(5.0) },
    ClaudeAnim { picture: claude_anim::WHEEL, caption: "Running the numbers…", run: Seconds(1.3) },
    ClaudeAnim { picture: claude_anim::DUCK, caption: "Consulting the duck…", run: Seconds(3.0) },
    ClaudeAnim { picture: claude_anim::SIMMER, caption: "Letting it simmer…", run: Seconds(5.4) },
    ClaudeAnim { picture: claude_anim::PACING, caption: "Pacing…", run: Seconds(5.0) },
    ClaudeAnim { picture: claude_anim::WALLBALL, caption: "Bouncing it off the wall…", run: Seconds(1.4) },
    ClaudeAnim { picture: claude_anim::DETECTIVE, caption: "Following the trail…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::UNTANGLING, caption: "Untangling it…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::STACKING, caption: "Stacking one more…", run: Seconds(4.5) },
    ClaudeAnim { picture: claude_anim::CHESS, caption: "Playing both sides…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::SCULPTOR, caption: "Chipping away…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::TIGHTROPE, caption: "Treading carefully…", run: Seconds(16.0) },
    ClaudeAnim { picture: claude_anim::LONG_WAIT, caption: "Still on it…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::DUCK_THINKS, caption: "The duck is thinking…", run: Seconds(3.1) },
    ClaudeAnim { picture: claude_anim::PLAYTEST, caption: "Playtesting yours…", run: Seconds(1.2) },
    ClaudeAnim { picture: claude_anim::GOOSE, caption: "A goose has the semicolon…", run: Seconds(4.5) },
    ClaudeAnim { picture: claude_anim::UFO, caption: "Consulting outside experts…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::DUCK_PANEL, caption: "Facing the review board…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::UNPLUGGED, caption: "Who turned off the lights?", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::POLE_SPIN, caption: "Spinning up…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::SMALLER_ME, caption: "Delegating to a smaller me…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::EXCALIBUR, caption: "Pulling out the one true fix…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::TOASTER, caption: "Nearly toasted…", run: Seconds(3.6) },
    ClaudeAnim { picture: claude_anim::BRAWL, caption: "Debating myself…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::CAT, caption: "Blocked by a cat…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::SUPERHERO, caption: "Flying to the rescue…", run: Seconds(5.1) },
    ClaudeAnim { picture: claude_anim::ROCKET, caption: "Preparing for launch…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::HORSE, caption: "Hold your horses…", run: Seconds(0.6) },
    ClaudeAnim { picture: claude_anim::DOG, caption: "Asking a very good boy…", run: Seconds(3.5) },
    ClaudeAnim { picture: claude_anim::SURF, caption: "Riding the wave…", run: Seconds(5.7) },
    ClaudeAnim { picture: claude_anim::SNOWBALL, caption: "Snowballing slightly…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::DJ, caption: "Finding the groove…", run: Seconds(3.9) },
    ClaudeAnim { picture: claude_anim::WEIGHTS, caption: "Doing the heavy lifting…", run: Seconds(5.0) },
    ClaudeAnim { picture: claude_anim::WHACK, caption: "Whacking the bugs…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::HEIST, caption: "Lifting one tiny file…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::MAGICIAN, caption: "Pulling something out of a hat…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::ARCHAEOLOGIST, caption: "Dusting off the legacy code…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::DRAGON, caption: "Facing the dragon…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::TIME_MACHINE, caption: "Going back a few commits…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::CONGA, caption: "Forming a conga line…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SUBMARINE, caption: "Taking a look around…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::YOGA, caption: "Holding perfectly still…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::MOON, caption: "One small step…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::HORSE_REFUSAL, caption: "Riding a horse, briefly…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::HERDING_CATS, caption: "Herding cats…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::DUNK, caption: "Going for the dunk…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::TUG_OF_WAR, caption: "Negotiating with the goose…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::VENDING, caption: "Fetching one package…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::LIFT, caption: "Taking the next one…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::ARCHERY, caption: "Testing the edge cases…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::CHIMNEY, caption: "Making a delivery…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::BOOMERANG, caption: "Trying that again…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::BOWLING, caption: "Clearing the lane…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::GOLF, caption: "Going around the problem…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::CANNON, caption: "Starting over…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::POLE_VAULT, caption: "Raising the bar…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::EDGE_OF_WORLD, caption: "Going round in circles…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::GRAVITY, caption: "Fixing the alignment…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::SAW, caption: "Removing a dependency…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::DOMINOES, caption: "Being very careful…", run: Seconds(14.0) },
    ClaudeAnim { picture: claude_anim::PINATA, caption: "Taking a few swings…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::FIGHTER_JET, caption: "Cleared for takeoff…", run: Seconds(11.0) },
    ClaudeAnim { picture: claude_anim::MOTORBIKE, caption: "Jumping over the ducks…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::MONTAGE, caption: "Cue the training montage…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::EXPLOSION, caption: "Not looking back…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::PANCAKES, caption: "Cooking dinner for two…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::BEDTIME, caption: "Reading just one more page…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::UMBRELLA, caption: "Got you covered…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::GARDENING, caption: "Letting it grow…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::TREE_STAR, caption: "Adding the finishing touch…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::GROUP_HUG, caption: "Merging, with feeling…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::SKIING, caption: "Mostly in control…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::JUMP_ROPE, caption: "Picking up speed…", run: Seconds(7.2) },
    ClaudeAnim { picture: claude_anim::DUCK_ROW, caption: "Getting my ducks in a row…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::TRAMPOLINE, caption: "Going a bit higher…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::TENNIS, caption: "Playing against myself…", run: Seconds(4.0) },
    ClaudeAnim { picture: claude_anim::SKATEBOARD, caption: "Landing the trick…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::ICE_SKATING, caption: "Spinning, gracefully…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::CLIMBING, caption: "Reaching for the next hold…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::CURLING, caption: "Sweeping for speed…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::HURDLES, caption: "Clearing the hurdles…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::HULA_HOOP, caption: "Keeping them all up…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::KITE, caption: "Getting a little carried away…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::HIDE_AND_SEEK, caption: "Ready or not…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::SEESAW, caption: "Balancing the load…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::LIMBO, caption: "How low can it go…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::MUSICAL_CHAIRS, caption: "Waiting for a seat…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::LAUNDRY, caption: "Hanging things out to dry…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::WET_PAINT, caption: "Painting myself into a corner…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SOFA, caption: "Making it fit…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::DOG_WALK, caption: "Walking the dog…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::REVOLVING_DOOR, caption: "Going round again…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::TREADMILL, caption: "Setting a sensible pace…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::INSIDE_OUT, caption: "A light breeze…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::PAINTED_TUNNEL, caption: "Making a shortcut…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::CATAPULT, caption: "Launching, straight up…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::PLATES, caption: "Carrying everything at once…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::PIE, caption: "Dodging that one…", run: Seconds(7.0) },
    ClaudeAnim { picture: claude_anim::MIRROR, caption: "Comparing, closely…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::BLANKET, caption: "Keeping things quiet…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::LAST_COOKIE, caption: "Sharing the last one…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::SUNSET_WALL, caption: "Helping someone see…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::PLASTER, caption: "Making it better…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::WAITING_UP, caption: "Leaving the light on…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::SNAIL_CROSSING, caption: "Letting someone cross…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::BABY_BIRD, caption: "Putting something back…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SHY_GOOSE, caption: "Room for one more…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::LONG_SCARF, caption: "Knitting something to share…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::FIRST_BIKE, caption: "Letting go at the right time…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::FIRST_FLIGHT, caption: "Third time lucky…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::DRAWING, caption: "Framing this one…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::STARGAZING, caption: "Looking up for a moment…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::FIREFLIES, caption: "Catching one, letting it go…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SLOW_DANCE, caption: "Swaying along…", run: Seconds(6.0) },
    ClaudeAnim { picture: claude_anim::LEANING, caption: "Not moving a muscle…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::BULLETS, caption: "Not today…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::KUNG_FU, caption: "I know kung fu…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::NO_SPOON, caption: "There is no spoon…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SPOON_CODE, caption: "There is no spoon…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::CLAUDE_BENDS, caption: "There is no spoon…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SLOW_DODGE, caption: "Missed me…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::THE_JUMP, caption: "Free your mind…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::SEE_CODE, caption: "Seeing the code…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::HERO_LAND, caption: "Making an entrance…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::RABBIT_HOLE, caption: "Down the rabbit hole…", run: Seconds(10.0) },
    ClaudeAnim { picture: claude_anim::WHITE_RABBIT, caption: "Follow the white rabbit…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::MUSHROOM, caption: "One side makes you taller…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::CAT_GRIN, caption: "All that is left is a grin…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::TEA_PARTY, caption: "Tea party…", run: Seconds(9.0) },
    ClaudeAnim { picture: claude_anim::LOOKING_GLASS, caption: "Through the looking glass…", run: Seconds(9.0) },
];

/// Those that show with `AT_WORK` late at night, and at no other time
/// (`is_late_at_night`).
///
/// Needed because their words are about the hour: "Late one" at noon reads
/// as a mistake.
pub static LATE_AT_NIGHT: &[ClaudeAnim] = &[ClaudeAnim { picture: claude_anim::NIGHTCAP, caption: "Late one, Op…", run: Seconds(10.8) }];

/// The animations that show while Claude compacts the conversation: the
/// manifest's group "Compacting". Their words do not show: the line
/// beside one says that Claude compacts.
pub static COMPACTING: &[ClaudeAnim] = &[
    ClaudeAnim { picture: claude_anim::VACUUM_PACK, caption: "Vacuum packing…", run: Seconds(8.0) },
    ClaudeAnim { picture: claude_anim::OVERPACKED, caption: "Making it all fit…", run: Seconds(24.0) },
    ClaudeAnim { picture: claude_anim::CONVEYOR, caption: "Flattening the backlog…", run: Seconds(12.0) },
    ClaudeAnim { picture: claude_anim::DRINK_ME, caption: "Drink me…", run: Seconds(10.0) },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn anim_that_runs(seconds: f32) -> ClaudeAnim {
        ClaudeAnim { picture: claude_anim::BEACH, caption: "", run: Seconds(seconds) }
    }

    fn by_day() -> bool {
        false
    }

    fn is_one_of(anims: &[ClaudeAnim], anim: Option<&ClaudeAnim>) -> bool {
        anim.is_some_and(|anim| anims.contains(anim))
    }

    /// Red when a short animation shows for less than six seconds, when
    /// one under 20 s shows once, when one of 20 s or more shows twice,
    /// or when a picture would change in the middle of a run.
    #[test]
    fn an_animation_shows_for_whole_runs_and_six_seconds_at_least() {
        for (run, shown_for) in [(0.6, 6.0), (1.2, 6.0), (1.3, 6.5), (2.9, 8.7), (3.0, 6.0), (5.0, 10.0), (9.0, 18.0), (16.0, 32.0), (20.0, 20.0), (24.0, 24.0)] {
            let got: f32 = anim_that_runs(run).shown_for().0;
            assert!((got - shown_for).abs() < 0.001, "a run of {run} s shows for {shown_for} s, not {got} s");
        }
    }

    /// Red when an animation gives way before it was shown for its time,
    /// stays after it, shows twice in a row, or when one that shows while
    /// Claude works is one for compacting.
    #[test]
    fn another_animation_shows_once_one_was_shown_for_its_time() {
        let mut shown: ShownAnim = ShownAnim::new(7, by_day);
        assert!(shown.anim().is_none() && !shown.advance(Seconds(100.0)), "nothing shows before Claude works");
        assert!(shown.show_for(Some(AnimFor::Work)));
        let mut pictures: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for _ in 0..500 {
            let anim: &'static ClaudeAnim = shown.anim().expect("one shows while Claude works");
            assert!(is_one_of(AT_WORK, Some(anim)), "{anim:?}");
            pictures.insert(anim.caption);
            assert!(!shown.advance(Seconds(anim.shown_for().0 - 0.1)) && shown.anim() == Some(anim), "{anim:?} shows for its time");
            assert!(shown.advance(Seconds(0.2)), "{anim:?} gives way after its time");
            assert!(shown.anim().expect("the next one") != anim, "{anim:?} shows twice in a row");
        }
        assert!(pictures.len() > AT_WORK.len() / 2, "500 picks show most of them: {}", pictures.len());
    }

    /// Red when "Late one, Op…" shows by day, or never at night.
    #[test]
    fn late_one_shows_late_at_night_alone() {
        let is_late: Vec<i8> = (0..24).filter(|hour| is_late_at_night(*hour)).collect();
        assert_eq!(is_late, [0, 1, 2, 3, 4, 23]);
        let does_show = |is_late: fn() -> bool| -> bool {
            let mut shown: ShownAnim = ShownAnim::new(7, is_late);
            shown.show_for(Some(AnimFor::Work));
            // Each is shown for its time at once: none runs for an hour.
            (0..5000).any(|_| is_one_of(LATE_AT_NIGHT, shown.anim()) || !shown.advance(Seconds(3600.0)))
        };
        assert!(!does_show(by_day), "by day");
        assert!(does_show(|| true), "at night");
    }

    /// Red when the animation changes while Claude compacts, when it is
    /// none of those for compacting, or when it stays after that.
    #[test]
    fn compacting_shows_one_animation_until_it_is_over() {
        let mut shown: ShownAnim = ShownAnim::new(7, by_day);
        shown.show_for(Some(AnimFor::Work));
        assert!(shown.show_for(Some(AnimFor::Compacting)));
        let anim: Option<&'static ClaudeAnim> = shown.anim();
        assert!(is_one_of(COMPACTING, anim), "{anim:?}");
        for _ in 0..100 {
            assert!(!shown.advance(Seconds(30.0)) && shown.anim() == anim);
        }
        assert!(!shown.show_for(Some(AnimFor::Compacting)) && shown.anim() == anim);
        assert!(shown.show_for(Some(AnimFor::Work)) && is_one_of(AT_WORK, shown.anim()));
        assert!(shown.show_for(None) && shown.anim().is_none());
    }

    /// Red when work that goes on (a tool after thinking) starts another
    /// animation: the picture would change at each tool.
    #[test]
    fn work_that_goes_on_keeps_its_animation() {
        let mut shown: ShownAnim = ShownAnim::new(7, by_day);
        shown.show_for(Some(AnimFor::Work));
        let anim: Option<&'static ClaudeAnim> = shown.anim();
        assert!(!shown.show_for(Some(AnimFor::Work)) && shown.anim() == anim);
    }

    /// Red when the page would show no words beside an animation, when
    /// an animation's time is none, or when one picture is in the tables
    /// twice. Two pictures may say the same words.
    #[test]
    fn each_animation_has_words_a_time_and_a_picture_of_its_own() {
        let all: Vec<&ClaudeAnim> = AT_WORK.iter().chain(LATE_AT_NIGHT).chain(COMPACTING).collect();
        for (at, anim) in all.iter().enumerate() {
            assert!(!anim.caption.is_empty() && anim.run.0 > 0.0, "{anim:?}");
            assert!(all[..at].iter().all(|before| before.picture != anim.picture), "{anim:?} is there twice");
        }
    }
}
