//! A rich text: one string and the runs of formats it is drawn in, for a
//! Label whose words are not all in one font, size or color
//! (docs/todo-richtext.md, RT2).
//!
//! Needed as one string and a list of runs, not a tree of parts: two
//! arrays with no pointers, which a text engine lays out as they are
//! (`parley` takes a table of styles and runs over a text), and which
//! code fills again without allocating.
//!
//! A rich text carries its own table of formats, so it stands alone: code
//! and a test make one with no page and no style. `RichText` owns its
//! parts; `RichStr` borrows them, as `&str` beside `String`.

use std::ops::Range;
use std::sync::Arc;

use crate::font_style::{FontKey, StyledFiles};
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, ImageKey, NO_IMAGE, NO_NODE, NodeId, NodeName, RichId, StrId};
use crate::runtime::TextStyleName;
use crate::units::{Epx, SizeEpx};

/// How the letters of a run of a rich text are drawn.
///
/// `None` and `false` are the label's own: a format with no font draws in
/// the label's font, and bold adds to a label's font that is bold
/// already. So `TextFormat::PLAIN` is the label's format itself.
///
/// A font and a size change where letters sit: a text whose formats change
/// them is laid out again. The rest only paints: a color, an underline,
/// a line through, a background, bold and italic (the text engine's bold
/// and italic are drawn, not laid out), so a hover that recolors a link
/// lays out nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextFormat {
    /// A face a text engine handed out (`FontKey`); its style ending
    /// (`#bold`) counts as `is_bold` and `is_italic` do.
    pub font: Option<FontKey>,
    pub font_size: Option<Epx>,
    pub is_bold: bool,
    pub is_italic: bool,
    /// The words may turn bold while they stay in place: a `when` of a
    /// sentence's `Run` writes `bold=` (`Run docs { when hovered
    /// bold=true }`). A text engine then keeps each of these words the
    /// room it takes in bold, bold or not: a regular word is followed
    /// by what its bold letters would fill, and the words after it stay
    /// where they are when it turns bold.
    ///
    /// Needed because a font file's own bold is wider: a link that
    /// turned bold under the mouse would push the rest of its line.
    pub can_turn_bold: bool,
    /// As `can_turn_bold`, for `italic=`: each word keeps the room of
    /// its upright letters, the wider in most font files.
    pub can_turn_italic: bool,
    /// The font whose room the words keep that may turn bold or italic, with
    /// its style (`FontKey::styled`): in a `font_family`, the file of the
    /// boldest look a `when` gives them. `None`: their own font's bold.
    pub room_font: Option<FontKey>,
    pub color: Option<Color_Straight_Srgb_4xU8_RGBA>,
    pub is_underlined: bool,
    /// A line through the letters, in their color: Markdown's
    /// `~~words~~`.
    pub is_struck_through: bool,
    /// Filled behind the run's letters, from its font's top to its
    /// bottom, on every line the run is on.
    pub background: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// Kept apart from the words around it in its reading direction, as
    /// Unicode's isolate and HTML's `<bdi>` keep it: a Latin file name in
    /// an Arabic sentence stays whole. A sentence's `{$value}` is.
    ///
    /// Needed in the format so the letters hold no mark: the text engine
    /// isolates the run where it lays the text out, and `text_of`, a copy
    /// and a screen reader read the letters alone. A run in an isolated
    /// format never grows into the run before it.
    pub is_isolated: bool,
    /// What a press on these letters presses: a sentence's `Run`
    /// (`[words](name)` whose `Run` has `on:activate=` or `url=`), or a
    /// link code wrote (`RichText::push_link`).
    ///
    /// Needed in the format so two links of the same color are two places:
    /// each has a format of its own. It neither lays out nor paints.
    pub tap: Option<Tap>,
    /// The style of the page's file this format follows (`of_style`): its
    /// words are the style's, read when the rich text is written on a
    /// Label and again when the theme changes.
    ///
    /// Needed so code's text follows the theme as a sentence's `Run`
    /// does: a theme that turns dark recolors the links code wrote.
    pub style: Option<StrId>,
}

impl TextFormat {
    /// The label's own format: nothing of its own.
    pub const PLAIN: TextFormat = TextFormat { font: None, font_size: None, is_bold: false, is_italic: false, can_turn_bold: false, can_turn_italic: false, room_font: None, color: None, is_underlined: false, is_struck_through: false, background: None, is_isolated: false, tap: None, style: None };

    /// The format the style `style` of a page's file gives text, in the
    /// theme shown at each frame: `TextFormat::of_style(TextStyle::Link)`.
    ///
    /// Needed so code's text follows the theme: the page reads the style's
    /// words when the rich text is written (`Runtime::set_rich`) and again
    /// when the theme variant changes. Every word comes from the style; a
    /// link that is also bold is a style of the file that starts from it.
    pub fn of_style(style: impl TextStyleName) -> TextFormat {
        TextFormat { style: Some(style.id()), ..TextFormat::PLAIN }
    }

    /// Whether the format moves letters: a font or a size of its own.
    pub fn is_laid_out(&self) -> bool {
        self.font.is_some() || self.font_size.is_some()
    }

