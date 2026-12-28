//! What somebody asks of a program that runs live (`rinko ask`): what its
//! pages show, a press, letters, a key, a picture of its window, which line
//! wrote what is at a place of it, and where the boxes of a line are.
//!
//! Needed so an AI agent, and a person in a terminal, tries a change in the
//! program that is open, in milliseconds and with no eye on the screen.
//!
//! What is on a page is what a screen reader is told (`access`), with the name
//! each box has in its file; a press is what a reader's press is. The answers
//! are short: who reads them pays for each word.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gogo_ui::access::{AccessAsk, AccessNode, AccessRole, AccessValue, outline};
use gogo_ui::{Epx, Key, Kind, Mods, NO_NODE, NO_STR, NodeId, Phase, PointEpx, PointPx, PxPerEpx, RectEpx, drawn_box};
use gogo_ui::reload::WrittenPage;
use rinko_player::Asked;

use super::{LiveApp, is_code_stopped};
use crate::Program;
use crate::access::PageToRead;
use crate::box_lines::{BoxLine, BoxLines};
use crate::pages::{PageId, PageUi};

/// A page that moves for longer than this after a press moves for good, as a
/// game does: then what it shows is told as it is at that moment.
const LONGEST_REST: Duration = Duration::from_millis(500);

/// A press shows in the first frame after it. What it asked for (another page,
/// a file) is there in the second.
const FRAMES_TO_SHOW: u32 = 2;

/// The most boxes `page` tells of: a long page costs its reader thousands of
/// words, and `page <name>` tells of one part.
const MOST_BOXES: usize = 150;

/// The most letters of a text in a list of boxes. `page <name>` has them all.
const MOST_LETTERS: usize = 80;

/// The most names told to who asked for one that is not there.
const MOST_NAMES: usize = 30;

/// What there is to ask.
const KNOWN: &str = "`page`, `page <name>`, `press <name>`, `press <x>,<y>`, `at <x>,<y>`, `at <file>:<line>`, `type <text>`, `key <key>` and `picture <file.png>`";

/// What the loop does for an ask, with the keyboard's own way in and the
/// window's GPU. It says when it is done (`Asks::is_done`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ForLoop {
    /// Nothing: the pages heard a press.
    Pressed,
    Key(Key, Mods),
    Text(String),
    Picture(PathBuf),
}

/// What was asked.
#[derive(Clone, Debug, PartialEq)]
enum Wish {
    /// What the pages show; of one box alone when it has a name.
    Page(Option<String>),
    Press(String),
    PressAt(PointEpx),
    /// Which boxes are there, for who works in this folder.
    At(PlaceAsked, PathBuf),
    /// Where the boxes of this line are, for who works in this folder.
    BoxesOf(LineAsked, PathBuf),
    Type(String),
    /// With its name as it was written.
    Key(String, Key, Mods),
    /// The file as it was written, and where it is.
    Picture(String, PathBuf),
}

/// An ask that is not answered yet.
struct Open {
    number: u32,
    wish: Wish,
    /// It is done, and this is what there is to say of it once the pages show
    /// what came of it. With the pages that showed before.
    done: Option<(String, Vec<(PageId, String)>)>,
}

/// What is asked of a program, one thing after the other.
pub(crate) struct Asks {
    now: Option<Open>,
    /// When the program was last changed by an ask, and how many frames were
    /// drawn since, or since this ask came.
    touched_at: Option<Instant>,
    frames: u32,
    /// Where the boxes of the pages were written that `at` was asked of.
    written: Vec<(PageId, WrittenPage)>,
    /// Where answers go.
    answer: Box<dyn Fn(u32, Result<String, String>)>,
    take: Box<dyn Fn() -> Option<Asked>>,
}

impl Asks {
    /// Those of the Rinko that started this program, if one did.
    pub(crate) fn of_rinko() -> Asks {
        let answer = |number: u32, answer: Result<String, String>| {
            if let Some(player) = rinko_player::connect() {
                player.answer(number, answer);
            }
        };
        Asks::new(|| rinko_player::connect().and_then(|player| player.take_asked()), answer)
    }

    /// `take`: the next thing that is asked. `answer`: gets what there is to say
    /// to an ask, by its number, or why it is not done.
    pub(super) fn new(take: impl Fn() -> Option<Asked> + 'static, answer: impl Fn(u32, Result<String, String>) + 'static) -> Asks {
        Asks { now: None, touched_at: None, frames: 0, written: Vec::new(), answer: Box::new(answer), take: Box::new(take) }
    }

