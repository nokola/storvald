//! How large each part of a program shows, kept between runs (`ZoomLevels`):
//! the text of its files, its lists, its tabs.
//!
//! The person zooms a part with Ctrl and the wheel over it, or in the program's
//! settings. A level is every box's of its part, on every page. So the levels
//! are the program's, in its state, and each page writes them on its boxes
//! (`PageZoom`) as it draws its next frame.

use std::collections::BTreeMap;

use gogo_ui::zoom::{WHEEL_LEAST, WHEEL_MOST, ZoomSteps};
use gogo_ui::{EventKind, NodeId, ZoomBy, prop};
use serde::{Deserialize, Serialize};

use crate::pages::PageUi;

/// A part of a program that has a zoom level of its own. The program writes one
/// constant for each:
///
/// ```
/// use turbodot::ZoomPart;
///
/// const TEXT: ZoomPart = ZoomPart::new("text");
/// // A picture is looked at closely.
/// const PICTURE: ZoomPart = ZoomPart::new("picture").between(0.25, 8.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomPart {
    name: &'static str,
    least: f32,
    most: f32,
}

impl ZoomPart {
    /// `name`: what the file of the levels calls it. It zooms from half its
    /// size to three times.
    pub const fn new(name: &'static str) -> ZoomPart {
        ZoomPart { name, least: WHEEL_LEAST, most: WHEEL_MOST }
    }

    /// The same part, which zooms from `least` to `most`.
    pub const fn between(self, least: f32, most: f32) -> ZoomPart {
        ZoomPart { least, most, ..self }
    }

    /// The least and the most it zooms to.
    pub const fn ends(self) -> (f32, f32) {
        (self.least, self.most)
    }

    /// The level that a press on "+" gives, from `level`: the next ten percent
    /// up to 200 %, and the next fifty from there. The wheel stops anywhere
    /// between them.
    pub fn larger(self, level: f32) -> f32 {
        let percent: i32 = whole_percent(level);
        let step: i32 = if percent >= 200 { 50 } else { 10 };
        self.at_percent((percent.div_euclid(step) + 1) * step)
    }

    /// The level that a press on "−" gives, from `level` (`larger`).
    pub fn smaller(self, level: f32) -> f32 {
        let percent: i32 = whole_percent(level);
        let step: i32 = if percent > 200 { 50 } else { 10 };
        self.at_percent((percent - 1).div_euclid(step) * step)
    }

    fn at_percent(self, percent: i32) -> f32 {
        (percent as f32 / 100.0).clamp(self.least, self.most)
    }
}

fn whole_percent(level: f32) -> i32 {
    (level * 100.0).round() as i32
}

/// The zoom level of each part, 1 for the size as designed.
///
/// A program keeps it in what it writes between runs, with its other settings
/// (`write_whole`). The file has the parts that are not at 1, by their names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ZoomLevels(BTreeMap<String, f32>);

impl ZoomLevels {
    /// The level of `part`, between its ends whatever the file says.
    pub fn of(&self, part: ZoomPart) -> f32 {
        self.0.get(part.name).map_or(1.0, |level| level.clamp(part.least, part.most))
    }

    /// Keeps `level` for `part`, between its ends.
    pub fn set(&mut self, part: ZoomPart, level: f32) {
        let level: f32 = level.clamp(part.least, part.most);
        if level == 1.0 {
            self.0.remove(part.name);
        } else if let Some(kept) = self.0.get_mut(part.name) {
            *kept = level;
        } else {
            self.0.insert(part.name.to_string(), level);
        }
    }

    /// Zooms `part` as the person did over one of its boxes: `heard` is what
    /// the `on:zoom=` line there heard, and `step` how far a notch of the wheel
    /// goes.
    ///
    /// Returns whether it was a zoom: the levels are then to be written.
    pub fn take(&mut self, part: ZoomPart, heard: EventKind, step: WheelStep) -> bool {
        let EventKind::Zoom { by, .. } = heard else { return false };
        self.set(part, step.zoomed(part, self.of(part), by));
        true
    }
}

/// How much larger one notch of the wheel makes a part, in whole percent of the
/// size it has. A program whose person sets it keeps it as `ZoomLevels`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WheelStep {
    percent: u32,
}

impl Default for WheelStep {
    fn default() -> WheelStep {
        WheelStep { percent: 4 }
    }
}

impl WheelStep {
    /// The ones that `larger` and `smaller` go through.
    const PERCENTS: [u32; 9] = [1, 2, 3, 4, 5, 10, 15, 20, 25];

    /// `percent`, from 1 to 25.
    pub fn of_percent(percent: u32) -> WheelStep {
        WheelStep { percent: percent.clamp(1, 25) }
    }

    /// From 1 to 25 whatever the file says.
    pub fn percent(self) -> u32 {
        WheelStep::of_percent(self.percent).percent
    }

    /// The next larger one, for a "+" in the settings. `None`: it is the
    /// largest.
    pub fn larger(self) -> Option<WheelStep> {
        WheelStep::PERCENTS.into_iter().find(|percent| *percent > self.percent()).map(WheelStep::of_percent)
    }

