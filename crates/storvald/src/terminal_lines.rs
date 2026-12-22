//! The lines of a terminal: the screen its program writes to, those that
//! scrolled away, and which of them are in view.
//!
//! Needed around `alacritty_terminal`, which makes a taller screen out of the
//! lines that scrolled away last. Windows' console keeps a screen of its own:
//! it makes it taller with blank lines at the end, and writes all of it again
//! after each new size, from the top. Those lines were written over, and gone.
//!
//! So the screen here goes as the console's does: its first line stays the
//! first while what is written fits. A taller pane shows lines that scrolled
//! away in place of the blank ones all the same, by being scrolled up
//! (`spare`).
//!
//! The same has the lines of an earlier run in view over a new program's
//! (`put_back`): for its console they have scrolled away.

use std::fmt::Write;
use std::time::Instant;

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Grid, GridCell, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::selection::Selection;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};

use crate::programs::ConsoleSize;

/// How many lines that scrolled away are kept.
const LINES_KEPT: usize = 10_000;

/// Clears the screen; what it showed has scrolled away.
const CLEAR_SCREEN: &[u8] = b"\x1b[2J";

/// The lines of a terminal, and what reads them out of what its program
/// writes. `E` hears what the program asks for.
pub struct Lines<E: EventListener> {
    term: Term<E>,
    reader: Processor,
    /// How many of the screen's last lines are under the view at rest: blank
    /// ones, that a taller pane brought. As many that scrolled away are in view
    /// at its top.
    spare: usize,
}

impl<E: EventListener> Lines<E> {
    pub fn new(size: ConsoleSize, hears: E) -> Lines<E> {
        let config: Config = Config { scrolling_history: LINES_KEPT, ..Config::default() };
        Lines { term: Term::new(config, &size, hears), reader: Processor::new(), spare: 0 }
    }

    pub fn term(&self) -> &Term<E> {
        &self.term
    }

    /// Reads what the program wrote.
    pub fn read(&mut self, bytes: &[u8]) {
        self.change(bytes, |lines| lines.reader.advance(&mut lines.term, bytes));
    }

    /// Until when the program asked that nothing shows of what it writes.
    ///
    /// `alacritty_terminal` holds what comes meanwhile, for `show_held`.
    pub fn held_until(&self) -> Option<Instant> {
        self.reader.sync_timeout().sync_timeout()
    }

    /// Reads what is held, though the program has not said that it is all.
    pub fn show_held(&mut self) {
        self.change(b"", |lines| lines.reader.stop_sync(&mut lines.term));
    }

    /// Has `read` read `bytes`. A view at rest stays at rest, and `spare` gets
    /// smaller as the program writes into the blank lines.
    fn change(&mut self, bytes: &[u8], read: impl FnOnce(&mut Lines<E>)) {
        let was_at_rest: bool = self.back() == 0;
        // A program that fills the screen has another one.
        let away: Option<usize> = (!self.fills_the_screen()).then(|| self.term.grid().history_size());
        read(self);
        if self.spare == 0 || self.fills_the_screen() {
            return;
        }
        let now_away: usize = self.term.grid().history_size();
        // While there are blank lines, a line scrolls away as the screen is
        // cleared alone. With as many kept as can be, their number does not
        // tell.
        let is_cleared: bool = away.is_some_and(|away| now_away > away) || (now_away == LINES_KEPT && bytes.windows(CLEAR_SCREEN.len()).any(|word| word == CLEAR_SCREEN));
        self.spare = if is_cleared { 0 } else { self.spare.min(now_away).min(blank_lines(self.term.grid())) };
        if was_at_rest {
            self.show_end();
        }
    }

    /// Makes the screen `size` large, as Windows' console does with its own.
    ///
    /// A view at rest stays at rest. One that is scrolled back keeps its first
    /// line, as far as the new width folds it at the same letter.
    pub fn resize(&mut self, size: ConsoleSize) {
        self.with_own_screen(|lines| lines.resize_screen(size));
    }