    /// Whether something is asked that takes frames: the loop draws on until
    /// nothing is. Takes the next thing in when there is none.
    ///
    /// Between two frames. A question for places is answered at once: who points
    /// with a mouse asks again and again.
    pub(crate) fn is_busy(&mut self, program: &mut Program<LiveApp>) -> bool {
        while self.now.is_none() && let Some(asked) = (self.take)() {
            let answer: Result<String, String> = match wish_of(&asked) {
                Ok(Wish::At(at, folder)) => boxes_text(program, &mut self.written, at, &folder),
                Ok(Wish::BoxesOf(line, folder)) => boxes_of_line_text(program, &mut self.written, &line, &folder),
                Ok(wish) => {
                    (self.now, self.frames) = (Some(Open { number: asked.number, wish, done: None }), 0);
                    break;
                }
                Err(why) => Err(why),
            };
            (self.answer)(asked.number, answer);
        }
        self.now.is_some()
    }

    /// Whether somebody waits for an answer: the loop may not sleep.
    pub(crate) fn is_answer_due(&self) -> bool {
        self.now.is_some()
    }

    /// Goes on with what is asked, between two frames, when no function of the
    /// project runs. `is_moving`: something on the pages moves, or has work.
    /// `can_draw`: the window's GPU is there.
    ///
    /// Returns what is left for the loop to do.
    pub(crate) fn go_on(&mut self, program: &mut Program<LiveApp>, is_moving: bool, can_draw: bool) -> Option<ForLoop> {
        let open: &Open = self.now.as_ref()?;
        self.frames += 1;
        let has_shown: bool = self.frames >= FRAMES_TO_SHOW;
        let is_at_rest: bool = !is_moving || self.touched_at.is_none_or(|at| at.elapsed() >= LONGEST_REST);
        if !has_shown || !is_at_rest || (!can_draw && matches!(open.wish, Wish::Picture(..))) {
            return None;
        }
        if let Some((said, before)) = &open.done {
            let now: Vec<(PageId, String)> = pages_shown(program);
            let names = || now.iter().map(|(_, name)| name.as_str()).collect::<Vec<&str>>().join(", ");
            let said: String = if now == *before { said.clone() } else { format!("{said} Now on {}.", names()) };
            self.close(Ok(said));
            return None;
        }
        let before: Vec<(PageId, String)> = pages_shown(program);
        let (said, for_loop): (String, ForLoop) = match open.wish.clone() {
            Wish::Page(name) => {
                self.close(page_text(program, name.as_deref()));
                return None;
            }
            Wish::Picture(_, file) => return Some(ForLoop::Picture(file)),
            // Answered as they came (`is_busy`).
            Wish::At(..) | Wish::BoxesOf(..) => return None,
            _ if is_code_stopped() => {
                self.close(Err("The program's code panicked and hears nothing until your next change.".to_string()));
                return None;
            }
            Wish::Type(_) if program.caret_box().is_none() && !program.takes_every_key() => {
                self.close(Err("Nothing here takes letters now. Press a field first.".to_string()));
                return None;
            }
            Wish::Type(text) => (format!("Typed {text:?}."), ForLoop::Text(text)),
            Wish::Key(name, key, mods) => (format!("Pressed {name}."), ForLoop::Key(key, mods)),
            Wish::PressAt(at) => {
                click(program, at);
                (format!("Pressed at {},{}.", at.x.0, at.y.0), ForLoop::Pressed)
            }
            Wish::Press(name) => match press(program, &name) {
                Ok(said) => (said, ForLoop::Pressed),
                Err(why) => {
                    self.close(Err(why));
                    return None;
                }
            },
        };
        if let Some(open) = self.now.as_mut() {
            open.done = Some((said, before));
        }
        (self.touched_at, self.frames) = (Some(Instant::now()), 0);
        Some(for_loop)
    }

    /// The picture that was asked for is saved, of this many pixels, or not.
    pub(crate) fn picture_saved(&mut self, saved: Result<(u32, u32), String>) {
        let Some(Open { wish: Wish::Picture(file, _), .. }) = &self.now else { return };
        let answer: Result<String, String> = saved.map(|(width, height)| format!("{file} ({width}x{height})"));
        self.close(answer);
    }

    fn close(&mut self, answer: Result<String, String>) {
        if let Some(open) = self.now.take() {
            (self.answer)(open.number, answer);
        }
    }
}