    /// The look, (bold, italic), whose room these words keep when
    /// `shown` is the look they show in: `None` when they show in it,
    /// and for words no `when` turns (`can_turn_bold`,
    /// `can_turn_italic`). The rule a box's wrapped text takes its lines
    /// by (`Page::lines_look`).
    ///
    /// For words whose bold is in their own font: of others, `room_font` says
    /// the look whole.
    pub fn room_look(&self, shown: (bool, bool)) -> Option<(bool, bool)> {
        let rooms: u8 = if self.can_turn_bold { crate::page::Node::BOLD_ROOM } else { 0 } | if self.can_turn_italic { crate::page::Node::ITALIC_ROOM } else { 0 };
        if rooms == 0 { None } else { crate::page::Page::lines_look(shown, rooms) }
    }

    /// The color the format paints its letters and its underline in, in a
    /// label of color `label`: its own, else the label's.
    ///
    /// Its own is faded by the label's alpha, so a label that fades out
    /// (a node's opacity, a page's slide) takes its formats along.
    pub fn color_in(&self, label: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
        self.color.map_or(label, |own| faded(own, label))
    }

    /// The format's background in a label of color `label`, faded as
    /// `color_in` fades; `None` when it has none.
    pub fn background_in(&self, label: Color_Straight_Srgb_4xU8_RGBA) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.background.map(|own| faded(own, label))
    }
}

/// `own` with its alpha times `label`'s.
fn faded(own: Color_Straight_Srgb_4xU8_RGBA, label: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
    let alpha: u32 = (u32::from(own.0[3]) * u32::from(label.0[3]) + 127) / 255;
    Color_Straight_Srgb_4xU8_RGBA([own.0[0], own.0[1], own.0[2], alpha as u8])
}

/// What a press on the letters of a format presses (`TextFormat::tap`).
///
/// One field for all of them, so a format cannot be a `Run`'s, a code
/// link's and a task's at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tap {
    /// A sentence's `Run` with `on:activate=` or `url=`: the press is the
    /// `Run`'s, with its states and its events.
    Run(NodeId),
    /// A link code wrote (`RichText::push_link`): a press on its words
    /// sends the Label's `on:run_activate=` handler its id, and opens its
    /// address when it has one (`RichText::set_link_url`).
    Link(LinkId),
    /// The words of a task (Markdown's `- [ ] words`), the task's place
    /// among the text's tasks from 0: a tap on them ticks the task as a
    /// tap on its Check does, when the Label or the Document hears
    /// `on:task_toggle=`. A link among them keeps its own press.
    ///
    /// Needed because a task's Check is as small as a letter: a reader
    /// taps the words, as on a checkbox with its words beside it.
    Task(u32),
}

/// The id code gives the words of a link it writes in a rich text
/// (`RichText::push_link`): a press on them hands it to the Label's
/// `on:run_activate=` handler (`EventKind::RunActivate`).
///
/// Needed because code's words are no node: the id says which link was
/// pressed, and code reads it as it likes (a row's number, a place in a
/// list of addresses). Two links with one id report the same id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(pub u32);

/// The address a link opens (`RichText::set_link_url`): its bytes in
/// the rich text's `urls`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkUrl {
    link: LinkId,
    start: u32,
    len: u32,
}

/// A format's place in its rich text's table of formats (`RichStr::formats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormatId(u16);

impl FormatId {
    /// The first format of a table. A text engine hands it out for the
    /// letters of a plain text.
    pub const FIRST: FormatId = FormatId(0);

    pub const fn new(index: u16) -> FormatId {
        FormatId(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// The next `len` bytes of a rich text, drawn in the format `format`.
///
/// 8 bytes, so a paragraph of a hundred runs is 800 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRun {
    pub len: u32,
    pub format: FormatId,
}

/// A box in a line: a node, a picture or a task's box laid into a rich
/// text's line as one letter that never breaks, U+FFFC in the text. A
/// sentence's `{name}` makes one for the Label's child `name`
/// (docs/todo-richtext.md, RT4); Markdown's `![words](address)` one for a
/// picture (RT7), its `- [ ]` one for a task (RT22).
///
/// Needed in the rich text so the text engine lays the box out with the
/// words around it, and a translation moves it with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    /// The byte its U+FFFC sits at in the text.
    pub at: u32,
    /// The node drawn in the box: a child of the Label. `NO_NODE` for a
    /// picture's box.
    pub node: NodeId,
    /// Its room in the line, its margins in it. A node's box in a page's
    /// rich text keeps zero here: the layout fills a copy in before it
    /// measures (`RichStr::with_boxes`). A picture's box keeps the
    /// picture's own size, which the text engine makes smaller to fit the
    /// line's width (`picture_box_size`).
    pub size: SizeEpx,
    /// Its middle at the middle of the small letters (`valign=center`);
    /// else its bottom on the line's baseline. A task's box: its middle
    /// at the middle of the capital letters, so it stands on its line
    /// as a capital does.
    pub is_centered: bool,
    /// The picture drawn in the box (`push_picture`); `NO_IMAGE` for a
    /// node's box.
    pub image: ImageKey,
    /// The picture's rounded corners (a text theme's `picture
    /// corner_radius=`), or a task's box's.
    pub corner: Epx,
    /// The task whose box this is (`push_task`); `None` for a node's box
    /// and a picture's.
    pub task: Option<TaskMark>,
}

impl LineBox {
    /// Whether the box holds a picture, not a node.
    pub fn is_picture(&self) -> bool {
        self.image != NO_IMAGE
    }

