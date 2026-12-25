//! The boxes of the program that runs live, and the lines that wrote them. Two
//! ways:
//!
//! - Pick: the box under the mouse is outlined, and a click opens its line. It is
//!   the tool of a page's preview (`pick_tool`).
//! - The boxes that the caret's line makes are outlined while a `.gogo` file is in
//!   use, as in that file's preview.
//!
//! Only the program itself knows its boxes:
//!
//! ```text
//! the mouse moves  -- `at 120,300 px` -------->  Rinko  ->  the program
//! an outline     <- `ui/home.gogo:12 Button play 72,280 396x78 px` --
//! the caret moves  -- `at ui/home.gogo:12 px` ->
//! ```
//!
//! One question is open at a time, and of each kind the newest waits: those
//! between are dropped, so a program that is slow to answer is never behind the
//! person by more than one.
//!
//! A box moves only when the program draws, so each new picture asks again
//! (`picture_came`), and a program at rest is asked nothing.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use turbodot::MarkLook;
use turbodot::gogo::{PointEpx, PointPx, Px, RectEpx, RectPx};

use crate::live_run::Answer;
use crate::pick_tool::{PICKED, PickTool, Picking, UNDER_MOUSE};

/// How long after the caret moved the program is asked again and again.
///
/// Needed for a text that is being typed: the program has the letters before its
/// page is made of them, and has no answer in between.
const TYPES_FOR: Duration = Duration::from_millis(500);

/// A line of a `.gogo` file.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// From the project's folder.
    pub file: PathBuf,
    /// From 1.
    pub line: u32,
}

/// A box of the program.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveBox {
    pub written: Line,
    /// Which of the boxes of its line it is, from 1: that of a row of a list.
    nth: u32,
    /// What it is and its name: `Button newGame`.
    what: String,
    /// In the program's window. `None`: out of view.
    rect: Option<RectPx>,
}

impl LiveBox {
    /// The box a line of `rinko ask at` tells of:
    /// `ui/home_page.gogo:12 Button newGame 72,380 396x78 px, 2 of 5`. `None`: one
    /// that no file wrote.
    fn of(told: &str) -> Option<LiveBox> {
        let (file, rest) = told.split_once(".gogo:")?;
        let (line, rest) = rest.split_once(' ')?;
        let (rest, nth): (&str, u32) = match rest.rsplit_once(", ").and_then(|(rest, count)| Some((rest, count.split_once(" of ")?.0.parse().ok()?))) {
            Some(both) => both,
            None => (rest, 1),
        };
        let written = Line { file: format!("{file}.gogo").into(), line: line.parse().ok()? };
        if let Some(what) = rest.strip_suffix(" out of view") {
            return Some(LiveBox { written, nth, what: what.to_string(), rect: None });
        }
        let two = |words: &str, between: char| {
            let (one, other) = words.split_once(between)?;
            Some((Px(one.parse().ok()?), Px(other.parse().ok()?)))
        };
        let (rest, size) = rest.strip_suffix(" px")?.rsplit_once(' ')?;
        let (what, place) = rest.rsplit_once(' ')?;
        let ((x, y), (w, h)) = (two(place, ',')?, two(size, 'x')?);
        Some(LiveBox { written, nth, what: what.to_string(), rect: Some(RectPx { x, y, w, h }) })
    }

    fn all_of(answer: &str) -> Vec<LiveBox> {
        answer.lines().filter_map(LiveBox::of).collect()
    }

    /// Those at a place that a click goes through, the one a person means first.
    /// One of each line: a click again goes to another.
    fn at_place(answer: &str) -> Vec<LiveBox> {
        let mut all: Vec<LiveBox> = Vec::new();
        for one in LiveBox::all_of(answer).into_iter().filter(|one| one.rect.is_some()) {
            if !all.iter().any(|before| before.written == one.written) {
                all.push(one);
            }
        }
        all
    }
}

/// What is to be known of the program.
#[derive(Clone, Debug, PartialEq)]
enum Question {
    /// The box the mouse is over.
    Hover(PointPx),
    /// The box a click picks. `is_again`: the one under the box picked last.
    Click { at: PointPx, is_again: bool },
    /// Where the boxes of this line are.
    Boxes(Line),
}

