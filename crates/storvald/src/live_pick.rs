//! Pick on the program that runs live: the box under the mouse is outlined, and
//! a click opens the line of the `.gogo` file that wrote it. It is the tool of a
//! page's preview (`pick_tool`), but only the program itself knows its boxes.
//!
//! ```text
//! the mouse moves  -- `at 120,300 px` ->  Rinko  ->  the program
//! an outline     <- `ui/home.gogo:12 Button play 72,280 396x78 px` --
//! ```
//!
//! One question is open at a time. The newest place waits for its turn, and
//! those between are dropped, so a program that is slow to answer is never
//! behind the mouse by more than one.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use turbodot::MarkLook;
use turbodot::gogo::{PointEpx, PointPx, Px, RectEpx, RectPx};

use crate::live_run::Answer;
use crate::pick_tool::{PICKED, PickTool, Picking, UNDER_MOUSE};

/// How long after the wheel turned, or a change went in, the program is asked
/// again and again: its boxes glide to where they go.
const MOVES_FOR: Duration = Duration::from_millis(500);

/// How far from the click the mouse is still on the box it picked: a hand is
/// never quite still.
const NEAR: Px = Px(6.0);

/// A box of the program.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveBox {
    /// The file that wrote it, from the folder of who asked.
    pub file: PathBuf,
    /// From 1.
    pub line: u32,
    /// In the program's window.
    rect: RectPx,
}

impl LiveBox {
    /// The box a line of `rinko ask at` tells of:
    /// `ui/home_page.gogo:12 Button newGame 72,380 396x78 px`. `None`: one no
    /// file wrote, or one out of view.
    fn of(line: &str) -> Option<LiveBox> {
        let (file, rest) = line.split_once(".gogo:")?;
        let mut words = rest.split(' ');
        let line: u32 = words.next()?.parse().ok()?;
        let mut from_end = words.rev();
        if from_end.next() != Some("px") {
            return None;
        }
        let (size, place): (&str, &str) = (from_end.next()?, from_end.next()?);
        let two = |words: &str, between: char| {
            let (one, other) = words.split_once(between)?;
            Some((Px(one.parse().ok()?), Px(other.parse().ok()?)))
        };
        let ((x, y), (w, h)) = (two(place, ',')?, two(size, 'x')?);
        Some(LiveBox { file: format!("{file}.gogo").into(), line, rect: RectPx { x, y, w, h } })
    }

    /// Those an answer tells of, the one a person means first. One of each line:
    /// a click again goes to another.
    fn all_of(answer: &str) -> Vec<LiveBox> {
        let mut all: Vec<LiveBox> = Vec::new();
        for one in answer.lines().filter_map(LiveBox::of) {
            if !all.iter().any(|before| before.is_of_line(&one)) {
                all.push(one);
            }
        }
        all
    }

    fn is_of_line(&self, other: &LiveBox) -> bool {
        self.line == other.line && self.file == other.file
    }
}

/// What is to be known of a place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Question {
    /// The box the mouse is over.
    Hover(PointPx),
    /// The box a click picks. `is_again`: the one under the box picked last.
    Click { at: PointPx, is_again: bool },
}

/// Pick, as the pane of the program has it.
#[derive(Default)]
pub struct LivePick {
    pub tool: PickTool,
    /// Where the mouse is on the program while Pick is on.
    mouse: Option<PointPx>,
    under_mouse: Option<LiveBox>,
    picked: Option<LiveBox>,
    /// Where the click was that picked it, until the program scrolls.
    picked_at: Option<PointPx>,
    /// It is known where the box picked is.
    is_picked_outlined: bool,
    /// The question the program has, with its number.
    open: Option<(u32, Question)>,
    last_number: u32,
    /// Those that wait: a click, and the newest place of the mouse.
    click: Option<Question>,
    hover: Option<Question>,
    moves_until: Option<Instant>,
}

impl LivePick {
    /// Turns it on or off. Off, no box is outlined.
    pub fn set(&mut self, picking: Picking) {
        self.tool.set(picking);
        if picking == Picking::Off {
            *self = LivePick { tool: std::mem::take(&mut self.tool), last_number: self.last_number, ..LivePick::default() };
        }
    }