    /// Whether the box holds a node of the page, which the layout places
    /// in it: not a picture, not a task's box.
    pub fn is_node(&self) -> bool {
        self.node != NO_NODE
    }
}

/// A tap on a task's Check in a Label's or a Document's Markdown
/// (`on:task_toggle=`): which task, its new side, and where its mark is in
/// the Markdown code wrote.
///
/// Needed so code ticks the task in its own text: gogo shows Markdown
/// and edits none of it (docs/todo-richtext.md RT25).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskToggle {
    /// The task's place among the text's tasks, from 0.
    pub index: u32,
    /// Whether the task is done now: the Check's new side.
    pub is_done: bool,
    /// The byte of the task's `[` in the Markdown code wrote
    /// (`Runtime::set_markdown`, `Runtime::append_markdown`).
    pub at: u32,
}

impl TaskToggle {
    /// Writes the task's new side into `markdown`, the text code wrote:
    /// `[ ]` becomes `[x]`, or back.
    ///
    /// Returns whether it wrote: false when `markdown` holds no task's
    /// mark at `at`, a text other than the one the tap was on.
    pub fn write_into(&self, markdown: &mut String) -> bool {
        let at: usize = self.at as usize;
        if !matches!(markdown.get(at..at + 3), Some("[ ]" | "[x]" | "[X]")) {
            return false;
        }
        markdown.replace_range(at + 1..at + 2, if self.is_done { "x" } else { " " });
        true
    }
}

/// A task's box in a line (Markdown's `- [ ]` and `- [x]`): a square in
/// its words' color, a check mark in it once done. The renderer draws it,
/// so it needs no letter of any font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskMark {
    /// A task to do: the square alone.
    ToDo,
    /// A task done: the square with a check mark.
    Done,
}

impl TaskMark {
    /// The letter a copy gives for the box: "☐" or "☑".
    pub fn letter(self) -> &'static str {
        match self {
            TaskMark::ToDo => "☐",
            TaskMark::Done => "☑",
        }
    }

    /// A task's box's line, as a share of its side.
    ///
    /// Needed by every renderer, so the box looks the same on the first
    /// frame (drawn on the CPU) and every frame after.
    pub const LINE_SHARE: f32 = 0.1;
}

/// The size a picture's box takes in a line at most `max_width` wide: its
/// own size, made smaller to the width with its shape kept, never bigger.
/// A node's box keeps its size.
///
/// Needed as one rule for every text engine and every draw of the same
/// text: a measure and a renderer that sized a picture apart would break
/// its lines in two places.
pub fn picture_box_size(line_box: &LineBox, max_width: Option<Epx>) -> SizeEpx {
    let size: SizeEpx = line_box.size;
    match max_width {
        Some(width) if line_box.is_picture() && size.w > width && size.w > Epx::ZERO => {
            let width: Epx = width.max(Epx::ZERO);
            SizeEpx { w: width, h: size.h * (width / size.w) }
        }
        _ => size,
    }
}

/// The letter a box stands for in a rich text's letters.
pub const LINE_BOX_LETTER: &str = "\u{FFFC}";

/// No rich text: a node that owns none (`Runtime::set_rich`).
pub(crate) const NO_RICH: RichId = RichId::new(u32::MAX);

/// Whether `kept`, a rich text as a page holds it, is `written` as code
/// wrote it: a format that names a style is the same when it names the
/// same style, whatever words the style gave it.
///
/// Needed so writing the same rich text again changes nothing: the page's
/// copy holds the style's words, code's has none.
pub(crate) fn is_written_as(kept: RichStr<'_>, written: RichStr<'_>) -> bool {
    kept.text == written.text
        && kept.runs == written.runs
        && kept.boxes == written.boxes
        && kept.links == written.links
        && kept.urls == written.urls
        && kept.formats.len() == written.formats.len()
        && kept.formats.iter().zip(written.formats).all(|(kept, written)| match written.style {
            Some(style) => kept.style == Some(style) && kept.tap == written.tap,
            None => kept == written,
        })
}

/// A rich text borrowed: its text, its runs and its formats, checked to fit
/// together (`RichStr::new`).
///
/// Needed beside `RichText` so code hands over a rich text it keeps in
/// its own buffers, and a test or a build hands over static data, with no
/// copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichStr<'a> {
    text: &'a str,
    runs: &'a [TextRun],
    formats: &'a [TextFormat],
    boxes: &'a [LineBox],
    links: &'a [LinkUrl],
    urls: &'a str,
    zoom: f32,
    /// The files of its font family for bold and italic words; `None` for a
    /// text whose font is one file.
    styled_files: Option<&'a StyledFiles>,
    /// Those files in the look whose line ends the text takes; `None` when
    /// they are the same (`in_lines_look`).
    lines_files: Option<&'a StyledFiles>,
}

