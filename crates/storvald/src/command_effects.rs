//! Small effects of letters and signs that play beside a command that runs, each
//! with a title, and which of them shows now.
//!
//! Needed because a command can run for minutes: the person who waits sees that
//! it does, with another picture now and then.
//!
//! An effect is a function of the time that draws into a `Surface`
//! (`drawings`), so it needs no file, and takes the chat's color.

mod drawings;
mod signs;

use std::time::{Duration, Instant};

use turbodot::gogo::SurfaceCommands;
use turbodot::gogo::outlines::motion::Seconds;

use crate::random::Random;
use signs::Signs;

/// The size an effect is drawn for, which the page's file gives its `Surface`.
pub const WIDTH: f64 = 72.0;
pub const HEIGHT: f64 = 28.0;

/// How long a command runs before an effect takes the place of its ring.
///
/// Needed because an effect moves the command's words to the right: at once,
/// the words of each quick command would jump there and back.
pub const SHOWS_AFTER: Duration = Duration::from_secs(2);

/// How long one picture of an effect shows before the next.
pub const PICTURE_TIME: Duration = Duration::from_millis(40);

/// Shortest time an effect shows before another takes its place.
///
/// Needed because each has a title of another length: with a new one every few
/// seconds the command's words, right of it, would not stand still to be read.
const MIN_SHOWN_SECONDS: Seconds = Seconds(20.0);

/// An effect's rare title shows once in so many times.
const RARE_TITLE_ONCE_IN: usize = 12;

/// One effect.
pub struct CommandEffect {
    /// Draws it as it is so many seconds after it began.
    draw: fn(&mut Signs<'_, '_>, f64),
    /// How long it takes to play once. Some never repeat: theirs is a time after
    /// which the next one may come.
    run: Seconds,
    /// What shows beside it: one of these.
    titles: &'static [&'static str],
    /// A title that shows now and then.
    rare_title: Option<&'static str>,
}

impl CommandEffect {
    /// How long it shows before another takes its place: whole runs, so it never
    /// ends in the middle of one.
    fn shown_for(&self) -> Duration {
        // Less a thousandth: 20 s of a 5 s run are 4 runs, and a run that is
        // rounded up makes them 4.000001.
        let runs: f32 = (MIN_SHOWN_SECONDS.0 / self.run.0 - 0.001).ceil();
        Duration::from_secs_f32(self.run.0 * runs)
    }
}

/// The effect that shows beside a command, and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownEffect {
    /// Its place in `EFFECTS`.
    at: usize,
    pub title: &'static str,
    /// When it began.
    pub since: Instant,
    /// When the command began.
    command_since: Instant,
}

impl ShownEffect {
    /// The effect at the place `at` of `EFFECTS`, beside a command, both from
    /// `since` on.
    ///
    /// Needed so a test draws each of them.
    pub fn of_place(at: usize, since: Instant) -> ShownEffect {
        ShownEffect { at, title: EFFECTS[at].titles[0], since, command_since: since }
    }

    /// The number of the picture it shows at `now`, from 0: another one after
    /// each `PICTURE_TIME`.
    pub fn picture_at(&self, now: Instant) -> u128 {
        now.duration_since(self.since).as_nanos() / PICTURE_TIME.as_nanos()
    }

    /// Draws it into `out` in `color`, as it is at `now`.
    pub fn draw(&self, now: Instant, color: [u8; 3], out: &mut SurfaceCommands<'_>) {
        let seconds_since = |began: Instant| now.duration_since(began).as_secs_f64();
        let mut signs: Signs<'_, '_> = Signs::new(out, color, seconds_since(self.command_since));
        (EFFECTS[self.at].draw)(&mut signs, seconds_since(self.since));
    }
}

/// Picks the effect that shows beside the command that runs.
///
/// Needed apart from the chat so that which one shows, and for how long, is
/// checked with no chat.
pub struct EffectPicker {
    random: Random,
    now: Option<ShownEffect>,
}

impl Default for EffectPicker {
    fn default() -> EffectPicker {
        EffectPicker { random: Random::seeded_by_os(), now: None }
    }
}

impl EffectPicker {
    pub fn shown(&self) -> Option<&ShownEffect> {
        self.now.as_ref()
    }