fn wish_of(asked: &Asked) -> Result<Wish, String> {
    let words: Vec<&str> = asked.words.iter().map(String::as_str).collect();
    let (what, rest): (&str, String) = words.split_first().map(|(what, rest)| (*what, rest.join(" "))).unwrap_or_default();
    match (what, rest.as_str()) {
        ("page", "") => Ok(Wish::Page(None)),
        ("page", name) => Ok(Wish::Page(Some(name.to_string()))),
        ("press" | "at" | "type" | "key" | "picture", "") => Err(format!("`{what}` needs a word behind it. There is {KNOWN}.")),
        ("press", name) => Ok(place_of(name).map_or_else(|| Wish::Press(name.to_string()), Wish::PressAt)),
        ("at", place) => {
            let wish: Option<Wish> = PlaceAsked::of(place).map(|at| Wish::At(at, asked.folder.clone().into())).or_else(|| Some(Wish::BoxesOf(LineAsked::of(place)?, asked.folder.clone().into())));
            wish.ok_or_else(|| format!("`at {place}`: name a place, as `at 120,300`, or a line, as `at ui/menu.gogo:12`."))
        }
        ("type", text) => Ok(Wish::Type(text.to_string())),
        ("key", name) => key_of(name).map(|(key, mods)| Wish::Key(name.to_string(), key, mods)),
        ("picture", file) if !Path::new(file).extension().is_some_and(|end| end.eq_ignore_ascii_case("png")) => Err(format!("`picture {file}`: name a .png file.")),
        ("picture", file) => Ok(Wish::Picture(file.to_string(), Path::new(&asked.folder).join(file))),
        _ => Err(format!("`{}` is nothing this program knows. There is {KNOWN}.", words.join(" "))),
    }
}

/// A place in the window, from its top left corner, in the unit the answer is
/// to have.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PlaceAsked {
    /// `120,300`.
    Epx(PointEpx),
    /// `120,300 px`: device pixels, as a picture of the window has them.
    Px(PointPx),
}

impl PlaceAsked {
    fn of(words: &str) -> Option<PlaceAsked> {
        match words.strip_suffix("px") {
            None => place_of(words).map(PlaceAsked::Epx),
            Some(place) => place_of(place.trim_end()).map(|at| PlaceAsked::Px(PointPx::new(at.x.0, at.y.0))),
        }
    }

    fn unit(self) -> Unit {
        match self {
            PlaceAsked::Epx(_) => Unit::Epx,
            PlaceAsked::Px(_) => Unit::Px,
        }
    }

    fn words(self) -> String {
        match self {
            PlaceAsked::Epx(at) => format!("{},{}", at.x.0, at.y.0),
            PlaceAsked::Px(at) => format!("{},{} px", at.x.0, at.y.0),
        }
    }
}

/// The unit an answer has places in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Epx,
    /// Device pixels.
    Px,
}

impl Unit {
    /// `48,253 264x52`, `72,380 396x78 px`.
    fn rect_words(self, rect: &RectEpx, px_per_epx: PxPerEpx) -> String {
        match self {
            Unit::Epx => rect_words(rect),
            Unit::Px => format!("{} px", rect_words(&RectEpx::new(rect.x.0 * px_per_epx.0, rect.y.0 * px_per_epx.0, rect.w.0 * px_per_epx.0, rect.h.0 * px_per_epx.0))),
        }
    }
}

/// A line of a page's file: `ui/menu.gogo:12`, or `ui/menu.gogo:12 px` for an
/// answer in device pixels.
#[derive(Clone, Debug, PartialEq)]
struct LineAsked {
    /// From the folder of who asks.
    file: String,
    /// From 1.
    line: u32,
    unit: Unit,
}

impl LineAsked {
    fn of(words: &str) -> Option<LineAsked> {
        let (place, unit): (&str, Unit) = words.strip_suffix(" px").map_or((words, Unit::Epx), |place| (place.trim_end(), Unit::Px));
        let (file, line) = place.rsplit_once(':')?;
        Some(LineAsked { file: file.to_string(), line: line.parse().ok().filter(|_| !file.is_empty())?, unit })
    }
}

/// `120,300`: a place in the window, in epx from its top left corner.
fn place_of(words: &str) -> Option<PointEpx> {
    let (x, y) = words.split_once(',')?;
    Some(PointEpx { x: Epx(x.trim().parse().ok()?), y: Epx(y.trim().parse().ok()?) })
}

