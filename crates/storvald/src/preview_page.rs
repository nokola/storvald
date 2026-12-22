//! The page a `.gogo` file makes, beside the file's text in its pane
//! (`file_page.rs`). gogo draws it as the program it is written for would:
//! the mouse, a press and an animation work in it. What that program's code
//! would do is missing: a list is empty, and a button does nothing.
//! Picture: `ui/preview_page.gogo`.
//!
//! The file is compiled on a thread when its text first shows, and again at
//! each letter typed in it or in a file it `uses`, before any save
//! (`typed_gogo.rs`), and when one of them, or a picture or font file it
//! names, changes on the disk. A mistake leaves the last good page up, with
//! the mistake and its line over it; a mistake of a word that is being typed
//! waits until the person stops. Its pictures and fonts are the project's
//! own, read from its crate's folder as `res://` says.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use turbodot::gogo;
use turbodot::gogo::compile::WidgetInfo;
use turbodot::gogo::page::{ScreenClass, When};
use turbodot::gogo::prop::{self, Halign, Sizing, Valign};
use turbodot::gogo::{ArrangementId, BASE, Color_Straight_Srgb_4xU8_RGBA, CompileOptions, Compiled, Diagnostic, Epx, EventKind, HoverPhase, Kind, NO_NODE, NO_STR, NodeId, NodeName, Phase, PointEpx, PropKey, Runtime, Severity, SizeEpx, SizeStory, SizeWhy, WordLines, compile_with};
use turbodot::prelude::*;
use turbodot::{FileOnlyPage, MarkLook, PageWithFiles};

use crate::AppState;
use crate::gogo_names::GogoNames;
use crate::settings::{PreviewLook, PreviewOrientation, PreviewSize};
use crate::project_files::{folder_of, is_in};
use crate::typed_gogo::{Texts, TypedGogo};
use crate::ui::preview_page::{Handler, LaidOutAs, NAMES, Orientation, PAGE, SampleRows, ShownAs, Signal, Size};
use crate::zoom_levels::{ZoomFollower, ZoomPart};

/// How each box the caret's line makes shows, and the box picked: as gogo's
/// Godot plugin showed them (its `gogo_editor_panel.gd`, `RevealFlash`).
const PICKED: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0xF2]), thickness: Epx(3.0), tint: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0x29]) };
/// How the box under the mouse shows while Pick is on: a little lighter than
/// the one picked.
const UNDER_MOUSE: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0xE6]), thickness: Epx(2.0), tint: Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x8C, 0x1A, 0x21]) };
/// How a box that takes a press shows while Input is on, as that plugin showed
/// it (its `gogo_input_overlay.gd`).
const TAKES_PRESS: MarkLook = MarkLook { line: Color_Straight_Srgb_4xU8_RGBA([0x2E, 0xD9, 0x73, 0xD9]), thickness: Epx(1.0), tint: Color_Straight_Srgb_4xU8_RGBA([0x2E, 0xD9, 0x73, 0x33]) };
/// How a list shows then, or another box that scrolls: with no tint, which
/// would lie over everything in it, and a button with none would not stand out.
const SCROLLS: MarkLook = MarkLook { tint: Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0]), ..TAKES_PRESS };

/// Where a box of the page shown was written.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxLine {
    /// The file, from the project's folder: `None` for the `.gogo` file
    /// itself, a path for a file it `uses` (a widget's).
    pub file: Option<String>,
    /// The line, from 1.
    pub line: u32,
}

/// Where the boxes of a page shown were written: each box's own line, and
/// the lines that place a widget (`EffectTile btnColorize …`), which write
/// no box of their own.
#[derive(Clone, Debug, Default)]
struct BoxLines {
    /// Each box's own line, by its number; `None` for a box the preview
    /// made (the list of a file of widgets).
    own: Vec<Option<BoxLine>>,
    /// How many widgets' bodies each box's own line is in, by its number
    /// (`WordLines::widget_depth`).
    depths: Vec<u32>,
    /// The lines that place a widget, with the widget's outermost box and how
    /// many widgets' bodies the line is in: lowest box first, innermost widget
    /// first.
    placings: Vec<(NodeId, BoxLine, u32)>,
}

impl BoxLines {
    /// The line `node` is written on.
    fn own(&self, node: NodeId) -> Option<&BoxLine> {
        self.own.get(node.index()).and_then(Option::as_ref)
    }

    /// `node`'s own line, then the lines that place it as a widget's
    /// outermost box, innermost widget first.
    fn all_of(&self, node: NodeId) -> impl Iterator<Item = &BoxLine> {
        self.own(node).into_iter().chain(self.placings_of(node).map(|(_, line, _)| line))
    }

    /// The lines that place `node` as a widget's outermost box.
    fn placings_of(&self, node: NodeId) -> impl Iterator<Item = &(NodeId, BoxLine, u32)> {
        let at: usize = self.placings.partition_point(|(placed, _, _)| placed.index() < node.index());
        self.placings[at..].iter().take_while(move |(placed, _, _)| *placed == node)
    }

    /// The widget a person means who points at `node`, a box written in a
    /// widget's body: the widget's outermost box and the line of the previewed
    /// file that places it. Of a label in `widget EffectTile`, the line
    /// `EffectTile btnColorize …` in the file's View.
    ///
    /// Of widgets placed in each other's bodies it is the one the View places
    /// (on a page of widgets, the one the widget shown places).
    ///
    /// `None` for a box that this file writes where it is shown: `x` in
    /// `Card first { Label x }` is the file's own.
    fn widget_around(&self, page: &gogo::Page, node: NodeId) -> Option<(NodeId, BoxLine)> {
        let mut depth: u32 = self.depths.get(node.index()).copied().unwrap_or(0);
        let mut found: Option<(NodeId, BoxLine)> = None;
        let mut at: NodeId = node;
        while depth > 0 && at != NO_NODE {
            for (placed, line, out) in self.placings_of(at) {
                if *out < depth {
                    (depth, found) = (*out, Some((*placed, line.clone())));
                }
            }
            at = page.nodes[at.index()].parent;
        }
        found
    }

    /// The boxes line `line` of the `.gogo` file itself writes or places.
    fn boxes_of(&self, line: u32) -> impl Iterator<Item = NodeId> {
        let is_it = move |at: &BoxLine| at.file.is_none() && at.line == line;
        let own = self.own.iter().enumerate().filter(move |(_, at)| at.as_ref().is_some_and(is_it)).map(|(node, _)| NodeId::from_index(node));
        own.chain(self.placings.iter().filter(move |(_, at, _)| is_it(at)).map(|(node, _, _)| *node))
    }
}

/// How long the page waits for its file's first compile when it is made:
/// a page file of a few hundred lines compiles in a few milliseconds, and
/// the pane opens with its page in it. A compile after a save is not
/// waited for: the page before it stays until it comes.
const WAIT_FOR_PAGE: Duration = Duration::from_millis(30);

/// How long a frame waits for the page that a letter typed makes: most pages
/// compile in less, and then change in the frame that shows the letter. A
/// page that takes longer comes in a later frame.
const WAIT_FOR_LETTER: Duration = Duration::from_millis(4);

/// How long after the last letter typed its mistake shows.
///
/// Needed because a word half typed is a mistake at each letter: shown at
/// once, it pushed the page down and back as the person typed.
const MISTAKE_AFTER_SECS: f32 = 0.5;

/// How long Ctrl is held before Pick is on for a person who types: the mouse
/// lies where it lay at their last letter. Any other time Pick is on at once.
///
/// Needed for the keys a person types with Ctrl while the mouse lies over the
/// page: an outline came and went at each Ctrl+Z.
const PICK_AFTER_CTRL_SECS: f32 = 0.2;

/// How far from the last click with Pick on a click still counts as a
/// click again at the same place: a hand that clicks over and over moves
/// the mouse a little.
const CLICK_AGAIN_EPX: Epx = Epx(4.0);

/// A size class a page is tried in: a row of the preview's "Layout".
#[derive(Debug, PartialEq)]
pub struct ClassTried {
    /// The row that picks it.
    row: LaidOutAs,
    /// The class the page is told it has.
    class: ScreenClass,
    /// A screen of that class: the page's under Fill. The sizes are those
    /// of gogo's Godot plugin.
    screen: SizeEpx,
}

/// Every class of "Layout", as the list has them.
const CLASSES: [ClassTried; 5] = [
    ClassTried { row: LaidOutAs::PortraitSmall, class: ScreenClass::PortraitSmall, screen: SizeEpx::new(320.0, 680.0) },
    ClassTried { row: LaidOutAs::PortraitMedium, class: ScreenClass::PortraitMedium, screen: SizeEpx::new(360.0, 780.0) },
    ClassTried { row: LaidOutAs::PortraitLarge, class: ScreenClass::PortraitLarge, screen: SizeEpx::new(600.0, 960.0) },
    ClassTried { row: LaidOutAs::LandscapeSmall, class: ScreenClass::LandscapeSmall, screen: SizeEpx::new(780.0, 360.0) },
    ClassTried { row: LaidOutAs::LotsOfSpace, class: ScreenClass::LotsOfSpace, screen: SizeEpx::new(1100.0, 800.0) },
];

impl ClassTried {
    /// The class `row` of "Layout" picks; `None` for "off".
    fn of_row(row: LaidOutAs) -> Option<&'static ClassTried> {
        CLASSES.iter().find(|tried| tried.row == row)
    }

    /// The class a settings file keeps by its word
    /// (`PreviewLook::screen_class`); `None` for a word of none.
    fn of_word(word: &str) -> Option<&'static ClassTried> {
        CLASSES.iter().find(|tried| tried.class.word() == word)
    }

    /// How its screen is held.
    fn orientation(&self) -> Orientation {
        if self.screen.w > self.screen.h { Orientation::Landscape } else { Orientation::Portrait }
    }
}

/// The screen the page is laid out on for `size` held as `orientation`
/// says, both picks of the preview's toolbar: a phone's, a tablet's, a
/// laptop's window; under Fill that of `class`, a pick of "Layout". `None`:
/// the pane.
///
/// Needed so a page is tried at the sizes it is written for: its `when
/// screen` lines and its rows that wrap read the screen's size, and a pane
/// beside a file's text is a size of no screen.
fn screen_of(size: Size, orientation: Orientation, class: Option<&ClassTried>) -> Option<SizeEpx> {
    let screen: SizeEpx = match size {
        Size::Fill => return class.map(|tried| tried.screen),
        Size::Phone => SizeEpx::new(412.0, 915.0),
        Size::Tablet => SizeEpx::new(800.0, 1280.0),
        Size::Window => SizeEpx::new(1280.0, 800.0),
    };
    let is_turned: bool = (screen.w > screen.h) != (orientation == Orientation::Landscape);
    Some(if is_turned { SizeEpx { w: screen.h, h: screen.w } } else { screen })
}

/// How the screen of `size` is held when it is picked: a phone and a
/// tablet upright, a window on its side.
fn own_orientation(size: Size) -> Orientation {
    match size {
        Size::Window => Orientation::Landscape,
        Size::Fill | Size::Phone | Size::Tablet => Orientation::Portrait,
    }
}

/// How many made-up rows each repeat of the page shows for `rows`, a pick
/// of the preview's toolbar.
fn count_of(rows: SampleRows) -> usize {
    match rows {
        SampleRows::NoRows => 0,
        SampleRows::ThreeRows => 3,
        SampleRows::TenRows => 10,
    }
}

/// The pick of the preview's toolbar that shows `count` made-up rows; 3
/// for a count it has no pick for.
fn rows_of(count: usize) -> SampleRows {
    match count {
        0 => SampleRows::NoRows,
        10 => SampleRows::TenRows,
        _ => SampleRows::ThreeRows,
    }
}