    /// The mouse is here on the program now; `None`: it left.
    pub fn point(&mut self, at: Option<PointPx>) {
        self.mouse = at;
        self.hover = at.map(Question::Hover);
        if at.is_none() {
            self.under_mouse = None;
        }
    }

    /// A click on the program: `at` in its box, `on_it` in its window.
    pub fn click(&mut self, at: PointEpx, on_it: PointPx) {
        self.click = Some(Question::Click { at: on_it, is_again: self.tool.clicks_again(at) });
    }

    /// The program's boxes move: a change went in, or its window has another
    /// size, as when a click opened a file beside it.
    pub fn boxes_move(&mut self) {
        self.is_picked_outlined = false;
        self.moves_until = Some(Instant::now() + MOVES_FOR);
    }

    /// The program scrolls: other boxes are under the mouse.
    pub fn scrolls(&mut self) {
        self.boxes_move();
        self.picked_at = None;
        self.tool.forget_click();
    }

    /// The program that was asked is gone.
    pub fn forget_questions(&mut self) {
        (self.open, self.click, self.under_mouse, self.is_picked_outlined) = (None, None, None, false);
    }

    /// The next question to send, with its number, when none is open.
    pub fn next_question(&mut self) -> Option<(u32, PointPx)> {
        if let Some(until) = self.moves_until {
            self.hover = self.hover.or_else(|| self.mouse.map(Question::Hover));
            // Once more after that: a frame can take longer.
            self.moves_until = Some(until).filter(|until| *until > Instant::now());
        }
        if self.open.is_some() {
            return None;
        }
        let question: Question = self.click.take().or_else(|| self.hover.take())?;
        self.last_number += 1;
        self.open = Some((self.last_number, question));
        let (Question::Hover(at) | Question::Click { at, .. }) = question;
        Some((self.last_number, at))
    }

    /// Takes in what the program said. Returns the box a click picked.
    pub fn hear(&mut self, answer: &Answer) -> Option<&LiveBox> {
        let (_, question) = self.open.take_if(|(number, _)| *number == answer.number)?;
        let mut boxes: Vec<LiveBox> = if answer.is_done { LiveBox::all_of(&answer.text) } else { Vec::new() };
        match question {
            Question::Hover(at) => {
                // It moved, and the mouse is still on it.
                let is_at_pick: bool = self.picked_at.is_some_and(|picked| picked.distance_to(at) <= NEAR);
                if let Some(picked) = self.picked.as_mut().filter(|_| is_at_pick && !self.is_picked_outlined)
                    && let Some(now) = boxes.iter().find(|one| one.is_of_line(picked))
                {
                    picked.clone_from(now);
                    self.is_picked_outlined = true;
                }
                self.under_mouse = self.mouse.and_then(|_| (!boxes.is_empty()).then(|| boxes.swap_remove(0)));
                None
            }
            Question::Click { at, is_again } => {
                let before: Option<usize> = self.picked.as_ref().filter(|_| is_again).and_then(|picked| boxes.iter().position(|one| one.is_of_line(picked)));
                let next: usize = before.map_or(0, |at| (at + 1) % boxes.len());
                let picked: LiveBox = (next < boxes.len()).then(|| boxes.swap_remove(next))?;
                (self.picked_at, self.is_picked_outlined) = (Some(at), true);
                Some(self.picked.insert(picked))
            }
        }
    }

    /// Whether it asks again though the mouse lies still, for
    /// `Page::needs_frames`.
    pub fn needs_frames(&self) -> bool {
        self.tool.counts_time() || (self.moves_until.is_some() && self.mouse.is_some())
    }