    /// Does `act` with the screen whose lines scroll away in reach: a program
    /// that fills the screen has another one.
    fn with_own_screen<T>(&mut self, act: impl FnOnce(&mut Lines<E>) -> T) -> T {
        if !self.fills_the_screen() {
            return act(self);
        }
        // Blank once the two are swapped back.
        let mut filled: Grid<Cell> = self.term.grid().clone();
        self.term.swap_alt();
        let out: T = act(self);
        self.term.swap_alt();
        filled.resize(false, self.term.screen_lines(), self.term.columns());
        *self.term.grid_mut() = filled;
        out
    }

    /// The last `most` lines with their colors, as a program would write them:
    /// what `put_back` takes in another run. "" when there is no letter.
    pub fn written(&mut self, most: usize) -> String {
        self.with_own_screen(|lines| {
            let grid: &Grid<Cell> = lines.term.grid();
            let last: Line = last_line(grid);
            let first: Line = begin_of_line(grid, (last - (most - 1)).max(grid.topmost_line()));
            let mut out: String = String::new();
            for line in first.0..=last.0 {
                write_line(grid, Line(line), &mut out);
            }
            let letters: usize = out.trim_end().len();
            out.truncate(letters);
            out
        })
    }

    /// Puts `written`, of an earlier run, over a screen nothing was written to
    /// yet: its lines have scrolled away, and are in view over the first ones
    /// the program writes.
    pub fn put_back(&mut self, written: &str) {
        self.reader.advance(&mut self.term, written.as_bytes());
        self.reader.advance(&mut self.term, b"\x1b[m\r\n");
        let grid: &mut Grid<Cell> = self.term.grid_mut();
        move_down(grid, grid.cursor.point.line.0);
        self.spare = blank_lines(grid).min(grid.history_size());
        self.show_end();
    }

    fn resize_screen(&mut self, size: ConsoleSize) {
        let grid: &mut Grid<Cell> = self.term.grid_mut();
        // The console folds its own lines alone: what it has forgotten is no
        // beginning of them.
        if grid.history_size() > 0 {
            let last = grid.last_column();
            grid[Line(-1)][last].flags.remove(Flags::WRAPLINE);
        }
        let screen: Place = Place::of(grid, Line(0));
        let view: Option<Place> = (grid.display_offset() > self.spare).then(|| Place::of(grid, Line(-(grid.display_offset() as i32))));
        // Blank lines the person sees under the text.
        let blank: usize = blank_lines(grid).saturating_sub(self.spare);
        // Lines under the cursor stay too: `resize` drops them.
        let over: i32 = last_line(grid).0 + 1 - i32::from(size.lines);
        move_down(grid, over.clamp(0, grid.cursor.point.line.0));

        self.term.resize(size);

        let grid: &mut Grid<Cell> = self.term.grid_mut();
        let least: Line = last_line(grid) - (grid.screen_lines() - 1);
        let first: Line = screen.line(grid).max(least).min(grid.cursor.point.line);
        move_down(grid, first.0);
        self.spare = blank_lines(grid).saturating_sub(blank).min(grid.history_size());
        match view.map(|view| view.line(grid)) {
            Some(line) => self.scroll_to((-line.0).max(0) as usize),
            None => self.show_end(),
        }
    }

    /// Whether the program fills the screen: no line of it scrolls away.
    pub fn fills_the_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// How many lines under the view at rest there are.
    fn under_rest(&self) -> usize {
        if self.fills_the_screen() { 0 } else { self.spare }
    }

    /// How many lines the view is scrolled back from where it rests.
    pub fn back(&self) -> usize {
        self.term.grid().display_offset().saturating_sub(self.under_rest())
    }

    /// How far back the view can scroll.
    pub fn furthest_back(&self) -> usize {
        self.term.grid().history_size() - self.under_rest()
    }

    /// Scrolls so that the view is `back` lines back, or as far as there are.
    pub fn scroll_back_to(&mut self, back: usize) {
        self.scroll_to(back.min(self.furthest_back()) + self.under_rest());
    }