impl From<PreviewSize> for Size {
    fn from(size: PreviewSize) -> Size {
        match size {
            PreviewSize::Fill => Size::Fill,
            PreviewSize::Phone => Size::Phone,
            PreviewSize::Tablet => Size::Tablet,
            PreviewSize::Window => Size::Window,
        }
    }
}

impl From<Size> for PreviewSize {
    fn from(size: Size) -> PreviewSize {
        match size {
            Size::Fill => PreviewSize::Fill,
            Size::Phone => PreviewSize::Phone,
            Size::Tablet => PreviewSize::Tablet,
            Size::Window => PreviewSize::Window,
        }
    }
}

impl From<PreviewOrientation> for Orientation {
    fn from(orientation: PreviewOrientation) -> Orientation {
        match orientation {
            PreviewOrientation::Portrait => Orientation::Portrait,
            PreviewOrientation::Landscape => Orientation::Landscape,
        }
    }
}

impl From<Orientation> for PreviewOrientation {
    fn from(orientation: Orientation) -> PreviewOrientation {
        match orientation {
            Orientation::Portrait => PreviewOrientation::Portrait,
            Orientation::Landscape => PreviewOrientation::Landscape,
        }
    }
}

/// Whether the file at `path` is a `.gogo` file: one that has a preview.
pub fn is_gogo(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("gogo"))
}

/// What a compile of a file brought.
struct Preview {
    /// The page with its pictures and fonts, when the file has no mistake.
    page: Option<PageWithFiles>,
    /// The first mistake in words, with its line; beside a page, the first
    /// picture or font file it names that is not there.
    problem: Option<String>,
    /// The code of the mistake (`G2028`), whose entry of gogo's error
    /// catalog shows under it; `None` for a problem of no code.
    code: Option<String>,
    /// The files the page is made from besides the file, from the project's
    /// folder: those it `uses`, and the picture and font files it names.
    /// One not found is listed where it was looked for.
    uses: Vec<String>,
    /// What the file and those files hold, as one number: the same files
    /// give the same page.
    stamp: u64,
    /// Where each box of the page was written.
    lines: BoxLines,
    /// The arrangements the page's file declares, in its order.
    arrangements: Vec<String>,
    /// The theme variants the page's files declare, by name.
    variants: Vec<String>,
    /// The page's boxes, as one number: their kinds and names, in order.
    /// Two pages of the same number have the same boxes, and a page made
    /// again keeps the state of the one before (`keeping_state`).
    shape: u64,
    /// The page has a `repeat`: the toolbar shows how many made-up rows
    /// it gets.
    has_repeats: bool,
    /// Where each word of the page's boxes is written (`WordLines`).
    words: Words,
    /// Where the names the file says lead, with a mistake in it too; `None`
    /// for a file that cannot be read.
    names: Option<Arc<GogoNames>>,
}

impl Preview {
    /// A compile that brought no page: `problem` says why.
    fn without_page(problem: String, uses: Vec<String>, stamp: u64) -> Preview {
        Preview { page: None, problem: Some(problem), code: None, uses, stamp, lines: BoxLines::default(), arrangements: Vec::new(), variants: Vec::new(), shape: 0, has_repeats: false, words: Words::default(), names: None }
    }

    /// This preview, its problem a mistake of code `code` (`G2028`).
    fn with_code(mut self, code: &str) -> Preview {
        self.code = Some(code.to_string());
        self
    }

    /// This preview, of a file with the names `names`.
    fn with_names(mut self, names: Arc<GogoNames>) -> Preview {
        self.names = Some(names);
        self
    }
}

/// Where each word of a page's boxes is written, as the file of the
/// project it is in.
#[derive(Default)]
struct Words {
    /// The line each word is written on, each file as `uses` named it.
    lines: WordLines,
    /// Each `uses` name with the file of the project it found.
    asked: Vec<(String, String)>,
    /// The `.gogo` file, from the project's folder.
    path: String,
    /// The page is the list of a file of widgets: its own lines are the
    /// preview's, in no file.
    is_widgets: bool,
}

impl Words {
    /// Line `line` of `file`, a file as the compile names it (`""`: the
    /// file compiled), as a place in the project. `None` for a line of
    /// the list the preview makes of a file of widgets, for a file not
    /// found, and for line 0 (a widget's default pose).
    fn place(&self, file: &str, line: u32) -> Option<BoxLine> {
        if line == 0 {
            return None;
        }
        if file.is_empty() {
            return (!self.is_widgets).then_some(BoxLine { file: None, line });
        }
        let found: &str = self.asked.iter().find(|(asked, _)| asked == file).map(|(_, found)| found.as_str())?;
        Some(BoxLine { file: (found != self.path).then(|| found.to_string()), line })
    }
}

/// `compiled`'s boxes as one number (`Preview::shape`).
fn shape_of(compiled: &Compiled) -> u64 {
    let mut shape: DefaultHasher = DefaultHasher::new();
    for node in &compiled.page.nodes {
        (node.kind as u32, compiled.page.str(node.name)).hash(&mut shape);
    }
    shape.finish()
}

/// The states `shown` holds on the box picked (`Runtime::force_states`).
fn states_of(shown: ShownAs) -> u16 {
    use turbodot::gogo::runtime::{DISABLED, FOCUSED, HELD, HOVERED, SELECTED};
    match shown {
        ShownAs::AsRest => 0,
        ShownAs::AsHovered => HOVERED,
        ShownAs::AsHeld => HOVERED | HELD,
        ShownAs::AsFocused => FOCUSED,
        ShownAs::AsSelected => SELECTED,
        ShownAs::AsDisabled => DISABLED,
    }
}

/// The theme variants `compiled` declares (`theme dark { … }`), each once,
/// by name.
fn variants_of(compiled: &Compiled) -> Vec<String> {
    let page = &compiled.page;
    let mut variants: Vec<String> = page.theme.iter().map(|entry| entry.variant).chain(page.kind_defaults.iter().map(|entry| entry.variant)).filter(|variant| *variant != NO_STR).map(|variant| page.str(variant).to_string()).collect();
    variants.sort();
    variants.dedup();
    variants
}

/// Where each box of `compiled`, the page made from the file at `path`, was
/// written: `asked` says which file of the project each `uses` line found,
/// by the name it asked for. On a page of widgets (`is_widgets`), a box of
/// the file itself is one the preview made.
fn box_lines(compiled: &Compiled, path: &str, asked: &[(String, String)], is_widgets: bool) -> BoxLines {
    // The line `line` of the file `uses` asked for as `name` (`None`: the
    // file compiled).
    let line_in = |name: Option<&str>, line: u32| -> Option<BoxLine> {
        let file: Option<String> = match name {
            None if is_widgets => return None,
            None => None,
            Some(name) => {
                let found: &str = asked.iter().find(|(asked, _)| asked == name).map(|(_, found)| found.as_str())?;
                (found != path).then(|| found.to_string())
            }
        };
        Some(BoxLine { file, line })
    };
    let mut lines: BoxLines = BoxLines::default();
    for node in compiled.page.node_ids() {
        let line: u32 = compiled.page.nodes[node.index()].line;
        lines.own.push(if line == 0 { None } else { line_in(compiled.file_of(node), line) });
        lines.depths.push(compiled.word_lines.widget_depth(node));
        for placing in compiled.word_lines.placing_lines(node) {
            if let Some(at) = line_in(Some(placing.file).filter(|file| !file.is_empty()), placing.line) {
                lines.placings.push((node, at, placing.depth));
            }
        }
    }
    lines
}

/// gogo's error catalog, `docs/gogo-errors.md` (a copy the program
/// carries): an entry for each code, what its message means and how to
/// fix it.
const ERROR_CATALOG: &str = include_str!("../assets/gogo-errors.md");

/// TurboDot's catalog of the import's errors, `docs/asset-errors.md` (a
/// copy the program carries, as `ERROR_CATALOG`): the entries of `A`
/// codes, an SVG a page names that the import refused.
const ASSET_ERROR_CATALOG: &str = include_str!("../assets/asset-errors.md");

/// The entry of gogo's error catalog for the code `code` (`G2028`), or of
/// the asset error catalog for an `A` code (`A0002`), as
/// Markdown: `Explanation of Error G2028` in bold, the entry's name, then
/// what it says, up to the next entry. `None` for a code the catalog has
/// no entry for.
///
/// Needed so the preview explains a mistake where it shows it, with no
/// search in the docs.
fn error_card(code: &str) -> Option<String> {
    let catalog: &str = if code.starts_with('A') { ASSET_ERROR_CATALOG } else { ERROR_CATALOG };
    let start: usize = catalog.find(&format!("\n## {code} — "))? + 1;
    let (title, rest): (&str, &str) = catalog[start..].split_once('\n')?;
    let body: &str = rest.find("\n## ").map_or(rest, |end| &rest[..end]);
    // The entry's own name, after its code: `unknown property`.
    let name: &str = title.split_once(" — ").map_or("", |(_, name)| name);
    let mut letters = name.chars();
    let name: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    Some(format!("**Explanation of Error {code}**\n\n{name}\n{}", body.trim_end()))
}

/// What the preview says of a file that makes no page and has no widget:
/// a file of styles and `$values` only.
const NOTHING_TO_SHOW: &str = "No View or widget to show.";

/// Whether `text`, a `.gogo` file, declares the widget `name` itself, on a
/// line of its own: `widget ProgressBar $value=0 {`.
///
/// Needed because a compile lists the widgets of the files the file `uses`
/// too, and a file of widgets shows its own.
fn declares(text: &str, name: &str) -> bool {
    text.lines().any(|line| declared_on(line) == Some(name))
}

/// The widget `line`, a line of a `.gogo` file, declares (`Pill` of
/// `widget Pill $label="" {`), or `None` for a line that declares none.
fn declared_on(line: &str) -> Option<&str> {
    let rest: &str = line.trim_start().strip_prefix("widget ")?.trim_start();
    rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().filter(|name| !name.is_empty())
}

/// The widget of `text`, a `.gogo` file, whose lines hold its line `line`:
/// the last declared on that line or above it.
fn widget_at(text: &str, line: u32) -> Option<&str> {
    text.lines().take(line as usize).filter_map(declared_on).last()
}

/// The line of `text`, a `.gogo` file, that declares the widget `name`.
fn declared_line(text: &str, name: &str) -> Option<u32> {
    text.lines().position(|line| declared_on(line) == Some(name)).map(|at| at as u32 + 1)
}

/// What the preview says of `diag`, an error of the page that shows the
/// widgets of the project's file `path` (its text `text`, which that page
/// `uses` as `file`), whose widgets' parts of that page lie at `parts`
/// (`widgets_page`): the line of the file, the widget that cannot show,
/// and why (`ui/odd.gogo:5: error G2028: can't preview widget `Odd`: …`).
/// `asked` gives the project's path of each file a compile asked for.
///
/// Needed so the error names the widget that cannot show at a line of its
/// file, not at a line of a page nobody wrote: an error on the line of
/// that page that places a widget goes to the widget's `widget` line.
fn widget_problem(diag: &Diagnostic, parts: &[(RangeInclusive<u32>, String)], path: &str, file: &str, text: &str, asked: &[(String, String)]) -> String {
    let (line, widget): (u32, Option<&str>) = if diag.file.is_empty() {
        match parts.iter().find(|(lines, _)| lines.contains(&diag.line)) {
            Some((_, widget)) => (declared_line(text, widget).unwrap_or(0), Some(widget.as_str())),
            None => (0, None),
        }
    } else if diag.file == file {
        (diag.line, widget_at(text, diag.line))
    } else {
        return problem_text(diag, path, asked);
    };
    let message: String = match widget {
        Some(widget) => format!("can't preview widget `{widget}`: {}", diag.message),
        None => diag.message.clone(),
    };
    Diagnostic { file: path.to_string(), line, message, ..diag.clone() }.to_text(path)
}