/// `Ctrl+S`, `enter`, `F2`: in any case, for nobody reads it later.
fn key_of(name: &str) -> Result<(Key, Mods), String> {
    let mut mods: Mods = Mods::NONE;
    let mut rest: &str = name;
    // The key itself is the last word, `+` too (`Ctrl++`).
    while let Some((held, after)) = rest.split_once('+').filter(|(held, after)| !held.is_empty() && !after.is_empty()) {
        match held.to_ascii_lowercase().as_str() {
            "ctrl" => mods.ctrl = true,
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            _ => return Err(format!("`{held}` is no key that is held: Ctrl, Shift and Alt are.")),
        }
        rest = after;
    }
    let mut letters = rest.chars();
    let key: Option<Key> = match (letters.next(), letters.next()) {
        (Some(letter), None) => Some(Key::Char(letter)),
        _ => Key::NAMED.iter().find(|(named, _)| named.eq_ignore_ascii_case(rest)).map(|(_, key)| *key).or_else(|| Key::function_key(&rest.to_ascii_uppercase())),
    };
    let names = || Key::NAMED.map(|(name, _)| name).join(", ");
    let key: Key = key.ok_or_else(|| format!("`{rest}` is no key. There are letters, digits, F1 to F24, {}.", names()))?;
    // As a keyboard says it.
    Ok((if key == Key::Tab && mods.shift { Key::TabBack } else { key }, mods))
}

/// The pages that show, by the name of their outermost box, the topmost last.
/// Not those in a box of another one.
fn pages_shown(program: &Program<LiveApp>) -> Vec<(PageId, String)> {
    program.pages_to_read().iter().filter(|page| page.parent.is_none()).map(|page| (page.id, name_of(program.stack.get(page.id), NodeId::new(0)).unwrap_or("a page").to_string())).collect()
}

/// The name `node` has in its page's file.
fn name_of(page: &PageUi, node: NodeId) -> Option<&str> {
    let name = page.page.nodes[node.index()].name;
    (name != NO_STR).then(|| page.page.str(name))
}

/// The boxes that `node` is in, the nearest first.
fn around(page: &PageUi, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    let above = move |node: &NodeId| Some(page.kept.look().placed_parent(&page.page, *node)).filter(|parent| *parent != NO_NODE);
    std::iter::successors(above(&node), above)
}

/// Where the window shows `node`. `None`: it is scrolled out of view, or has no
/// size.
fn place_in_window(page: &PageUi, node: NodeId) -> Option<RectEpx> {
    let shown: RectEpx = drawn_box(&page.page, page.kept.frame(), node)?.rect;
    Some(rect_in_window(page, &shown))
}

/// Where the window shows `rect`, a rectangle of the page's own layout.
fn rect_in_window(page: &PageUi, rect: &RectEpx) -> RectEpx {
    let pose: PointEpx = page.pose.map_or(PointEpx::ZERO, |pose| PointEpx { x: pose.offset_x, y: pose.offset_y });
    let from: PointEpx = page.to_window(PointEpx { x: rect.x, y: rect.y });
    let to: PointEpx = page.to_window(PointEpx { x: rect.right(), y: rect.bottom() });
    RectEpx { x: from.x + pose.x, y: from.y + pose.y, w: to.x - from.x, h: to.y - from.y }
}

/// `48,253 264x52`.
fn rect_words(rect: &RectEpx) -> String {
    format!("{},{} {}x{}", rect.x.0.round(), rect.y.0.round(), rect.w.0.round(), rect.h.0.round())
}

/// A box that is told of, one line.
struct Line {
    page: PageId,
    node: NodeId,
    /// What a screen reader is told of it. `None`: a box that has a name in the
    /// file, and says nothing.
    read: Option<AccessNode>,
    /// How many boxes that are told of it is in.
    depth: usize,
}

/// Every box that is told of, in the order a reader reads them: what a screen
/// reader is told, and each other box with a name, such as the drawing of a
/// game.
fn lines_of(program: &Program<LiveApp>) -> Vec<Line> {
    let nodes: Vec<(PageId, AccessNode)> = program.access_nodes();
    let read: Vec<(PageId, NodeId)> = nodes.iter().map(|(page, node)| (*page, node.node)).collect();
    let mut lines: Vec<Line> = Vec::with_capacity(nodes.len());
    // Where the first line of each box is.
    let mut told: HashMap<(PageId, NodeId), usize> = HashMap::new();
    let mut line_of_node: Vec<usize> = Vec::with_capacity(nodes.len());
    for (id, node) in nodes {
        let page: &PageUi = program.stack.get(id);
        let mut depth: usize = node.parent.map_or(0, |parent| lines[line_of_node[parent]].depth + 1);
        let mut boxes: Vec<NodeId> = around(page, node.node).take_while(|above| !read.contains(&(id, *above))).filter(|above| name_of(page, *above).is_some() && page.page.nodes[above.index()].kind != Kind::Repeat).collect();
        // A part of a text is under the text, whose boxes were told.
        if told.contains_key(&(id, node.node)) {
            boxes.clear();
        }
        for above in boxes.into_iter().rev() {
            if let Some(at) = told.get(&(id, above)) {
                depth = lines[*at].depth + 1;
            } else {
                told.insert((id, above), lines.len());
                lines.push(Line { page: id, node: above, read: None, depth });
                depth += 1;
            }
        }
        told.entry((id, node.node)).or_insert(lines.len());
        line_of_node.push(lines.len());
        lines.push(Line { page: id, node: node.node, read: Some(node), depth });
    }
    add_silent_boxes(program, &mut lines);
    lines
}