    /// Scrolls the last lines into view.
    pub fn show_end(&mut self) {
        self.scroll_back_to(0);
    }

    fn scroll_to(&mut self, offset: usize) {
        let delta: i32 = offset as i32 - self.term.grid().display_offset() as i32;
        if delta != 0 {
            self.term.scroll_display(Scroll::Delta(delta));
        }
    }

    /// The line the cursor is in, counted in the view. `None` when that line is
    /// scrolled out of it.
    pub fn cursor_in_view(&self) -> Option<usize> {
        let grid = self.term.grid();
        usize::try_from(grid.cursor.point.line.0 + grid.display_offset() as i32).ok().filter(|line| *line < grid.screen_lines())
    }

    /// The line `in_view`, counted in the view, among all there are.
    pub fn line(&self, in_view: usize) -> Line {
        Line(in_view as i32 - self.term.grid().display_offset() as i32)
    }

    pub fn select(&mut self, selection: Option<Selection>) {
        self.term.selection = selection;
    }

    pub fn selection_mut(&mut self) -> Option<&mut Selection> {
        self.term.selection.as_mut()
    }
}

/// A letter's place among what the program wrote, whatever the width: a line
/// the person sees folded is one to the program.
#[derive(Clone, Copy)]
struct Place {
    /// How many of the program's lines it is over the cursor's.
    over_cursor: usize,
    /// How many letters are before it in its line.
    letters: usize,
}

impl Place {
    /// The first letter of `line`, which is not under the cursor.
    fn of(grid: &Grid<Cell>, line: Line) -> Place {
        let begin: Line = begin_of_line(grid, line);
        let over_cursor: usize = (line.0 + 1..=grid.cursor.point.line.0).filter(|below| !goes_on(grid, Line(below - 1))).count();
        Place { over_cursor, letters: (line - begin).0 as usize * grid.columns() }
    }

    /// The line it is in now.
    fn line(self, grid: &Grid<Cell>) -> Line {
        let mut line: Line = begin_of_line(grid, grid.cursor.point.line);
        for _ in 0..self.over_cursor {
            if line > grid.topmost_line() {
                line = begin_of_line(grid, line - 1);
            }
        }
        for _ in 0..self.letters / grid.columns() {
            if line < grid.cursor.point.line && goes_on(grid, line) {
                line += 1;
            }
        }
        line
    }
}

/// Adds the letters of `line` to `out` with what gives them their looks, and
/// the line's end when it has one there.
fn write_line(grid: &Grid<Cell>, line: Line, out: &mut String) {
    let row = &grid[line];
    let is_folded: bool = goes_on(grid, line);
    let end: usize = if is_folded { grid.columns() } else { (0..grid.columns()).rfind(|column| !row[Column(*column)].is_empty()).map_or(0, |last| last + 1) };
    let plain: String = look_of(&Cell::default());
    let mut look: String = plain.clone();
    for cell in (0..end).map(|column| &row[Column(column)]).filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)) {
        let now: String = look_of(cell);
        if now != look {
            *out += &now;
            look = now;
        }
        out.push(if cell.c == '\t' { ' ' } else { cell.c });
        out.extend(cell.zerowidth().into_iter().flatten());
    }
    // Before the line's end: the next one would be filled with the color.
    if look != plain {
        *out += &plain;
    }
    if !is_folded {
        *out += "\r\n";
    }
}