/// A page that shows each widget of `widgets`, declared in the file `file`
/// (`menu_widgets.gogo`), one under another with its name over it, in a
/// list that scrolls down. A widget shows where it has to be to build:
/// - a row (its body a `ListItem` or a `TreeItem`): as the rows of a List
///   or a Tree, as many as the preview's rows tool says;
/// - the look of a control (`widget Dot for=Radio`): as the body of that
///   control, twice for a Radio or a Check, on and off;
/// - a Radio (its body one): twice, in a `choice`.
///
/// Needed so a widget is laid out at the width the preview shows, as a
/// page is: a list that also pans sideways offers its widgets endless
/// width, and a text that wraps shows as one line cut at the edge. A row,
/// a control's look and a Radio do not build on their own.
///
/// Gotcha: a widget wider than the preview is cut at its edge, as a page
/// is.
///
/// Returns the page's text, and the lines of each widget's part of it.
fn widgets_page(file: &str, widgets: &[&WidgetInfo]) -> (String, Vec<(RangeInclusive<u32>, String)>) {
    let mut text: String = format!("uses \"{file}\"\nView widgets {{\n    Scroll all width=fill, height=fill, allow=vertical {{\n        Column list width=fill, padding=16, spacing=16 {{\n");
    let mut lines: Vec<(RangeInclusive<u32>, String)> = Vec::with_capacity(widgets.len());
    for (at, widget) in widgets.iter().enumerate() {
        let name: &str = &widget.name;
        let first: u32 = text.matches('\n').count() as u32 + 1;
        text.push_str(&format!("            Column shown{at} width=fill, spacing=4 {{\n                Label name{at} text=\"{name}\", font_size=11, font_color=#8A8F98\n"));
        let shown: String = match (widget.host, widget.root) {
            (Some(Kind::Radio), _) => format!("choice pick{at} value=on{at} {{\n    Radio on{at} {{\n        {name} widget{at}\n    }}\n    Radio off{at} {{\n        {name} also{at}\n    }}\n}}\n"),
            (Some(Kind::Check), _) => format!("Check on{at} selected=true {{\n    {name} widget{at}\n}}\nCheck off{at} {{\n    {name} also{at}\n}}\n"),
            (Some(host), _) => format!("{} host{at} {{\n    {name} widget{at}\n}}\n", host.word()),
            (None, Some(Kind::ListItem)) => format!("List rows{at} width=fill, height=hug {{\n    empty {{ }}\n    repeat row{at} by $item.id {{\n        {name} widget{at}\n    }}\n}}\n"),
            (None, Some(Kind::TreeItem)) => format!("Tree rows{at} width=fill, height=hug {{\n    empty {{ }}\n    repeat row{at} by $item.id {{\n        {name} widget{at}\n    }}\n}}\n"),
            (None, Some(Kind::Radio)) => format!("choice pick{at} {{\n    {name} widget{at}\n    {name} also{at}\n}}\n"),
            (None, _) => format!("{name} widget{at}\n"),
        };
        for line in shown.lines() {
            text.push_str(&format!("                {line}\n"));
        }
        text.push_str("            }\n");
        lines.push((first..=text.matches('\n').count() as u32, name.to_string()));
    }
    text.push_str("        }\n    }\n}\n");
    (text, lines)
}

/// What a compile brought, or, when it crashed, the crash's message as an
/// internal error.
///
/// Needed so a crash of gogo's compiler on a file shows what happened and
/// who to tell, where the preview shows a file's mistakes; without it the
/// compile thread ends with no answer.
///
/// Gotcha: a stack overflow is no crash a thread can catch: it ends the
/// program.
fn compile_or_crash(compile: impl FnOnce() -> Preview) -> Preview {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(compile)).unwrap_or_else(|crash| {
        let why: &str = crash.downcast_ref::<&str>().copied().or_else(|| crash.downcast_ref::<String>().map(String::as_str)).unwrap_or("a crash with no message");
        Preview::without_page(internal_error(why), Vec::new(), 0)
    })
}

/// The words the preview shows for a fault of gogo's or of the OS, not of
/// the file: `why` is the crash's or the OS's message.
fn internal_error(why: &str) -> String {
    format!("Internal gogo error. Please contact the developers: {why}")
}

/// `diag`, an error of the compile of the project's file `path`, as the
/// preview says it: its place first, by the project's paths, as a build
/// prints it (`ui/look.gogo:3: error G2001: …`). `asked` gives the
/// project's path of each file the compile asked for.
fn problem_text(diag: &Diagnostic, path: &str, asked: &[(String, String)]) -> String {
    let file: String = match diag.file.as_str() {
        "" => path.to_string(),
        name => asked.iter().find(|(asked, _)| asked == name).map_or_else(|| name.to_string(), |(_, found)| found.clone()),
    };
    Diagnostic { file, ..diag.clone() }.to_text(path)
}

/// Where the `res://` paths of a `.gogo` file of a project are looked for.
struct ResFolders {
    /// The folders tried, in order: each file is read from the first that
    /// has it.
    folders: Vec<PathBuf>,
    /// The folder of the file's workspace, when it lies above the
    /// project's: it is not looked in, and the preview says to open it.
    workspace_above: Option<PathBuf>,
}

/// Where the `res://` paths of the `.gogo` file at `path` of the project
/// in `folder` are looked for: from the folder of its Cargo workspace (the
/// nearest at or above the file's whose `Cargo.toml` says `[workspace]`,
/// else the nearest with a `Cargo.toml`) down to its crate's, each folder
/// with a `Cargo.toml`; never above the workspace's folder nor the
/// project's. A file in no crate: the project's folder.
///
/// Needed because a program's build says where its pictures and fonts are,
/// and the rule here is its workspace's top: FanRust reads them from
/// `FanRust/` (`crates/app/../..`). A folder above that may hold another
/// program's files of the same names: `PaintTest1/Assets`, Unity's, has
/// hundreds of FanRust's pictures in older versions.
fn res_folders_of(folder: &Path, path: &str) -> ResFolders {
    let start: PathBuf = folder.join(folder_of(path));
    // Each folder with a `Cargo.toml`, from the file's up, nearest first.
    let crates: Vec<&Path> = start.ancestors().filter(|at| at.join("Cargo.toml").is_file()).collect();
    let Some(workspace) = crates.iter().copied().find(|at| declares_workspace(at)).or_else(|| crates.first().copied()) else {
        return ResFolders { folders: vec![folder.to_path_buf()], workspace_above: None };
    };
    let is_above: bool = !workspace.starts_with(folder);
    let top: &Path = if is_above { folder } else { workspace };
    let mut folders: Vec<PathBuf> = vec![top.to_path_buf()];
    folders.extend(crates.iter().rev().filter(|at| at.starts_with(top) && **at != top).map(|at| at.to_path_buf()));
    ResFolders { folders, workspace_above: is_above.then(|| workspace.to_path_buf()) }
}

/// Whether the `Cargo.toml` in `folder` makes it a workspace's: a
/// `[workspace]` table, or one of its parts (`[workspace.dependencies]`).
fn declares_workspace(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join("Cargo.toml")).is_ok_and(|text| text.lines().any(|line| line.trim_start().starts_with("[workspace")))
}

/// Compiles the `.gogo` file at `path` of the project in `folder`, and
/// reads the picture and font files it names.
///
/// A file it `uses` is looked for in the file's own folder, then in each
/// folder above it up to the project's: a project's pages name those files
/// from their `ui` folder, and a page may lie in a folder of it.
///
/// `typed`: what the files say that are typed in, in place of the disk's.
///
/// WARNING: reads the disk and compiles: call it on a thread.
fn compile_file(folder: &Path, path: &str, typed: &Texts, has_longer_texts: bool) -> Preview {
    let read = |path: &str| -> std::io::Result<String> {
        let file: PathBuf = folder.join(path);
        typed.get(&file).map_or_else(|| std::fs::read_to_string(&file), |text| Ok(text.to_string()))
    };
    let text: String = match read(path) {
        Ok(text) => text,
        Err(why) => return Preview::without_page(format!("Can't read file: {why}"), Vec::new(), 0),
    };
    let stamp: RefCell<DefaultHasher> = RefCell::new(DefaultHasher::new());
    (text.as_str(), has_longer_texts).hash(&mut *stamp.borrow_mut());
    let mut places: Vec<&str> = vec![folder_of(path)];
    while let Some(&place) = places.last().filter(|place| !place.is_empty()) {
        places.push(folder_of(place));
    }
    let uses: RefCell<Vec<String>> = RefCell::new(Vec::new());
    // Each `uses` name with the file of the project it found.
    let asked: RefCell<Vec<(String, String)>> = RefCell::new(Vec::new());
    let loader = |name: &str| -> Option<String> {
        let at = |place: &str| if place.is_empty() { name.to_string() } else { format!("{place}/{name}") };
        let found: Option<(String, String)> = places.iter().map(|place| at(place)).find_map(|used| Some((read(&used).ok()?, used)));
        uses.borrow_mut().push(found.as_ref().map_or_else(|| at(places[0]), |(_, used)| used.clone()));
        if let Some((_, used)) = &found {
            asked.borrow_mut().push((name.to_string(), used.clone()));
        }
        found.as_ref().map(|(text, _)| text).hash(&mut *stamp.borrow_mut());
        found.map(|(text, _)| text)
    };
    let name: &str = path.rsplit('/').next().unwrap_or(path);
    let res: ResFolders = res_folders_of(folder, path);
    let res_folders: &[PathBuf] = &res.folders;
    // What an `atlas` line reads: its picture's header, a packer's list.
    let read_asset = |key: &str| -> Result<Vec<u8>, String> {
        let name: &str = key.strip_prefix("res://").unwrap_or(key);
        let file: PathBuf = res_folders.iter().map(|at| at.join(name)).find(|file| file.is_file()).unwrap_or_else(|| res_folders[0].join(name));
        std::fs::read(&file).map_err(|why| format!("{}: {why}", file.display()))
    };
    let options = || CompileOptions { source_name: name, assets: Some(&read_asset), keeps_word_lines: true, ..CompileOptions::default() };
    let mut compiled: Compiled = compile_with(&text, &loader, options());
    let mistake: Option<(String, String)> = compiled.diags.iter().find(|diag| diag.severity == Severity::Error).map(|diag| (problem_text(diag, path, &asked.borrow()), diag.code.clone()));
    // Those the file itself says: the page made of its widgets is another text.
    let names: Arc<GogoNames> = Arc::new(GogoNames {
        written: std::mem::take(&mut compiled.written_names),
        asked: asked.borrow().clone(),
        folder: folder.to_path_buf(),
        path: path.to_string(),
        res_folders: res_folders.to_vec(),
        has_mistake: mistake.is_some(),
    });
    // A file of widgets: its own widgets, each one under another.
    let is_widgets: bool = mistake.is_none() && compiled.page.nodes.is_empty();
    if is_widgets {
        let own: Vec<&WidgetInfo> = compiled.widgets.iter().filter(|widget| declares(&text, &widget.name)).collect();
        if own.is_empty() {
            return Preview::without_page(NOTHING_TO_SHOW.to_string(), uses.into_inner(), stamp.into_inner().finish()).with_names(names);
        }
        let (shown, parts): (String, Vec<(RangeInclusive<u32>, String)>) = widgets_page(name, &own);
        compiled = compile_with(&shown, &loader, CompileOptions { source_name: "", ..options() });
        // A mistake of the page made here: the widget that cannot show.
        if let Some(diag) = compiled.diags.iter().find(|diag| diag.severity == Severity::Error) {
            let problem: String = widget_problem(diag, &parts, path, name, &text, &asked.borrow());
            return Preview::without_page(problem, uses.into_inner(), stamp.into_inner().finish()).with_code(&diag.code).with_names(names);
        }
    }
    let mut uses: Vec<String> = uses.into_inner();
    let mut stamp: DefaultHasher = stamp.into_inner();
    if let Some((mistake, code)) = mistake {
        return Preview::without_page(mistake, uses, stamp.finish()).with_code(&code).with_names(names);
    }
    if has_longer_texts {
        compiled.page.lengthen_texts();
    }
    let lines: BoxLines = box_lines(&compiled, path, &asked.borrow(), is_widgets);
    let arrangements: Vec<String> = compiled.page.arrangements.iter().map(|name| compiled.page.str(*name).to_string()).collect();
    let variants: Vec<String> = variants_of(&compiled);
    let shape: u64 = shape_of(&compiled);
    let has_repeats: bool = !compiled.page.repeats.is_empty();
    let words: Words = Words { lines: std::mem::take(&mut compiled.word_lines), asked: asked.into_inner(), path: path.to_string(), is_widgets };
    let page: PageWithFiles = PageWithFiles::read(compiled, res_folders);
    // Its pictures and fonts are its workspace's, which is not open: some
    // may not be found, or be other files of the same names.
    let mut problem: Option<String> = res.workspace_above.filter(|_| page.files().next().is_some()).map(|workspace| format!("Open {}, its workspace, to find its pictures and fonts.", workspace.display()));
    for file in page.files() {
        file.stamp.hash(&mut stamp);
        if let Ok(inside) = file.path.strip_prefix(folder) {
            uses.push(inside.to_string_lossy().replace('\\', "/"));
        }
        if file.stamp.is_none() && problem.is_none() {
            problem = Some(format!("Not found: {}", file.name));
        }
    }
    // An SVG the import refused shows nothing: the page shows, and over
    // it why, with the SVG's line, as a mistake of the page's own.
    let mut code: Option<String> = None;
    if problem.is_none()
        && let Some(refused) = page.import_errors().first()
    {
        let file: String = Path::new(&refused.file).strip_prefix(folder).map_or_else(|_| refused.file.clone(), |inside| inside.to_string_lossy().replace('\\', "/"));
        problem = Some(Diagnostic { file, ..refused.clone() }.to_text(""));
        code = Some(refused.code.clone());
    }
    Preview { page: Some(page), problem, code, uses, stamp: stamp.finish(), lines, arrangements, variants, shape, has_repeats, words, names: Some(names) }
}