    /// Takes in what runs at `now`: a command since `command_since`, or `None`
    /// for nothing that an effect plays beside. An effect that was shown for its
    /// time gives way to another one.
    ///
    /// Returns whether another effect shows than before the call, or another
    /// command is the one that has run longest.
    pub fn follow(&mut self, command_since: Option<Instant>, now: Instant) -> bool {
        let before: Option<ShownEffect> = self.now;
        self.now = command_since.map(|command_since| match before {
            Some(shown) if now.duration_since(shown.since) < EFFECTS[shown.at].shown_for() => ShownEffect { command_since, ..shown },
            _ => self.pick(before, command_since, now),
        });
        self.now != before
    }

    /// Another effect than `before`, from `now` on.
    fn pick(&mut self, before: Option<ShownEffect>, command_since: Instant, now: Instant) -> ShownEffect {
        let mut at: usize = self.random.below(EFFECTS.len());
        if before.is_some_and(|before| before.at == at) {
            at = (at + 1) % EFFECTS.len();
        }
        let CommandEffect { titles, rare_title, .. } = &EFFECTS[at];
        let rare_title: Option<&'static str> = rare_title.filter(|_| self.random.below(RARE_TITLE_ONCE_IN) == 0);
        let title: &'static str = rare_title.unwrap_or_else(|| titles[self.random.below(titles.len())]);
        ShownEffect { at, title, since: now, command_since }
    }
}