/// What a program writes so that its next letters look as `cell` does.
fn look_of(cell: &Cell) -> String {
    const MARKS: [(Flags, &str); 7] = [(Flags::BOLD, "1"), (Flags::DIM, "2"), (Flags::ITALIC, "3"), (Flags::ALL_UNDERLINES, "4"), (Flags::INVERSE, "7"), (Flags::HIDDEN, "8"), (Flags::STRIKEOUT, "9")];
    let mut out: String = "\x1b[0".to_string();
    for (_, mark) in MARKS.iter().filter(|(flag, _)| cell.flags.intersects(*flag)) {
        out += ";";
        out += mark;
    }
    // Its ink and what is behind it.
    for (color, own, from) in [(cell.fg, NamedColor::Foreground, 30), (cell.bg, NamedColor::Background, 40)] {
        // Writing into a text has no error.
        let _ = match color {
            Color::Spec(rgb) => write!(out, ";{};2;{};{};{}", from + 8, rgb.r, rgb.g, rgb.b),
            Color::Indexed(at) => write!(out, ";{};5;{at}", from + 8),
            Color::Named(name) if name == own => Ok(()),
            Color::Named(name) => match name as usize {
                at @ 0..8 => write!(out, ";{}", from + at),
                at @ 8..16 => write!(out, ";{}", from + 60 + at - 8),
                _ => Ok(()),
            },
        };
    }
    out + "m"
}

/// Whether `line` goes on in the one under it.
fn goes_on(grid: &Grid<Cell>, line: Line) -> bool {
    grid[line][grid.last_column()].flags.contains(Flags::WRAPLINE)
}

/// Where the program's line that has `line` in it begins.
fn begin_of_line(grid: &Grid<Cell>, mut line: Line) -> Line {
    while line > grid.topmost_line() && goes_on(grid, line - 1) {
        line -= 1;
    }
    line
}

/// The last line of the screen with anything in it: letters or the cursor.
fn last_line(grid: &Grid<Cell>) -> Line {
    let cursor: Line = grid.cursor.point.line;
    let mut line: Line = grid.bottommost_line();
    while line > cursor && grid[line].is_clear() {
        line -= 1;
    }
    line
}

/// How many blank lines the screen ends in.
fn blank_lines(grid: &Grid<Cell>) -> usize {
    (grid.bottommost_line() - last_line(grid)).0 as usize
}