impl<'a> RichStr<'a> {
    /// `text` drawn in `runs`, each run's format a place in `formats`.
    ///
    /// Needed checked, because a text engine cuts the text where a run
    /// ends: a cut inside a letter would stop the program there, far from
    /// the mistake.
    ///
    /// Returns `None` when the runs do not cover the text exactly, a run
    /// ends inside a letter, a run is empty, or a run's format is not in
    /// `formats`.
    pub fn new(text: &'a str, runs: &'a [TextRun], formats: &'a [TextFormat]) -> Option<RichStr<'a>> {
        let mut end: usize = 0;
        for run in runs {
            if run.len == 0 || run.format.index() >= formats.len() {
                return None;
            }
            end += run.len as usize;
            if !text.is_char_boundary(end) {
                return None;
            }
        }
        (end == text.len()).then_some(RichStr { text, runs, formats, boxes: &[], links: &[], urls: "", zoom: 1.0, styled_files: None, lines_files: None })
    }

    /// This rich text in a box at `zoom` (`zoom=`): the sizes its formats and
    /// its boxes have of their own show that much larger.
    ///
    /// Needed so a zoom writes no text again: its formats keep the sizes the
    /// file and code gave them.
    pub fn zoomed(self, zoom: f32) -> RichStr<'a> {
        RichStr { zoom, ..self }
    }

    /// What a text engine multiplies the sizes in `formats` and `boxes` by.
    pub fn zoom(self) -> f32 {
        self.zoom
    }

    /// This rich text with `boxes` in its lines: the same boxes, sizes
    /// filled in.
    ///
    /// Needed by a layout, which knows a box's size only once it measured
    /// the box's node, and hands the text engine the text with it.
    ///
    /// WARNING: stops the program when a box does not sit on a U+FFFC of
    /// the text.
    pub fn with_boxes(self, boxes: &'a [LineBox]) -> RichStr<'a> {
        for line_box in boxes {
            assert!(self.text.get(line_box.at as usize..).is_some_and(|rest| rest.starts_with(LINE_BOX_LETTER)), "a box in a line sits on a U+FFFC of its text");
        }
        RichStr { boxes, ..self }
    }

    /// A rich text this crate made, whose runs cover its text
    /// (`Blocks::block`): checked in a debug build alone.
    pub(crate) fn from_parts(text: &'a str, runs: &'a [TextRun], formats: &'a [TextFormat]) -> RichStr<'a> {
        debug_assert!(RichStr::new(text, runs, formats).is_some(), "runs that cover the text, each naming a format it has");
        RichStr { text, runs, formats, boxes: &[], links: &[], urls: "", zoom: 1.0, styled_files: None, lines_files: None }
    }

    /// The letters, with no format: what a screen reader reads and a copy
    /// takes as plain text.
    pub fn text(self) -> &'a str {
        self.text
    }

    pub fn runs(self) -> &'a [TextRun] {
        self.runs
    }

    pub fn formats(self) -> &'a [TextFormat] {
        self.formats
    }

    /// The boxes in its lines, in the order of their letters.
    pub fn boxes(self) -> &'a [LineBox] {
        self.boxes
    }

    /// The address the link `link` opens (`RichText::set_link_url`); `None`
    /// for a link with none.
    pub fn link_url(self, link: LinkId) -> Option<&'a str> {
        let url: &LinkUrl = self.links.iter().rev().find(|url| url.link == link)?;
        Some(&self.urls[url.start as usize..(url.start + url.len) as usize])
    }

    /// The format `id` names.
    ///
    /// WARNING: stops the program for an id of another rich text that is
    /// past this one's formats.
    pub fn format(self, id: FormatId) -> &'a TextFormat {
        &self.formats[id.index()]
    }

    /// The font the letters of `format` are in, and what a text engine still
    /// draws of its look: (the font, bold, italic). A bold or italic format
    /// that names no font is in its font family's file for that look, with
    /// nothing left to draw where the family has one.
    ///
    /// Needed as the one way from a format to a font: a text engine that reads
    /// `TextFormat::font` and `is_bold` itself draws a family's bold words in
    /// its regular file, thicker.
    ///
    /// Returns no font for letters in the text's own font.
    pub fn font_look(self, format: &'a TextFormat) -> (Option<&'a FontKey>, bool, bool) {
        let own: (Option<&FontKey>, bool, bool) = (format.font.as_ref(), format.is_bold, format.is_italic);
        match self.styled_files {
            Some(files) if format.font.is_none() => files.font_look(format.is_bold, format.is_italic).unwrap_or(own),
            _ => own,
        }
    }

    /// This text as its box shows it in the look whose line ends it takes: the
    /// boldest a `when` turns the box to. Its bold and italic words are in that
    /// look's files.
    ///
    /// Needed where a text engine or the layout measures that look while
    /// another shows: in a `font_family` the italic word of a bold Label is in
    /// another file than that of a regular one.
    pub fn in_lines_look(self) -> RichStr<'a> {
        RichStr { styled_files: self.lines_files.or(self.styled_files), ..self }
    }

    /// The format of the letter at byte `at`; the first format past the
    /// text's end.
    ///
    /// Needed for a box in a line: the text engine hands out its place
    /// alone, and a renderer draws a task's box in its letter's color.
    pub fn format_at(self, at: usize) -> FormatId {
        self.spans().find(|(bytes, _)| bytes.contains(&at)).map_or(FormatId::FIRST, |(_, format)| format)
    }

    /// Each run's bytes in the text, with its format, in order.
    pub fn spans(self) -> impl Iterator<Item = (Range<usize>, FormatId)> + 'a {
        let mut start: usize = 0;
        self.runs.iter().map(move |run| {
            let bytes: Range<usize> = start..start + run.len as usize;
            start = bytes.end;
            (bytes, run.format)
        })
    }

    /// Whether any format moves letters (`TextFormat::is_laid_out`).
    pub fn has_laid_out_formats(self) -> bool {
        self.formats.iter().any(TextFormat::is_laid_out)
    }
}

