//! An open file, as its pane of a project's page shows it: Markdown as it
//! reads, any other text in letters all one width, a picture fitted to the
//! pane, and of any other file what it is and how large. Picture:
//! `ui/file_page.gogo`.
//!
//! The file is read on a thread when the page is made, which is when its
//! pane first shows, and again when it changes on the disk: what it says now
//! shows with no press, and the reader's place in it stays. The thread reads
//! a text into blocks too, so the window does not stop for a long one.
//!
//! A text is typed in where it shows, a Markdown file after "Edit"
//! (`editing`).

mod completing;
mod docs;
mod editing;
mod names;
mod picture_play;
mod replace;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use turbodot::gogo::{Key, Mods, NodeId, SourceByte, Syntax, WholeSizePx};
use turbodot::box_lines::BoxLine;
use turbodot::{ClipboardAct, FindBar, FindBarEvent};
use turbodot::prelude::*;

use crate::cannot::{cannot, name_at};
use crate::code_previews::{CodeOf, CodePreviews, CopyButton};
use crate::{AppState, UnsavedFile};
use crate::find_key::{find_in_all_files, go_on_in_all_files, offer_all_files};
use crate::merge::Keep;
use crate::offer::{Offer, OwnFile, OwnKind, names_of_person, storvald_among};
use crate::preview_page::{PreviewPage, is_gogo};
use crate::ai_files::path_text;
use crate::kept_typing::Kept;
use crate::project_files::{folder_of, is_in};
use crate::project_page::ProjectPage;
use crate::project_page::jumps::Place;
use crate::sessions::stamp_now;
use crate::system_set::{SETS, UPDATES_PATH, carried_text, copy_to_own, is_carried, own_version, write_rules_again};
use crate::text_file::{Stamp, TextFile};
use crate::ui::file_page::{Handler, NAMES, PAGE};
use crate::zoom_parts;
use completing::Completing;
use docs::Docs;
use editing::Trouble;
use names::Names;
use replace::{GoToLine, first_letter, line_places};

pub use editing::OnDisk;

/// How long a page that is made waits for its file: most are read in
/// less than a millisecond, and the pane opens with its words in it. A
/// large one, and a drive that is asleep, come a few frames later.
const WAIT_FOR_FILE: Duration = Duration::from_millis(10);

/// A longer text shows before all of it has its colors (`Answer::Start`). One
/// of this length has them in about 2 ms.
const COLORED_AT_ONCE: usize = 128 * 1024;

/// How much of it has them then: more than the tallest pane shows, of lines as
/// long as it is wide.
const COLORED_FIRST: usize = 64 * 1024;

/// The largest text that shows. All of it is read into blocks, on the
/// file's thread, and its words are laid out near the view only.
pub(crate) const MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;

/// The largest picture file that is read.
const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;

/// What a file that is not there says: the words of a folder that is gone.
const GONE_NOTE: &str = "Missing file";

/// What "Offer to Storvald" says when none of the person's projects is the
/// Storvald repository.
const NO_REPOSITORY: &str = "Storvald copies what you offer into its own repository on this PC, and none of your projects is it. Clone <https://github.com/nokola/storvald>, open its folder as a project, then press again.";

/// The most words a text lists that may be private.
const MOST_PRIVATE_SHOWN: usize = 12;

/// What "Offer to Storvald" does with `offer`, a file that is `kind`, as
/// Markdown.
fn offer_text(offer: &Offer, kind: OwnKind) -> String {
    let (kind, repository): (&str, String) = (kind.name(), path_text(&offer.repository));
    if offer.is_there() {
        return format!("The Storvald repository in `{repository}` has this {kind} already, word for word: `{}`.", offer.path);
    }
    let mut text: String = format!("Storvald copies this {kind} into its repository on this PC: `{}` in `{repository}`. You look at the change there and commit it. Each version built after that gives it to everyone.\n\n**The repository is public: read the file below first.**", offer.path);
    if kind == OwnKind::Fact.name() {
        text.push_str(" It goes in as a rule, which Claude reads at the start of every session");
        text.push_str(if offer.loses_head { ", without the lines between its two `---`." } else { "." });
    }
    if offer.replaces() {
        text.push_str(" It takes the place of the one that is there, which says something else.");
    }
    if offer.left_out > 0 {
        text.push_str(&format!(" Storvald carries a skill's `SKILL.md` alone: {} of its files {} here.", offer.left_out, if offer.left_out == 1 { "stays" } else { "stay" }));
    }
    if offer.private.is_empty() {
        text.push_str("\n\nStorvald found no name of yours, email address, folder of a PC or key in it.");
        return text;
    }
    text.push_str("\n\nThis may be private:\n");
    text.extend(offer.private.iter().take(MOST_PRIVATE_SHOWN).map(|part| format!("\n- line {}: `{}` ({})", part.line, part.words, part.what)));
    if let Some(more) = offer.private.len().checked_sub(MOST_PRIVATE_SHOWN).filter(|more| *more > 0) {
        text.push_str(&format!("\n- and {more} more"));
    }
    text
}

/// What a file holds, as its page shows it: a text already read into
/// blocks for its Document.
#[derive(Clone, Debug)]
pub enum FileContent {
    /// With no `OnDisk`: one Storvald carries itself.
    Markdown(ReadText, Option<OnDisk>),
    Text(ReadText, OnDisk),
    /// Its size, then four bytes a pixel, then how it is imported when it
    /// is in a program's `assets/` (`import_settings_text`), then the
    /// shapes of an SVG that moves, which its tab plays.
    Picture(WholeSizePx, Vec<u8>, Option<ReadText>, Option<Box<turbodot::gogo::outlines::Outlines>>),
    /// A file that does not show: what it is, in words, then how it is
    /// imported when it is in a program's `assets/` (a sound).
    Note(String, Option<ReadText>),
}

/// `1.2 MB`, `340 KB`, `12 bytes`.
fn size_in_words(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let bytes_f: f64 = bytes as f64;
    match bytes {
        0..1024 => format!("{bytes} {}", if bytes == 1 { "byte" } else { "bytes" }),
        1024..1_048_576 => format!("{:.0} KB", bytes_f / KB),
        _ => format!("{:.1} MB", bytes_f / KB / KB),
    }
}