/// Adds the boxes with a name that show, say nothing and hold nothing that
/// does: each first in the box it is in, as what lies behind the others.
fn add_silent_boxes(program: &Program<LiveApp>, lines: &mut Vec<Line>) {
    for page in program.pages_to_read() {
        let (id, page): (PageId, &PageUi) = (page.id, program.stack.get(page.id));
        for node in page.page.node_ids() {
            let is_told = |node: NodeId| lines.iter().position(|line| (line.page, line.node) == (id, node));
            let look = page.kept.look();
            if name_of(page, node).is_none() || is_told(node).is_some() || page.page.nodes[node.index()].kind == Kind::Repeat || look.gone(&page.page, node) || look.hidden(&page.page, node) || place_in_window(page, node).is_none() {
                continue;
            }
            let Some(outer) = around(page, node).find_map(is_told) else { continue };
            // A line's own words are not told twice: an icon in a button.
            if lines[outer].read.as_ref().is_some_and(|read| takes_a_press(read.role)) {
                continue;
            }
            let depth: usize = lines[outer].depth + 1;
            // Behind those of this kind that were put there before it.
            let count: usize = lines[outer + 1..].iter().take_while(|line| line.depth == depth && line.read.is_none() && line.page == id && line.node.index() < node.index()).count();
            lines.insert(outer + 1 + count, Line { page: id, node, read: None, depth });
        }
    }
}

/// What the pages show, a line for each box; of the box `name` and what is in
/// it when there is one.
fn page_text(program: &Program<LiveApp>, name: Option<&str>) -> Result<String, String> {
    let lines: Vec<Line> = lines_of(program);
    let (from, to): (usize, usize) = match name {
        None => (0, lines.len()),
        Some(name) => {
            let from: usize = find(program, &lines, name)?;
            (from, lines.iter().skip(from + 1).position(|line| line.depth <= lines[from].depth).map_or(lines.len(), |count| from + 1 + count))
        }
    };
    let focus: Option<(PageId, NodeId)> = program.stack.focused().and_then(|id| Some((id, program.stack.get(id).input.focused()?)));
    let mut out: String = String::new();
    let mut told: usize = 0;
    let mut left_out: usize = 0;
    for line in &lines[from..to] {
        // Each heading and each paragraph of a long text: who wants to read it
        // asks for that text alone.
        let is_part_of_text: bool = name.is_none() && line.read.as_ref().is_some_and(|node| node.role != AccessRole::Document) && program.stack.get(line.page).page.nodes[line.node.index()].kind == Kind::Document;
        if is_part_of_text {
            continue;
        }
        if name.is_none() && told == MOST_BOXES {
            left_out += 1;
            continue;
        }
        told += 1;
        let page: &PageUi = program.stack.get(line.page);
        let _ = write!(out, "{:indent$}", "", indent = line.depth - lines[from].depth);
        if let Some(own) = name_of(page, line.node) {
            let _ = write!(out, "{own} ");
        }
        if let Some(node) = &line.read {
            // One line of the outline a test reads.
            let _ = write!(out, "{} ", outline(std::slice::from_ref(&short(node, name.is_some()))).trim_end());
        }
        // A part of a text has a place of its own.
        let rect: Option<RectEpx> = match &line.read {
            Some(node) if node.rect != page.rect_at_last_layout(line.node) => Some(rect_in_window(page, &node.rect)),
            _ => place_in_window(page, line.node),
        };
        let _ = match rect {
            Some(rect) => write!(out, "{}", rect_words(&rect)),
            None => write!(out, "out of view"),
        };
        if focus == Some((line.page, line.node)) && line.read.as_ref().is_some_and(|node| node.takes_keys) {
            out.push_str(" has the keyboard");
        }
        out.push('\n');
    }
    if left_out > 0 {
        let _ = writeln!(out, "… and {left_out} more. `page <name>` tells of one box and what is in it.");
    }
    Ok(out.trim_end().to_string())
}