/// A rich text that owns its parts: code fills one a piece at a time.
///
/// ```
/// use gogo_ui::rich::{RichText, TextFormat};
/// let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
/// let mut text: RichText = RichText::new();
/// text.push("Saved to ");
/// text.push_with("notes.md", &bold);
/// assert_eq!(text.as_rich_str().text(), "Saved to notes.md");
/// assert_eq!(text.as_rich_str().runs().len(), 2);
/// ```
///
/// `clear` keeps what the parts allocated: a text filled again with as
/// many letters, runs and formats allocates nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    text: String,
    runs: Vec<TextRun>,
    formats: Vec<TextFormat>,
    boxes: Vec<LineBox>,
    links: Vec<LinkUrl>,
    urls: String,
    /// The files of bold and italic words in the font family of the box that
    /// shows this text (`set_styled_files`). They are the box's, not the
    /// words': `clear` and `copy_from` leave them.
    styled_files: Option<Arc<StyledFiles>>,
    /// Those files in the look whose line ends the text takes
    /// (`RichStr::in_lines_look`); `None` when they are the same.
    lines_files: Option<Arc<StyledFiles>>,
}

impl RichText {
    pub fn new() -> RichText {
        RichText::default()
    }

    /// Shows its bold and italic words in `files`; in `None`, the text engine
    /// draws them. `lines`: the files in the look whose line ends the text
    /// takes, when they are others. Allocates nothing: the files are shared.
    ///
    /// Returns whether they are others than before: the text is then laid out
    /// again.
    pub(crate) fn set_styled_files(&mut self, files: Option<&Arc<StyledFiles>>, lines: Option<&Arc<StyledFiles>>) -> bool {
        let is_same: bool = StyledFiles::are_same(self.styled_files.as_ref(), files) && StyledFiles::are_same(self.lines_files.as_ref(), lines);
        if !is_same {
            (self.styled_files, self.lines_files) = (files.cloned(), lines.cloned());
        }
        !is_same
    }

    /// Gives each picture of the text's boxes another key: `map` writes it.
    /// `Page::map_pictures` calls it.
    pub(crate) fn map_pictures(&mut self, map: impl Fn(&mut ImageKey)) {
        self.boxes.iter_mut().for_each(|line_box| map(&mut line_box.image));
    }

    /// Empties the text, its runs and its formats, keeping their room.
    pub fn clear(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.formats.clear();
        self.boxes.clear();
        self.links.clear();
        self.urls.clear();
    }

    /// Adds `text` in the label's own format (`TextFormat::PLAIN`).
    pub fn push(&mut self, text: &str) {
        self.push_with(text, &TextFormat::PLAIN);
    }

    /// Adds `text` in `format`. A format equal to one the text has is that
    /// one; text in the format of the last run makes that run longer.
    ///
    /// WARNING: stops the program past 65,536 formats or 4 GB of text.
    pub fn push_with(&mut self, text: &str, format: &TextFormat) {
        if text.is_empty() {
            return;
        }
        let id: FormatId = self.format_id(format);
        self.push_run(text, id, !format.is_isolated);
    }

    /// Adds `text` as words of the link `link`, in `format`: a press on
    /// them sends the Label's `on:run_activate=` handler `link`
    /// (`EventKind::RunActivate`), and opens the link's address when it
    /// has one (`set_link_url`).
    ///
    /// Needed for a link in a text code writes: "Not sent. Try again" with
    /// "Try again" pressed. A link made of words in two formats (a bold
    /// word inside) is two pushes with one id.
    ///
    /// ```
    /// use gogo_ui::rich::{LinkId, RichText, Tap, TextFormat};
    /// let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
    /// let mut text: RichText = RichText::new();
    /// text.push("Not sent. ");
    /// text.push_link("Try again", LinkId(1), &link);
    /// let rich = text.as_rich_str();
    /// assert_eq!(rich.format(rich.runs()[1].format).tap, Some(Tap::Link(LinkId(1))));
    /// ```
    pub fn push_link(&mut self, text: &str, link: LinkId, format: &TextFormat) {
        self.push_with(text, &TextFormat { tap: Some(Tap::Link(link)), ..format.clone() });
    }