impl Question {
    /// As `rinko ask at` takes it.
    fn words(&self) -> String {
        match self {
            Question::Hover(at) | Question::Click { at, .. } => format!("{},{}", at.x.0, at.y.0),
            Question::Boxes(Line { file, line }) => format!("{}:{line}", file.display()),
        }
    }

    /// Whether `newer` is asked in its place.
    fn makes_room_for(&self, newer: &Question) -> bool {
        match (self, newer) {
            (Question::Hover(_), Question::Hover(_)) | (Question::Click { .. }, Question::Click { .. }) => true,
            _ => self == newer,
        }
    }
}

/// The outlines over the program, as its pane has them.
#[derive(Default)]
pub struct LivePick {
    pub tool: PickTool,
    /// Where the mouse is on the program while Pick is on.
    mouse: Option<PointPx>,
    under_mouse: Option<LiveBox>,
    /// The box picked last, until Pick is turned off.
    picked: Option<LiveBox>,
    /// The caret's line in the `.gogo` file in use, and its boxes.
    line: Option<Line>,
    of_line: Vec<LiveBox>,
    /// Not outlined until the caret is in another one: Pick was turned off, which
    /// takes all outlines away. The caret may still be on its way to the line of
    /// the box picked.
    lines_left_out: Vec<Line>,
    /// The question the program has, with its number.
    open: Option<(u32, Question)>,
    last_number: u32,
    waiting: VecDeque<Question>,
    types_until: Option<Instant>,
    /// Of the picture that shows (`Guest::picture_count`).
    picture: u64,
}

impl LivePick {
    /// Turns Pick on or off. Off, no box is outlined, but for those of the
    /// caret's line when nothing was picked.
    pub fn set(&mut self, picking: Picking) {
        let was: Picking = self.tool.set(picking);
        if picking != Picking::Off {
            return;
        }
        // Ctrl may have been held for a key.
        if was == Picking::ByButton || self.picked.is_some() {
            self.lines_left_out = self.line.take().into_iter().chain(self.picked.as_ref().map(|picked| picked.written.clone())).collect();
            self.of_line.clear();
        }
        (self.picked, self.under_mouse, self.mouse) = (None, None, None);
        self.waiting.retain(|question| matches!(question, Question::Boxes(_)));
    }

    fn ask(&mut self, question: Question) {
        match self.waiting.iter_mut().find(|waits| waits.makes_room_for(&question)) {
            Some(waits) => *waits = question,
            None => self.waiting.push_back(question),
        }
    }

    /// The mouse is here on the program now; `None`: it left.
    pub fn point(&mut self, at: Option<PointPx>) {
        self.mouse = at;
        match at {
            Some(at) => self.ask(Question::Hover(at)),
            None => {
                self.under_mouse = None;
                self.waiting.retain(|question| !matches!(question, Question::Hover(_)));
            }
        }
    }

    /// A click on the program: `at` in its box, `on_it` in its window.
    pub fn click(&mut self, at: PointEpx, on_it: PointPx) {
        let click = Question::Click { at: on_it, is_again: self.tool.clicks_again(at) };
        self.ask(click);
    }

    /// The program scrolls: other boxes are under the mouse.
    pub fn scrolls(&mut self) {
        self.tool.forget_click();
    }

    /// The line whose boxes are outlined (`follow_line`).
    pub fn line(&self) -> Option<&Line> {
        self.line.as_ref()
    }

    /// The caret is in this line of the `.gogo` file in use. `None`: in none.
    pub fn follow_line(&mut self, line: Option<Line>) {
        let line: Option<Line> = line.filter(|line| !self.lines_left_out.contains(line));
        if line.is_some() {
            self.lines_left_out.clear();
        }
        if line == self.line {
            return;
        }
        if line.is_none() {
            self.of_line.clear();
        }
        self.line = line;
        self.types_until = self.line.is_some().then(|| Instant::now() + TYPES_FOR);
        self.ask_for_boxes();
    }

    /// The person typed in a `.gogo` file.
    pub fn text_typed(&mut self) {
        if self.line.is_some() {
            self.types_until = Some(Instant::now() + TYPES_FOR);
        }
    }

    /// Asks where the boxes are that have an outline for longer.
    fn ask_for_boxes(&mut self) {
        let of_picked: Option<Line> = self.picked.as_ref().map(|picked| picked.written.clone());
        self.line.clone().into_iter().chain(of_picked).for_each(|line| self.ask(Question::Boxes(line)));
    }