/// Why a file is to be compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    /// The person typed in it, or in a file it `uses`.
    Typed,
    /// It never was, one of its files changed on the disk, or the page is to
    /// be made in another way.
    Changed,
}

/// What has the preview in Pick mode: the mouse points at boxes and presses
/// none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picking {
    Off,
    /// The Pick button: until it is turned off.
    ByButton,
    /// Ctrl, held with the mouse over the page: until it is let go or the
    /// mouse leaves.
    ByCtrl,
}

/// The page made by one `.gogo` file, beside its text.
pub struct PreviewPage {
    /// The project's folder.
    folder: PathBuf,
    /// The file, from the project's folder.
    path: String,
    /// The files that file `uses`, as its last compile read them.
    uses: Vec<String>,
    /// The `Preview::stamp` of the page that shows; `None` while none does.
    shown_stamp: Option<u64>,
    /// How many changes typed (`TypedGogo::changes`) this page knows of.
    typed_seen: u64,
    /// Why the file is to be compiled (again); `None` when it is not.
    due: Option<Due>,
    /// The compile that runs, and why it does.
    compiling: Option<(Receiver<Preview>, Due)>,
    /// It opens with other files (`with_others`).
    is_with_others: bool,
    /// Until when the first frame waits for the page, then.
    waits_until: Option<Instant>,
    /// A compile with a mistake of what is being typed, and the seconds until
    /// it shows (`MISTAKE_AFTER_SECS`).
    held: Option<(Preview, f32)>,
    /// Where each box of the page that shows was written (`Preview::lines`).
    lines: BoxLines,
    /// The text has a mistake: the page from before it shows, and its
    /// lines may no longer be the file's.
    has_mistake: bool,
    /// The line of the file picked in its text, whose boxes are marked while
    /// Reveal is on (`show_line`). `None` too since Pick was turned off,
    /// until the text's selection moves.
    line_shown: Option<u32>,
    /// Whether Reveal is on.
    reveals_line: bool,
    /// Whether Input is on.
    shows_input: bool,
    /// The boxes of the page that take the mouse, as its last layout has them,
    /// while Input is on (`find_input_boxes`), each with whether it scrolls.
    input_boxes: Vec<(NodeId, bool)>,
    /// The marks are to follow `line_shown` once the page of what was
    /// typed is there (`show_line`).
    are_marks_due: bool,
    /// Whether Pick is on, and what turned it on.
    picking: Picking,
    zoom: ZoomFollower,
    /// The wheel zoomed the page with the Ctrl that is held still: until it is
    /// let go it turns no Pick on.
    is_ctrl_for_zoom: bool,
    /// While Ctrl is held over the page and Pick is not on yet: for how many
    /// seconds (`follow_ctrl`).
    ctrl_held: Option<f32>,
    /// Where the mouse was as the person typed last.
    mouse_at_typing: Option<PointEpx>,
    /// The wheel scrolled the page with Pick on since the last `frame`: the
    /// frame that follows lays it out there.
    is_page_scrolled: bool,
    /// That frame was made: another box may be under the mouse, and no hover
    /// says so.
    is_hovered_stale: bool,
    /// The box the first click at the mouse's place picks, while Pick is on.
    hovered: Option<NodeId>,
    /// Where the last click with Pick on was, in the window: a click again
    /// there picks the next box under it (`box_to_pick`).
    last_click: Option<PointEpx>,
    /// Where the box picked with Pick was written, until the file's page
    /// takes it (`take_pick`).
    pick: Option<BoxLine>,
    /// The arrangements of the page that shows, in its file's order.
    arrangements: Vec<String>,
    /// The arrangement picked on the toolbar; `None`: the base. Kept
    /// through saves while the file declares it.
    arrangement: Option<String>,
    /// The theme variants of the page that shows, by name.
    variants: Vec<String>,
    /// The theme variant picked on the toolbar; `None`: the defaults.
    /// Kept through saves while the files declare it.
    variant: Option<String>,
    /// The box picked last with Pick: it stays marked, and the
    /// toolbar shows it in a state, until Pick is turned off. Kept through
    /// saves that keep the page's boxes.
    picked: Option<NodeId>,
    /// The line the box picked last with Pick went to: its own, or a line
    /// that places it as a widget (`box_to_pick`).
    picked_line: Option<BoxLine>,
    /// The boxes of the page that shows (`Preview::shape`).
    shape: u64,
    /// How many made-up rows each repeat of the page shows, as picked on
    /// the toolbar. Kept through saves.
    sample_rows: usize,
    /// The page's texts are about 40% longer (`Page::lengthen_texts`), as
    /// switched on the toolbar. Kept through saves.
    has_longer_texts: bool,
    /// Where each word of the page that shows is written.
    words: Words,
    /// Where the names of the file lead, as the last compile found them.
    names: Option<Arc<GogoNames>>,
    /// The readout's height this page wrote last from the settings
    /// (`Settings::why_panel_height`).
    why_height: Option<u32>,
    /// The screen size picked on the toolbar.
    size: Size,
    /// How the screen picked is held, as picked on the toolbar.
    orientation: Orientation,
    /// The size class the page is tried in, picked as "Layout"; `None`: "off",
    /// the class its size has.
    class_tried: Option<&'static ClassTried>,
}

impl PreviewPage {
    /// The preview of the `.gogo` file at `path` of the project in
    /// `folder`.
    pub fn new(folder: PathBuf, path: String) -> PreviewPage {
        PreviewPage { folder, path, zoom: ZoomFollower::new(ZoomPart::UiPreview), is_ctrl_for_zoom: false, uses: Vec::new(), shown_stamp: None, typed_seen: 0, due: Some(Due::Changed), compiling: None, is_with_others: false, waits_until: None, held: None, lines: BoxLines::default(), has_mistake: false, line_shown: None, reveals_line: true, shows_input: false, input_boxes: Vec::new(), are_marks_due: false, picking: Picking::Off, ctrl_held: None, mouse_at_typing: None, is_page_scrolled: false, is_hovered_stale: false, hovered: None, last_click: None, pick: None, arrangements: Vec::new(), arrangement: None, variants: Vec::new(), variant: None, picked: None, picked_line: None, shape: 0, sample_rows: count_of(SampleRows::ThreeRows), has_longer_texts: false, words: Words::default(), names: None, why_height: None, size: Size::Fill, orientation: Orientation::Portrait, class_tried: None }
    }

    /// The preview of a file that opens with others, before the next frame: it
    /// waits for its page in that frame, not when it is made.
    ///
    /// Needed at a start, as `FilePage::with_others`: the page is compiled
    /// while the window is made, and no frame waits for it. Started in the
    /// first frame, it kept the window away for 15 ms.
    pub fn with_others(mut self, is_with_others: bool) -> PreviewPage {
        self.is_with_others = is_with_others;
        self
    }

    /// Outlines each box that line `line` of the file makes (`None`: no
    /// line), as the outline follows the box. None while the text
    /// has a mistake.
    ///
    /// Needed so a click on a line of the file's text shows what that line
    /// is on the page. The file's page calls it when its text's selection
    /// moves.
    ///
    /// Gotcha: while the page of what was typed is on its way, the outlines
    /// stay where they are. The page that shows has the lines from before:
    /// after Enter, the caret's line is another box's there.
    pub fn show_line(&mut self, host: &mut Host<AppState>, line: Option<u32>) {
        self.line_shown = line;
        self.are_marks_due = self.is_behind(host.app);
        if !self.are_marks_due {
            self.mark_boxes(host);
        }
    }

    /// Lays the page out on the screen picked, held as picked, in the size
    /// class picked, and lights the way it is held; under Fill that pick is
    /// greyed out.
    fn show_screen(&self, host: &mut Host<AppState>) {
        host.ui.runtime.pick(NAMES.orientation, self.orientation);
        for radio in NAMES.orientation.radios() {
            host.ui.runtime.set_state(*radio, gogo::runtime::DISABLED, self.size == Size::Fill);
        }
        self.size_page(host);
        host.ui.set_child_page_class(NAMES.page, self.class_tried.map(|tried| tried.class));
    }

    /// Gives the page the size it is laid out at, and its box the room it is
    /// drawn in: at 100% all of the pane, where a screen picked is made
    /// smaller to fit. Zoomed, the box is that much larger, and the page keeps
    /// the layout it has at 100%.
    ///
    /// Called after each layout too: the pane may have another size, and a
    /// zoom that glides back to 100% is there.
    fn size_page(&self, host: &mut Host<AppState>) {
        let screen: Option<SizeEpx> = screen_of(self.size, self.orientation, self.class_tried);
        let is_zoomed: bool = host.ui.runtime.resolved().zoom_of(NAMES.page) != 1.0 || host.app.settings.zoom.of(ZoomPart::UiPreview) != 1.0;
        let pane: Option<RectEpx> = host.ui.layout().map(|layout| layout.rect(NAMES.pan)).filter(|pane| is_zoomed && pane.w > Epx::ZERO && pane.h > Epx::ZERO);
        let (laid_out, width, height): (Option<SizeEpx>, Sizing, Sizing) = match pane {
            None => (screen, Sizing::Fill(1.0), Sizing::Fill(1.0)),
            Some(pane) => {
                let size: SizeEpx = screen.unwrap_or(SizeEpx { w: pane.w, h: pane.h });
                let fit: f32 = (pane.w / size.w).min(pane.h / size.h).min(1.0);
                (Some(size), Sizing::Exact(size.w * fit), Sizing::Exact(size.h * fit))
            }
        };
        host.ui.set_child_page_size(NAMES.page, laid_out);
        let rt: &mut Runtime = &mut host.ui.runtime;
        rt.set_prop(NAMES.page, prop::WIDTH, width);
        rt.set_prop(NAMES.page, prop::HEIGHT, height);
        rt.set_prop(NAMES.page, prop::HALIGN, Halign::Center);
        rt.set_prop(NAMES.page, prop::VALIGN, Valign::Center);
    }