    /// Adds `text` as words of the link `link` to the address `url`, in
    /// `format`: `push_link` and `set_link_url` in one call.
    ///
    /// Needed for the usual link, words in one format that open an
    /// address: "Read the guide" opening a web page. A link whose words
    /// take two formats (a bold word inside) is two `push_link`s with one
    /// id, and one `set_link_url`.
    ///
    /// ```
    /// use gogo_ui::rich::{LinkId, RichText, TextFormat};
    /// let mut text: RichText = RichText::new();
    /// text.push_link_to("the guide", LinkId(0), "https://example.com/guide", &TextFormat::PLAIN);
    /// assert_eq!(text.as_rich_str().link_url(LinkId(0)), Some("https://example.com/guide"));
    /// ```
    ///
    /// WARNING: stops the program past 4 GB of addresses.
    pub fn push_link_to(&mut self, text: &str, link: LinkId, url: &str, format: &TextFormat) {
        self.push_link(text, link, format);
        self.set_link_url(link, url);
    }

    /// Gives the link `link` an address: after the page's handlers of a
    /// press on its words, TurboDot opens it, unless a handler called
    /// `PageEvent::prevent_default` (what a `Run`'s `url=` does).
    ///
    /// Needed so a link opens with no handler in code: a Markdown link
    /// (`markdown::read_markdown`) opens its address by itself. Set again,
    /// the last address counts.
    ///
    /// ```
    /// use gogo_ui::rich::{LinkId, RichText, TextFormat};
    /// let mut text: RichText = RichText::new();
    /// text.push_link("the guide", LinkId(0), &TextFormat::PLAIN);
    /// text.set_link_url(LinkId(0), "https://example.com/guide");
    /// assert_eq!(text.as_rich_str().link_url(LinkId(0)), Some("https://example.com/guide"));
    /// ```
    ///
    /// WARNING: stops the program past 4 GB of addresses.
    pub fn set_link_url(&mut self, link: LinkId, url: &str) {
        let start: u32 = u32::try_from(self.urls.len()).expect("addresses of 4 GB or less");
        let len: u32 = u32::try_from(url.len()).expect("an address of 4 GB or less");
        self.urls.push_str(url);
        self.links.push(LinkUrl { link, start, len });
    }

    /// Its boxes, to fill in the room the layout gave each
    /// (`Runtime::frame_retained`).
    pub(crate) fn boxes_mut(&mut self) -> &mut [LineBox] {
        &mut self.boxes
    }

    /// Its formats, to fill in the words of the ones that name a style
    /// (`Runtime::set_rich`).
    pub(crate) fn formats_mut(&mut self) -> &mut [TextFormat] {
        &mut self.formats
    }

    /// Adds a box for `node` in the label's own format: one letter in the
    /// line, as wide and as tall as the layout measures `node`.
    ///
    /// Needed for a picture or a widget between the words of a text code
    /// writes: "Saved ✓" with the app's own check mark. `node` is a child
    /// of the Label the text is shown on (`Runtime::set_rich`), written in
    /// its `.gogo` file; a child that no box places is not shown.
    ///
    /// ```
    /// use gogo_ui::NodeId;
    /// use gogo_ui::rich::RichText;
    /// let check: NodeId = NodeId::from_index(2);
    /// let mut text: RichText = RichText::new();
    /// text.push("Saved ");
    /// text.push_box(check);
    /// assert_eq!(text.as_rich_str().text(), "Saved \u{FFFC}");
    /// assert_eq!(text.as_rich_str().boxes()[0].node, check);
    /// ```
    pub fn push_box(&mut self, node: impl NodeName) {
        self.push_box_with(node, &TextFormat::PLAIN);
    }

    /// Adds a box for `node` in `format`: one letter in the line, as wide
    /// and as tall as the layout measures `node`.
    ///
    /// Needed for a box among words of another size: the letter's font
    /// and size set the line it sits on, as a heading's do.
    pub fn push_box_with(&mut self, node: impl NodeName, format: &TextFormat) {
        let at: u32 = u32::try_from(self.text.len()).expect("a text of 4 GB or less");
        self.push_with(LINE_BOX_LETTER, format);
        self.boxes.push(LineBox { at, node: node.node(), size: SizeEpx::ZERO, is_centered: false, image: NO_IMAGE, corner: Epx::ZERO, task: None });
    }

    /// Adds the picture `image`, `size` big, in `format`: one letter in
    /// the line, as big as the picture or as wide as the line, its shape
    /// kept (`picture_box_size`), its corners rounded by `corner`.
    ///
    /// Needed for a picture among words: Markdown's `![words](address)`
    /// once the picture's size is known.
    pub fn push_picture(&mut self, image: ImageKey, size: SizeEpx, corner: Epx, format: &TextFormat) {
        let at: u32 = u32::try_from(self.text.len()).expect("a text of 4 GB or less");
        self.push_with(LINE_BOX_LETTER, format);
        self.boxes.push(LineBox { at, node: NO_NODE, size, is_centered: false, image, corner, task: None });
    }