    /// The next smaller one. `None`: it is the smallest.
    pub fn smaller(self) -> Option<WheelStep> {
        WheelStep::PERCENTS.into_iter().rev().find(|percent| *percent < self.percent()).map(WheelStep::of_percent)
    }

    /// The level of `part` once the person did `by` over it at `level`.
    fn zoomed(self, part: ZoomPart, level: f32, by: ZoomBy) -> f32 {
        ZoomSteps { notch: 1.0 + self.percent() as f32 / 100.0, least: part.least, most: part.most }.zoomed(level, by)
    }
}

/// The zoom of one part of the program on one page: writes its level on the
/// page's boxes when they show another. A page has one for each part it shows.
///
/// Needed because the levels are the whole program's: a wheel over one file
/// zooms every open file, and each page finds out in its own next frame.
#[derive(Clone, Copy, Debug)]
pub struct PageZoom {
    part: ZoomPart,
    shown: f32,
}

impl PageZoom {
    /// For boxes whose file writes no `zoom=`.
    pub const fn new(part: ZoomPart) -> PageZoom {
        PageZoom { part, shown: 1.0 }
    }

    /// The level to write when the page writes it in its own way. `None`: the
    /// boxes have it.
    pub fn due(&mut self, levels: &ZoomLevels) -> Option<f32> {
        let level: f32 = levels.of(self.part);
        (std::mem::replace(&mut self.shown, level) != level).then_some(level)
    }

    /// Writes the level on `boxes`: they glide to it. For a page's `frame`,
    /// with `host.ui`.
    pub fn apply(&mut self, ui: &mut PageUi, levels: &ZoomLevels, boxes: &[NodeId]) {
        if let Some(level) = self.due(levels) {
            for node in boxes {
                ui.runtime.set_prop(*node, prop::ZOOM, level);
            }
        }
    }

    /// As `apply`, with no glide. For a page's `show`: nobody saw it at the
    /// level before.
    pub fn apply_at_once(&mut self, ui: &mut PageUi, levels: &ZoomLevels, boxes: &[NodeId]) {
        if let Some(level) = self.due(levels) {
            for node in boxes {
                ui.runtime.set_prop_instant(*node, prop::ZOOM, level);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: ZoomPart = ZoomPart::new("text");
    const PICTURE: ZoomPart = ZoomPart::new("picture").between(0.25, 8.0);

    #[test]
    fn a_press_steps_to_whole_tens_and_fifties() {
        let (up, down) = (|level: f32| PICTURE.larger(level), |level: f32| PICTURE.smaller(level));
        assert_eq!((up(1.0), down(1.0)), (1.1, 0.9));
        assert_eq!((up(1.21), down(1.21)), (1.3, 1.2), "from between two");
        assert_eq!((up(2.0), down(2.0)), (2.5, 1.9));
        assert_eq!((up(2.2), down(2.2)), (2.5, 2.0));
        assert_eq!((up(8.0), down(0.3), down(0.25)), (8.0, 0.25, 0.25), "at the ends");
        assert_eq!((TEXT.larger(3.0), TEXT.smaller(0.5)), (3.0, 0.5));
    }

    #[test]
    fn a_wheel_step_goes_by_ones_then_fives() {
        assert_eq!(WheelStep::default().percent(), 4);
        let step: WheelStep = WheelStep::of_percent(1);
        assert_eq!(step.smaller(), None);
        let up: Vec<u32> = std::iter::successors(Some(step), |step| step.larger()).map(WheelStep::percent).collect();
        assert_eq!(up, WheelStep::PERCENTS);
        let odd: WheelStep = serde_json::from_str("7").expect("a step");
        assert_eq!((odd.larger(), odd.smaller()), (Some(WheelStep::of_percent(10)), Some(WheelStep::of_percent(5))), "from between two");
        let (none, huge): (WheelStep, WheelStep) = (serde_json::from_str("0").expect("a step"), serde_json::from_str("900").expect("a step"));
        assert_eq!((none.percent(), huge.percent(), huge.larger()), (1, 25, None), "whatever the file says");
        assert!((step.zoomed(TEXT, 1.5, ZoomBy::Notches(2.0)) - 1.5 * 1.01 * 1.01).abs() < 1e-5);
        assert_eq!(step.zoomed(TEXT, 1.5, ZoomBy::Factor(1.2)), 1.5 * 1.2, "two fingers go as far as they move");
    }

    #[test]
    fn a_level_stays_between_its_ends_and_is_kept_by_name() {
        let mut levels: ZoomLevels = ZoomLevels::default();
        assert_eq!(levels.of(TEXT), 1.0);
        levels.set(TEXT, 100.0);
        levels.set(PICTURE, 0.5);
        assert_eq!((levels.of(TEXT), levels.of(PICTURE)), (3.0, 0.5));
        assert_eq!(serde_json::to_string(&levels).expect("levels"), "{\"picture\":0.5,\"text\":3.0}");
        levels.set(TEXT, 1.0);
        assert_eq!(serde_json::to_string(&levels).expect("levels"), "{\"picture\":0.5}", "as designed: nothing to keep");
        let odd: ZoomLevels = serde_json::from_str("{ \"text\": -4.0, \"a part of a later version\": 1.25 }").expect("levels");
        assert_eq!((odd.of(TEXT), odd.of(PICTURE)), (0.5, 1.0));
    }
}