/// The ending of the name of the file at `path`, small letters (`md`), ""
/// when it has none.
fn ending_of(path: &Path) -> String {
    path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// The language the file at `path` is in, for the colors of its words and
/// what its keys do (Ctrl+/ puts that language's comment).
fn syntax_of(path: &Path) -> Syntax {
    path.file_name().map_or(Syntax::None, |name| Syntax::of_file(&name.to_string_lossy()))
}

/// Reads the file at `path`, in the project's folder `project`, and says
/// what it holds: a Markdown text read into blocks by `markdown`, the
/// reader of the Document that shows Markdown, any other text by `code`'s,
/// in the colors of its language (`syntax_of`).
///
/// WARNING: reads the disk, decodes pictures and reads texts into blocks:
/// call it on a thread.
///
/// `show_start`: gets a long text as soon as its first screen can be shown,
/// before the rest of it has its colors.
pub fn read_file(project: &Path, path: &Path, markdown: &TextReader, code: &TextReader, show_start: impl FnOnce(ReadText)) -> FileContent {
    let note = |words: String| FileContent::Note(words, None);
    let Some(length) = std::fs::metadata(path).ok().filter(|is| is.is_file()).map(|is| is.len()) else { return note(GONE_NOTE.to_string()) };
    // Before its bytes: one written in between is read again.
    let stamp: Option<Stamp> = Stamp::of(path);
    let ending: String = ending_of(path);
    let size: String = size_in_words(length);
    let name: Cow<'_, str> = name_at(path);
    let is: String = if ending.is_empty() { size.clone() } else { format!("{} file, {size}", ending.to_uppercase()) };
    let is_picture: bool = matches!(ending.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp");
    let is_svg: bool = ending == "svg";
    let most: u64 = if is_picture { MAX_PICTURE_BYTES } else { MAX_TEXT_BYTES };
    if length > most {
        return note(format!("{is}\nToo large to show: {} at most.", size_in_words(most)));
    }
    let bytes: Vec<u8> = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(why) => return note(format!("{is}\n{}", cannot(format!("read file `{name}`"), why))),
    };
    let settings = || import_settings_text(project, path).map(|text| markdown.read_markdown(text));
    if is_picture {
        return match turbodot::pictures::decode_picture(&bytes) {
            Ok((size, rgba)) => FileContent::Picture(size, rgba, settings(), None),
            Err(why) => note(format!("{is}\n{}", cannot(format!("show picture `{name}`"), why))),
        };
    }
    if is_svg {
        return match svg_drawn(path, &bytes) {
            Ok((size, rgba, moving)) => FileContent::Picture(size, rgba, settings(), moving),
            // The reason names the file and its line first.
            Err(why) => note(format!("{is}\nCannot show picture `{name}`.\n{}", why.to_text(&name))),
        };
    }
    match TextFile::of(bytes) {
        Some(file) => {
            let on_disk: OnDisk = OnDisk::of(&file, stamp);
            if on_disk.text.len() > COLORED_AT_ONCE && !is_markdown(&ending) {
                show_start(code.read_code_start(on_disk.text.to_string(), syntax_of(path), COLORED_FIRST));
            }
            text_content(path, on_disk, markdown, code)
        }
        // A sound of a program's `assets/` has its import settings.
        None => FileContent::Note(format!("{is}\nStorvald does not show this kind of file."), settings()),
    }
}

/// The text of the file at `path`, which the disk holds as `on_disk` says:
/// Markdown as it reads, any other text in the colors of its language.
fn text_content(path: &Path, on_disk: OnDisk, markdown: &TextReader, code: &TextReader) -> FileContent {
    let text: String = on_disk.text.to_string();
    if is_markdown(&ending_of(path)) {
        return FileContent::Markdown(markdown.read_markdown(text), Some(on_disk));
    }
    FileContent::Text(code.read_code(text, syntax_of(path)), on_disk)
}

/// Whether a file whose name ends with `ending` shows as it reads.
fn is_markdown(ending: &str) -> bool {
    matches!(ending, "md" | "markdown")
}

/// The longer side, in pixels, an SVG opened as a file is drawn at, at
/// least: an icon of 16 shows 16 times larger.
const SVG_SHOWN_PX: f32 = 256.0;

/// What `svg_drawn` makes of an SVG: its size, its pixels, and its
/// shapes when it moves.
type SvgDrawn = (WholeSizePx, Vec<u8>, Option<Box<turbodot::gogo::outlines::Outlines>>);

/// The longer side, in pixels, an SVG that moves is drawn at, at most.
///
/// Needed because its tab draws it again each frame it plays: a picture
/// 4096 wide is 64 MB of pixels a frame.
const SVG_PLAYED_PX: f32 = 512.0;

/// The SVG `bytes` of the file at `path`, imported as a program's build
/// imports it (its `assets.toml` settings too) and drawn at its own size,
/// or larger, to `SVG_SHOWN_PX`. One that moves is drawn at rest, and
/// no larger than `SVG_PLAYED_PX`.
///
/// Returns its size and pixels (straight RGBA), and the shapes of one
/// that moves, or the import's error.
fn svg_drawn(path: &Path, bytes: &[u8]) -> Result<SvgDrawn, turbodot::gogo::Diagnostic> {
    use turbodot::import::settings::{SettingsOfFiles, SvgAs};
    let outlines = match SettingsOfFiles::default().settings_of(path) {
        Some(Err(errors)) => return Err(errors.into_iter().next().expect("an error at least")),
        Some(Ok(settings)) if settings.svg.value == SvgAs::Picture => turbodot::import::svg_kept_as_picture(bytes, &settings.picture_scales.value)?,
        _ => turbodot::import::svg_outlines(bytes)?,
    };
    let [w, h] = outlines.size;
    let longer: f32 = w.max(h).max(1.0);
    let is_moving: bool = outlines.motion_end().is_some();
    let scale: f32 = match (SVG_SHOWN_PX / longer).clamp(1.0, 64.0) {
        scale if is_moving => scale.min(SVG_PLAYED_PX / longer),
        scale => scale,
    };
    let size: WholeSizePx = WholeSizePx::new(((w * scale).round() as u32).clamp(1, 4096), ((h * scale).round() as u32).clamp(1, 4096));
    let mut rgba: Vec<u8> = turbodot::pictures::OutlineDrawer::default().pixels(&outlines, size.w, size.h, turbodot::pictures::PictureLook::AT_REST).to_vec();
    // `set_picture` takes straight color; the drawing is premultiplied.
    picture_play::straight_from_premultiplied(&mut rgba);
    Ok((size, rgba, is_moving.then(|| Box::new(outlines))))
}

/// How the asset at `path` is imported, as Markdown: a line for each
/// setting that applies to it, written as `assets.toml` writes it, with
/// what it does and its source, the `assets.toml` line it comes from
/// (`/assets/assets.toml:5`, a path from the project's folder `project`,
/// a link that opens it) or TurboDot's default:
/// `` `loading = "lazy"` # decoded on a thread, … Source: … ``. An SVG has
/// `svg`, and `picture_scales` when it is kept as a picture; a picture
/// the program decodes has `loading` and `load_group` (not an SVG drawn
/// as outlines: the text engine draws it in the frame that shows it); a
/// sound has none yet.
///
/// Needed so a person sees why a file loads late or is drawn as pixels,
/// and where to change it, without reading every `assets.toml` above it.
/// Each line is TOML, `#` starting its comment, so a copied line works
/// pasted into an `assets.toml`.
///
/// Returns `None` for a file in no program's `assets/` (no `assets.toml`
/// at its top), or of no kind an asset folder holds (a README).
fn import_settings_text(project: &Path, path: &Path) -> Option<String> {
    use turbodot::import::settings::{AssetKind, From, SettingsOfFiles, SvgAs, kind_of};
    let name: String = path.file_name()?.to_string_lossy().into_owned();
    let kind: AssetKind = kind_of(&name)?;
    let settings = match SettingsOfFiles::default().settings_of(path)? {
        Ok(settings) => settings,
        Err(errors) => return Some(format!("**Import settings**\n\n{}", errors.iter().map(|e| format!("`{}`", e.to_text(""))).collect::<Vec<_>>().join("\n\n"))),
    };
    if kind == AssetKind::Sound {
        return Some("**Import settings**\n\nNo setting is used for a sound yet: the program plays it from its own file.\n".to_string());
    }
    let is_svg: bool = name.to_ascii_lowercase().ends_with(".svg");
    let is_kept_as_picture: bool = settings.svg.value == SvgAs::Picture;
    let is_decoded: bool = !is_svg || is_kept_as_picture;
    let mut text: String = String::from("**Import settings**\n\n");
    for (setting, value, from) in settings.lines() {
        let what_it_does: &str = match setting {
            "svg" if !is_svg => continue,
            "svg" if is_kept_as_picture => "drawn into pixels by the build, at each size of `picture_scales`",
            "svg" => "drawn from its shapes in the frame that shows it, sharp at any size; `loading` and `load_group` don't apply",
            "picture_scales" if is_kept_as_picture => "the sizes the build draws it at, times the SVG's own size",
            "picture_scales" => continue,
            "loading" | "load_group" if !is_decoded => continue,
            "loading" if settings.loading.value == prop::Loading::Lazy => "decoded on a thread, so it shows a frame or more late",
            "loading" => "ready in the first frame that shows it, never late",
            "load_group" if settings.load_group.value.is_some() => "loaded ahead and freed together with its group's pictures, when a page asks for the group",
            "load_group" => "in no load group",
            _ => "what it does is in TurboDot's docs/assets.md",
        };
        // Written `""`, as `assets.toml` writes "in no group", so a copied
        // line works pasted into one.
        let value: String = value.unwrap_or_else(|| "\"\"".to_string());
        let source: String = match from {
            From::Line { file, line } => {
                let inside: String = file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/");
                format!("[/{inside}:{line}](/{inside})")
            }
            From::Default => "TurboDot's default".to_string(),
        };
        text.push_str(&format!("`{setting} = {value}` # {what_it_does}. Source: {source}\n\n"));
    }
    Some(text)
}

/// The file a link in the file at `path` leads to, both from the project's
/// folder: `todo-dock.md#words` in `docs/plan.md` is `docs/todo-dock.md`.
/// One that starts with `/` is read from the project's folder, as GitHub
/// reads it.
///
/// Returns `None` for an address that is no file's (`https://…`, `C:\…`), a
/// place in the file itself (`#words`), and a file outside the project.
pub fn linked_file(path: &str, link: &str) -> Option<String> {
    let file: &str = link.split(['#', '?']).next().unwrap_or(link);
    if file.is_empty() || file.contains([':', '\\']) {
        return None;
    }
    let file: String = without_percent_codes(file);
    let mut parts: Vec<&str> = if file.starts_with('/') { Vec::new() } else { folder_of(path).split('/').filter(|part| !part.is_empty()).collect() };
    for part in file.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// `link` with each `%20` and its like as the letter it stands for.
fn without_percent_codes(link: &str) -> String {
    let mut bytes: Vec<u8> = Vec::with_capacity(link.len());
    let mut rest: &[u8] = link.as_bytes();
    while let [first, after @ ..] = rest {
        let code: Option<u8> = if *first == b'%' { after.get(..2).and_then(|digits| std::str::from_utf8(digits).ok()).filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit())).and_then(|digits| u8::from_str_radix(digits, 16).ok()) } else { None };
        bytes.push(code.unwrap_or(*first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What a read of the file brought.
enum Answer {
    /// A long text with the colors of its first screen alone. All of it comes
    /// after (`Content`).
    ///
    /// Needed because a file of 1 MB has its colors in 10 to 20 ms: its pane
    /// stood empty for that long.
    Start(Box<ReadText>),
    /// The file, to show in full.
    Content(Box<FileContent>),
    /// What an earlier run of Storvald kept of it: the text the typing began
    /// with, that with what was typed, and what the disk holds now.
    Typed(Box<FileContent>, String, Option<OnDisk>),
    /// What it holds now, for a text that shows already
    /// (`FilePage::take_again`).
    Again(Option<OnDisk>),
}

/// Where a person was in an open file, for the page that shows it under
/// another name.
#[derive(Clone, Debug)]
pub struct PlaceLeft {
    /// The text showed as it is written, not as it reads (Markdown).
    is_source: bool,
    selected: Option<std::ops::Range<SourceByte>>,
    top: Option<SourceByte>,
}

/// Where in a file's text to put the caret and bring into view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceToShow {
    /// A line, from 1: its first letter.
    Line(u32),
    /// A name on a line, selected.
    Name { line: u32, name: String },
    /// Words on a line, selected: where they are in it, in bytes.
    Words { line: u32, at: std::ops::Range<usize> },
    /// The caret, with nothing selected.
    Caret(SourceByte),
}

impl From<u32> for PlaceToShow {
    fn from(line: u32) -> PlaceToShow {
        PlaceToShow::Line(line)
    }
}

impl PlaceToShow {
    /// What to select in `text`; nothing, for a caret alone. The caret goes to
    /// its line when a name is not on it, as after an edit the preview has not
    /// seen yet, and to the text's end when its place is past that.
    ///
    /// A line is not selected: the text lights the caret's line
    /// (`caret_line_color=`), and a letter typed there would take the place of
    /// the whole line.
    fn places(&self, text: &str) -> std::ops::Range<SourceByte> {
        let line_at = |line: u32| line_places(text, line as usize);
        let caret_at = |line: u32| first_letter(text, line as usize)..first_letter(text, line as usize);
        match self {
            PlaceToShow::Line(line) => caret_at(*line),
            PlaceToShow::Name { line, name } => {
                let std::ops::Range { start: SourceByte(start), end } = line_at(*line);
                let name = turbodot::gogo::name_in_line(&text[start..end.0], name);
                name.map_or_else(|| caret_at(*line), |name| SourceByte(start + name.start)..SourceByte(start + name.end))
            }
            PlaceToShow::Words { line, at } => {
                let std::ops::Range { start: SourceByte(start), end: SourceByte(end) } = line_at(*line);
                // The line may be another one since the words were found.
                let place = |at: usize| SourceByte(text.floor_char_boundary((start + at).min(end)));
                place(at.start)..place(at.end)
            }
            PlaceToShow::Caret(at) => {
                let at: SourceByte = SourceByte(text.floor_char_boundary(at.0));
                at..at
            }
        }
    }
}

/// The boxes that zoom with "Text": the text, and the list of words at its
/// caret.
fn text_boxes() -> [NodeId; 2] {
    [NAMES.code, NAMES.word_box]
}

/// The boxes that zoom as Markdown does.
fn markdown_boxes() -> [NodeId; 2] {
    [NAMES.markdown, NAMES.docs]
}

/// The page of one open file.
pub struct FilePage {
    /// The project's folder.
    folder: PathBuf,
    /// The file, from there.
    path: String,
    text_zoom: PageZoom,
    markdown_zoom: PageZoom,
    /// The file is to be read (again): it never was, or it changed.
    is_read_due: bool,
    /// The read that runs.
    reading: Option<Receiver<Answer>>,
    /// A `.gogo` file has the page it makes (`PreviewPage`), shown or not.
    has_preview: bool,
    /// That page shows beside the text, with the docs under it: "Preview" over
    /// the file is lit (`show_preview`).
    shows_preview: bool,
    /// The page is hidden and has a compile to start or to take in
    /// (`follow_hidden_preview`).
    is_hidden_preview_behind: bool,
    /// The file shows as Markdown, as it reads: the find bar looks in
    /// that Document, else in the text's.
    is_markdown: bool,
    /// The file is a Markdown file, however it shows.
    is_markdown_file: bool,
    /// What a file that shows as text holds on the disk. `None` for any
    /// other, and for one Storvald carries itself.
    disk: Option<OnDisk>,
    /// The Document `code` holds the file's text, what was typed in it. For
    /// a Markdown file from its first "Edit" on.
    has_source: bool,
    /// The text has changes that are not on the disk, whatever its undo
    /// says: what another program wrote came in between.
    must_save: bool,
    /// Why what was typed cannot be saved by itself.
    trouble: Option<Trouble>,
    /// The file is among `AppState::unsaved_files`.
    is_listed_unsaved: bool,
    /// The text changed since the Document `markdown` was given it.
    is_formatted_stale: bool,
    /// What showed at the top of the Markdown as it reads when the person
    /// came back to it from its text: still there at the next "Edit", they
    /// find the text as they left it.
    left_at: Option<SourceByte>,
    is_left_at_due: bool,
    /// The text takes the keyboard after the layout that shows it.
    is_text_focus_due: bool,
    /// The file opens to type in, once its text shows (`start_typing`).
    is_typing_due: bool,
    /// "Go to line" while it shows (Ctrl+G).
    go_to_line: Option<GoToLine>,
    /// The file shows as text, Markdown or not: Ctrl+F has something to
    /// look in.
    shows_text: bool,
    /// Its lines fold at the pane's width, as `Settings::wraps_lines` said
    /// last.
    wraps_lines: bool,
    /// The project's page knows that lines show here that can fold: it has
    /// "Wrap" over them (`ProjectPage::note_lines`).
    is_wrap_offered: bool,
    /// Ctrl+F over the text, and over the docs.
    find: FindBar,
    docs_find: FindBar,
    /// Where the caret goes once the text shows (`show_at`).
    shown_due: Option<PlaceToShow>,
    /// The names in a `.gogo` file.
    names: Names,
    /// The list of words that fit at its caret.
    completing: Completing,
    /// What the word at its caret does, under its page.
    docs: Docs,
    /// What the examples in the docs draw.
    examples: CodePreviews,
    /// What the gogo code in a Markdown file draws.
    previews: CodePreviews,
    /// The "Copy" beside a block of code, in the file or in the docs.
    copy: CopyButton,
    /// The file's pane was picked while its text did not show yet: the
    /// text takes the keyboard once it does (`take_keyboard`).
    is_keyboard_due: bool,
    /// The file is a rule, a fact or a skill of the person's own, for every
    /// project: one a version of Storvald can carry.
    own: Option<OwnFile>,
    /// What "Copy it there" writes, while the bar asks for it.
    offer: Option<Offer>,
    /// When the typing is kept for the next start. `None` while it is, or there
    /// is none.
    keep_in_secs: Option<f32>,
    /// What an earlier run kept of this file is read, and does not show yet.
    waits_for_typing: bool,
    /// It opens with other files (`with_others`).
    is_with_others: bool,
    /// Until when the first frame waits for the file, then.
    waits_until: Option<Instant>,
    /// The place to show once the text does (`at_place`).
    place_due: Option<PlaceLeft>,
    /// The text's menu was opened in this frame: what it offers depends on
    /// where the caret goes with it.
    is_text_menu_due: bool,
    /// The file is an SVG that moves: its clock, which the page's frames
    /// run.
    picture_play: Option<picture_play::PicturePlay>,
}

impl FilePage {
    /// The page of the file at `path` of the project in `folder`.
    pub fn new(folder: PathBuf, path: String) -> FilePage {
        let previews: CodePreviews = CodePreviews::new(NAMES.markdown, CodeOf::Project { folder: folder.clone(), near: folder_of(&path).to_string() });
        FilePage { folder, path, text_zoom: PageZoom::new(zoom_parts::TEXT), markdown_zoom: PageZoom::new(zoom_parts::MARKDOWN_PREVIEW), is_read_due: true, reading: None, has_preview: false, shows_preview: true, is_hidden_preview_behind: false, is_markdown: false, is_markdown_file: false, disk: None, has_source: false, must_save: false, trouble: None, is_listed_unsaved: false, is_formatted_stale: false, left_at: None, is_left_at_due: false, is_text_focus_due: false, is_typing_due: false, go_to_line: None, shows_text: false, wraps_lines: false, is_wrap_offered: false, find: FindBar::new(NAMES.find), docs_find: FindBar::new(NAMES.docs_find), shown_due: None, names: Names::default(), completing: Completing::default(), docs: Docs::default(), examples: CodePreviews::new(NAMES.docs, CodeOf::Docs), previews, copy: CopyButton::default(), is_keyboard_due: false, own: None, offer: None, keep_in_secs: None, waits_for_typing: false, is_with_others: false, waits_until: None, place_due: None, is_text_menu_due: false, picture_play: None }
    }

    /// The page of the file, open to type in once its text shows
    /// (`start_typing`).
    pub fn to_type_in(mut self, is_due: bool) -> FilePage {
        self.is_typing_due = is_due;
        self
    }

    /// The page of a file that opens with others, before the next frame: it
    /// waits for its file in that frame, not when it is made.
    ///
    /// Needed at the start with five files side by side: the five are read at
    /// once then, and the window waits for the slowest. One after another took
    /// 50 ms.
    pub fn with_others(mut self, is_with_others: bool) -> FilePage {
        self.is_with_others = is_with_others;
        self
    }

    /// The page of a `.gogo` file, with the page it makes beside its text
    /// (`shows`) or its text alone, as "Preview" over it says.
    pub fn with_preview(mut self, shows: bool) -> FilePage {
        self.shows_preview = shows;
        self
    }

    /// Shows the page that the `.gogo` file makes beside its text, with the docs
    /// under it, or the text alone: "Preview" over the file.
    ///
    /// Gotcha: hidden, the page is still compiled at each change
    /// (`follow_hidden_preview`).
    pub fn show_preview(&mut self, host: &mut Host<AppState>, shows: bool) {
        self.shows_preview = shows;
        if self.has_preview {
            host.ui.set_visible(NAMES.split, shows);
            host.ui.set_visible(NAMES.page_side, shows);
        }
    }

    /// Lights "Preview" and shows the page beside the text when it is hidden.
    ///
    /// Needed for F1 and "Docs" in the text's menu: the docs are under that
    /// page, and a key that showed nothing would look broken.
    fn show_preview_for_docs(&mut self, host: &mut Host<AppState>) {
        if self.shows_preview {
            return;
        }
        self.show_preview(host, true);
        host.with_parent_page(|project: &mut ProjectPage, host| project.note_preview(host, project.path_here(&self.folder, &self.path), true));
    }

    /// Has the page of a `.gogo` file compiled at each change while "Preview"
    /// is off.
    ///
    /// Needed because a page in a hidden box gets no frames, and F12, the
    /// colors under the text and the words offered at the caret work with the
    /// names a compile finds.
    fn follow_hidden_preview(&mut self, host: &mut Host<AppState>) {
        let mut is_behind: bool = false;
        if self.has_preview && !self.shows_preview {
            host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, host| is_behind = preview.follow_while_hidden(host));
        }
        self.is_hidden_preview_behind = is_behind;
    }

    /// The page of the file, at the place `place` of its text once it shows.
    ///
    /// Needed when an open file is renamed: it gets another page, and the
    /// person was in the middle of it.
    pub fn at_place(mut self, place: Option<PlaceLeft>) -> FilePage {
        self.place_due = place;
        self
    }

    /// Where the person is in the file. `None`: it shows no text.
    pub fn place_left(&self, host: &Host<AppState>) -> Option<PlaceLeft> {
        let doc: NodeId = self.searched();
        let selected = host.ui.runtime.selected_places(doc).or_else(|| host.ui.runtime.selection_start(doc).map(|caret| caret..caret));
        self.shows_text.then(|| PlaceLeft { is_source: !self.is_markdown, selected, top: host.ui.place_at_top(doc) })
    }

    /// Shows the place of `at_place`.
    fn show_place(&mut self, host: &mut Host<AppState>) {
        let Some(place) = self.place_due.take().filter(|_| self.shows_text) else { return };
        let is_focus_due: bool = self.is_text_focus_due;
        if place.is_source {
            self.show_source(host, true);
        }
        self.is_text_focus_due = is_focus_due;
        let doc: NodeId = self.searched();
        if let Some(selected) = place.selected {
            host.ui.runtime.select_places(doc, selected);
        }
        if let Some(top) = place.top {
            host.ui.runtime.set_place_at_top(doc, top);
        }
    }

    /// The page of the file, taking the keyboard once its text shows: its
    /// pane was picked before the page was made (`take_keyboard`).
    pub fn with_keyboard(mut self, is_due: bool) -> FilePage {
        self.is_keyboard_due = is_due;
        self
    }

    /// Takes the keyboard: the file's pane was picked, by a click on its
    /// tab, a key, or a press in the pane. What of this page has the
    /// keyboard keeps it, else the text takes it, and every other page
    /// lets go (`Host::focus`). A file whose text does not show yet
    /// takes it once its text does. Over one that shows no text, such as a
    /// picture, nothing has the keyboard.
    ///
    /// Needed so a key goes to the file in use: after a click on a tab,
    /// the tab had the keyboard and Ctrl+F went nowhere, or to another
    /// file that kept it, whose find bar opened.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        self.is_keyboard_due = !self.shows_text && self.is_reading();
        if self.is_keyboard_due {
            return;
        }
        match host.ui.input.focused().or(self.shows_text.then(|| self.searched())) {
            Some(node) => host.focus(node),
            None => host.unfocus(),
        }
    }

    /// The page of the file, with `place` in its text selected and in view once
    /// it shows (`show_at`).
    pub fn showing(mut self, place: Option<PlaceToShow>) -> FilePage {
        self.shown_due = place;
        self
    }

    /// Puts the caret at a place in the file's text and scrolls it into view: now
    /// when the text shows, else once it does. In a Markdown file that shows as it
    /// reads, the words there are selected.
    ///
    /// Needed so a box picked in a `.gogo` file's page lands on the line
    /// that wrote it, in this file or in the widget's file it `uses`, and a
    /// name on the one that writes it.
    pub fn show_at(&mut self, host: &mut Host<AppState>, place: impl Into<PlaceToShow>) {
        let place: PlaceToShow = place.into();
        if self.is_reading() {
            self.shown_due = Some(place);
            return;
        }
        let shown: NodeId = self.searched();
        let Some(text) = host.ui.runtime.source_of(shown) else { return };
        let places: std::ops::Range<SourceByte> = place.places(text);
        host.ui.runtime.select_places(shown, places);
    }

    /// Where the caret is in the text. `None`: nobody put it there yet, or no
    /// text shows.
    pub fn caret(&self, host: &Host<AppState>) -> Option<SourceByte> {
        host.ui.runtime.selection_start(NAMES.code).filter(|_| self.shows_text)
    }

    /// The person leaves `caret` in this file by a jump: Alt+Left comes back to
    /// it.
    fn note_jump(&self, host: &mut Host<AppState>, caret: Option<SourceByte>) {
        host.with_parent_page(|project: &mut ProjectPage, _| project.note_jump(Place { path: project.path_here(&self.folder, &self.path), caret }));
    }

    /// The line of the file's text its selection starts on, from 1.
    pub(crate) fn selected_line(host: &Host<AppState>) -> Option<u32> {
        let start: SourceByte = host.ui.runtime.selection_start(NAMES.code)?;
        let text: &str = host.ui.runtime.source_of(NAMES.code)?;
        Some(text.as_bytes()[..start.0.min(text.len())].iter().filter(|byte| **byte == b'\n').count() as u32 + 1)
    }

    /// `key`, a file or a folder of the project, changed on the disk ("":
    /// anything may have). The file is read again at the pane's next frame
    /// when it is `key` or lies in it; a `.gogo` file's page is compiled
    /// again when `key` is the file or one it `uses`. The project's page
    /// calls it, which hears of the changes.
    ///
    /// Gotcha: a pane behind a tab has no frames, so its file is read once
    /// when it shows, however often it was saved meanwhile.
    pub fn file_changed(&mut self, host: &mut Host<AppState>, key: &str) {
        if is_in(&self.path, key) {
            // Storvald's own save, or nothing at all: the disk has it as the
            // page knows it.
            if self.disk.as_ref().is_none_or(|disk| disk.stamp.is_none() || disk.stamp != Stamp::of(&self.file())) {
                self.is_read_due = true;
            }
            // What the bar asks for, and whether the file says the same as
            // Storvald's, is of the text as it was.
            if self.own.is_some() {
                self.show_offer_bar(host);
            }
        } else if is_carried(&self.path) && host.app.claude_folder.as_ref().is_some_and(|claude_folder| Path::new(key).starts_with(claude_folder)) {
            // The person made one of the same name, or took theirs away.
            self.show_offer_bar(host);
        }
        if self.has_preview {
            host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, _| preview.file_changed(key));
            // A hidden one is compiled from this page's frames.
            self.is_hidden_preview_behind = !self.shows_preview;
        }
    }

    /// Whether the find bar is open (Ctrl+F, until Esc).
    pub fn is_finding(&self) -> bool {
        self.find.is_open()
    }

    /// Whether what shows may not be what the file holds.
    pub fn is_reading(&self) -> bool {
        self.is_read_due || self.reading.is_some()
    }

    fn start_reading(&mut self, host: &mut Host<AppState>) {
        let (to_page, of_thread) = mpsc::channel();
        let (project, file): (PathBuf, PathBuf) = (self.folder.clone(), self.file());
        let (markdown, code): (TextReader, TextReader) = (host.ui.text_reader(NAMES.markdown), host.ui.text_reader(NAMES.code));
        // One of Storvald's own lies in the program, not on the disk.
        let carried: Option<String> = carried_text(&self.path);
        let has_source: bool = self.has_source;
        let kept: Option<PathBuf> = if has_source { None } else { host.app.kept_typing.place_of(&self.unsaved_file()) };
        self.waits_for_typing = kept.is_some();
        // A place further down, and what shows already, wait for all of it.
        let is_start_shown: bool = self.disk.is_none() && self.shown_due.is_none() && self.place_due.is_none();
        // An error: the OS has no thread to give. The page then hears that
        // the read ended with nothing.
        let _ = std::thread::Builder::new().name("storvald-file".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(match carried {
                Some(text) => Answer::Content(Box::new(FileContent::Markdown(markdown.read_markdown(text), None))),
                None if has_source => Answer::Again(OnDisk::read(&file)),
                None => match kept.and_then(|place| Kept::read(&place)) {
                    Some(kept) => {
                        let began_with: OnDisk = OnDisk { text: Arc::from(kept.on_disk), encoding: kept.encoding, stamp: None, is_exact: true };
                        Answer::Typed(Box::new(text_content(&file, began_with, &markdown, &code)), kept.typed, OnDisk::read(&file))
                    }
                    None => {
                        let show_start = |read: ReadText| {
                            if is_start_shown {
                                // An error: the page is gone.
                                let _ = to_page.send(Answer::Start(Box::new(read)));
                            }
                        };
                        Answer::Content(Box::new(read_file(&project, &file, &markdown, &code, show_start)))
                    }
                },
            });
        });
        self.reading = Some(of_thread);
    }

    /// Starts a read that is due and shows what a read brought, waiting for
    /// it no longer than `wait`.
    fn follow_file(&mut self, host: &mut Host<AppState>, wait: Duration) {
        // One at a time: a file saved while it is read is read again after.
        if self.is_read_due && self.reading.is_none() {
            self.is_read_due = false;
            self.start_reading(host);
        }
        let Some(reading) = &self.reading else { return };
        let answer: Answer = match reading.recv_timeout(wait) {
            Ok(Answer::Start(read)) => match reading.try_recv() {
                Ok(whole) => whole,
                // Not yet: the next frames ask.
                Err(_) => return self.show_start(host, *read),
            },
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => Answer::Content(Box::new(FileContent::Note(cannot(format!("read file `{}`", name_at(Path::new(&self.path))), "Close the tab and open the file again."), None))),
        };
        self.reading = None;
        self.waits_for_typing = false;
        match answer {
            // Comes first, and was taken above.
            Answer::Start(_) => {}
            Answer::Typed(content, typed, now) => {
                self.show_content(host, *content);
                self.bring_back(host, &typed, now);
            }
            Answer::Again(now) => self.take_again(host, now),
            // Its text came to be typed in while it was read ("Edit"): what it
            // holds now is asked for that.
            Answer::Content(_) if self.has_source => self.is_read_due = true,
            Answer::Content(content) => self.show_content(host, *content),
        }
    }

    /// The Document the find bar looks in: the one the file shows in.
    fn searched(&self) -> NodeId {
        if self.is_markdown { NAMES.markdown } else { NAMES.code }
    }

    /// Shows the find bar over the text, or over the docs.
    fn open_find(&mut self, host: &mut Host<AppState>, is_in_docs: bool) {
        let (bar, doc) = self.find_bar(is_in_docs);
        bar.open(host, doc);
        if is_in_docs {
            self.count_docs_elsewhere(host);
        } else {
            offer_all_files(host, &self.find, self.searched());
        }
    }

    /// The find bar of the docs, or of the text, and the Document it looks in.
    fn find_bar(&mut self, is_in_docs: bool) -> (&mut FindBar, NodeId) {
        let doc: NodeId = if is_in_docs { NAMES.docs } else { self.searched() };
        (if is_in_docs { &mut self.docs_find } else { &mut self.find }, doc)
    }

    /// Hides that find bar, and the bar under the text's. Returns whether it was
    /// open.
    fn close_find(&mut self, host: &mut Host<AppState>, is_in_docs: bool) -> bool {
        if !is_in_docs {
            host.ui.set_visible(NAMES.replace_bar, false);
        }
        let (bar, doc) = self.find_bar(is_in_docs);
        bar.close(host, doc)
    }

    /// Hides that find bar, and gives what it looked in the keyboard.
    fn leave_find(&mut self, host: &mut Host<AppState>, is_in_docs: bool) -> bool {
        let is_closed: bool = self.close_find(host, is_in_docs);
        if is_closed {
            host.focus(self.find_bar(is_in_docs).1);
        }
        is_closed
    }

    /// Shows the bar over a rule, a fact or a skill for every project on the PC,
    /// as it is before a press. Over one of the person's own: "Offer to
    /// Storvald", or which of the two Claude uses when this version carries one
    /// of the same name. Over one of Storvald's: "Change it". Over what the
    /// rules and skills taken from GitHub changed: "Take the version before".
    fn show_offer_bar(&mut self, host: &mut Host<AppState>) {
        self.offer = None;
        if self.path == UPDATES_PATH {
            host.ui.set_visible(NAMES.offer_bar, SETS.changes().is_some());
            self.say_in_offer_bar(host, "", "");
            host.ui.set_visible(NAMES.take_before, true);
            return;
        }
        let claude_folder: Option<&Path> = host.app.claude_folder.as_deref().filter(|_| is_carried(&self.path));
        if let Some(claude_folder) = claude_folder {
            let is_replaced: bool = own_version(claude_folder, &self.path).is_some();
            host.ui.set_visible(NAMES.offer_bar, true);
            self.say_in_offer_bar(host, "", if is_replaced { "" } else { "Makes a copy of your own, which Claude uses in place of this one." });
            host.ui.set_visible(NAMES.change_it, !is_replaced);
            host.ui.set_visible(NAMES.open_own, is_replaced);
            return;
        }
        host.ui.set_visible(NAMES.offer_bar, self.own.is_some());
        let Some(own) = &self.own else { return };
        let kind: &str = own.kind.name();
        let has_carried: bool = own.carried().is_some();
        let is_whole: bool = own.is_carried_whole();
        let says_the_same: &str = if is_whole { ", which says the same" } else { "" };
        let words: String = match own.kind {
            _ if !has_carried => String::new(),
            OwnKind::Skill => format!("Claude uses yours, `/{0}`, in place of `/storvald:{0}`{says_the_same}.", own.name),
            OwnKind::Rule => format!("Claude uses yours in place of Storvald's{says_the_same}."),
            OwnKind::Fact if is_whole => "Storvald carries this fact itself now, word for word: Claude reads it twice.".to_string(),
            OwnKind::Fact => format!("Storvald carries a rule `{}` too, in other words than yours: Claude reads both.", own.name),
        };
        let about: String = match own.in_place_of() {
            Some(_) => "\u{201C}Remove mine\u{201D} goes back to Storvald's, and keeps yours in Storvald's own folder.".to_string(),
            None if has_carried => "\u{201C}Remove mine\u{201D} keeps yours in Storvald's own folder.".to_string(),
            None => format!("A next version of Storvald can carry this {kind}, for everyone."),
        };
        self.say_in_offer_bar(host, &words, &about);
        host.ui.set_visible(NAMES.offer, !is_whole);
        host.ui.set_visible(NAMES.remove_own, has_carried);
    }

    /// Makes the file Storvald carries the person's own, for them to change, and
    /// opens their copy.
    fn change_carried(&mut self, host: &mut Host<AppState>) {
        let Some(claude_folder) = host.app.claude_folder.clone() else { return };
        match copy_to_own(&claude_folder, &self.path) {
            Ok(path) => {
                self.show_offer_bar(host);
                host.with_parent_page(|project: &mut ProjectPage, host| project.open_own_file(host, &self.folder, &path, true));
            }
            Err(why) => self.say_in_offer_bar(host, &cannot(format!("copy `{}`", name_at(Path::new(&self.path))), why), ""),
        }
    }

    /// Goes back to the rules and skills Storvald had before it took the ones
    /// from GitHub (`Sets::take_back`), and shows what those changed.
    fn take_before(&mut self, host: &mut Host<AppState>) {
        let Some(data_folder) = host.app.data_folder.clone() else { return };
        match SETS.take_back(&data_folder) {
            Ok(()) => {
                self.is_read_due = true;
                self.show_offer_bar(host);
            }
            Err(why) => self.say_in_offer_bar(host, &cannot("go back to the earlier version", why), ""),
        }
    }

    /// Opens the person's own file that Claude uses in place of this one.
    fn open_own(&mut self, host: &mut Host<AppState>) {
        let Some(own) = host.app.claude_folder.as_deref().and_then(|claude_folder| own_version(claude_folder, &self.path)) else { return };
        host.with_parent_page(|project: &mut ProjectPage, host| project.open_own_file(host, &self.folder, &own.path(), false));
    }

    /// Shows `words` in the bar over the file ("": none), and `about` beside its
    /// buttons. No button shows after it.
    fn say_in_offer_bar(&self, host: &mut Host<AppState>, words: &str, about: &str) {
        host.ui.set_visible(NAMES.offer_words, !words.is_empty());
        host.ui.set_markdown(NAMES.offer_words, words);
        host.ui.set_scroll(NAMES.offer_words, PointEpx::ZERO);
        host.ui.set_text(NAMES.offer_about, about);
        for button in [NAMES.change_it, NAMES.take_before, NAMES.open_own, NAMES.offer, NAMES.copy_offer, NAMES.remove_own, NAMES.close_offer] {
            host.ui.set_visible(button, false);
        }
    }

    /// Says what offering the file does, and asks for it.
    fn ask_to_offer(&mut self, host: &mut Host<AppState>) {
        self.save(host);
        let Some(own) = &self.own else { return };
        let app: &AppState = host.app;
        let projects = std::iter::once(&self.folder).chain(app.tabs.projects.iter().map(|open| &open.folder)).chain(&app.settings.recent_projects).map(PathBuf::as_path);
        let offer: Result<Offer, String> = storvald_among(projects).ok_or_else(|| NO_REPOSITORY.to_string()).and_then(|repository| own.offer(&repository, &names_of_person()));
        let (words, is_new): (String, bool) = match &offer {
            Ok(offer) => (offer_text(offer, own.kind), !offer.is_there()),
            Err(why) => (why.clone(), false),
        };
        self.say_in_offer_bar(host, &words, "");
        host.ui.set_visible(NAMES.copy_offer, is_new);
        host.ui.set_visible(NAMES.close_offer, true);
        host.ui.set_text(NAMES.close_offer, if is_new { "Cancel" } else { "OK" });
        self.offer = offer.ok().filter(|_| is_new);
    }

    /// Copies what the bar asks for into the Storvald repository.
    fn copy_offer(&mut self, host: &mut Host<AppState>) {
        let Some(offer) = self.offer.take() else { return };
        let words: String = match offer.copy() {
            Ok(()) => format!("Copied to `{}` in `{}`. Look at the change there, then commit it.", offer.path, path_text(&offer.repository)),
            Err(why) => cannot(format!("copy `{}`", name_at(Path::new(&offer.path))), why),
        };
        self.say_in_offer_bar(host, &words, "");
        host.ui.set_text(NAMES.close_offer, "OK");
        host.ui.set_visible(NAMES.close_offer, true);
    }

    /// Moves the person's own file out of Claude Code's folder: this version
    /// of Storvald carries one of the same name, which Claude uses again.
    fn remove_own(&mut self, host: &mut Host<AppState>) {
        if !self.save(host) {
            return;
        }
        let Some(own) = &self.own else { return };
        let moved: Result<PathBuf, String> = host.app.data_folder.as_deref().ok_or("Storvald has no folder of its own to keep it in.".to_string()).and_then(|data| own.remove(data, &stamp_now()));
        match moved {
            Ok(to) => {
                let is_storvalds_back: bool = own.in_place_of().is_some();
                self.own = None;
                self.is_read_due = true;
                let again: Result<(), String> = host.app.claude_folder.as_deref().map_or(Ok(()), write_rules_again);
                let words: String = match again {
                    Err(why) => format!("Moved yours to `{}`. {}", path_text(&to), cannot(format!("save Storvald's version of `{}`", name_at(Path::new(&self.path))), why)),
                    Ok(()) if is_storvalds_back => format!("Claude uses Storvald's again. Yours is now `{}`.", path_text(&to)),
                    Ok(()) => format!("Moved to `{}`.", path_text(&to)),
                };
                self.say_in_offer_bar(host, &words, "");
            }
            Err(why) => self.say_in_offer_bar(host, &cannot(format!("move `{}`", name_at(Path::new(&self.path))), why), ""),
        }
    }

    /// Shows how the file is imported, under the file, when it is in a
    /// program's `assets/` (`import_settings_text`).
    fn show_import_settings(&self, host: &mut Host<AppState>, settings: Option<ReadText>) {
        if let Some(settings) = settings {
            let folder: PathBuf = self.folder.join(folder_of(&self.path));
            host.ui.set_read_text_in(NAMES.import_settings, settings, &folder);
        }
    }

    /// Shows the first screen of a long text, to read alone: all of it comes a
    /// moment later, and is what is typed in (`show_content`).
    fn show_start(&self, host: &mut Host<AppState>, read: ReadText) {
        host.ui.set_visible(NAMES.text, true);
        host.ui.set_visible(NAMES.code, true);
        host.ui.runtime.set_prop(NAMES.code, prop::EDITABLE, false);
        host.ui.set_read_text(NAMES.code, read);
    }

    /// Makes the page beside a `.gogo` file's text, once: it compiles the file
    /// from then on. `is_start`: before the first frame
    /// (`PreviewPage::with_others`).
    fn make_preview(&mut self, host: &mut Host<AppState>, is_start: bool) {
        if std::mem::replace(&mut self.has_preview, true) {
            return;
        }
        let (folder, path): (PathBuf, String) = (self.folder.clone(), self.path.clone());
        host.nav.show_child_page(NAMES.preview, "preview", move || PreviewPage::new(folder, path).with_others(is_start));
    }

    /// Shows `content` in its box and hides the others. A `.gogo` file's
    /// text has its page beside it, made at its first show at the latest.
    fn show_content(&mut self, host: &mut Host<AppState>, content: FileContent) {
        let is_preview: bool = matches!(content, FileContent::Text(..)) && is_gogo(&self.path);
        host.ui.set_visible(NAMES.split, is_preview && self.shows_preview);
        host.ui.set_visible(NAMES.page_side, is_preview && self.shows_preview);
        if is_preview {
            self.make_preview(host, false);
        }
        self.is_markdown_file = matches!(content, FileContent::Markdown(..));
        self.is_markdown = self.is_markdown_file;
        host.ui.set_visible(NAMES.markdown, self.is_markdown);
        host.ui.set_visible(NAMES.code, matches!(content, FileContent::Text(..)));
        self.shows_text = matches!(content, FileContent::Markdown(..) | FileContent::Text(..));
        self.disk = match &content {
            FileContent::Markdown(_, on_disk) => on_disk.clone(),
            FileContent::Text(_, on_disk) => Some(on_disk.clone()),
            _ => None,
        };
        self.has_source = matches!(content, FileContent::Text(..)) && self.can_type();
        host.ui.runtime.set_prop(NAMES.code, prop::EDITABLE, self.can_type());
        host.ui.set_visible(NAMES.edit_toggle, self.is_markdown_file && self.can_type());
        host.ui.set_text(NAMES.edit_toggle, "Edit");
        (self.is_formatted_stale, self.left_at) = (false, None);
        self.show_trouble(host);
        // A file that shows no text has nothing to look in.
        if !self.shows_text {
            self.close_find(host, false);
            self.close_go_to_line(host, false);
        }
        host.ui.set_visible(NAMES.text, self.shows_text);
        host.ui.set_visible(NAMES.asset_side, matches!(content, FileContent::Picture(..) | FileContent::Note(..)));
        host.ui.set_visible(NAMES.picture_room, matches!(content, FileContent::Picture(..)));
        host.ui.set_visible(NAMES.note, matches!(content, FileContent::Note(..)));
        host.ui.set_visible(NAMES.import_settings, matches!(content, FileContent::Picture(_, _, Some(_), _) | FileContent::Note(_, Some(_))));
        host.ui.set_visible(NAMES.picture_bar, matches!(content, FileContent::Picture(_, _, _, Some(_))));
        self.picture_play = None;
        match content {
            FileContent::Markdown(read, _) => {
                self.show_formatted(host, read);
                // One with nothing in it has nothing to read.
                if self.is_typing_due || self.disk.as_ref().is_some_and(|disk| disk.text.is_empty()) {
                    self.show_source(host, true);
                    self.is_text_focus_due = self.is_typing_due;
                }
                self.is_typing_due = false;
            }
            FileContent::Text(read, _) => {
                host.ui.set_read_text(NAMES.code, read);
                if is_preview {
                    self.show_colors(host);
                }
                self.is_text_focus_due |= std::mem::take(&mut self.is_typing_due);
            }
            FileContent::Picture(size, rgba, settings, moving) => {
                host.ui.runtime.set_prop(NAMES.picture, prop::MAX_WIDTH, Epx(size.w as f32));
                host.ui.runtime.set_prop(NAMES.picture, prop::MAX_HEIGHT, Epx(size.h as f32));
                host.ui.set_picture(NAMES.picture, size, rgba);
                self.show_import_settings(host, settings);
                // One that moves plays from its start, also after the
                // file was saved again.
                self.picture_play = moving.and_then(|outlines| picture_play::PicturePlay::of(*outlines, size));
                self.show_picture_clock(host);
            }
            FileContent::Note(words, settings) => {
                host.ui.set_text(NAMES.note, &words);
                self.show_import_settings(host, settings);
            }
        }
        if let Some(place) = self.shown_due.take().filter(|_| self.shows_text) {
            self.show_at(host, place);
        }
        self.show_place(host);
        // The file changed: the words are looked for in the text as it is now.
        self.find.look_in(host, self.searched());
    }

    /// Shows where the clock of an SVG that moves is: the slider, the
    /// time in words, and what the button does next.
    fn show_picture_clock(&mut self, host: &mut Host<AppState>) {
        let Some(play) = &self.picture_play else { return };
        host.ui.set_value(NAMES.picture_time, play.share());
        host.ui.set_text(NAMES.picture_at, &play.words());
        host.ui.set_text(NAMES.play_pause, if play.is_playing() { "Pause" } else { "Play" });
    }

    /// Draws an SVG that moves at its clock's time, and shows the clock.
    fn show_picture_now(&mut self, host: &mut Host<AppState>) {
        let Some(play) = &mut self.picture_play else { return };
        let spare: Vec<u8> = std::mem::take(&mut play.spare);
        let rgba: Vec<u8> = play.pixels(spare);
        play.spare = host.ui.set_picture(NAMES.picture, play.size(), rgba);
        self.show_picture_clock(host);
    }

    /// Runs the clock of an SVG that moves by a frame, and draws the
    /// picture when its time is another one.
    fn play_picture(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if self.picture_play.as_mut().is_some_and(|play| play.advance(turbodot::gogo::outlines::motion::Seconds(dt_sec))) {
            self.show_picture_now(host);
        }
    }

    /// Whether the file shows as its lines, which can fold or not: not one that
    /// reads as Markdown, whose words always fold, and no picture.
    fn shows_lines(&self) -> bool {
        self.shows_text && !self.is_markdown
    }

    /// Folds the lines or not as the settings say now, which another file's page
    /// may have changed, and tells the project's page whether "Wrap" has
    /// anything to do here.
    fn follow_wrap(&mut self, host: &mut Host<AppState>) {
        let wraps: bool = host.app.settings.wraps_lines;
        if std::mem::replace(&mut self.wraps_lines, wraps) != wraps {
            host.ui.runtime.set_prop(NAMES.code, prop::WRAP, wraps);
        }
        let shows_lines: bool = self.shows_lines();
        if shows_lines != self.is_wrap_offered && host.with_parent_page(|project: &mut ProjectPage, host| project.note_lines(host, project.path_here(&self.folder, &self.path), shows_lines)) {
            self.is_wrap_offered = shows_lines;
        }
    }

    /// Shows `read`, the file's text read as Markdown. Its pictures lie beside
    /// it.
    fn show_formatted(&self, host: &mut Host<AppState>, read: ReadText) {
        let folder: PathBuf = self.folder.join(folder_of(&self.path));
        host.ui.set_read_text_in(NAMES.markdown, read, &folder);
    }
}