    /// Keeps a pick of this preview's toolbar, made by `change`, as the way
    /// the next preview opened starts (`Settings::preview`).
    ///
    /// Needed so a size, a turn or a count of rows picked once holds for
    /// every file opened after, and the next runs: a person tries many
    /// files the same way. A preview already open keeps its own.
    ///
    /// Gotcha: only the pick made is kept. A theme variant picked in one
    /// file stays kept while a file without it is tried in another size.
    /// A settings file that cannot be written keeps the pick for this run
    /// alone.
    fn keep_look(host: &mut Host<AppState>, change: impl FnOnce(&mut PreviewLook)) {
        let mut look: PreviewLook = host.app.settings.preview.clone();
        change(&mut look);
        let _ = host.app.set_preview_look(look);
    }

    /// Where the box picked with Pick was written, once: the file's page
    /// takes it when the preview says `picked`.
    pub fn take_pick(&mut self) -> Option<BoxLine> {
        self.pick.take()
    }

    /// Where the names of the file lead, as the last compile found them: the
    /// file's page takes them when the preview says `names_found`. `None`
    /// before the first.
    pub fn names(&self) -> Option<Arc<GogoNames>> {
        self.names.clone()
    }

    /// Lists the page's arrangements and theme variants in the toolbar's two
    /// drop-downs of them, the base and the defaults first, each shown when
    /// the page has any, with the picked one picked.
    fn show_names(&self, host: &mut Host<AppState>) {
        let lists = [(NAMES.arrangement, NAMES.arrangements.node(), &self.arrangements, self.arrangement.as_deref(), "Arrangement: base"), (NAMES.variant, NAMES.variants.node(), &self.variants, self.variant.as_deref(), "Theme: default")];
        for (drop_down, repeat, names, picked, first) in lists {
            host.ui.set_visible(drop_down, !names.is_empty());
            let picked: usize = picked.and_then(|picked| names.iter().position(|name| name == picked)).map_or(0, |at| at + 1);
            // The first's name is no gogo name: no name of the file has it.
            let rows = std::iter::once(("(first)", first)).chain(names.iter().map(|name| (name.as_str(), name.as_str())));
            let items: Vec<Item> = rows.enumerate().map(|(at, (name, label))| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string())), ("label".to_string(), ItemValue::Str(label.to_string())), ("is_picked".to_string(), ItemValue::Bool(at == picked))])).collect();
            // An error: two items of one name, which names of one file are not.
            let _ = host.ui.set_items(repeat, &items);
        }
    }

    /// The boxes to mark, each with how it shows: those that take the mouse
    /// while Input is on, and over them those the line shown makes while Reveal
    /// is on, the one picked, and the one under the mouse while Pick is on.
    fn marks(&self) -> Vec<(NodeId, MarkLook)> {
        let mut marks: Vec<(NodeId, MarkLook)> = self.input_boxes.iter().map(|&(node, scrolls)| (node, if scrolls { SCROLLS } else { TAKES_PRESS })).collect();
        if !self.has_mistake {
            let of_line = self.line_shown.filter(|_| self.reveals_line).into_iter().flat_map(|line| self.lines.boxes_of(line));
            let under_mouse = self.hovered.into_iter().map(|node| (node, UNDER_MOUSE));
            let first: usize = marks.len();
            for (node, look) in of_line.chain(self.picked).map(|node| (node, PICKED)).chain(under_mouse) {
                // Once each: two tints over one box are a darker one.
                if !marks[first..].iter().any(|(marked, _)| *marked == node) {
                    marks.push((node, look));
                }
            }
        }
        marks
    }

    /// Finds the boxes of the page that take the mouse, marks them, and says
    /// so when there are none.
    ///
    /// Needed at each layout of the page while Input is on: a press in it can
    /// show a menu, or turn a button off.
    fn find_input_boxes(&mut self, host: &mut Host<AppState>) {
        let mut boxes: Vec<NodeId> = Vec::new();
        let mut found: Vec<(NodeId, bool)> = Vec::new();
        if self.shows_input {
            host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| {
                host.ui.input_boxes(&mut boxes);
                found.extend(boxes.iter().map(|&node| (node, host.ui.page.nodes[node.index()].kind.is_scroller())));
            });
        }
        host.ui.set_visible(NAMES.no_input, self.shows_input && self.shown_stamp.is_some() && found.is_empty());
        if found != self.input_boxes {
            self.input_boxes = found;
            self.mark_boxes(host);
        }
    }

    /// Marks the boxes of the page that shows (`marks`).
    ///
    /// Gotcha: a page handed to the box in this function (`set_child_page`)
    /// is not there yet, and gets its own (`FileOnlyPage::with_marks`).
    fn mark_boxes(&self, host: &mut Host<AppState>) {
        let marks: Vec<(NodeId, MarkLook)> = self.marks();
        host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.set_marks(&marks));
    }

    /// The box the first click with Pick on at `at`, a point of the window,
    /// picks, and the line it goes to. Of the top box there that shows
    /// something of its own or takes a press (a `Layers` over the whole page
    /// that holds one button in its corner is passed over), else of the top
    /// one:
    ///
    /// 1. the widget it is in, by the line of this file that places it
    ///    (`BoxLines::widget_around`);
    /// 2. else the box that takes a press there, when it holds the top box: a
    ///    Button, not its label. A box that only scrolls is passed over, or a
    ///    click on any text of a long page would pick its Scroll;
    /// 3. else the top box.
    ///
    /// Needed because the top box is rarely the one a person means: of a tile,
    /// it is a label in the body of `widget EffectTile`, on a line that every
    /// tile shares (docs/todo-gogo-tools.md/GT62).
    fn first_pick(&self, host: &mut Host<AppState>, at: PointEpx) -> Option<(NodeId, BoxLine)> {
        let mut found: Option<(NodeId, BoxLine)> = None;
        host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| {
            let page: &gogo::Page = &host.ui.page;
            let pick_of = |node: NodeId| self.widget_of_or_own(page, node);
            let mut under: Vec<NodeId> = Vec::new();
            host.ui.boxes_at(at, &mut under);
            let pressed: Option<NodeId> = host.ui.hit(at).filter(|node| !page.nodes[node.index()].kind.is_scroller());
            let top: Option<&NodeId> = under.iter().find(|node| Some(**node) == pressed || host.ui.shows_itself(**node)).or(under.first());
            let Some(top) = top.and_then(|node| self.written_box(page, *node)) else { return };
            let pressed: Option<NodeId> = pressed.filter(|node| page.is_under(top, *node)).and_then(|node| self.written_box(page, node));
            found = self.lines.widget_around(page, top).or_else(|| pick_of(pressed?)).or_else(|| pick_of(top));
        });
        found
    }

    /// The widget `node` is in by the line that places it
    /// (`BoxLines::widget_around`), else `node` by its own.
    fn widget_of_or_own(&self, page: &gogo::Page, node: NodeId) -> Option<(NodeId, BoxLine)> {
        self.lines.widget_around(page, node).or_else(|| Some((node, self.lines.own(node)?.clone())))
    }

    /// The box a click with Pick on at `at` picks, and the line it goes
    /// to: `first_pick`, and on a click again at the place of the last one
    /// the next of the others there, from the top box down, then the first
    /// again. A widget's outermost box comes with its own line, then the
    /// lines that place the widget.
    ///
    /// Needed so every box under the mouse can be picked: a label in a
    /// Button, a parent its child fills, a picture under a label.
    fn box_to_pick(&mut self, host: &mut Host<AppState>, at: PointEpx) -> Option<(NodeId, BoxLine)> {
        let is_again: bool = self.last_click.is_some_and(|last| last.distance_to(at) <= CLICK_AGAIN_EPX);
        self.last_click = Some(at);
        let mut written: Vec<NodeId> = Vec::new();
        host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| {
            let mut under: Vec<NodeId> = Vec::new();
            host.ui.boxes_at(at, &mut under);
            for node in under {
                if let Some(node) = self.written_box(&host.ui.page, node)
                    && !written.contains(&node)
                {
                    written.push(node);
                }
            }
        });
        let first: (NodeId, BoxLine) = self.first_pick(host, at)?;
        let others = written.iter().flat_map(|node| self.lines.all_of(*node).map(|line| (*node, line))).filter(|(node, line)| (*node, *line) != (first.0, &first.1));
        let picks: Vec<(NodeId, &BoxLine)> = std::iter::once((first.0, &first.1)).chain(others).collect();
        let at_picked: Option<usize> = self.picked.zip(self.picked_line.as_ref()).filter(|_| is_again).and_then(|(picked, line)| picks.iter().position(|(node, at)| *node == picked && *at == line));
        picks.get(at_picked.map_or(0, |at| (at + 1) % picks.len())).map(|(node, line)| (*node, (*line).clone()))
    }

    /// `node` or the nearest box it is in that has a line of the file;
    /// `None` when none has (a box a widget of another file made).
    fn written_box(&self, page: &gogo::Page, mut node: NodeId) -> Option<NodeId> {
        while self.lines.own(node).is_none() {
            if node.index() == 0 {
                return None;
            }
            node = page.nodes[node.index()].parent;
        }
        Some(node)
    }

    /// Makes `node` the box picked (`None`: none): it stays marked,
    /// and the toolbar's states show it, at rest at first. The box picked
    /// before lets go of the state it was held in.
    fn pick_box(&mut self, host: &mut Host<AppState>, node: Option<NodeId>) {
        if let Some(before) = self.picked.take() {
            host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.runtime.force_states(before, 0));
        }
        self.picked = node;
        self.picked_line = None;
        host.ui.runtime.pick(NAMES.shown_as, ShownAs::AsRest);
        // Nobody reads the readout or presses a tool with Ctrl held: the
        // mouse would leave the page. And a readout that comes and goes moves
        // the page under the mouse.
        let node: Option<NodeId> = node.filter(|_| self.picking != Picking::ByCtrl);
        host.ui.set_visible(NAMES.shown_as, node.is_some());
        // Each layout of the page tells why the box has its size; the
        // readout shows it (`show_why`).
        host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.explain_size_of(node));
        if node.is_none() {
            host.ui.set_visible(NAMES.why_panel, false);
        }
        self.mark_boxes(host);
    }

    /// Shows why the box picked is as big as it is, as the page's last
    /// layout placed it, and the line each of its words is written on.
    /// Hidden with no box picked, and while the text has a mistake:
    /// its lines may no longer be the file's.
    fn show_why(&mut self, host: &mut Host<AppState>) {
        let Some(node) = self.picked.filter(|_| !self.has_mistake) else {
            host.ui.set_visible(NAMES.why_panel, false);
            return;
        };
        let mut why: Option<String> = None;
        host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| {
            let Some(story) = host.ui.size_story() else { return };
            let line_of = |box_id: NodeId| self.lines.own(box_id).cloned();
            why = Some(why_text(node, story, &host.ui.page, &host.ui.runtime, &self.words, &line_of));
        });
        match why {
            Some(text) => {
                host.ui.set_markdown(NAMES.why, &text);
                host.ui.set_visible(NAMES.why_panel, true);
                // The height dragged last, in this file's preview or
                // another's.
                let kept: Option<u32> = host.app.settings.why_panel_height;
                if kept != self.why_height {
                    self.why_height = kept;
                    if let Some(height) = kept {
                        host.ui.runtime.set_prop(NAMES.why_panel, prop::HEIGHT, Sizing::Exact(Epx(height as f32)));
                    }
                }
            }
            None => host.ui.set_visible(NAMES.why_panel, false),
        }
    }

    /// Turns Pick on or off: the cover over the page that takes the mouse
    /// shows while it is on. Off, no box is picked and none has an outline:
    /// the page shows as it is. The line's comes back when the selection in
    /// the text moves.
    ///
    /// Gotcha: Ctrl let go with nothing picked leaves the line's outline. It
    /// may have been held for a key (Ctrl+S) with the mouse at rest there.
    fn set_picking(&mut self, host: &mut Host<AppState>, picking: Picking) {
        let was: Picking = std::mem::replace(&mut self.picking, picking);
        let is_on: bool = picking != Picking::Off;
        host.ui.set_checked(NAMES.pick, is_on);
        host.ui.set_visible(NAMES.picker, is_on);
        self.last_click = None;
        if is_on {
            return;
        }
        self.hovered = None;
        if was == Picking::ByCtrl && self.picked.is_none() {
            self.mark_boxes(host);
        } else {
            self.line_shown = None;
            self.pick_box(host, None);
        }
    }

    /// Pick is on while Ctrl is held with the mouse over the page, unless its
    /// button has it on.
    ///
    /// Needed here in each frame: the page shown has the mouse, and this one
    /// hears nothing of it, nor of Ctrl alone. For a person who types it waits
    /// for `PICK_AFTER_CTRL_SECS`.
    fn follow_ctrl(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if self.picking == Picking::ByButton {
            self.ctrl_held = None;
            return;
        }
        self.is_ctrl_for_zoom &= host.device.mods().ctrl;
        let is_over = |at: &PointEpx| host.ui.layout().is_some_and(|layout| layout.rect(NAMES.pane).contains(*at));
        let Some(at) = host.device.mouse_at().filter(|_| host.device.mods().ctrl && !self.is_ctrl_for_zoom).filter(is_over) else {
            self.ctrl_held = None;
            if self.picking == Picking::ByCtrl {
                self.set_picking(host, Picking::Off);
            }
            return;
        };
        if self.picking == Picking::ByCtrl {
            return;
        }
        let secs: f32 = self.ctrl_held.map_or(0.0, |secs| secs + dt_sec);
        self.ctrl_held = Some(secs);
        if self.mouse_at_typing != Some(at) || secs >= PICK_AFTER_CTRL_SECS {
            self.ctrl_held = None;
            self.set_picking(host, Picking::ByCtrl);
            // The mouse may be at rest: no hover says where it is.
            self.hovered = self.first_pick(host, at).map(|(node, _)| node);
            self.mark_boxes(host);
        }
    }

    /// The outline goes to the box that is under the mouse since the page was
    /// scrolled, a frame after it: a box's place is known once it is laid out.
    fn follow_scroll(&mut self, host: &mut Host<AppState>) {
        let is_stale: bool = std::mem::replace(&mut self.is_hovered_stale, std::mem::take(&mut self.is_page_scrolled));
        if is_stale && self.picking != Picking::Off {
            self.hovered = host.device.mouse_at().and_then(|at| self.first_pick(host, at)).map(|(node, _)| node);
            self.mark_boxes(host);
        }
    }

    /// `key`, a file or a folder of the project, changed on the disk ("":
    /// anything may have): the page is compiled again when that is the
    /// file or one it `uses`. The file's page calls it, which hears of the
    /// changes.
    ///
    /// Gotcha: a pane behind a tab has no frames, so its file is compiled
    /// once when it shows, however often it was saved meanwhile.
    pub fn file_changed(&mut self, key: &str) {
        if is_in(&self.path, key) || self.uses.iter().any(|used| is_in(used, key)) {
            self.due = Some(Due::Changed);
        }
    }

    /// Looks whether the person typed in the file or in one it `uses`: the
    /// page follows.
    ///
    /// Returns whether they did since the last look.
    fn follow_typing(&mut self, typed: &TypedGogo, mouse_at: Option<PointEpx>) -> bool {
        let since: u64 = std::mem::replace(&mut self.typed_seen, typed.changes());
        if since == self.typed_seen {
            return false;
        }
        self.mouse_at_typing = mouse_at;
        let is_ours: bool = typed.changed_since(since).filter_map(|file| file.strip_prefix(&self.folder).ok()).any(|file| file == Path::new(&self.path) || self.uses.iter().any(|used| file == Path::new(used)));
        if is_ours {
            self.due.get_or_insert(Due::Typed);
        }
        is_ours
    }

    /// Whether what shows may not be the page the file makes now.
    pub fn is_compiling(&self) -> bool {
        self.due.is_some() || self.compiling.is_some()
    }

    /// Whether a page, or the mistake in its place, is still to come for what
    /// the files say now. The typing of this frame counts too, which this page
    /// may not have looked at yet.
    fn is_behind(&self, app: &AppState) -> bool {
        self.is_compiling() || self.held.is_some() || app.typed_gogo.changes() != self.typed_seen
    }

    fn start_compile(&mut self, why: Due, typed: Texts) {
        let (to_page, of_thread) = mpsc::channel();
        let to_page_from_thread: mpsc::Sender<Preview> = to_page.clone();
        let (folder, path, has_longer_texts): (PathBuf, String, bool) = (self.folder.clone(), self.path.clone(), self.has_longer_texts);
        let started = std::thread::Builder::new().name("storvald-preview".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page_from_thread.send(compile_or_crash(|| compile_file(&folder, &path, &typed, has_longer_texts)));
        });
        // The OS had no thread to give: the page hears why, as from a
        // compile. An error of the send: the page is gone.
        if let Err(why) = started {
            let _ = to_page.send(Preview::without_page(internal_error(&why.to_string()), Vec::new(), 0));
        }
        self.compiling = Some((of_thread, why));
    }

    /// Starts a compile that is due and shows what a compile brought,
    /// waiting for it no longer than `wait`.
    fn follow_file(&mut self, host: &mut Host<AppState>, wait: Duration) {
        // One at a time: a file saved while it compiles is compiled again
        // after.
        if self.compiling.is_none() && let Some(why) = self.due.take() {
            self.start_compile(why, host.app.typed_gogo.texts());
        }
        let Some((compiling, why)) = &self.compiling else { return };
        let is_typed: bool = *why == Due::Typed;
        let mut preview: Preview = match compiling.recv_timeout(wait) {
            Ok(preview) => preview,
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => Preview::without_page(internal_error("the compile ended with no answer"), Vec::new(), 0),
        };
        self.compiling = None;
        if let Some(names) = preview.names.take() {
            self.names = Some(names);
            host.emit(Signal::NamesFound);
        }
        if is_typed && preview.page.is_none() && self.shown_stamp.is_some() {
            self.uses.clone_from(&preview.uses);
            self.held = Some((preview, MISTAKE_AFTER_SECS));
        } else {
            self.held = None;
            self.show(host, preview);
        }
    }

    /// Shows the mistake of what was typed once no letter came for a while
    /// (`held`), `dt_sec` seconds after the last frame.
    fn follow_held(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        // A letter typed since: what it makes is on its way.
        if self.is_compiling() {
            return;
        }
        let Some((_, left_secs)) = &mut self.held else { return };
        *left_secs -= dt_sec;
        if *left_secs <= 0.0 && let Some((preview, _)) = self.held.take() {
            self.show(host, preview);
        }
    }

    /// Shows the page `preview` brought, and its problem over it. With a
    /// mistake, the page the file made before stays. A page of the same
    /// texts as the one that shows is dropped.
    ///
    /// Needed for a change that changed nothing: the watch of the
    /// project's folder says "anything may have changed" when it begins,
    /// a moment after a start, and a new page would play its animations
    /// again and lose what the mouse did in it.
    fn show(&mut self, host: &mut Host<AppState>, preview: Preview) {
        self.uses = preview.uses;
        let mut problem: String = preview.problem.unwrap_or_default();
        self.has_mistake = preview.page.is_none();
        match preview.page {
            Some(_) if self.shown_stamp == Some(preview.stamp) => self.mark_boxes(host),
            Some(page) => {
                self.lines = preview.lines;
                // Other boxes: the page starts as new, and the box picked
                // is no more.
                if preview.shape != self.shape {
                    self.shape = preview.shape;
                    self.pick_box(host, None);
                }
                self.hovered = None;
                // A pick the file still has stays.
                self.arrangement = self.arrangement.take().filter(|picked| preview.arrangements.contains(picked));
                self.variant = self.variant.take().filter(|picked| preview.variants.contains(picked));
                // What was done in the page that shows stays, when the new
                // one has the same boxes.
                let mut shown: FileOnlyPage = FileOnlyPage::with_files(page).keeping_state().with_sample_rows(self.sample_rows).with_marks(self.marks());
                if !host.app.settings.plays_preview_entrances {
                    shown = shown.without_entrances();
                }
                if let Some(arrangement) = &self.arrangement {
                    shown = shown.in_arrangement(arrangement);
                }
                if let Some(variant) = &self.variant {
                    shown = shown.with_theme_variant(variant);
                }
                host.nav.set_child_page(NAMES.page, shown);
                self.shown_stamp = Some(preview.stamp);
                self.arrangements = preview.arrangements;
                self.variants = preview.variants;
                self.words = preview.words;
                host.ui.set_visible(NAMES.sample_rows, preview.has_repeats);
                self.show_names(host);
            }
            // Its lines may no longer be the file's: no marks.
            None if self.shown_stamp.is_some() => {
                problem.push_str(" Showing last good page.");
                self.mark_boxes(host);
            }
            None => {}
        }
        self.are_marks_due = false;
        host.ui.set_visible(NAMES.problem, !problem.is_empty());
        host.ui.set_text(NAMES.problem.node(), &problem);
        let card: Option<String> = preview.code.as_deref().and_then(error_card);
        host.ui.set_visible(NAMES.error_card, card.is_some());
        // With no page to show under it, the explanation takes the room.
        host.ui.set_visible(NAMES.pane, self.shown_stamp.is_some() || card.is_none());
        host.ui.set_markdown(NAMES.error_card, card.as_deref().unwrap_or(""));
    }
}