    /// The program shows its picture `count`. Another one: its boxes may be
    /// elsewhere.
    pub fn picture_came(&mut self, count: u64) {
        if std::mem::replace(&mut self.picture, count) != count {
            self.mouse.into_iter().for_each(|at| self.ask(Question::Hover(at)));
            self.ask_for_boxes();
        }
    }

    /// The program that was asked is gone, and with it where its boxes were.
    pub fn forget_program(&mut self) {
        (self.open, self.under_mouse, self.picture) = (None, None, 0);
        self.waiting.clear();
        self.of_line.clear();
        self.picked.iter_mut().for_each(|picked| picked.rect = None);
    }

    /// The next question to send, with its number and as `rinko ask at` takes it,
    /// when none is open.
    pub fn next_question(&mut self) -> Option<(u32, String)> {
        if let Some(until) = self.types_until {
            self.ask_for_boxes();
            // Once more after that: a frame can take longer.
            self.types_until = Some(until).filter(|until| *until > Instant::now());
        }
        if self.open.is_some() {
            return None;
        }
        let click: Option<usize> = self.waiting.iter().position(|question| matches!(question, Question::Click { .. }));
        let question: Question = self.waiting.remove(click.unwrap_or(0))?;
        let words: String = question.words();
        self.last_number += 1;
        self.open = Some((self.last_number, question));
        Some((self.last_number, words))
    }

    /// Takes in what the program said. Returns the box a click picked.
    pub fn hear(&mut self, answer: &Answer) -> Option<&LiveBox> {
        let (_, question) = self.open.take_if(|(number, _)| *number == answer.number)?;
        let text: &str = if answer.is_done { &answer.text } else { "" };
        match question {
            Question::Hover(_) => {
                self.under_mouse = self.mouse.and_then(|_| LiveBox::at_place(text).into_iter().next());
                None
            }
            Question::Click { is_again, .. } => {
                let mut boxes: Vec<LiveBox> = LiveBox::at_place(text);
                let before: Option<usize> = self.picked.as_ref().filter(|_| is_again).and_then(|picked| boxes.iter().position(|one| one.written == picked.written));
                let next: usize = before.map_or(0, |at| (at + 1) % boxes.len());
                let picked: LiveBox = (next < boxes.len()).then(|| boxes.swap_remove(next))?;
                Some(self.picked.insert(picked))
            }
            Question::Boxes(line) => {
                self.hear_boxes(&line, answer.is_done.then(|| LiveBox::all_of(text)));
                None
            }
        }
    }

    /// `boxes`: `None` when the program knows none of this line.
    fn hear_boxes(&mut self, line: &Line, boxes: Option<Vec<LiveBox>>) {
        let Some(boxes) = boxes else {
            // While a letter is typed the page has none for a moment, and the
            // outline stays. The boxes of another line go at once.
            let is_typed: bool = self.types_until.is_some() && self.of_line.iter().all(|one| one.written == *line);
            if self.line.as_ref() == Some(line) && !is_typed {
                self.of_line.clear();
            }
            self.picked.iter_mut().filter(|picked| picked.written == *line && !is_typed).for_each(|picked| picked.rect = None);
            return;
        };
        if let Some(picked) = self.picked.as_mut().filter(|picked| picked.written == *line) {
            // Another box there: the file has other lines now.
            let now: Option<&LiveBox> = boxes.iter().find(|one| (one.nth, &one.what) == (picked.nth, &picked.what));
            self.picked = now.cloned();
        }
        if self.line.as_ref() == Some(line) {
            self.of_line = boxes;
        }
    }

    /// Whether there is something to ask or to wait for though nobody does
    /// anything, for `Page::needs_frames`. `is_there`: the program can answer.
    pub fn needs_frames(&self, is_there: bool) -> bool {
        self.tool.counts_time() || (is_there && (self.types_until.is_some() || (self.open.is_none() && !self.waiting.is_empty())))
    }