/// What is at `at`, a line for each box, the one a person means first
/// (`BoxLines::picks_at`): `ui/home_page.gogo:12 Button newGame 48,253 264x52`.
/// Boxes of a page that shows nothing there and takes no press there come
/// after those of the page under it. `written`: what is known of the pages
/// already.
fn boxes_text(program: &Program<LiveApp>, written: &mut Vec<(PageId, WrittenPage)>, asked: PlaceAsked, folder: &Path) -> Result<String, String> {
    let at: PointEpx = match asked {
        PlaceAsked::Epx(at) => at,
        PlaceAsked::Px(at) => at / program.px_per_epx(),
    };
    let mut lines: Vec<String> = Vec::new();
    // Of pages above that show nothing at this place and take no press there.
    //
    // Needed for a layer whose empty outermost box covers the window, as one
    // that shows a line of text now and then: Storvald's Pick outlined that
    // box alone, the whole window, and no box of the page under it.
    let mut behind: Vec<String> = Vec::new();
    // Of a page and its child pages.
    let mut of_page: Vec<String> = Vec::new();
    let mut shows_something: bool = false;
    // The topmost page first, and a child page before the box it is in.
    for PageToRead { id, parent } in program.pages_to_read().into_iter().rev() {
        let page: &PageUi = program.stack.get(id);
        if page.box_at(at).is_some() {
            let line_of = |node: NodeId, place: Option<String>| {
                let rect: Option<String> = place_in_window(page, node).map(|rect| asked.unit().rect_words(&rect, program.px_per_epx()));
                box_words(page, node, place.as_deref(), rect.as_deref())
            };
            let mut under: Vec<NodeId> = Vec::new();
            page.boxes_at(at, &mut under);
            shows_something |= page.hit(at).is_some() || under.iter().any(|node| page.shows_itself(*node));
            match lines_of_page(program, written, id) {
                Some((file, boxes)) => of_page.extend(boxes.picks_at(page, at).into_iter().map(|(node, BoxLine { file: used, line })| {
                    let of_line: Vec<NodeId> = boxes_that_show(page, &boxes, used.as_deref(), line);
                    let place: String = format!("{}:{line}", shown_path(program, used.as_deref().unwrap_or(&file), folder));
                    line_of(node, Some(place)) + &of_how_many(of_line.iter().position(|one| *one == node).unwrap_or(0), of_line.len())
                })),
                // Its file says something else for the moment.
                None => of_page.extend(under.iter().find(|node| page.shows_itself(**node)).map(|node| line_of(*node, None))),
            }
        }
        if parent.is_some() {
            continue;
        }
        if std::mem::take(&mut shows_something) && !of_page.is_empty() {
            lines.append(&mut of_page);
            break;
        }
        behind.append(&mut of_page);
    }
    lines.append(&mut behind);
    if lines.is_empty() { Err(format!("Nothing is at {}.", asked.words())) } else { Ok(lines.join("\n")) }
}

/// Where the boxes of a line are, each as `boxes_text` tells it.
fn boxes_of_line_text(program: &Program<LiveApp>, written: &mut Vec<(PageId, WrittenPage)>, asked: &LineAsked, folder: &Path) -> Result<String, String> {
    let file: PathBuf = folder.join(&asked.file);
    // As the pages' folder names it.
    let name: String = program.page_files().1.and_then(|pages| file.strip_prefix(pages).ok()).unwrap_or(&file).display().to_string().replace('\\', "/");
    let mut found: Vec<(PageId, NodeId)> = Vec::new();
    let mut is_another_text: bool = false;
    for PageToRead { id, .. } in program.pages_to_read() {
        // Another text has something else in this line.
        let is_of_file: bool = program.page_files().0.shows_its_files(&program.stack.get(id).page);
        match lines_of_page(program, written, id).filter(|_| is_of_file) {
            Some((own, boxes)) => {
                let used: Option<&str> = Some(name.as_str()).filter(|name| *name != own);
                found.extend(boxes_that_show(program.stack.get(id), &boxes, used, asked.line).into_iter().map(|node| (id, node)));
            }
            None => is_another_text = true,
        }
    }
    let LineAsked { file, line, unit } = asked;
    if found.is_empty() {
        return Err(if is_another_text { "The app shows an older text of its pages: a file of theirs has a mistake now.".to_string() } else { format!("Line {line} of `{file}` makes no box of an open page.") });
    }
    let all: usize = found.len();
    let told = found.iter().take(MOST_BOXES).enumerate().map(|(at, &(id, node))| {
        let page: &PageUi = program.stack.get(id);
        let rect: String = place_in_window(page, node).map_or_else(|| "out of view".to_string(), |rect| unit.rect_words(&rect, program.px_per_epx()));
        box_words(page, node, Some(&format!("{file}:{line}")), Some(&rect)) + &of_how_many(at, all)
    });
    let mut lines: Vec<String> = told.collect();
    if all > MOST_BOXES {
        lines.push(format!("… and {} more.", all - MOST_BOXES));
    }
    Ok(lines.join("\n"))
}