impl Page<AppState> for PreviewPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Starts as the preview picked last tried its page, and compiles the
    /// file, so the pane's first frame has its page in it.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_checked(NAMES.entrances, host.app.settings.plays_preview_entrances);
        let look: PreviewLook = host.app.settings.preview.clone();
        self.size = Size::from(look.size);
        self.orientation = Orientation::from(look.orientation);
        self.class_tried = look.screen_class.as_deref().and_then(ClassTried::of_word);
        self.sample_rows = count_of(rows_of(look.sample_rows));
        self.has_longer_texts = look.has_longer_texts;
        self.variant = look.variant;
        self.reveals_line = look.reveals_line;
        host.ui.set_checked(NAMES.reveal, self.reveals_line);
        host.ui.runtime.pick(NAMES.size, self.size);
        host.ui.runtime.pick(NAMES.laid_out_as, self.class_tried.map_or(LaidOutAs::ItsSize, |tried| tried.row));
        host.ui.runtime.pick(NAMES.sample_rows, rows_of(self.sample_rows));
        host.ui.set_checked(NAMES.longer_texts, self.has_longer_texts);
        self.show_screen(host);
        let wait: Duration = host.app.wait_for_file(WAIT_FOR_PAGE);
        if self.is_with_others {
            self.waits_until = Some(Instant::now() + wait);
        }
        self.follow_file(host, if self.is_with_others { Duration::ZERO } else { wait });
    }

    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        let is_typed: bool = self.follow_typing(&host.app.typed_gogo, host.device.mouse_at());
        let wait: Duration = match self.waits_until.take() {
            Some(until) => until.saturating_duration_since(Instant::now()),
            None if is_typed => WAIT_FOR_LETTER,
            None => Duration::ZERO,
        };
        if let Some(level) = self.zoom.due(host.app) {
            host.ui.runtime.set_prop(NAMES.page, prop::ZOOM, level);
            self.size_page(host);
        }
        self.follow_file(host, wait);
        self.follow_held(host, dt_sec);
        self.follow_ctrl(host, dt_sec);
        self.follow_scroll(host);
        // What was typed is in no file of this page.
        if self.are_marks_due && !self.is_behind(host.app) {
            self.are_marks_due = false;
            self.mark_boxes(host);
        }
    }

    /// The typing is asked for too: a file's page may have changed its text in
    /// this frame after this one looked.
    fn needs_frames(&self, app: &AppState) -> bool {
        self.is_behind(app) || self.ctrl_held.is_some() || self.is_page_scrolled || self.is_hovered_stale
    }

    /// The page shown beside the file was laid out, or this pane was: the
    /// readout of the box picked tells that layout, and so do the boxes that
    /// take the mouse.
    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        self.size_page(host);
        self.show_why(host);
        self.find_input_boxes(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::SizePicked(size) => {
                self.size = size;
                self.orientation = self.class_tried.map_or_else(|| own_orientation(size), ClassTried::orientation);
                self.show_screen(host);
                let orientation: PreviewOrientation = PreviewOrientation::from(self.orientation);
                Self::keep_look(host, |look| (look.size, look.orientation) = (PreviewSize::from(size), orientation));
            }
            Handler::OrientationPicked(orientation) => {
                self.orientation = orientation;
                self.show_screen(host);
                Self::keep_look(host, |look| look.orientation = PreviewOrientation::from(orientation));
            }
            // A class is of a screen upright or on its side: the screen turns
            // with it. "Layout: off" leaves the screen as it is held.
            Handler::LayoutPicked(row) => {
                self.class_tried = ClassTried::of_row(row);
                self.orientation = self.class_tried.map_or(self.orientation, ClassTried::orientation);
                self.show_screen(host);
                let (orientation, class): (PreviewOrientation, Option<String>) = (PreviewOrientation::from(self.orientation), self.class_tried.map(|tried| tried.class.word().to_string()));
                Self::keep_look(host, |look| (look.orientation, look.screen_class) = (orientation, class));
            }
            Handler::PickToggled(is_on) => self.set_picking(host, if is_on { Picking::ByButton } else { Picking::Off }),
            Handler::RevealToggled(is_on) => {
                self.reveals_line = is_on;
                self.mark_boxes(host);
                Self::keep_look(host, |look| look.reveals_line = is_on);
            }
            Handler::InputToggled(is_on) => {
                self.shows_input = is_on;
                host.ui.hear_layouts_of(NAMES.page, is_on);
                self.find_input_boxes(host);
            }
            // The box picked, held in the state picked.
            Handler::StateForced(shown) => {
                let Some(picked) = self.picked else { return };
                host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.runtime.force_states(picked, states_of(shown)));
            }
            // An error: the settings file cannot be written; the switch
            // holds for this run.
            Handler::EntrancesToggled(plays) => {
                let _ = host.app.set_preview_entrances(plays);
                // Turned on: the page is made again from its file, and
                // its entrances play, as at a save.
                if plays && self.shown_stamp.is_some() {
                    self.shown_stamp = None;
                    self.due = Some(Due::Changed);
                }
            }
            Handler::PickHovered => {
                let hovered: Option<NodeId> = match event.kind {
                    EventKind::Hover(HoverPhase::Over, sample) => self.first_pick(host, picker_origin(host) + sample.at).map(|(node, _)| node),
                    _ => None,
                };
                if hovered != self.hovered {
                    self.hovered = hovered;
                    self.mark_boxes(host);
                }
            }
            // The page moves to the arrangement, as `go()` moves it.
            Handler::ArrangementPicked(row) => {
                self.arrangement = row.checked_sub(1).and_then(|at| self.arrangements.get(at)).cloned();
                let id: ArrangementId = row.checked_sub(1).filter(|at| *at < self.arrangements.len()).map_or(BASE, ArrangementId::from_index);
                host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.runtime.go_id(id));
                self.show_names(host);
            }
            Handler::VariantPicked(row) => {
                self.variant = row.checked_sub(1).and_then(|at| self.variants.get(at)).cloned();
                let variant: String = self.variant.clone().unwrap_or_default();
                host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| host.ui.runtime.set_theme_variant(&host.ui.page, &variant));
                self.show_names(host);
                let variant: Option<String> = self.variant.clone();
                Self::keep_look(host, |look| look.variant = variant);
            }
            // The page is made again from its file, in the other language,
            // keeping what was done in it: its boxes are the same.
            Handler::LongerTextsToggled(is_on) => {
                self.has_longer_texts = is_on;
                self.due = Some(Due::Changed);
                Self::keep_look(host, |look| look.has_longer_texts = is_on);
            }
            // An error: no made-up item fits a row; that repeat shows none.
            Handler::SampleRowsPicked(rows) => {
                self.sample_rows = count_of(rows);
                let n: usize = self.sample_rows;
                host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| {
                    let ui = &mut *host.ui;
                    let _ = ui.runtime.show_sample_rows(&mut ui.page, n);
                });
                Self::keep_look(host, |look| look.sample_rows = n);
            }
            // The readout's bar let go: its height, for every file and the
            // next runs. An error: the settings file cannot be written;
            // the height holds for this run.
            Handler::WhySized(height) => {
                let height: u32 = height.round().max(0.0) as u32;
                self.why_height = Some(height);
                let _ = host.app.set_why_panel_height(height);
            }
            // A link of the readout: its line, here or in another file.
            Handler::WhyLinkPressed(link) => {
                let Some(at) = host.ui.link_url(NAMES.why, link).and_then(place_of_link) else { return };
                self.pick = Some(at);
                host.emit(Signal::Picked);
            }
            // The page under the cover scrolls: another box is under the mouse,
            // so a click at the same place is a first one.
            Handler::PickTurned => {
                let EventKind::Wheel { at, notches, mods } = event.kind else { return };
                let at: PointEpx = picker_origin(host) + at;
                host.with_child_page(NAMES.page, |_: &mut FileOnlyPage, host| self.is_page_scrolled |= host.ui.scroll_by_wheel(at, notches, mods));
                // Nothing in it does: a page larger than the pane moves.
                self.is_page_scrolled = self.is_page_scrolled || host.ui.scroll_by_wheel(at, notches, mods);
                if self.is_page_scrolled {
                    self.last_click = None;
                }
            }
            // Ctrl turned Pick on as it went down, before the wheel turned: its
            // marks go.
            Handler::PageZoomed => {
                host.app.take_zoom(ZoomPart::UiPreview, event.kind);
                self.is_ctrl_for_zoom = true;
                self.follow_ctrl(host, 0.0);
            }
            // A click: the box it is on is picked, and a click again at the
            // same place picks the box under it. Pick stays on until it is
            // turned off, for one box after another.
            Handler::PickPressed => {
                let EventKind::Pointer(Phase::Up, sample) = event.kind else { return };
                let Some((node, line)) = self.box_to_pick(host, picker_origin(host) + sample.at) else { return };
                self.pick = Some(line.clone());
                self.pick_box(host, Some(node));
                self.picked_line = Some(line);
                host.emit(Signal::Picked);
            }
        }
    }
}