/// Every effect.
pub static EFFECTS: [CommandEffect; 63] = [
    CommandEffect { draw: drawings::system_active, run: Seconds(5.0), titles: &["Systems hot"], rare_title: None },
    CommandEffect { draw: drawings::lock_picking, run: Seconds(5.0), titles: &["Going in"], rare_title: None },
    CommandEffect { draw: drawings::three_lanes, run: Seconds(5.0), titles: &["All cores"], rare_title: Some("Making the other line faster") },
    CommandEffect { draw: drawings::three_locks, run: Seconds(6.0), titles: &["I'm in"], rare_title: None },
    CommandEffect { draw: drawings::rain, run: Seconds(6.0), titles: &["Follow the white rabbit"], rare_title: None },
    CommandEffect { draw: drawings::helix, run: Seconds(6.0), titles: &["Built different"], rare_title: None },
    CommandEffect { draw: drawings::circuit, run: Seconds(6.0), titles: &["Bare metal"], rare_title: None },
    CommandEffect { draw: drawings::slot_reels, run: Seconds(6.0), titles: &["Never tell me the odds"], rare_title: Some("Reusing background people") },
    CommandEffect { draw: drawings::glitch, run: Seconds(6.0), titles: &["There is no spoon"], rare_title: Some("Patching the simulation") },
    CommandEffect { draw: drawings::typing, run: Seconds(2.2222), titles: &["It's a UNIX system"], rare_title: None },
    CommandEffect { draw: drawings::ripple, run: Seconds(6.0), titles: &["Reticulating splines"], rare_title: Some("Checking the edge of the map") },
    CommandEffect { draw: drawings::stacking_up, run: Seconds(5.1111), titles: &["Combo x3"], rare_title: None },
    CommandEffect { draw: drawings::braille_wave, run: Seconds(6.0), titles: &["Steady"], rare_title: None },
    CommandEffect { draw: drawings::access_granted, run: Seconds(5.0), titles: &["Root access", "God mode"], rare_title: None },
    CommandEffect { draw: drawings::firewall_breach, run: Seconds(5.0), titles: &["Punch it", "Full send"], rare_title: None },
    CommandEffect { draw: drawings::cipher_wheel, run: Seconds(6.0), titles: &["Decrypting"], rare_title: None },
    CommandEffect { draw: drawings::address_log, run: Seconds(6.0), titles: &["Counting cycles"], rare_title: None },
    CommandEffect { draw: drawings::binary_counter, run: Seconds(6.0), titles: &["Every byte counts"], rare_title: None },
    CommandEffect { draw: drawings::handshake, run: Seconds(4.2), titles: &["Handshake accepted"], rare_title: None },
    CommandEffect { draw: drawings::hop_trace, run: Seconds(2.8), titles: &["Patching through"], rare_title: None },
    CommandEffect { draw: drawings::uplink, run: Seconds(4.0), titles: &["Uplink established"], rare_title: None },
    CommandEffect { draw: drawings::run_timer, run: Seconds(20.0), titles: &["88 miles per hour", "Pedal down"], rare_title: Some("Fixing yesterday") },
    CommandEffect { draw: drawings::countdown, run: Seconds(5.0), titles: &["All stations go", "Escape velocity"], rare_title: None },
    CommandEffect { draw: drawings::dead_drop, run: Seconds(4.6), titles: &["In position"], rare_title: Some("Sending the quiet van") },
    CommandEffect { draw: drawings::ghost_typing, run: Seconds(5.0), titles: &["Ghost in the shell"], rare_title: None },
    CommandEffect { draw: drawings::blackout, run: Seconds(5.2), titles: &["Cold boot"], rare_title: Some("Resetting the moon set") },
    CommandEffect { draw: drawings::memory_count, run: Seconds(25.0), titles: &["640K is enough"], rare_title: None },
    CommandEffect { draw: drawings::disk_defrag, run: Seconds(6.2857), titles: &["High density"], rare_title: Some("Hiding the seams") },
    CommandEffect { draw: drawings::modem, run: Seconds(6.0), titles: &["Dialing in", "Carrier detected"], rare_title: None },
    CommandEffect { draw: drawings::crt_power_on, run: Seconds(5.0), titles: &["Reactor online", "Praise the sun"], rare_title: Some("Dimming the moon") },
    CommandEffect { draw: drawings::dos_prompt, run: Seconds(10.4), titles: &["Loading high"], rare_title: None },
    CommandEffect { draw: drawings::drive_seek, run: Seconds(6.0), titles: &["Parking the heads"], rare_title: Some("Moving Atlantis slightly left") },
    CommandEffect { draw: drawings::turbo_button, run: Seconds(4.4), titles: &["Overclocked"], rare_title: Some("Slowing down the old phones") },
    CommandEffect { draw: drawings::tape_loading, run: Seconds(6.0), titles: &["Press play on tape"], rare_title: Some("Updating bird firmware") },
    CommandEffect { draw: drawings::satellite_link, run: Seconds(6.0), titles: &["Long-range scan"], rare_title: Some("It was a weather balloon") },
    CommandEffect { draw: drawings::orbit_track, run: Seconds(2.8), titles: &["Leaving orbit"], rare_title: Some("Second take, same moon") },
    CommandEffect { draw: drawings::blast_door, run: Seconds(6.0), titles: &["Shields up"], rare_title: Some("Nothing to see in Nevada") },
    CommandEffect { draw: drawings::going_down, run: Seconds(10.9091), titles: &["Boss phase"], rare_title: None },
    CommandEffect { draw: drawings::target_lock, run: Seconds(5.0), titles: &["Locked in"], rare_title: Some("Relocating Bigfoot") },
    CommandEffect { draw: drawings::world_pings, run: Seconds(6.0), titles: &["Hack the planet"], rare_title: Some("Bird 4,117 is back online") },
    CommandEffect { draw: drawings::radar_sweep, run: Seconds(4.8332), titles: &["On approach"], rare_title: Some("Installing bird monitors") },
    CommandEffect { draw: drawings::voice_match, run: Seconds(5.0), titles: &["Copy that"], rare_title: Some("Swamp gas confirmed") },
    CommandEffect { draw: drawings::keycard, run: Seconds(4.6), titles: &["Assuming control"], rare_title: Some("Badging into Hangar 18") },
    CommandEffect { draw: drawings::two_keys, run: Seconds(6.0), titles: &["Make it so", "So say we all"], rare_title: Some("Moving the keys you just put down") },
    CommandEffect { draw: drawings::numbers_station, run: Seconds(3.75), titles: &["Kept you waiting, huh?"], rare_title: None },
    CommandEffect { draw: drawings::morse, run: Seconds(7.8261), titles: &["Signal found"], rare_title: None },
    CommandEffect { draw: drawings::microfilm, run: Seconds(6.0), titles: &["Eyes on"], rare_title: None },
    CommandEffect { draw: drawings::laser_hallway, run: Seconds(6.0), titles: &["Noclip"], rare_title: None },
    CommandEffect { draw: drawings::wiretap, run: Seconds(6.0), titles: &["On the wire"], rare_title: None },
    CommandEffect { draw: drawings::burn_after_reading, run: Seconds(6.0), titles: &["No safety net"], rare_title: Some("This meeting didn't happen") },
    CommandEffect { draw: drawings::submarine_ping, run: Seconds(5.0), titles: &["Standing by"], rare_title: Some("Feeding the thing in the lake") },
    CommandEffect { draw: drawings::safe_house, run: Seconds(7.0), titles: &["Holding position"], rare_title: None },
    CommandEffect { draw: drawings::red_phone, run: Seconds(8.0), titles: &["Zero latency"], rare_title: None },
    CommandEffect { draw: drawings::sine_scroller, run: Seconds(16.4286), titles: &["Sine scroller", "Greetz"], rare_title: None },
    CommandEffect { draw: drawings::raster_bars, run: Seconds(6.0), titles: &["Copper bars", "Syncing the raster"], rare_title: Some("Repainting the horizon") },
    CommandEffect { draw: drawings::starfield, run: Seconds(6.0), titles: &["Warp stable", "Plotting the jump"], rare_title: None },
    CommandEffect { draw: drawings::plasma, run: Seconds(6.0), titles: &["Plasma on"], rare_title: Some("Adjusting cloud cover") },
    CommandEffect { draw: drawings::music_tracker, run: Seconds(10.6667), titles: &["Party version", "Heavy metal"], rare_title: None },
    CommandEffect { draw: drawings::endless_maze, run: Seconds(6.0), titles: &["Nightmare difficulty"], rare_title: None },
    CommandEffect { draw: drawings::load_from_disk, run: Seconds(7.0), titles: &["LOAD \"*\",8,1", "Insert disk 2"], rare_title: Some("Reloading the same cat") },
    CommandEffect { draw: drawings::wire_cube, run: Seconds(6.0), titles: &["64K or less", "On the Grid"], rare_title: None },
    CommandEffect { draw: drawings::level_meters, run: Seconds(6.0), titles: &["Redline", "Power overwhelming"], rare_title: Some("Recharging the pigeons") },
    CommandEffect { draw: drawings::twister, run: Seconds(6.0), titles: &["Do a barrel roll", "Folding space"], rare_title: None },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when an effect ends in the middle of a run, or gives way before the
    /// person read the words beside it.
    #[test]
    fn an_effect_shows_for_whole_runs_and_twenty_seconds_at_least() {
        for effect in &EFFECTS {
            let (shown, run): (f32, f32) = (effect.shown_for().as_secs_f32(), effect.run.0);
            let runs: f32 = shown / run;
            assert!((runs - runs.round()).abs() < 0.001 && (19.9..=40.0).contains(&shown), "{:?}: {runs} runs of {run} s", effect.titles);
        }
    }

    /// Red when an effect changes while it has time left, stays after that, shows
    /// twice in a row, or stays once no command runs. Each of its titles shows,
    /// the rare one seldom.
    #[test]
    fn another_effect_shows_once_one_was_shown_for_its_time() {
        let mut picker: EffectPicker = EffectPicker { random: Random::new(7), now: None };
        let began: Instant = Instant::now();
        assert!(!picker.follow(None, began) && picker.shown().is_none(), "nothing runs");
        let mut now: Instant = began;
        let mut titles: Vec<&str> = Vec::new();
        for _ in 0..12_000 {
            assert!(picker.follow(Some(began), now), "another one");
            let shown: ShownEffect = *picker.shown().expect("a command runs");
            titles.push(shown.title);
            let time: Duration = EFFECTS[shown.at].shown_for();
            assert!(!picker.follow(Some(began), now + time - Duration::from_millis(1)) && picker.shown() == Some(&shown), "{} shows for its time", shown.title);
            now += time;
            assert!(picker.follow(Some(began), now) && picker.shown().expect("the next").at != shown.at, "{} gives way", shown.title);
            now += Duration::from_secs(60);
        }
        for CommandEffect { titles: usual, rare_title, .. } in &EFFECTS {
            let count = |title: &str| titles.iter().filter(|shown| **shown == title).count();
            let usual: Vec<usize> = usual.iter().map(|title| count(title)).collect();
            let rare: Option<usize> = rare_title.map(count);
            assert!(usual.iter().all(|count| *count > 0) && rare.is_none_or(|rare| rare > 0 && rare < usual.iter().sum::<usize>()), "{rare_title:?}: {rare:?} times, the usual ones {usual:?}");
        }
        assert!(picker.follow(None, now) && picker.shown().is_none(), "the command ended");
    }
}