/// `ui/home_page.gogo:12 Button newGame 48,253 264x52`, of what is known.
fn box_words(page: &PageUi, node: NodeId, place: Option<&str>, rect: Option<&str>) -> String {
    let kind: String = format!("{:?}", page.page.nodes[node.index()].kind);
    [place, Some(&kind), name_of(page, node), rect].into_iter().flatten().collect::<Vec<&str>>().join(" ")
}

/// Behind a box whose line makes others too, as each row of a list: `, 2 of 5`.
/// `at`: from 0.
fn of_how_many(at: usize, all: usize) -> String {
    if all > 1 { format!(", {} of {all}", at + 1) } else { String::new() }
}

/// The boxes this line makes on the page as it is, in the page's order.
fn boxes_that_show(page: &PageUi, boxes: &BoxLines, file: Option<&str>, line: u32) -> Vec<NodeId> {
    let mut found: Vec<NodeId> = boxes.boxes_of(file, line).filter(|node| !page.page.is_in_template(*node)).collect();
    found.sort_unstable_by_key(|node| node.index());
    found.dedup();
    found
}

/// The file of page `id`, and where its boxes were written. Compiles the file
/// unless `written` has it as the page shows it.
fn lines_of_page(program: &Program<LiveApp>, written: &mut Vec<(PageId, WrittenPage)>, id: PageId) -> Option<(String, BoxLines)> {
    let page: &gogo_ui::Page = &program.stack.get(id).page;
    let (files, _) = program.page_files();
    if !written.iter().any(|(of, known)| *of == id && files.is_written_so(page, known)) {
        written.retain(|(of, _)| *of != id);
        written.push((id, files.written(page)?));
    }
    let (_, known) = written.iter().find(|(of, _)| *of == id)?;
    let line_in = |file: Option<&str>, line: u32| Some(BoxLine { file: file.map(str::to_string), line });
    Some((known.file.clone(), BoxLines::of(page.nodes.len(), &known.compiled, |node| known.node(page, node), line_in)))
}

/// The page file `name` as who works in `folder` writes it: `ui/menu.gogo`.
fn shown_path(program: &Program<LiveApp>, name: &str, folder: &Path) -> String {
    let file: PathBuf = program.page_files().1.map_or_else(|| PathBuf::from(name), |pages| pages.join(name));
    file.strip_prefix(folder).unwrap_or(&file).display().to_string().replace('\\', "/")
}

/// `node`, with its texts cut unless they are asked for whole (`is_whole`), and
/// by itself: its place among the others is told by the line.
fn short(node: &AccessNode, is_whole: bool) -> AccessNode {
    let mut node: AccessNode = AccessNode { parent: None, ..node.clone() };
    if is_whole {
        return node;
    }
    let cut = |text: &mut String| {
        if let Some((end, _)) = text.char_indices().nth(MOST_LETTERS) {
            text.truncate(end);
            text.push('…');
        }
    };
    cut(&mut node.name);
    match &mut node.value {
        AccessValue::Words(words) => cut(words),
        AccessValue::Text { text, .. } => cut(text),
        AccessValue::Nothing | AccessValue::Number(_) => {}
    }
    node.caret = None;
    node
}

/// Whether a reader's press does something to what has `role`. The others hear
/// a click at their place: a game's drawing, a box code listens to.
fn takes_a_press(role: AccessRole) -> bool {
    matches!(
        role,
        AccessRole::Button
            | AccessRole::Check
            | AccessRole::Switch
            | AccessRole::Radio
            | AccessRole::Slider
            | AccessRole::Link
            | AccessRole::Field
            | AccessRole::DropDown
            | AccessRole::PickRow
            | AccessRole::Row
            | AccessRole::TreeRow
            | AccessRole::Tab
            | AccessRole::MenuItem
    )
}

