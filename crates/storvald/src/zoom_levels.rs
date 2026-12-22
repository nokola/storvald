//! How large each part of Storvald shows (`ZoomLevels`): the text of files,
//! Markdown as it reads, the project's tree, tabs, the preview of a page,
//! terminals and chats.
//!
//! The person zooms a part with Ctrl and the wheel over it, or in Settings. A
//! level is every box's of its part: each open file's text, in every project.
//! So the levels are the program's (`AppState::settings`), and each page
//! writes them on its boxes (`ZoomFollower`) as it draws its next frame.

use serde::{Deserialize, Serialize};
use turbodot::gogo::zoom::ZoomSteps;
use turbodot::gogo::{NodeId, ZoomBy};
use turbodot::prelude::*;

use crate::AppState;

/// A part of Storvald that has a zoom level of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomPart {
    /// Files shown as text, a Markdown file as it is written too.
    Text,
    /// The side pane of a project: its tree, and its name over it.
    ProjectTree,
    /// The tabs of the window, and those of a project's panes.
    Tabs,
    /// The page a `.gogo` file makes.
    UiPreview,
    /// Markdown files as they read.
    MarkdownPreview,
    /// Terminals.
    Terminal,
    /// Chats.
    AiSessions,
}

impl ZoomPart {
    /// Every part, in the order Settings lists them.
    pub const ALL: [ZoomPart; 7] = [ZoomPart::Text, ZoomPart::ProjectTree, ZoomPart::Tabs, ZoomPart::UiPreview, ZoomPart::MarkdownPreview, ZoomPart::Terminal, ZoomPart::AiSessions];

    /// What Settings calls it.
    pub fn title(self) -> &'static str {
        match self {
            ZoomPart::Text => "Text",
            ZoomPart::ProjectTree => "Project Tree",
            ZoomPart::Tabs => "Tabs",
            ZoomPart::UiPreview => "UI Preview",
            ZoomPart::MarkdownPreview => "Markdown Preview",
            ZoomPart::Terminal => "Terminal",
            ZoomPart::AiSessions => "AI Sessions",
        }
    }

    /// The least and the most it zooms to. A page in the preview is looked at
    /// closely, or whole when it is large.
    pub fn ends(self) -> (f32, f32) {
        if self == ZoomPart::UiPreview { (0.25, 8.0) } else { (turbodot::gogo::zoom::WHEEL_LEAST, turbodot::gogo::zoom::WHEEL_MOST) }
    }
}

/// The zoom level of each part, 1 for the size as designed. Kept between runs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoomLevels {
    text: f32,
    project_tree: f32,
    tabs: f32,
    ui_preview: f32,
    markdown_preview: f32,
    terminal: f32,
    ai_sessions: f32,
}

impl Default for ZoomLevels {
    fn default() -> ZoomLevels {
        ZoomLevels { text: 1.0, project_tree: 1.0, tabs: 1.0, ui_preview: 1.0, markdown_preview: 1.0, terminal: 1.0, ai_sessions: 1.0 }
    }
}

impl ZoomLevels {
    /// The level of `part`, between its ends whatever the file of the settings
    /// says.
    pub fn of(&self, part: ZoomPart) -> f32 {
        let (least, most): (f32, f32) = part.ends();
        self.kept(part).clamp(least, most)
    }

    /// Keeps `level` for `part`, between its ends.
    pub fn set(&mut self, part: ZoomPart, level: f32) {
        let (least, most): (f32, f32) = part.ends();
        let kept: &mut f32 = match part {
            ZoomPart::Text => &mut self.text,
            ZoomPart::ProjectTree => &mut self.project_tree,
            ZoomPart::Tabs => &mut self.tabs,
            ZoomPart::UiPreview => &mut self.ui_preview,
            ZoomPart::MarkdownPreview => &mut self.markdown_preview,
            ZoomPart::Terminal => &mut self.terminal,
            ZoomPart::AiSessions => &mut self.ai_sessions,
        };
        *kept = level.clamp(least, most);
    }

    fn kept(&self, part: ZoomPart) -> f32 {
        match part {
            ZoomPart::Text => self.text,
            ZoomPart::ProjectTree => self.project_tree,
            ZoomPart::Tabs => self.tabs,
            ZoomPart::UiPreview => self.ui_preview,
            ZoomPart::MarkdownPreview => self.markdown_preview,
            ZoomPart::Terminal => self.terminal,
            ZoomPart::AiSessions => self.ai_sessions,
        }
    }
}