    /// The outlines to draw: the box picked, and the one under the mouse unless
    /// that is the same. `in_box`: where a part of the program's window is in
    /// its box in the pane.
    pub fn outlines(&self, in_box: impl Fn(&RectPx) -> RectEpx) -> [Option<(RectEpx, MarkLook)>; 2] {
        let picked: Option<&LiveBox> = self.picked.as_ref().filter(|_| self.is_picked_outlined);
        // Two tints over one box are a darker one.
        let under_mouse: Option<&LiveBox> = self.under_mouse.as_ref().filter(|under| picked.is_none_or(|picked| picked.rect != under.rect));
        [picked.map(|one| (in_box(&one.rect), PICKED)), under_mouse.map(|one| (in_box(&one.rect), UNDER_MOUSE))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_BUTTON: &str = "ui/home page.gogo:12 Row first 8,8 200x60 px\nui/parts.gogo:3 Button first/go 8,8 80x40 px\nD:/look/parts.gogo:2 Row first 8,8 200x60 px\nLabel made 0,0 5x5 px\nui/a.gogo:7 Label far out of view";

    fn answer(number: u32, text: &str) -> Answer {
        Answer { number, text: text.to_string(), is_done: true }
    }

    fn at(x: f32) -> PointPx {
        PointPx::new(x, 0.0)
    }

    fn place(file: &str, line: u32) -> Option<(PathBuf, u32)> {
        Some((file.into(), line))
    }

    /// Red when the words of `turbodot::live` are read as something else, or a
    /// box with no line to open is picked.
    #[test]
    fn a_box_is_read_from_its_line() {
        let boxes: Vec<LiveBox> = LiveBox::all_of(AT_BUTTON);
        assert_eq!(boxes.iter().map(|one| (one.file.to_str().unwrap(), one.line)).collect::<Vec<_>>(), [("ui/home page.gogo", 12), ("ui/parts.gogo", 3), ("D:/look/parts.gogo", 2)]);
        assert_eq!(boxes[1].rect, RectPx { x: Px(8.0), y: Px(8.0), w: Px(80.0), h: Px(40.0) });
    }

    #[test]
    fn one_question_is_open_and_the_newest_place_waits() {
        let mut pick = LivePick::default();
        pick.point(Some(at(1.0)));
        assert_eq!(pick.next_question(), Some((1, at(1.0))));
        (2..9).for_each(|x| pick.point(Some(at(x as f32))));
        assert_eq!(pick.next_question(), None);
        assert!(pick.hear(&answer(7, AT_BUTTON)).is_none() && pick.next_question().is_none(), "of another program");
        pick.hear(&answer(1, AT_BUTTON));
        assert_eq!((pick.next_question(), pick.next_question()), (Some((2, at(8.0))), None));
        pick.point(None);
        pick.hear(&answer(2, AT_BUTTON));
        assert_eq!((pick.under_mouse.clone(), pick.next_question()), (None, None), "the mouse has left");
    }

    #[test]
    fn a_click_again_picks_the_box_under_it() {
        let mut pick = LivePick::default();
        let mut picked = |x: f32| {
            pick.click(PointEpx::new(x, 0.0), at(x));
            let (number, _) = pick.next_question().expect("nothing is open");
            pick.hear(&answer(number, AT_BUTTON)).map(|one| (one.file.clone(), one.line))
        };
        assert_eq!([picked(20.0), picked(21.0), picked(20.0), picked(20.0)], [place("ui/home page.gogo", 12), place("ui/parts.gogo", 3), place("D:/look/parts.gogo", 2), place("ui/home page.gogo", 12)]);
        assert_eq!(picked(90.0), place("ui/home page.gogo", 12), "another place");
    }

    /// Red when the box picked has its outline where it was before the file it
    /// opened made the program's window smaller.
    #[test]
    fn the_outline_goes_with_the_box_picked() {
        let outlines = |pick: &LivePick| pick.outlines(|rect| RectEpx::new(rect.x.0, rect.y.0, rect.w.0, rect.h.0)).map(|one| one.map(|(rect, _)| rect.w.0));
        let mut pick = LivePick::default();
        pick.point(Some(at(20.0)));
        pick.click(PointEpx::new(20.0, 0.0), at(20.0));
        pick.next_question();
        pick.hear(&answer(1, AT_BUTTON));
        assert_eq!(outlines(&pick), [Some(200.0), None]);
        pick.boxes_move();
        assert_eq!(outlines(&pick), [None, None]);
        pick.next_question();
        pick.hear(&answer(2, &AT_BUTTON.replace("200x60", "150x60")));
        assert_eq!(outlines(&pick), [Some(150.0), None]);
        // The next frame comes long after.
        pick.scrolls();
        pick.moves_until = Some(Instant::now());
        assert!(pick.next_question().is_some() && !pick.needs_frames());
        pick.hear(&answer(3, AT_BUTTON));
        assert_eq!(outlines(&pick), [None, Some(200.0)], "only the mouse's");
    }
}