    /// Adds a task's box, a square `side` wide with its corners rounded
    /// by `corner`, in `format`: one letter in the line, its middle at the
    /// middle of the capital letters. The renderer draws it in the format's
    /// color, a check mark in it for `TaskMark::Done`.
    ///
    /// Needed for Markdown's `- [ ]` and `- [x]`: the letters "☐" and "☑"
    /// are in few fonts, and show as an empty box in the rest.
    pub fn push_task(&mut self, mark: TaskMark, side: Epx, corner: Epx, format: &TextFormat) {
        let at: u32 = u32::try_from(self.text.len()).expect("a text of 4 GB or less");
        self.push_with(LINE_BOX_LETTER, format);
        self.boxes.push(LineBox { at, node: NO_NODE, size: SizeEpx::new(side.0, side.0), is_centered: true, image: NO_IMAGE, corner, task: Some(mark) });
    }

    /// Adds `text` to the last run, in its format; to an empty rich text, in
    /// the label's own format.
    ///
    /// Needed for a reply that arrives word by word: its words keep the
    /// format the last piece had, with no format named again.
    pub fn append(&mut self, text: &str) {
        match self.runs.last() {
            Some(last) => {
                if !text.is_empty() {
                    let format: FormatId = last.format;
                    self.push_run(text, format, true);
                }
            }
            None => self.push(text),
        }
    }

    /// Makes this rich text a copy of `from`, in the room it has.
    pub fn copy_from(&mut self, from: RichStr<'_>) {
        self.text.clear();
        self.text.push_str(from.text);
        self.runs.clear();
        self.runs.extend_from_slice(from.runs);
        // A format's font is a shared key: a clone allocates nothing.
        self.formats.clear();
        self.formats.extend(from.formats.iter().cloned());
        self.boxes.clear();
        self.boxes.extend_from_slice(from.boxes);
        self.links.clear();
        self.links.extend_from_slice(from.links);
        self.urls.clear();
        self.urls.push_str(from.urls);
    }

    pub fn as_rich_str(&self) -> RichStr<'_> {
        RichStr { text: &self.text, runs: &self.runs, formats: &self.formats, boxes: &self.boxes, links: &self.links, urls: &self.urls, zoom: 1.0, styled_files: self.styled_files.as_deref(), lines_files: self.lines_files.as_deref() }
    }

    /// The letters, with no format.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Shows the letters `bytes` in `color`. What else their formats say stays.
    ///
    /// Needed for a text whose runs are made already: a color that a line of
    /// code says (`Runtime::show_colors`) is known after the line is written.
    pub(crate) fn recolor(&mut self, bytes: Range<usize>, color: Color_Straight_Srgb_4xU8_RGBA) {
        let (mut start, mut index): (usize, usize) = (0, 0);
        while index < self.runs.len() && start < bytes.end {
            let run: TextRun = self.runs[index];
            let end: usize = start + run.len as usize;
            let (from, to): (usize, usize) = (bytes.start.max(start), bytes.end.min(end));
            if from < to {
                let format: FormatId = self.format_id(&TextFormat { color: Some(color), ..self.formats[run.format.index()].clone() });
                let parts = [(from - start, run.format), (to - from, format), (end - to, run.format)].into_iter().filter(|(len, _)| *len > 0);
                let count: usize = parts.clone().count();
                self.runs.splice(index..=index, parts.map(|(len, format)| TextRun { len: len as u32, format }));
                index += count;
            } else {
                index += 1;
            }
            start = end;
        }
    }

    /// `format`'s place in the table, added at its end when the table has
    /// no equal format.
    fn format_id(&mut self, format: &TextFormat) -> FormatId {
        if let Some(place) = self.formats.iter().position(|kept| kept == format) {
            return FormatId(place as u16);
        }
        assert!(self.formats.len() <= u16::MAX as usize, "a rich text has at most 65,536 formats");
        self.formats.push(format.clone());
        FormatId((self.formats.len() - 1) as u16)
    }

    /// Adds `text` in `format`: to the last run when it is in `format`
    /// and `may_grow`, else as a run of its own.
    fn push_run(&mut self, text: &str, format: FormatId, may_grow: bool) {
        let len: u32 = u32::try_from(text.len()).expect("a run of 4 GB or less");
        match self.runs.last_mut() {
            Some(last) if may_grow && last.format == format => last.len = last.len.checked_add(len).expect("a run of 4 GB or less"),
            _ => self.runs.push(TextRun { len, format }),
        }
        self.text.push_str(text);
    }
}