/// A line break inside a Markdown paragraph: two spaces at a line's end.
const HARD_BREAK: &str = "  \n";

/// `value` as the readout writes it: whole, or with one figure after the
/// point.
fn num(value: Epx) -> String {
    let tenths: f32 = (value.0 * 10.0).round() / 10.0;
    if tenths.fract() == 0.0 { format!("{}", tenths as i64) } else { format!("{tenths}") }
}

/// The link of the readout to `at`: `line:12`, or `line:3:ui/look.gogo`
/// for a line of another file (`place_of_link` reads it back).
fn link_to(at: &BoxLine) -> String {
    match &at.file {
        None => format!("line:{}", at.line),
        Some(file) => format!("line:{}:{file}", at.line),
    }
}

/// The place a link of the readout leads to (`link_to`); `None` for an
/// address that is no such link.
fn place_of_link(address: &str) -> Option<BoxLine> {
    let rest: &str = address.strip_prefix("line:")?;
    let (line, file): (&str, Option<&str>) = match rest.split_once(':') {
        Some((line, file)) => (line, Some(file)),
        None => (rest, None),
    };
    Some(BoxLine { file: file.map(str::to_string), line: line.parse().ok()? })
}

/// ` · [menu.gogo:12](line:12)`, or ` · [look.gogo:3](…)` for a line of
/// another file: the link the readout puts after what a line wrote, named
/// by its file's name and its line. `page_path` is the previewed file's
/// path, for a line of its own. Empty with no place.
fn link_text(at: Option<BoxLine>, page_path: &str) -> String {
    let Some(at) = at else { return String::new() };
    let file: &str = at.file.as_deref().unwrap_or(page_path);
    format!(" · [{}:{}]({})", file.rsplit('/').next().unwrap_or(file), at.line, link_to(&at))
}