/// Has the screen begin `lines` lines further down, or up when less than 0.
/// The cursor stays with its letter.
///
/// WARNING: the last lines are dropped on a way up: they have to be blank. The
/// cursor has to be on the screen after it.
fn move_down(grid: &mut Grid<Cell>, lines: i32) {
    let count: usize = lines.unsigned_abs() as usize;
    if lines < 0 {
        // `resize` takes lines that scrolled away for a taller screen, and
        // drops the last ones for a lower one.
        let (height, columns): (usize, usize) = (grid.screen_lines(), grid.columns());
        grid.resize(false, height + count, columns);
        grid.resize(false, height, columns);
    } else if lines > 0 {
        // Lines made blank get the colors the program writes in.
        let colors: Cell = std::mem::take(&mut grid.cursor.template);
        let screen = Line(0)..Line(grid.screen_lines() as i32);
        grid.scroll_up(&screen, count);
        grid.cursor.template = colors;
        grid.cursor.point.line -= lines;
        grid.saved_cursor.point.line = (grid.saved_cursor.point.line - lines).max(Line(0));
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::VoidListener;

    use super::*;

    fn size(columns: u16, lines: u16) -> ConsoleSize {
        ConsoleSize { columns, lines }
    }

    /// Lines on a screen `columns` wide and `lines` high, after `words`.
    fn with(columns: u16, lines: u16, words: &str) -> Lines<VoidListener> {
        let mut with: Lines<VoidListener> = Lines::new(size(columns, lines), VoidListener);
        with.read(words.as_bytes());
        with
    }

    /// `count` numbered lines, then the `>` of a shell.
    fn numbered(count: usize) -> String {
        (1..=count).map(|at| format!("line {at}\r\n")).chain([">".to_string()]).collect()
    }

    fn text_of(lines: &Lines<VoidListener>, from: Line, to: Line) -> Vec<String> {
        let grid: &Grid<Cell> = lines.term().grid();
        (from.0..=to.0).map(|line| grid[Line(line)].into_iter().map(|cell| cell.c).collect::<String>().trim_end().to_string()).collect()
    }

    /// Every line there is, those that scrolled away first.
    fn all(lines: &Lines<VoidListener>) -> Vec<String> {
        text_of(lines, lines.term().topmost_line(), lines.term().bottommost_line())
    }

    /// The lines in view.
    fn seen(lines: &Lines<VoidListener>) -> Vec<String> {
        text_of(lines, lines.line(0), lines.line(lines.term().screen_lines() - 1))
    }

    /// Makes the screen `columns` wide and `height` high, and writes all of it
    /// again as Windows' console does: what is in its place is written over.
    fn resize(lines: &mut Lines<VoidListener>, columns: u16, height: u16) {
        lines.resize(size(columns, height));
        show_again(lines);
    }

    fn show_again(lines: &mut Lines<VoidListener>) {
        let grid: &Grid<Cell> = lines.term().grid();
        let cursor = grid.cursor.point;
        let mut words: String = "\x1b[H".to_string();
        for (at, text) in text_of(lines, Line(0), lines.term().bottommost_line()).iter().enumerate() {
            let is_folded: bool = goes_on(grid, Line(at as i32));
            let is_last: bool = at + 1 == lines.term().screen_lines();
            words += text;
            words += if is_folded || is_last { "" } else if text.len() == grid.columns() { "\r\n" } else { "\x1b[K\r\n" };
        }
        words += &format!("\x1b[{};{}H", cursor.line.0 + 1, cursor.column.0 + 1);
        lines.read(words.as_bytes());
    }

    /// A pane made lower and higher again shows what it did, and no line is
    /// gone, though the console writes its screen over (the user, 2026-12-20:
    /// "top lines are lost").
    ///
    /// Red when a higher screen takes the lines that scrolled away back, or the
    /// blank lines it got show in their place.
    #[test]
    fn a_pane_made_lower_and_higher_shows_what_it_did() {
        let mut lines = with(30, 20, &numbered(18));
        let before: Vec<String> = seen(&lines);
        assert_eq!((before[0].as_str(), before[18].as_str(), before[19].as_str()), ("line 1", ">", ""));
        for height in [12, 5, 6, 12, 19, 20] {
            resize(&mut lines, 30, height);
            let at_end: Vec<String> = seen(&lines);
            assert_eq!(at_end.last().map(String::as_str), Some(if height == 20 { "" } else { ">" }), "{height} high: {at_end:?}");
            let there: Vec<String> = all(&lines).into_iter().filter(|line| line.starts_with("line")).collect();
            assert_eq!(there, (1..=18).map(|at| format!("line {at}")).collect::<Vec<_>>(), "{height} high");
        }
        assert_eq!(seen(&lines), before);
        assert_eq!((lines.back(), lines.furthest_back()), (0, 0), "all of it is in view");
    }

    /// What the program writes next follows the last line, also after a pane
    /// was made higher.
    #[test]
    fn writing_goes_on_under_the_last_line() {
        let mut lines = with(30, 20, &numbered(40));
        resize(&mut lines, 30, 5);
        resize(&mut lines, 30, 20);
        assert_eq!(seen(&lines)[19], ">");
        for at in 1..40 {
            lines.read(format!("\r\nmore {at}").as_bytes());
            assert_eq!((seen(&lines)[18].as_str(), seen(&lines)[19].clone()), (if at == 1 { ">".to_string() } else { format!("more {}", at - 1) }.as_str(), format!("more {at}")));
        }
        assert_eq!(lines.spare, 0);
        assert_eq!(all(&lines).len(), 40 + 1 + 39);
    }

    /// A screen that is cleared shows nothing of what scrolled away, also after
    /// the pane was made higher; nor does one whose shell forgets all of it.
    #[test]
    fn a_cleared_screen_is_blank() {
        for (clears, is_kept) in [("\x1b[2J\x1b[H>", true), ("\x1b[H\x1b[J\x1b[3J>", false)] {
            let mut lines = with(30, 20, &numbered(40));
            resize(&mut lines, 30, 5);
            resize(&mut lines, 30, 20);
            lines.read(clears.as_bytes());
            let shown: Vec<String> = seen(&lines);
            assert!(shown[0] == ">" && shown[1..].iter().all(String::is_empty), "{clears:?}: {shown:?}");
            assert_eq!(all(&lines).iter().any(|line| line == "line 1"), is_kept, "{clears:?}");
        }
    }

    /// With as many lines kept as can be, their number does not tell that the
    /// screen was cleared.
    #[test]
    fn a_screen_is_cleared_with_all_the_lines_kept() {
        let mut lines = with(30, 20, &numbered(LINES_KEPT + 100));
        resize(&mut lines, 30, 5);
        resize(&mut lines, 30, 20);
        assert_eq!(lines.term().grid().history_size(), LINES_KEPT);
        lines.read(b"\x1b[2J\x1b[H>");
        assert!(seen(&lines)[1..].iter().all(String::is_empty));
    }

    /// Lines folded by a narrower pane use the blank ones under the text up
    /// before one scrolls away, as the console has it.
    #[test]
    fn folded_lines_use_the_blank_ones_up() {
        let words: String = (1..=4).map(|at| format!("{at}{}\r\n", "=".repeat(24))).chain([">".to_string()]).collect();
        let mut lines = with(30, 12, &words);
        let before: Vec<String> = seen(&lines);
        resize(&mut lines, 15, 12);
        assert_eq!((seen(&lines)[0].clone(), seen(&lines)[8].as_str(), all(&lines).len()), (format!("1{}", "=".repeat(14)), ">", 12), "none scrolled away");
        resize(&mut lines, 30, 12);
        assert_eq!(seen(&lines), before);
        // One line more than there is room for.
        resize(&mut lines, 10, 12);
        assert_eq!((seen(&lines)[11].as_str(), all(&lines).len()), (">", 13));
        resize(&mut lines, 30, 12);
        assert_eq!((seen(&lines)[0].clone(), seen(&lines)[2..6].to_vec()), (format!("1{}", "=".repeat(9)), before[1..5].to_vec()), "the console has forgotten that line's beginning: it stays one of its own");
    }

    /// A view that is scrolled back keeps its first line at every width and
    /// height.
    #[test]
    fn a_view_scrolled_back_keeps_its_first_line() {
        let words: String = (1..=60).map(|at| format!("{at}.{}\r\n", "=".repeat(at % 45))).collect();
        let mut lines = with(40, 10, &words);
        lines.scroll_back_to(25);
        let first: String = seen(&lines)[0].clone();
        assert!(first.contains('.'), "{first}");
        for (columns, height) in [(20, 10), (9, 10), (40, 10), (40, 4), (40, 16), (12, 7), (40, 10)] {
            resize(&mut lines, columns, height);
            let now: String = seen(&lines)[0].clone();
            assert!(!now.is_empty() && first.starts_with(&now), "{columns} x {height}: {now}, not {first}");
        }
        lines.show_end();
        assert_eq!(lines.back(), 0);
    }

    /// A pane that changes while a program fills the screen loses no line of
    /// what was there before it, and the program's own letters stay.
    #[test]
    fn lines_under_a_program_that_fills_the_screen_stay() {
        let mut lines = with(30, 20, &numbered(40));
        let before: Vec<String> = all(&lines);
        lines.read(b"\x1b[?1049h\x1b[2J\x1b[Hfull\x1b[3;5H");
        for height in [6, 20] {
            lines.resize(size(30, height));
            assert_eq!((seen(&lines)[0].as_str(), lines.term().grid().cursor.point.column.0, lines.furthest_back()), ("full", 4, 0));
        }
        lines.read(b"\x1b[?1049l");
        assert_eq!(text_of(&lines, Line(0), Line(6)), ["line 36", "line 37", "line 38", "line 39", "line 40", ">", ""], "as the console has them");
        show_again(&mut lines);
        assert_eq!((seen(&lines)[19].as_str(), seen(&lines)[0].as_str()), (">", "line 22"));
        assert_eq!(all(&lines).into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>(), before);
    }

    /// What was written in an earlier run is in view over a new program's first
    /// lines, with its colors and its long lines whole, at another width too.
    /// The console, which knows nothing of it, writes none of it over.
    #[test]
    fn lines_of_an_earlier_run_come_back() {
        let long: String = "=".repeat(45);
        let words: String = format!("\x1b[1;32mgreen\x1b[0m and \x1b[48;2;1;2;3mdark\x1b[0m \x1b[38;5;200;4;9mpink\x1b[0m\r\n{long}\r\n\r\n\u{6F22} e\u{301}\r\n{}", numbered(20));
        let mut before = with(30, 12, &words);
        let written: String = before.written(1000);
        let mut lines = with(40, 12, "");
        lines.put_back(&written);
        assert_eq!(lines.written(1000), written, "the same again");
        assert_eq!(all(&lines)[..6], ["green and dark pink", &*"=".repeat(40), "=====", "", "\u{6F22}  e", "line 1"]);
        let cells: Vec<Cell> = lines.term().grid()[lines.term().topmost_line()].into_iter().cloned().collect();
        let of_before: Vec<Cell> = before.term().grid()[before.term().topmost_line()].into_iter().cloned().collect();
        assert_eq!(cells[..19], of_before[..19], "each letter with its colors");
        // The new program's console begins at its first line.
        assert_eq!((seen(&lines)[11].as_str(), seen(&lines)[10].as_str(), lines.term().grid().cursor.point.line), ("", ">", Line(0)));
        lines.read(b"new 1\r\nnew 2\r\n>");
        assert_eq!(seen(&lines)[8..], [">", "new 1", "new 2", ">"]);
        resize(&mut lines, 40, 5);
        resize(&mut lines, 40, 12);
        assert_eq!(seen(&lines)[6..], ["line 19", "line 20", ">", "new 1", "new 2", ">"]);
        // Some of it, and from a program that fills the screen.
        lines.read(b"\x1b[?1049h\x1b[Hfull");
        assert_eq!(lines.written(3), "new 1\r\nnew 2\r\n>");
        assert_eq!(seen(&lines)[0], "full");
        assert_eq!(with(30, 12, "").written(5), "");
    }

    /// Letters under the cursor, such as the foot of a question, stay as the
    /// pane gets lower.
    #[test]
    fn letters_under_the_cursor_stay() {
        let mut lines = with(30, 20, &format!("{}\r\nfoot\x1b[1A", numbered(10)));
        resize(&mut lines, 30, 6);
        assert_eq!(seen(&lines)[4..], [">".to_string(), "foot".to_string()]);
        assert_eq!(lines.term().grid().cursor.point.line, Line(4));
    }

    /// Whatever sizes follow whatever writing, each letter is there once, in
    /// its order, and a view at rest ends with what was written last.
    #[test]
    fn no_letter_is_lost_or_doubled_at_any_sizes() {
        for seed in 0..20_u64 {
            let mut random: u64 = seed * 7919 + 1;
            let mut below = |most: u64| -> u64 {
                random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (random >> 33) % most
            };
            let mut lines = with(40, 20, "");
            let mut written: String = String::new();
            for step in 0..40 {
                if below(3) == 0 {
                    let line: String = format!("<{step}:{}>", "=".repeat(below(70) as usize));
                    lines.read(format!("{line}\r\n").as_bytes());
                    written += &line;
                } else {
                    let (columns, height): (u16, u16) = (5 + below(60) as u16, 2 + below(30) as u16);
                    resize(&mut lines, columns, height);
                }
                assert_eq!(all(&lines).concat(), written, "seed {seed}, step {step}");
                assert_eq!(lines.back(), 0);
                let shown: String = seen(&lines).concat();
                assert!(written.ends_with(&shown) && (!shown.is_empty() || written.is_empty() || lines.term().screen_lines() < 2), "seed {seed}, step {step}: {shown}");
            }
        }
    }
}