    /// The outlines to draw: the boxes of the caret's line, the box picked, and
    /// the one under the mouse, each place once: two tints over one box are a
    /// darker one. `in_box`: where a part of the program's window is in its box in
    /// the pane.
    pub fn outlines(&self, in_box: impl Fn(&RectPx) -> RectEpx) -> Vec<(RectEpx, MarkLook)> {
        let picked = self.of_line.iter().chain(&self.picked).map(|one| (one, PICKED));
        let mut shown: Vec<(RectPx, MarkLook)> = Vec::new();
        for (one, look) in picked.chain(self.under_mouse.iter().map(|one| (one, UNDER_MOUSE))) {
            if let Some(rect) = one.rect.filter(|rect| shown.iter().all(|(before, _)| before != rect)) {
                shown.push((rect, look));
            }
        }
        shown.into_iter().map(|(rect, look)| (in_box(&rect), look)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_BUTTON: &str = "ui/home page.gogo:12 Row first 8,8 200x60 px\nui/parts.gogo:3 Button first/go 8,8 80x40 px, 2 of 3\nD:/look/parts.gogo:2 Row first 8,8 200x60 px\nLabel made 0,0 5x5 px\nui/a.gogo:7 Label far out of view, 1 of 2";

    fn answer(number: u32, text: &str) -> Answer {
        Answer { number, text: text.to_string(), is_done: !text.is_empty() }
    }

    fn at(x: f32) -> PointPx {
        PointPx::new(x, 0.0)
    }

    fn line(file: &str, line: u32) -> Line {
        Line { file: file.into(), line }
    }

    /// The widths of the outlines, and whether each is the look of a box picked.
    fn outlines(pick: &LivePick) -> Vec<(f32, bool)> {
        pick.outlines(|rect| RectEpx::new(rect.x.0, rect.y.0, rect.w.0, rect.h.0)).into_iter().map(|(rect, look)| (rect.w.0, look == PICKED)).collect()
    }

    fn asked(pick: &mut LivePick) -> Option<String> {
        pick.next_question().map(|(_, words)| words)
    }

    /// The program answers the question it has.
    fn hear(pick: &mut LivePick, text: &str) -> Option<LiveBox> {
        let number: u32 = pick.last_number;
        pick.hear(&answer(number, text)).cloned()
    }

    /// Red when the words of `turbodot::live` are read as something else, or a
    /// box with no line to open is picked.
    #[test]
    fn a_box_is_read_from_its_line() {
        let boxes: Vec<LiveBox> = LiveBox::all_of(AT_BUTTON);
        assert_eq!(boxes.iter().map(|one| one.written.clone()).collect::<Vec<_>>(), [line("ui/home page.gogo", 12), line("ui/parts.gogo", 3), line("D:/look/parts.gogo", 2), line("ui/a.gogo", 7)]);
        assert_eq!(boxes[1], LiveBox { written: line("ui/parts.gogo", 3), nth: 2, what: "Button first/go".to_string(), rect: Some(RectPx { x: Px(8.0), y: Px(8.0), w: Px(80.0), h: Px(40.0) }) });
        assert_eq!((boxes[3].what.as_str(), boxes[3].rect), ("Label far", None));
        assert_eq!(LiveBox::at_place(AT_BUTTON).len(), 3);
    }

    #[test]
    fn one_question_is_open_and_the_newest_place_waits() {
        let mut pick = LivePick::default();
        pick.point(Some(at(1.0)));
        assert_eq!(pick.next_question(), Some((1, "1,0".to_string())));
        (2..9).for_each(|x| pick.point(Some(at(x as f32))));
        assert_eq!(pick.next_question(), None);
        assert!(pick.hear(&answer(7, AT_BUTTON)).is_none() && pick.next_question().is_none(), "of another program");
        hear(&mut pick, AT_BUTTON);
        assert_eq!((pick.next_question(), pick.next_question()), (Some((2, "8,0".to_string())), None));
        pick.point(None);
        hear(&mut pick, AT_BUTTON);
        assert_eq!((pick.under_mouse.clone(), pick.next_question()), (None, None), "the mouse has left");
    }

    #[test]
    fn a_click_again_picks_the_box_under_it() {
        let mut pick = LivePick::default();
        let mut picked = |x: f32| {
            pick.click(PointEpx::new(x, 0.0), at(x));
            assert_eq!(asked(&mut pick), Some(format!("{x},0")));
            hear(&mut pick, AT_BUTTON).map(|one| one.written)
        };
        assert_eq!([picked(20.0), picked(21.0), picked(20.0), picked(20.0)], [Some(line("ui/home page.gogo", 12)), Some(line("ui/parts.gogo", 3)), Some(line("D:/look/parts.gogo", 2)), Some(line("ui/home page.gogo", 12))]);
        assert_eq!(picked(90.0), Some(line("ui/home page.gogo", 12)), "another place");
    }

    /// Red when the box picked has its outline where it was before the file it
    /// opened made the program's window smaller, or loses it.
    #[test]
    fn the_outline_goes_with_the_box_picked() {
        let mut pick = LivePick::default();
        pick.set(Picking::ByButton);
        pick.click(PointEpx::new(20.0, 0.0), at(20.0));
        pick.next_question();
        hear(&mut pick, "ui/parts.gogo:3 Button b/go 8,8 80x40 px, 2 of 3");
        assert_eq!((outlines(&pick), asked(&mut pick)), (vec![(80.0, true)], None), "nothing is asked of a program at rest");

        pick.picture_came(1);
        assert_eq!(asked(&mut pick).as_deref(), Some("ui/parts.gogo:3"));
        hear(&mut pick, "ui/parts.gogo:3 Button a/go 0,8 50x40 px, 1 of 3\nui/parts.gogo:3 Button b/go 8,8 60x40 px, 2 of 3\nui/parts.gogo:3 Button c/go out of view, 3 of 3");
        assert_eq!((outlines(&pick), asked(&mut pick)), (vec![(60.0, true)], None));
        pick.picture_came(1);
        assert_eq!(asked(&mut pick), None, "the same picture");

        // Lines typed above it: another box is there now.
        pick.picture_came(2);
        asked(&mut pick);
        hear(&mut pick, "ui/parts.gogo:3 Label 8,8 60x40 px");
        assert_eq!(outlines(&pick), []);
    }

    /// As a preview outlines them (`PreviewPage::show_line`).
    #[test]
    fn the_boxes_of_the_carets_line_are_outlined() {
        const ROWS: &str = "ui/list.gogo:8 Row 0,0 30x9 px, 1 of 3\nui/list.gogo:8 Row 0,9 40x9 px, 2 of 3\nui/list.gogo:8 Row out of view, 3 of 3";
        let rows = Some(line("ui/list.gogo", 8));
        let mut pick = LivePick::default();
        pick.picture_came(1);
        assert!(asked(&mut pick).is_none() && !pick.needs_frames(true), "neither Pick nor a file is in use");
        pick.follow_line(rows.clone());
        assert_eq!(asked(&mut pick).as_deref(), Some("ui/list.gogo:8"));
        hear(&mut pick, ROWS);
        assert_eq!(outlines(&pick), [(30.0, true), (40.0, true)]);

        // A letter typed: the page is not made of it yet.
        asked(&mut pick);
        hear(&mut pick, "");
        assert_eq!(outlines(&pick).len(), 2);
        // It has a mistake for longer.
        pick.types_until = Some(Instant::now());
        asked(&mut pick);
        hear(&mut pick, "");
        assert_eq!(outlines(&pick), []);

        // A line with no box takes the outlines away at once.
        pick.follow_line(rows.clone());
        pick.picture_came(2);
        asked(&mut pick);
        hear(&mut pick, ROWS);
        pick.follow_line(Some(line("ui/list.gogo", 9)));
        asked(&mut pick);
        hear(&mut pick, "");
        assert_eq!(outlines(&pick), []);

        // Ctrl held for a key leaves them, and Pick turned off takes them away
        // until the caret moves.
        pick.follow_line(rows.clone());
        asked(&mut pick);
        hear(&mut pick, ROWS);
        [Picking::ByCtrl, Picking::Off].into_iter().for_each(|picking| pick.set(picking));
        assert_eq!(outlines(&pick).len(), 2);
        [Picking::ByButton, Picking::Off].into_iter().for_each(|picking| pick.set(picking));
        pick.follow_line(rows.clone());
        assert_eq!(outlines(&pick), []);
        pick.follow_line(Some(line("ui/list.gogo", 9)));
        pick.follow_line(rows);
        assert!(pick.line.is_some());

        // The file of the box picked opens after Ctrl is up.
        pick.set(Picking::ByCtrl);
        pick.click(PointEpx::new(20.0, 0.0), at(20.0));
        asked(&mut pick);
        let picked: LiveBox = hear(&mut pick, AT_BUTTON).expect("a box is there");
        pick.set(Picking::Off);
        pick.follow_line(Some(picked.written));
        assert_eq!(pick.line, None);

        pick.types_until = None;
        pick.waiting.clear();
        pick.picture_came(3);
        assert_eq!(pick.waiting, [], "no file is in use");
    }
}