impl Page<AppState> for FilePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Reads the file, so the pane's first frame has its words in it.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.own = host.app.claude_folder.as_deref().and_then(|claude_folder| OwnFile::of(claude_folder, &self.path));
        if self.own.is_some() || is_carried(&self.path) {
            self.show_offer_bar(host);
        }
        let wait: Duration = host.app.longest_wait_for(WAIT_FOR_FILE);
        if self.is_with_others {
            self.waits_until = Some(Instant::now() + wait);
        }
        self.follow_file(host, if self.is_with_others { Duration::ZERO } else { wait });
        // Its page is made while the window is. Not from what the disk holds
        // when something else was typed: that would show first.
        if self.is_with_others && is_gogo(&self.path) && !self.waits_for_typing {
            self.make_preview(host, true);
        }
    }

    /// Takes what a read brought, and finds the words of the find bar again in
    /// a text that changed. Keeps what was typed a moment ago.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        let wait: Duration = self.waits_until.take().map_or(Duration::ZERO, |until| until.saturating_duration_since(Instant::now()));
        self.follow_file(host, wait);
        self.follow_hidden_preview(host);
        self.find.look_again(host, self.searched());
        self.follow_ctrl(host);
        self.follow_handler(host);
        self.keep_in_time(host, dt_sec);
        self.text_zoom.apply(host.ui, &host.app.settings.zoom, &text_boxes());
        self.markdown_zoom.apply(host.ui, &host.app.settings.zoom, &markdown_boxes());
        self.follow_docs(host, dt_sec);
        self.previews.follow(host);
        self.copy.follow(host, dt_sec);
        self.follow_wrap(host);
        self.play_picture(host, dt_sec);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        if let Some(play) = &mut self.picture_play {
            play.cover(false);
        }
        self.text_zoom.apply_at_once(host.ui, &host.app.settings.zoom, &text_boxes());
        self.markdown_zoom.apply_at_once(host.ui, &host.app.settings.zoom, &markdown_boxes());
    }

    /// Another tab or another page shows in its place.
    fn covered(&mut self, host: &mut Host<AppState>) {
        self.close_words(host);
        self.save(host);
        if let Some(play) = &mut self.picture_play {
            play.cover(true);
        }
    }

    /// Another program has the keyboard.
    fn focus_lost(&mut self, host: &mut Host<AppState>) {
        self.close_words(host);
        self.save(host);
    }

    /// The window closes: the last moment to save.
    fn quitting(&mut self, host: &mut Host<AppState>) {
        self.save(host);
    }

    /// Its pane is closed: nothing of it waits to be saved any more.
    fn left(&mut self, host: &mut Host<AppState>) {
        if self.is_listed_unsaved {
            let file: UnsavedFile = self.unsaved_file();
            host.app.kept_typing.forget(&file);
            host.app.unsaved_files.retain(|unsaved| *unsaved != file);
            host.app.note_typed_gogo(&self.file(), None);
        }
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.is_reading() || self.previews.is_due() || self.copy.is_due() || self.is_hidden_preview_behind || self.keep_in_secs.is_some() || (self.shows_preview && self.docs.is_due()) || self.is_handler_due() || self.picture_play.as_ref().is_some_and(|play| play.is_moving())
    }

    /// Over a file that shows as text: Ctrl+F finds, Ctrl+H replaces, Ctrl+G
    /// goes to a line, Ctrl+S saves, Ctrl+Shift+V turns a Markdown file to its
    /// text as it is written and back. In a `.gogo` file F12 goes to where the
    /// name at the caret is written, F1 shows what the word there does, and
    /// Ctrl+Space what fits there; the list that shows hears its keys here.
    /// While the keyboard is in the docs under its page, Ctrl+F finds in them.
    /// Ctrl+F in a find bar goes on in all files of the project.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        if mods == Mods::NONE && self.key_in_words(host, key) {
            return true;
        }
        if key == Key::F(12) && mods == Mods::NONE && self.shows_text {
            return self.go_to_name_at_caret(host);
        }
        if key == Key::F(1) && mods == Mods::NONE && self.has_preview {
            self.show_preview_for_docs(host);
            self.ask_for_docs(host);
            return true;
        }
        if key == Key::F(3) && matches!(mods, Mods::NONE | Mods::SHIFT) {
            let (bar, doc) = self.find_bar(FilePage::is_in_docs(host));
            bar.step(host, doc, mods.shift);
            return bar.is_open();
        }
        let is_in_docs: bool = FilePage::is_in_docs(host);
        let (bar, doc) = self.find_bar(is_in_docs);
        if go_on_in_all_files(host, bar, doc, key, mods) {
            return true;
        }
        let Key::Char(letter) = key else { return false };
        // On a Mac, Option with Z is the letter Ω.
        if mods == Mods::ALT && matches!(letter, 'z' | 'Z' | 'Ω') && self.shows_lines() {
            let _ = host.app.set_wraps_lines(!host.app.settings.wraps_lines);
            return true;
        }
        if !mods.ctrl || mods.alt || !self.shows_text {
            return false;
        }
        match (letter.to_ascii_lowercase(), mods.shift) {
            ('f', false) => self.open_find(host, is_in_docs),
            ('h', false) => self.open_replace(host),
            ('g', false) => self.open_go_to_line(host),
            ('s', false) => {
                self.save(host);
            }
            ('v', true) if self.is_markdown_file => self.show_source(host, self.is_markdown),
            (' ', false) => return self.ask_for_words(host),
            _ => return false,
        }
        true
    }

    /// Back (Esc) closes the list of words at the caret, then "Go to line",
    /// then a find bar: the one in use first.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.close_words(host) {
            return Back::Stay;
        }
        if self.close_go_to_line(host, false) {
            return Back::Stay;
        }
        let is_in_docs: bool = FilePage::is_in_docs(host);
        if self.leave_find(host, is_in_docs) || self.leave_find(host, !is_in_docs) { Back::Stay } else { Back::Leave }
    }

    /// Gives a bar's field the keyboard once it is laid out. A picked file
    /// whose text came to show takes the keyboard (`take_keyboard`).
    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_left_at_due) {
            self.left_at = host.ui.place_at_top(NAMES.markdown);
        }
        if self.is_keyboard_due && (self.shows_text || !self.is_reading()) {
            self.take_keyboard(host);
        }
        if std::mem::take(&mut self.is_text_menu_due) {
            self.show_definition_item(host);
        }
        if std::mem::take(&mut self.is_text_focus_due) {
            host.focus(self.searched());
        }
        if let Some(go_to_line) = self.go_to_line.as_mut().filter(|go_to_line| go_to_line.is_focus_due) {
            go_to_line.is_focus_due = false;
            host.focus(NAMES.line_text);
        }
        self.find.after_layout(host, self.searched());
        offer_all_files(host, &self.find, self.searched());
        self.docs_find.after_layout(host, NAMES.docs);
        self.examples.after_layout(host);
        self.previews.after_layout(host);
        // Last: a field above may have taken the keyboard.
        self.follow_caret(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // A web page opens in the browser, a mail in the mail program:
            // TurboDot does both, and opens no other address. A file of
            // the project opens in a pane.
            Handler::LinkPressed(link) => {
                let Some(address) = host.ui.link_url(NAMES.markdown, link).map(str::to_string) else { return };
                if turbodot::is_web_or_mail(&address) {
                    return;
                }
                if let Some(path) = linked_file(&self.path, &address) {
                    self.note_jump(host, self.caret(host));
                    host.with_parent_page(|project: &mut ProjectPage, host| project.open_link_of(host, &self.folder, &path));
                }
            }
            Handler::Find => {
                let is_in_docs: bool = FilePage::is_docs(host, event.node);
                let (bar, doc) = self.find_bar(is_in_docs);
                match bar.handle(host, doc, &event) {
                    FindBarEvent::Typed if is_in_docs => self.count_docs_elsewhere(host),
                    FindBarEvent::MorePressed if is_in_docs => self.list_docs_found(host),
                    FindBarEvent::MorePressed => _ = find_in_all_files(host, self.find.words()),
                    FindBarEvent::Closed if !is_in_docs => host.ui.set_visible(NAMES.replace_bar, false),
                    _ => {}
                }
            }
            Handler::ReplaceKey => {
                if matches!(event.kind, EventKind::Key { key: Key::Enter, .. }) {
                    self.replace_one(host);
                }
            }
            // The fields' `change`: what they say was used as it was typed.
            Handler::ReplaceText | Handler::LineText => {}
            Handler::ReplacedOne => self.replace_one(host),
            Handler::ReplacedAll => self.replace_all(host),
            Handler::LineTyped => self.show_line_typed(host),
            Handler::LineKey => {
                if matches!(event.kind, EventKind::Key { key: Key::Enter, .. }) {
                    self.close_go_to_line(host, true);
                }
            }
            Handler::CodeTyped => {
                host.app.file_typing_count += 1;
                self.text_changed(host);
                self.note_typed();
            }
            // The keyboard left the text: for another tab, another pane, a
            // chat with Claude.
            Handler::CodeLeft => {
                if !self.is_mouse_on_words(host) {
                    self.close_words(host);
                    self.save(host);
                }
            }
            Handler::WordPressed(word) => self.word_pressed(host, &word),
            Handler::EditToggled => self.show_source(host, self.is_markdown),
            Handler::PlayPressed => {
                if let Some(play) = &mut self.picture_play {
                    play.press_play();
                }
                self.show_picture_now(host);
            }
            Handler::PictureTimeHeld => {
                if let Some(play) = &mut self.picture_play {
                    play.hold(true);
                }
            }
            Handler::PictureTimeLetGo => {
                if let Some(play) = &mut self.picture_play {
                    play.hold(false);
                }
            }
            Handler::PictureTimeMoved(share) => {
                if let Some(play) = &mut self.picture_play {
                    play.go_to(share);
                }
                self.show_picture_now(host);
            }
            Handler::MineKept => self.answer(host, Keep::Mine),
            Handler::TheirsTaken => self.answer(host, Keep::Theirs),
            Handler::SavedAgain => self.write_again(host),
            Handler::ChangesDropped => self.drop_changes(host),
            Handler::ChangePressed => self.change_carried(host),
            Handler::TakeBeforePressed => self.take_before(host),
            Handler::OpenOwnPressed => self.open_own(host),
            Handler::OfferPressed => self.ask_to_offer(host),
            Handler::CopyPressed => self.copy_offer(host),
            Handler::RemovePressed => self.remove_own(host),
            Handler::OfferClosed => self.show_offer_bar(host),
            // The selection of the text moved: the preview outlines the
            // boxes its line makes.
            Handler::CodeSelected => {
                self.follow_caret(host);
                if self.has_preview {
                    let line: Option<u32> = FilePage::selected_line(host);
                    host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, host| preview.show_line(host, line));
                }
            }
            Handler::NamesFound => self.take_names(host),
            Handler::DocsLinkPressed(link) => self.docs_link_pressed(host, link),
            Handler::ExampleShown(code) => self.examples.show(host, NAMES.docs_gogo_code.at(code.row).example, &code),
            Handler::CopyCode(code) => self.copy.pressed(host, event.node, &code.text),
            Handler::GogoCodeShown(code) => self.previews.show(host, NAMES.markdown_gogo_code.at(code.row).preview, &code),
            Handler::DocsHome => self.docs_home(host),
            Handler::DocsPinned(is_pinned) => self.pin_docs(host, is_pinned),
            Handler::DocsBack => self.docs_back(host),
            // An error: the settings cannot be written; the height holds for
            // this run.
            Handler::DocsSized(height) => self.docs_sized(host, height),
            Handler::NamePressed(_) => self.go_to_name_under_mouse(host),
            Handler::TextMenuOpened => {
                for item in [NAMES.word_line, NAMES.go_to_definition, NAMES.docs_of_word] {
                    host.ui.set_visible(item, self.has_preview);
                }
                // The caret goes to the mouse with the next layout.
                self.is_text_menu_due = self.has_preview;
            }
            Handler::CutText => host.platform.clipboard(ClipboardAct::Cut),
            Handler::CopyText => host.platform.clipboard(ClipboardAct::Copy),
            Handler::PasteText => host.platform.clipboard(ClipboardAct::Paste),
            Handler::GoToDefinition => _ = self.go_to_name_at_caret(host),
            Handler::DocsOfWord => {
                self.show_preview_for_docs(host);
                self.ask_for_docs(host);
            }
            Handler::TextZoomed => host.app.take_zoom(zoom_parts::TEXT, event.kind),
            Handler::MarkdownZoomed => host.app.take_zoom(zoom_parts::MARKDOWN_PREVIEW, event.kind),
            // A box was picked in the preview: its line, here or in the
            // widget's file it comes from.
            Handler::BoxPicked => {
                let mut pick: Option<BoxLine> = None;
                host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, _| pick = preview.take_pick());
                let Some(BoxLine { file, line }) = pick else { return };
                self.note_jump(host, self.caret(host));
                match file {
                    None => self.show_at(host, line),
                    Some(path) => {
                        host.with_parent_page(|project: &mut ProjectPage, host| project.open_at_of(host, &self.folder, &path, line));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_to_a_file_of_the_project() {
        let from = |link: &str| linked_file("docs/cards/Dock.md", link);
        assert_eq!(from("Tabs.md"), Some("docs/cards/Tabs.md".to_string()));
        assert_eq!(from("./Tabs.md#a-place"), Some("docs/cards/Tabs.md".to_string()));
        assert_eq!(from("../../src/main.rs#L42"), Some("src/main.rs".to_string()));
        assert_eq!(from("/README.md"), Some("README.md".to_string()));
        assert_eq!(from("my%20notes%2.md"), Some("docs/cards/my notes%2.md".to_string()));
        assert_eq!(linked_file("README.md", "docs/a.md"), Some("docs/a.md".to_string()));
        for elsewhere in ["#a-place", "", "../../../secret.txt", "https://example.com/a.md", "file:///C:/a.exe", "C:/a.exe", "\\\\server\\a.exe", "../.."] {
            assert_eq!(from(elsewhere), None, "{elsewhere}");
        }
    }

    #[test]
    fn a_size_is_said_in_words() {
        assert_eq!([1, 900, 2048, 1_300_000].map(size_in_words), ["1 byte", "900 bytes", "2 KB", "1.2 MB"]);
    }
}