/// How much larger one notch of the wheel makes a part ("Wheel step" in
/// Settings), in whole percent of the size it has. Kept between runs.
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
    /// The ones "+" and "−" in Settings go through.
    const PERCENTS: [u32; 9] = [1, 2, 3, 4, 5, 10, 15, 20, 25];

    /// `percent`, between the ends of the ones Settings has.
    pub fn of_percent(percent: u32) -> WheelStep {
        WheelStep { percent: percent.clamp(1, 25) }
    }

    /// Between its ends whatever the file of the settings says.
    pub fn percent(self) -> u32 {
        WheelStep::of_percent(self.percent).percent
    }

    /// The next larger one. `None`: it is the largest.
    pub fn larger(self) -> Option<WheelStep> {
        WheelStep::PERCENTS.into_iter().find(|percent| *percent > self.percent()).map(WheelStep::of_percent)
    }

    /// The next smaller one. `None`: it is the smallest.
    pub fn smaller(self) -> Option<WheelStep> {
        WheelStep::PERCENTS.into_iter().rev().find(|percent| *percent < self.percent()).map(WheelStep::of_percent)
    }

    /// The level of `part` once the person did `by` over it at `level`.
    pub fn zoomed(self, part: ZoomPart, level: f32, by: ZoomBy) -> f32 {
        let (least, most): (f32, f32) = part.ends();
        ZoomSteps { notch: 1.0 + self.percent() as f32 / 100.0, least, most }.zoomed(level, by)
    }
}

/// The next level of `part` that a press on "+" or "−" in Settings gives: tens
/// of a percent up to 200 %, and fifties from there. The wheel stops anywhere
/// between them.
pub fn next_level(part: ZoomPart, level: f32, is_larger: bool) -> f32 {
    let (least, most): (f32, f32) = part.ends();
    let percent: i32 = (level * 100.0).round() as i32;
    let step: i32 = if percent > 200 || (percent == 200 && is_larger) { 50 } else { 10 };
    let next: i32 = if is_larger { (percent / step + 1) * step } else { (percent - 1).div_euclid(step) * step };
    (next as f32 / 100.0).clamp(least, most)
}

/// `level` as Settings says it: `110%`.
pub fn in_percent(level: f32) -> String {
    format!("{:.0}%", level * 100.0)
}

/// Writes the level of one part on a page's boxes when it is another than they
/// show.
///
/// Needed because the levels are the whole program's: a wheel over one file
/// zooms every open file, and each page finds out in its own next frame.
#[derive(Clone, Copy, Debug)]
pub struct ZoomFollower {
    part: ZoomPart,
    shown: f32,
}

impl ZoomFollower {
    /// For boxes whose file writes no `zoom=`.
    pub const fn new(part: ZoomPart) -> ZoomFollower {
        ZoomFollower { part, shown: 1.0 }
    }

    /// Returns the level to write, `None` when the boxes have it.
    pub fn due(&mut self, app: &AppState) -> Option<f32> {
        let level: f32 = app.settings.zoom.of(self.part);
        (std::mem::replace(&mut self.shown, level) != level).then_some(level)
    }

    /// Writes the level on `boxes`: they glide to it. For a page's `frame`.
    pub fn follow(&mut self, host: &mut Host<AppState>, boxes: &[NodeId]) {
        if let Some(level) = self.due(host.app) {
            for node in boxes {
                host.ui.runtime.set_prop(*node, prop::ZOOM, level);
            }
        }
    }

    /// As `follow`, with no glide. For a page's `show`: nobody saw it at the
    /// level before.
    pub fn follow_at_once(&mut self, host: &mut Host<AppState>, boxes: &[NodeId]) {
        if let Some(level) = self.due(host.app) {
            for node in boxes {
                host.ui.runtime.set_prop_instant(*node, prop::ZOOM, level);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_steps_to_whole_tens_and_fifties() {
        let up = |level: f32| next_level(ZoomPart::UiPreview, level, true);
        let down = |level: f32| next_level(ZoomPart::UiPreview, level, false);
        assert_eq!((up(1.0), down(1.0)), (1.1, 0.9));
        assert_eq!((up(1.21), down(1.21)), (1.3, 1.2), "from between two");
        assert_eq!((up(2.0), down(2.0)), (2.5, 1.9));
        assert_eq!((up(2.2), down(2.2)), (2.5, 2.0));
        assert_eq!((up(8.0), down(0.3), down(0.25)), (8.0, 0.25, 0.25), "at the ends");
        assert_eq!((next_level(ZoomPart::Text, 3.0, true), next_level(ZoomPart::Text, 0.5, false)), (3.0, 0.5));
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
        assert!((step.zoomed(ZoomPart::Text, 1.5, ZoomBy::Notches(2.0)) - 1.5 * 1.01 * 1.01).abs() < 1e-5);
        assert_eq!(step.zoomed(ZoomPart::Text, 1.5, ZoomBy::Factor(1.2)), 1.5 * 1.2, "two fingers go as far as they move");
    }

    #[test]
    fn a_level_stays_between_its_ends() {
        let mut levels: ZoomLevels = ZoomLevels::default();
        for part in ZoomPart::ALL {
            assert_eq!(levels.of(part), 1.0);
            levels.set(part, 100.0);
            assert_eq!(levels.of(part), part.ends().1, "{}", part.title());
        }
        let odd: ZoomLevels = serde_json::from_str("{ \"text\": -4.0, \"tabs\": 1.25 }").expect("levels");
        assert_eq!((odd.of(ZoomPart::Text), odd.of(ZoomPart::Tabs), odd.of(ZoomPart::Terminal)), (0.5, 1.25, 1.0));
    }
}