impl From<RichStr<'_>> for RichText {
    fn from(rich: RichStr<'_>) -> RichText {
        let mut text: RichText = RichText::new();
        text.copy_from(rich);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text in the format of the run before makes that run longer, and an
    /// equal format is the same place in the table.
    #[test]
    fn a_format_is_kept_once_and_a_run_grows_with_its_format() {
        let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
        let mut text: RichText = RichText::new();
        text.push("a");
        text.push("b");
        text.push_with("c", &bold);
        text.push("d");
        text.push_with("", &bold);
        text.push_with("e", &bold.clone());
        let rich: RichStr<'_> = text.as_rich_str();
        assert_eq!(rich.text(), "abcde");
        assert_eq!(rich.formats(), &[TextFormat::PLAIN, bold]);
        assert_eq!(rich.runs(), &[TextRun { len: 2, format: FormatId(0) }, TextRun { len: 1, format: FormatId(1) }, TextRun { len: 1, format: FormatId(0) }, TextRun { len: 1, format: FormatId(1) }]);
        let spans: Vec<(Range<usize>, FormatId)> = rich.spans().collect();
        assert_eq!(spans, vec![(0..2, FormatId(0)), (2..3, FormatId(1)), (3..4, FormatId(0)), (4..5, FormatId(1))]);
    }

    /// A borrowed rich text is checked: its runs cover the text, end on a
    /// letter's edge, and name formats it has.
    #[test]
    fn a_borrowed_rich_text_is_checked() {
        let formats: [TextFormat; 1] = [TextFormat::PLAIN];
        let run = |len: u32| TextRun { len, format: FormatId(0) };
        // "héllo" is 6 bytes: "é" is bytes 1 and 2.
        assert!(RichStr::new("héllo", &[run(3), run(3)], &formats).is_some());
        assert!(RichStr::new("", &[], &formats).is_some());
        assert!(RichStr::new("héllo", &[run(3)], &formats).is_none(), "the runs stop short of the text's end");
        assert!(RichStr::new("héllo", &[run(3), run(4)], &formats).is_none(), "the runs go past the text's end");
        assert!(RichStr::new("héllo", &[run(2), run(4)], &formats).is_none(), "a run ends inside é");
        assert!(RichStr::new("héllo", &[run(0), run(6)], &formats).is_none(), "an empty run");
        assert!(RichStr::new("héllo", &[TextRun { len: 6, format: FormatId(1) }], &formats).is_none(), "a format the table lacks");
    }

    /// Text in an isolated format is a run of its own, even after a run in
    /// the same format: two values side by side stay two isolates. Text
    /// appended to it grows it.
    #[test]
    fn an_isolated_run_never_grows_into_the_run_before_it() {
        let isolated: TextFormat = TextFormat { is_isolated: true, ..TextFormat::PLAIN };
        let mut text: RichText = RichText::new();
        text.push_with("a", &isolated);
        text.push_with("b", &isolated);
        text.append("c");
        assert_eq!(text.as_rich_str().runs(), &[TextRun { len: 1, format: FormatId(0) }, TextRun { len: 2, format: FormatId(0) }]);
    }

    /// `append` grows the last run in its format; on an empty rich text it
    /// starts a plain run.
    #[test]
    fn append_grows_the_last_run() {
        let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let mut text: RichText = RichText::new();
        text.append("Reply: ");
        text.push_with("one", &link);
        text.append(" two");
        assert_eq!(text.as_rich_str().runs(), &[TextRun { len: 7, format: FormatId(0) }, TextRun { len: 7, format: FormatId(1) }]);
        assert_eq!(text.text(), "Reply: one two");
    }

    /// A link's words take a format of their own, the same id twice is one
    /// format, and an address set again replaces the first; a copy keeps
    /// the addresses.
    #[test]
    fn a_link_is_a_format_of_its_own_and_keeps_its_last_address() {
        let link: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let mut text: RichText = RichText::new();
        text.push_link("a", LinkId(1), &link);
        text.push_link("b", LinkId(2), &link);
        text.push_link("c", LinkId(1), &link);
        text.set_link_url(LinkId(1), "first");
        text.set_link_url(LinkId(1), "second");
        let rich: RichStr<'_> = text.as_rich_str();
        assert_eq!(rich.formats().len(), 2);
        assert_eq!(rich.formats()[0].tap, Some(Tap::Link(LinkId(1))));
        assert_eq!(rich.formats()[1].tap, Some(Tap::Link(LinkId(2))));
        assert_eq!(rich.runs().iter().map(|run| run.format.index()).collect::<Vec<usize>>(), vec![0, 1, 0]);
        assert_eq!(rich.link_url(LinkId(1)), Some("second"));
        assert_eq!(rich.link_url(LinkId(2)), None);
        let copy: RichText = RichText::from(rich);
        assert_eq!(copy.as_rich_str().link_url(LinkId(1)), Some("second"));
        assert!(is_written_as(copy.as_rich_str(), rich));
    }

    /// A rich text filled again with as much allocates nothing: `clear`
    /// keeps its room.
    #[test]
    fn a_rich_text_filled_again_keeps_its_room() {
        let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
        let mut text: RichText = RichText::new();
        let fill = |text: &mut RichText| {
            text.clear();
            text.push("Saved to ");
            text.push_with("notes.md", &bold);
        };
        fill(&mut text);
        let room: (usize, usize, usize) = (text.text.capacity(), text.runs.capacity(), text.formats.capacity());
        let places: (*const u8, *const TextRun, *const TextFormat) = (text.text.as_ptr(), text.runs.as_ptr(), text.formats.as_ptr());
        fill(&mut text);
        assert_eq!((text.text.capacity(), text.runs.capacity(), text.formats.capacity()), room);
        assert_eq!((text.text.as_ptr(), text.runs.as_ptr(), text.formats.as_ptr()), places, "no part was allocated again");
    }
}