/// The line of the box called `name`: by its name in the file, on the topmost
/// page that has it, else by the words on it. Of `notes/0/remove`, the box
/// `remove` in the first row of `notes`, the last word does when no other row
/// has one.
fn find(program: &Program<LiveApp>, lines: &[Line], name: &str) -> Result<usize, String> {
    let name_at = |line: &Line| name_of(program.stack.get(line.page), line.node);
    let is_in_row = |line: &Line| name_at(line).and_then(|own| own.rsplit_once('/')).is_some_and(|(_, last)| last == name);
    let says_it = |line: &Line| line.read.as_ref().is_some_and(|node| node.name.trim().eq_ignore_ascii_case(name));
    // A Button "Save" beside a text "Save".
    let is_pressed = |line: &Line| line.read.as_ref().is_some_and(|node| takes_a_press(node.role));
    let ways: [&dyn Fn(&Line) -> bool; 4] = [&|line| name_at(line) == Some(name), &is_in_row, &|line| says_it(line) && is_pressed(line), &says_it];
    for is_it in ways {
        // Pages come lowest first, and a part of a text after the text.
        let Some(page) = lines.iter().rev().find(|line| is_it(line)).map(|line| line.page) else { continue };
        let mut found: Vec<usize> = (0..lines.len()).filter(|at| lines[*at].page == page && is_it(&lines[*at])).collect();
        found.dedup_by_key(|at| lines[*at].node);
        let [one] = found.as_slice() else {
            let each: Vec<String> = found.iter().take(MOST_NAMES).map(|at| told_apart(program, &lines[*at])).collect();
            return Err(format!("{} boxes are called `{name}`: {}.", found.len(), each.join(", ")));
        };
        return Ok(*one);
    }
    Err(not_there(program, lines, name))
}

/// What `press` finds a box by that shares its words with others: its name, or
/// the place of its middle.
fn told_apart(program: &Program<LiveApp>, line: &Line) -> String {
    let page: &PageUi = program.stack.get(line.page);
    let place = || place_in_window(page, line.node).map(|rect| rect.center());
    name_of(page, line.node).map(str::to_string).or_else(|| place().map(|at| format!("{},{}", at.x.0.round(), at.y.0.round()))).unwrap_or_else(|| "one out of view".to_string())
}

/// Why there is no box `name`.
fn not_there(program: &Program<LiveApp>, lines: &[Line], name: &str) -> String {
    let is_hidden: bool = program.pages_to_read().iter().any(|page| {
        let page: &PageUi = program.stack.get(page.id);
        page.page.node_ids().any(|node| name_of(page, node) == Some(name))
    });
    if is_hidden {
        return format!("`{name}` is on the page and does not show.");
    }
    let mut names: Vec<String> = Vec::new();
    for line in lines {
        let page: &PageUi = program.stack.get(line.page);
        let is_drawing: bool = page.page.nodes[line.node.index()].kind == Kind::Surface;
        if !is_drawing && !line.read.as_ref().is_some_and(|node| takes_a_press(node.role)) {
            continue;
        }
        let own: String = match (name_of(page, line.node), &line.read) {
            (Some(own), _) => own.to_string(),
            (None, Some(node)) if !node.name.is_empty() => format!("{:?}", short(node, false).name),
            _ => continue,
        };
        if !names.contains(&own) {
            names.push(own);
        }
    }
    if names.is_empty() {
        return format!("Nothing here is called `{name}`, and nothing here can be pressed.");
    }
    let more: &str = if names.len() > MOST_NAMES { ", …" } else { "" };
    names.truncate(MOST_NAMES);
    format!("Nothing here is called `{name}`. There is {}{more}.", names.join(", "))
}

/// Presses the box `name`. Returns what was done, or why nothing was.
fn press(program: &mut Program<LiveApp>, name: &str) -> Result<String, String> {
    let lines: Vec<Line> = lines_of(program);
    let line: &Line = &lines[find(program, &lines, name)?];
    let said: String = format!("Pressed {name}.");
    if let Some(node) = &line.read {
        if node.is_disabled {
            return Err(format!("`{name}` is disabled."));
        }
        if takes_a_press(node.role) {
            program.carry_out_ask(line.page, line.node, &AccessAsk::Show);
            program.carry_out_ask(line.page, line.node, &node.link.map_or(AccessAsk::Press, AccessAsk::PressLink));
            return Ok(said);
        }
    }
    let place: RectEpx = place_in_window(program.stack.get(line.page), line.node).ok_or_else(|| format!("`{name}` is out of view."))?;
    click(program, place.center());
    Ok(said)
}

/// A finger's press and lift at `at` of the window.
fn click(program: &mut Program<LiveApp>, at: PointEpx) {
    let now: f64 = program.now_secs();
    program.touch(Phase::Down, at, now);
    program.touch(Phase::Up, at, now + 0.05);
}