/// The readout of `node`, the box picked, as Markdown: why it is as wide
/// and as tall as `story` says, the room its parent gives it, and where
/// each of its words is written, with a link to each line. `line_of`
/// gives the line that wrote a box. The size's lines are one paragraph,
/// a line each (`HARD_BREAK`), so no empty room stands between them.
///
/// Needed so a size can be understood without reading the layout's
/// rules, and the line to change is one click away.
fn why_text(node: NodeId, story: &SizeStory, page: &gogo::Page, runtime: &Runtime, words: &Words, line_of: &dyn Fn(NodeId) -> Option<BoxLine>) -> String {
    let link = |at: Option<BoxLine>| link_text(at, &words.path);
    let box_node = &page.nodes[node.index()];
    let kind: &str = if box_node.widget != NO_STR { page.str(box_node.widget) } else { box_node.kind.word() };
    let name: &str = if box_node.name != NO_STR { page.str(box_node.name) } else { "" };
    let mut out: String = format!("**{kind} {name}**{}", link(line_of(node)));
    // The line of the last word of `keys` written for the box.
    let word_at = |keys: &[PropKey]| words.lines.of(node).filter(|word| keys.contains(&word.key)).last().and_then(|word| words.place(word.file, word.line));
    let parent: String = match &story.parent {
        Some(parent) => format!("its {}", page.nodes[parent.node.index()].kind.word()),
        None => "the page".to_string(),
    };
    let sides = [(&story.width, "Width", "wide", "narrower", "wider", [PropKey::Width, PropKey::Size], PropKey::MinWidth, PropKey::MaxWidth, "width", "halign", "height"), (&story.height, "Height", "tall", "shorter", "taller", [PropKey::Height, PropKey::Size], PropKey::MinHeight, PropKey::MaxHeight, "height", "valign", "width")];
    for (side, title, big, smaller, bigger, size_keys, min_key, max_key, word, align, other) in sides {
        let size_link: String = link(word_at(&size_keys));
        let holds: String = num(side.holds);
        let why: String = match side.why {
            SizeWhy::Written => format!("the number written for it{size_link}"),
            SizeWhy::Floor => format!("raised to its `min_{word}=`{}; what it holds is {holds}", link(word_at(&[min_key, PropKey::MinSize]))),
            SizeWhy::Cap => format!("cut to its `max_{word}=`{}; what it holds is {holds}", link(word_at(&[max_key]))),
            SizeWhy::Hugs => format!("as {big} as what it holds{size_link}"),
            SizeWhy::FillsRoom { room, is_stretched: true } => format!("all the {} {parent} gives it: no `{word}=` and no `{align}=`", num(room)),
            SizeWhy::FillsRoom { room, is_stretched: false } => format!("`{word}=fill`{size_link}: all the {} {parent} gives it", num(room)),
            SizeWhy::FillsLine { left, sharers } => {
                let shared: String = match sharers {
                    0 => String::new(),
                    1 => ", shared by weight with 1 other box that fills".to_string(),
                    n => format!(", shared by weight with {n} other boxes that fill"),
                };
                format!("`{word}=fill`{size_link}: what {parent} has left after the other boxes and the spacing ({}){shared}", num(left))
            }
            SizeWhy::GivesWay { words: wide } => format!("{smaller} than its words ({}): {parent} is short, and a cut label (`clip_text=`{}) gives way first", num(wide), link(word_at(&[PropKey::ClipText]))),
            SizeWhy::Content { room } => format!("{bigger} than the {} {parent} gives it: a box that fills is never {smaller} than what it holds", num(room)),
            SizeWhy::Aspect => format!("worked out from its {other} by `aspect=`{}", link(word_at(&[PropKey::Aspect]))),
            SizeWhy::ByParent => format!("{parent} gives it this place"),
        };
        out.push_str(&format!("{HARD_BREAK}**{title} {}** — {why}.", num(side.size)));
    }
    match &story.parent {
        Some(parent) => {
            let in_line: String = match parent.line {
                Some(line) => format!("; {} boxes {}, {} apart; this one is box {} of {}", line.count, if line.is_across { "side by side" } else { "one under another" }, num(line.spacing), line.place + 1, line.count),
                None => String::new(),
            };
            out.push_str(&format!("{HARD_BREAK}**Its {}**{} — {} × {} inside its padding{in_line}.", page.nodes[parent.node.index()].kind.word(), link(line_of(parent.node)), num(parent.room.w), num(parent.room.h)));
        }
        None => out.push_str(&format!("{HARD_BREAK}It is the page's root: it has the whole page.")),
    }
    out.push_str("\n\n");
    // Each key once, where it was written last: the word that counts.
    let mut written: Vec<(PropKey, Option<BoxLine>)> = Vec::new();
    for word in words.lines.of(node) {
        let at: Option<BoxLine> = words.place(word.file, word.line);
        match written.iter_mut().find(|(key, _)| *key == word.key) {
            Some(kept) => kept.1 = at,
            None => written.push((word.key, at)),
        }
    }
    let whens: &[When] = &page.whens[box_node.whens.0 as usize..(box_node.whens.0 + box_node.whens.1) as usize];
    let whens: Vec<(&When, Option<BoxLine>)> = whens.iter().filter_map(|when| words.lines.when_file(when).map(|file| (when, words.place(file, when.line)))).collect();
    if !written.is_empty() || !whens.is_empty() {
        out.push_str("**Written for it**\n\n");
    }
    for (key, at) in &written {
        out.push_str(&format!("- `{}=`{}\n", key.word(), link(at.clone())));
    }
    for (when, at) in whens {
        let mut keys: Vec<&str> = page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize].iter().map(|prop| prop.key.word()).collect();
        keys.dedup();
        let shown: String = keys.iter().map(|key| format!("`{key}=`")).collect::<Vec<String>>().join(", ");
        let of: NodeId = if when.of == NO_NODE { node } else { when.of };
        let now: &str = if runtime.state_active(page, of, when.state) { "now" } else { "not now" };
        out.push_str(&format!("- `when {}`{}: {shown}, {now}\n", when.state.word(page), link(at)));
    }
    out
}

/// Where the cover over the page that takes the mouse while Pick is on
/// sits in the window: its events' places are from its top left.
fn picker_origin(host: &Host<AppState>) -> PointEpx {
    host.ui.layout().map_or(PointEpx::ZERO, |layout| layout.rect(NAMES.picker).origin())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_is_declared_on_a_line_of_its_own() {
        let text: &str = "uses \"look.gogo\"\nwidget Pill $label=\"\" {\n}\n  widget Chip{\n}\n// widget Gone {\n";
        assert!(declares(text, "Pill") && declares(text, "Chip"));
        assert!(!declares(text, "Gone") && !declares(text, "Pil") && !declares(text, "look"));
    }

    /// An error of the page of a file's widgets names the widget that
    /// cannot show, at a line of the file: the error's own line, or the
    /// widget's `widget` line for a line of the page made to show them.
    /// An error in another file names that file, by the project's path.
    ///
    /// Red when an error names a line of the page nobody wrote, names the
    /// widget whose part of that page holds the line number, or names a
    /// file by the name its `uses` line gives it.
    #[test]
    fn an_error_names_the_widget_that_cannot_show() {
        let text: &str = "widget Fine {\n    Panel p width=10, height=10\n}\nwidget Odd {\n    Run part\n}\n";
        let widget = |name: &str| WidgetInfo { name: name.to_string(), code: None, signals: Vec::new(), root: Some(Kind::Panel), host: None };
        let (fine, odd): (WidgetInfo, WidgetInfo) = (widget("Fine"), widget("Odd"));
        let (_, parts): (String, Vec<(RangeInclusive<u32>, String)>) = widgets_page("odd.gogo", &[&fine, &odd]);
        let asked: [(String, String); 1] = [("look.gogo".to_string(), "ui/look.gogo".to_string())];
        let problem = |file: &str, line: u32| widget_problem(&Diagnostic { file: file.to_string(), ..Diagnostic::error("G2028", line, "why") }, &parts, "ui/odd.gogo", "odd.gogo", text, &asked);
        assert_eq!(problem("odd.gogo", 5), "ui/odd.gogo:5: error G2028: can't preview widget `Odd`: why", "a line of the file");
        assert_eq!(problem("odd.gogo", 2), "ui/odd.gogo:2: error G2028: can't preview widget `Fine`: why");
        assert_eq!(problem("", *parts[1].0.start() + 2), "ui/odd.gogo:4: error G2028: can't preview widget `Odd`: why", "a line of the page made here");
        assert_eq!(problem("look.gogo", 3), "ui/look.gogo:3: error G2028: why", "a line of another file");
        assert_eq!((widget_at(text, 3), widget_at(text, 4), widget_at("// top\n", 1)), (Some("Fine"), Some("Odd"), None));
        assert_eq!((declared_line(text, "Odd"), declared_line(text, "Gone")), (Some(4), None));
    }

    /// The entry of gogo's error catalog for a code is its own title, bold,
    /// and what follows it, up to the next entry; a code with no entry has
    /// none.
    ///
    /// Red when an entry runs into the next, loses its title, or a code
    /// with no entry shows another's.
    #[test]
    fn an_errors_card_is_its_codes_entry() {
        let card: String = error_card("G2001").expect("G2001 has an entry");
        assert!(card.starts_with("**Explanation of Error G2001**\n\nUnknown property\n"), "{card}");
        assert!(!card.contains("\n## ") && !card.contains("G2002 —"), "its entry alone: {card}");
        assert!(card.contains("```gogo"), "its examples tagged `gogo`, shown in gogo's colors: {card}");
        assert_eq!(error_card("G9999"), None);
        assert_eq!(error_card("G200"), None, "a code is whole");
    }

    /// A compile that crashes brings its message as an internal error; one
    /// that does not, its preview.
    ///
    /// Red when a crash ends the compile with no answer, or loses its
    /// message.
    #[test]
    fn a_crash_of_a_compile_says_so() {
        let crashed: Preview = compile_or_crash(|| panic!("index out of bounds: the len is 3 but the index is 7"));
        assert_eq!(crashed.problem.as_deref(), Some("Internal gogo error. Please contact the developers: index out of bounds: the len is 3 but the index is 7"));
        let words: String = "no line".to_string();
        let crashed: Preview = compile_or_crash(|| panic!("{words} 12"));
        assert_eq!(crashed.problem.as_deref(), Some("Internal gogo error. Please contact the developers: no line 12"), "a message made at the crash");
        let fine: Preview = compile_or_crash(|| Preview::without_page("Line 2: x".to_string(), Vec::new(), 7));
        assert_eq!((fine.problem.as_deref(), fine.stamp), (Some("Line 2: x"), 7));
    }

    #[test]
    fn each_widget_shown_has_its_line() {
        let widget = |name: &str, root: Option<Kind>, host: Option<Kind>| WidgetInfo { name: name.to_string(), code: None, signals: Vec::new(), root, host };
        let widgets: [WidgetInfo; 7] = [
            widget("Chip", Some(Kind::Panel), None),
            widget("FileRow", Some(Kind::ListItem), None),
            widget("Pill", None, None),
            widget("Dot", Some(Kind::Panel), Some(Kind::Radio)),
            widget("Tick", Some(Kind::Panel), Some(Kind::Check)),
            widget("Face", Some(Kind::Panel), Some(Kind::Button)),
            widget("SizeRadio", Some(Kind::Radio), None),
        ];
        let (text, lines): (String, Vec<(RangeInclusive<u32>, String)>) = widgets_page("parts.gogo", &widgets.iter().collect::<Vec<&WidgetInfo>>());
        assert!(text.starts_with("uses \"parts.gogo\"\n"), "{text}");
        let all: Vec<&str> = text.lines().collect();
        for (at, (range, name)) in lines.iter().enumerate() {
            let part: &[&str] = &all[*range.start() as usize - 1..*range.end() as usize];
            assert!(part[0].trim().starts_with(&format!("Column shown{at} ")), "{text}");
            assert!(part.iter().any(|line| line.trim() == format!("{name} widget{at}")), "{text}");
            assert_eq!(part.iter().filter(|line| line.contains('{')).count(), part.iter().filter(|line| line.contains('}')).count(), "a whole part: {part:?}");
        }
        assert!(lines.windows(2).all(|two| two[0].0.end() + 1 == *two[1].0.start()), "one part after another: {lines:?}");
    }

    /// A link of the readout leads back to the line it was made for, in
    /// the file itself or in another file of the project.
    ///
    /// Red when a link loses its line or its file, or an address that is
    /// no such link leads somewhere.
    #[test]
    fn a_link_of_the_readout_leads_to_its_line() {
        for at in [BoxLine { file: None, line: 12 }, BoxLine { file: Some("ui/look.gogo".to_string()), line: 3 }] {
            assert_eq!(place_of_link(&link_to(&at)), Some(at.clone()));
        }
        assert_eq!(place_of_link("https://example.com"), None);
        assert_eq!(place_of_link("line:x"), None);
        assert_eq!(link_text(Some(BoxLine { file: Some("ui/look.gogo".to_string()), line: 3 }), "ui/menu.gogo"), " · [look.gogo:3](line:3:ui/look.gogo)");
        assert_eq!(link_text(Some(BoxLine { file: None, line: 12 }), "ui/menu.gogo"), " · [menu.gogo:12](line:12)", "a line of the file itself, by its name");
        assert_eq!((num(Epx(236.0)), num(Epx(12.25)), num(Epx(0.04))), ("236".to_string(), "12.3".to_string(), "0".to_string()));
    }

    #[test]
    fn a_gogo_file_is_told_by_its_ending() {
        assert!(is_gogo("ui/menu.gogo") && is_gogo("MENU.GOGO"));
        assert!(!is_gogo("gogo") && !is_gogo("notes.md") && !is_gogo("ui.gogo/readme"));
    }
}
