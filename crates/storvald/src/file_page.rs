//! An open file, as its pane of a project's page shows it: Markdown as it
//! reads, any other text in letters all one width, a picture fitted to the
//! pane, and of any other file what it is and how large. Picture:
//! `ui/file_page.gogo`.
//!
//! The file is only read, never written. It is read on a thread when the
//! page is made, which is when its pane first shows, and again when it
//! changes on the disk: what it says now shows with no press, and the
//! reader's place in it stays. The thread reads a text into blocks too,
//! so the window does not stop for a long one.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use turbodot::gogo::{Key, Mods, NodeId, SourceByte, Syntax, WholeSizePx};
use turbodot::prelude::*;

use crate::AppState;
use crate::offer::{Offer, OwnFile, OwnKind, names_of_person, storvald_among};
use crate::preview_page::{BoxLine, PreviewPage, is_gogo};
use crate::ai_files::path_text;
use crate::project_files::{folder_of, is_in};
use crate::project_page::ProjectPage;
use crate::sessions::stamp_now;
use crate::system_set::{carried_text, copy_to_own, is_carried, own_version, write_rules_again};
use crate::ui::file_page::{Handler, NAMES, PAGE};

/// How long a page that is made waits for its file: most are read in
/// less than a millisecond, and the pane opens with its words in it. A
/// large one, and a drive that is asleep, come a few frames later.
const WAIT_FOR_FILE: Duration = Duration::from_millis(10);

/// The largest text that shows. All of it is read into blocks, on the
/// file's thread, and its words are laid out near the view only.
const MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;

/// The largest picture file that is read.
const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;

/// How much of a file is looked at to tell text from anything else.
const LOOKED_AT_BYTES: usize = 8 * 1024;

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
    Markdown(ReadText),
    Text(ReadText),
    /// Its size, then four bytes a pixel, then how it is imported when it
    /// is in a program's `assets/` (`import_settings_text`).
    Picture(WholeSizePx, Vec<u8>, Option<ReadText>),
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

/// `bytes` as text, when they are text: UTF-8, or UTF-16 that says so in its
/// first two bytes, as Windows' own programs write it.
///
/// Needed by what a file holds, not by its name: `LICENSE` and
/// `.gitignore` have no ending that says it. A byte 0 among the first says
/// no text, as git tells the two apart.
///
/// Gotcha: letters that are no UTF-8 (a text in an old code page) show as
/// `�`.
fn text_of(bytes: Vec<u8>) -> Option<String> {
    let utf_16 = |read: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].as_chunks::<2>().0.iter().map(|pair| read(*pair)).collect::<Vec<u16>>());
    match bytes.as_slice() {
        [0xFF, 0xFE, ..] => return Some(utf_16(u16::from_le_bytes)),
        [0xFE, 0xFF, ..] => return Some(utf_16(u16::from_be_bytes)),
        _ => {}
    }
    if bytes[..bytes.len().min(LOOKED_AT_BYTES)].contains(&0) {
        return None;
    }
    let text: String = String::from_utf8(bytes).unwrap_or_else(|not_utf_8| String::from_utf8_lossy(not_utf_8.as_bytes()).into_owned());
    // A mark some programs put before UTF-8, no letter of the text.
    Some(text.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(text))
}

/// Reads the file at `path`, in the project's folder `project`, and says
/// what it holds: a Markdown text read into blocks by `markdown`, the
/// reader of the Document that shows Markdown, any other text by `code`'s,
/// a `.gogo` file's in gogo's colors.
///
/// WARNING: reads the disk, decodes pictures and reads texts into blocks:
/// call it on a thread.
pub fn read_file(project: &Path, path: &Path, markdown: &TextReader, code: &TextReader) -> FileContent {
    let note = |words: String| FileContent::Note(words, None);
    let Some(length) = std::fs::metadata(path).ok().filter(|is| is.is_file()).map(|is| is.len()) else { return note(GONE_NOTE.to_string()) };
    let ending: String = ending_of(path);
    let size: String = size_in_words(length);
    let is: String = if ending.is_empty() { size.clone() } else { format!("{} file, {size}", ending.to_uppercase()) };
    let is_picture: bool = matches!(ending.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp");
    let is_svg: bool = ending == "svg";
    let most: u64 = if is_picture { MAX_PICTURE_BYTES } else { MAX_TEXT_BYTES };
    if length > most {
        return note(format!("{is}\nToo large to show: {} at most.", size_in_words(most)));
    }
    let bytes: Vec<u8> = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(why) => return note(format!("{is}\nCan't read file: {why}")),
    };
    let settings = || import_settings_text(project, path).map(|text| markdown.read_markdown(text));
    if is_picture {
        return match turbodot::pictures::decode_picture(&bytes) {
            Ok((size, rgba)) => FileContent::Picture(size, rgba, settings()),
            Err(why) => note(format!("{is}\nCannot be shown: {why}")),
        };
    }
    if is_svg {
        return match svg_drawn(path, &bytes) {
            Ok((size, rgba)) => FileContent::Picture(size, rgba, settings()),
            Err(why) => note(format!("{is}\nCannot be shown: {}", why.to_text(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))),
        };
    }
    match text_of(bytes) {
        Some(text) if text.is_empty() => note("This file is empty.".to_string()),
        Some(text) if matches!(ending.as_str(), "md" | "markdown") => FileContent::Markdown(markdown.read_markdown(text)),
        // A `.gogo` file's words in their colors: kinds, properties,
        // values, comments.
        Some(text) if ending == "gogo" => FileContent::Text(code.read_code(text, Syntax::Gogo)),
        Some(text) => FileContent::Text(code.read_plain(text)),
        // A sound of a program's `assets/` has its import settings.
        None => FileContent::Note(format!("{is}\nStorvald does not show this kind of file."), settings()),
    }
}

/// The longer side, in pixels, an SVG opened as a file is drawn at, at
/// least: an icon of 16 shows 16 times larger.
const SVG_SHOWN_PX: f32 = 256.0;

/// The SVG `bytes` of the file at `path`, imported as a program's build
/// imports it (its `assets.toml` settings too) and drawn at its own size,
/// or larger, to `SVG_SHOWN_PX`.
///
/// Returns its size and pixels (straight RGBA), or the import's error.
fn svg_drawn(path: &Path, bytes: &[u8]) -> Result<(WholeSizePx, Vec<u8>), turbodot::gogo::Diagnostic> {
    use turbodot::import::settings::{SettingsOfFiles, SvgAs};
    let outlines = match SettingsOfFiles::default().settings_of(path) {
        Some(Err(errors)) => return Err(errors.into_iter().next().expect("an error at least")),
        Some(Ok(settings)) if settings.svg.value == SvgAs::Picture => turbodot::import::svg_kept_as_picture(bytes, &settings.picture_scales.value)?,
        _ => turbodot::import::svg_outlines(bytes)?,
    };
    let [w, h] = outlines.size;
    let scale: f32 = (SVG_SHOWN_PX / w.max(h).max(1.0)).clamp(1.0, 64.0);
    let size: WholeSizePx = WholeSizePx::new(((w * scale).round() as u32).clamp(1, 4096), ((h * scale).round() as u32).clamp(1, 4096));
    let mut rgba: Vec<u8> = turbodot::pictures::outline_pixels(&mut None, &mut None, &outlines, size.w, size.h);
    // `set_picture` takes straight color; the drawing is premultiplied.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a: u32 = u32::from(pixel[3]);
        if a != 0 && a != 255 {
            for c in &mut pixel[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Ok((size, rgba))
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

/// The places of `words` in `text`, where each starts, with no notice of
/// capitals in the letters A to Z. Empty words are found nowhere.
///
/// Needed by the find bar (Ctrl+F): a place is where a selection starts,
/// and `text` is the Document's own text, so a capital found in an
/// accented letter would move every place after it.
pub fn places_of(text: &str, words: &str) -> Vec<usize> {
    if words.is_empty() {
        return Vec::new();
    }
    let (text, words): (&[u8], &[u8]) = (text.as_bytes(), words.as_bytes());
    let mut places: Vec<usize> = Vec::new();
    let mut at: usize = 0;
    while at + words.len() <= text.len() {
        if text[at..at + words.len()].eq_ignore_ascii_case(words) {
            places.push(at);
            at += words.len();
        } else {
            at += 1;
        }
    }
    places
}

/// What the find bar (Ctrl+F) looks for, and where.
#[derive(Debug, Default)]
struct Find {
    /// The words typed; empty when none.
    words: String,
    /// Where they are in the text shown, in order.
    places: Vec<usize>,
    /// The place selected, among `places`.
    at: Option<usize>,
    /// The bar showed in this frame: its field takes the keyboard after
    /// the layout that shows it (`Host::focus`).
    is_focus_due: bool,
}

/// The page of one open file.
pub struct FilePage {
    /// The project's folder.
    folder: PathBuf,
    /// The file, from there.
    path: String,
    /// The file is to be read (again): it never was, or it changed.
    is_read_due: bool,
    /// The read that runs.
    reading: Option<Receiver<FileContent>>,
    /// A `.gogo` file's page shows beside its text (`PreviewPage`).
    has_preview: bool,
    /// The file shows as Markdown, as it reads: the find bar looks in
    /// that Document, else in the text's.
    is_markdown: bool,
    /// The file shows as text, Markdown or not: Ctrl+F has something to
    /// look in.
    shows_text: bool,
    /// The find bar's state while it shows (Ctrl+F); `None` while it does
    /// not.
    find: Option<Find>,
    /// A line to select once the text shows (`show_line`).
    line_due: Option<u32>,
    /// The file's pane was picked while its text did not show yet: the
    /// text takes the keyboard once it does (`take_keyboard`).
    is_keyboard_due: bool,
    /// The file is a rule, a fact or a skill of the person's own, for every
    /// project: one a version of Storvald can carry.
    own: Option<OwnFile>,
    /// What "Copy it there" writes, while the bar asks for it.
    offer: Option<Offer>,
}

impl FilePage {
    /// The page of the file at `path` of the project in `folder`.
    pub fn new(folder: PathBuf, path: String) -> FilePage {
        FilePage { folder, path, is_read_due: true, reading: None, has_preview: false, is_markdown: false, shows_text: false, find: None, line_due: None, is_keyboard_due: false, own: None, offer: None }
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
    /// takes it once its text does.
    ///
    /// Needed so a key goes to the file in use: after a click on a tab,
    /// the tab had the keyboard and Ctrl+F went nowhere, or to another
    /// file that kept it, whose find bar opened.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        if !self.shows_text {
            self.is_keyboard_due = true;
            return;
        }
        self.is_keyboard_due = false;
        let node: NodeId = host.ui.input.focused().unwrap_or(self.searched());
        host.focus(node);
    }

    /// The page of the file, with line `line` of its text selected and in
    /// view once it shows (`show_line`).
    pub fn at_line(mut self, line: Option<u32>) -> FilePage {
        self.line_due = line;
        self
    }

    /// Selects line `line` of the file's text, from 1, and scrolls it into
    /// view: now when the text shows, else once it does.
    ///
    /// Needed so a box picked in a `.gogo` file's page lands on the line
    /// that wrote it, in this file or in the widget's file it `uses`.
    pub fn show_line(&mut self, host: &mut Host<AppState>, line: u32) {
        if self.is_reading() {
            self.line_due = Some(line);
            return;
        }
        let Some(text) = host.ui.runtime.source_of(NAMES.code) else { return };
        let start: usize = if line <= 1 { 0 } else { text.match_indices('\n').nth(line as usize - 2).map_or(text.len(), |(at, _)| at + 1) };
        let end: usize = text[start..].find('\n').map_or(text.len(), |length| start + length);
        host.ui.runtime.select_places(NAMES.code, SourceByte(start)..SourceByte(end));
    }

    /// The line of the file's text its selection starts on, from 1.
    fn selected_line(host: &Host<AppState>) -> Option<u32> {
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
            self.is_read_due = true;
            // What the bar asks for is the text as it was.
            if self.offer.is_some() {
                self.show_offer_bar(host);
            }
        } else if is_carried(&self.path) && host.app.claude_folder.as_ref().is_some_and(|claude_folder| Path::new(key).starts_with(claude_folder)) {
            // The person made one of the same name, or took theirs away.
            self.show_offer_bar(host);
        }
        if self.has_preview {
            host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, _| preview.file_changed(key));
        }
    }

    /// Whether what shows may not be what the file holds.
    /// Whether the find bar is open (Ctrl+F, until Esc).
    pub fn is_finding(&self) -> bool {
        self.find.is_some()
    }

    pub fn is_reading(&self) -> bool {
        self.is_read_due || self.reading.is_some()
    }

    fn start_reading(&mut self, host: &mut Host<AppState>) {
        let (to_page, of_thread) = mpsc::channel();
        let (project, file): (PathBuf, PathBuf) = (self.folder.clone(), self.folder.join(&self.path));
        let (markdown, code): (TextReader, TextReader) = (host.ui.text_reader(NAMES.markdown), host.ui.text_reader(NAMES.code));
        // One of Storvald's own lies in the program, not on the disk.
        let carried: Option<String> = carried_text(&self.path);
        // An error: the OS has no thread to give. The page then hears that
        // the read ended with nothing.
        let _ = std::thread::Builder::new().name("storvald-file".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(match carried {
                Some(text) => FileContent::Markdown(markdown.read_markdown(text)),
                None => read_file(&project, &file, &markdown, &code),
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
        let content: FileContent = match reading.recv_timeout(wait) {
            Ok(content) => content,
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => FileContent::Note("This file cannot be read now.".to_string(), None),
        };
        self.reading = None;
        self.show_content(host, content);
    }

    /// The Document the find bar looks in: the one the file shows in.
    fn searched(&self) -> NodeId {
        if self.is_markdown { NAMES.markdown } else { NAMES.code }
    }

    /// Shows the find bar, with the words selected in the text in its
    /// field when they are on one line, and looks for its words.
    fn open_find(&mut self, host: &mut Host<AppState>) {
        let doc: NodeId = self.searched();
        let selected: Option<String> = host.ui.runtime.selected_source(doc).filter(|words| !words.is_empty() && !words.contains('\n')).map(str::to_string);
        if let Some(words) = &selected {
            host.ui.set_text(NAMES.find_text, words);
        }
        host.ui.set_visible(NAMES.find_bar, true);
        let find: &mut Find = self.find.get_or_insert_with(Find::default);
        find.is_focus_due = true;
        let words: String = host.ui.text_of(NAMES.find_text).unwrap_or_default().to_string();
        self.find_words(host, words);
    }

    /// Looks for `words` in the text shown and selects the first place
    /// from the selection's start on, else the first.
    fn find_words(&mut self, host: &mut Host<AppState>, words: String) {
        let doc: NodeId = self.searched();
        let Some(find) = self.find.as_mut() else { return };
        let text: &str = host.ui.runtime.source_of(doc).unwrap_or_default();
        find.places = places_of(text, &words);
        let lit: Vec<std::ops::Range<SourceByte>> = find.places.iter().map(|place| SourceByte(*place)..SourceByte(place + words.len())).collect();
        host.ui.runtime.highlight_places(doc, &lit);
        find.words = words;
        let from: usize = host.ui.runtime.selection_start(doc).map_or(0, |start| start.0);
        find.at = (!find.places.is_empty()).then(|| find.places.iter().position(|place| *place >= from).unwrap_or(0));
        self.show_found(host);
    }

    /// Goes to the next place of the find bar's words, or the one before
    /// (`is_back`), round at the ends.
    fn find_step(&mut self, host: &mut Host<AppState>, is_back: bool) {
        let Some(find) = self.find.as_mut() else { return };
        let count: usize = find.places.len();
        if count == 0 {
            return;
        }
        find.at = Some(match (find.at, is_back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(at), false) => (at + 1) % count,
            (Some(at), true) => (at + count - 1) % count,
        });
        self.show_found(host);
    }

    /// Selects the place found and says which of how many it is: "2 of
    /// 5", "No results".
    fn show_found(&mut self, host: &mut Host<AppState>) {
        let doc: NodeId = self.searched();
        let Some(find) = self.find.as_ref() else { return };
        let count: String = match find.at {
            _ if find.words.is_empty() => String::new(),
            Some(at) => format!("{} of {}", at + 1, find.places.len()),
            None => "No results".to_string(),
        };
        host.ui.set_text(NAMES.find_count, &count);
        if let Some(start) = find.at.map(|at| find.places[at]) {
            host.ui.runtime.select_places(doc, SourceByte(start)..SourceByte(start + find.words.len()));
        }
    }

    /// Hides the find bar, and the places it lit.
    fn close_find(&mut self, host: &mut Host<AppState>) {
        if self.find.take().is_some() {
            host.ui.runtime.highlight_places(self.searched(), &[]);
        }
        host.ui.set_visible(NAMES.find_bar, false);
        host.ui.set_text(NAMES.find_count, "");
    }

    /// Shows the bar over a rule, a fact or a skill for every project on the PC,
    /// as it is before a press. Over one of the person's own: "Offer to
    /// Storvald", or which of the two Claude uses when this version carries one
    /// of the same name. Over one of Storvald's: "Change it".
    fn show_offer_bar(&mut self, host: &mut Host<AppState>) {
        self.offer = None;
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
                host.with_parent_page(|project: &mut ProjectPage, host| project.open_own_file(host, path));
            }
            Err(why) => self.say_in_offer_bar(host, &format!("It could not be copied. {why}"), ""),
        }
    }

    /// Opens the person's own file that Claude uses in place of this one.
    fn open_own(&mut self, host: &mut Host<AppState>) {
        let Some(own) = host.app.claude_folder.as_deref().and_then(|claude_folder| own_version(claude_folder, &self.path)) else { return };
        host.with_parent_page(|project: &mut ProjectPage, host| project.open_own_file(host, own.path()));
    }

    /// Shows `words` in the bar over the file ("": none), and `about` beside its
    /// buttons. No button shows after it.
    fn say_in_offer_bar(&self, host: &mut Host<AppState>, words: &str, about: &str) {
        host.ui.set_visible(NAMES.offer_words, !words.is_empty());
        host.ui.set_markdown(NAMES.offer_words, words);
        host.ui.set_scroll(NAMES.offer_words, PointEpx::ZERO);
        host.ui.set_text(NAMES.offer_about, about);
        for button in [NAMES.change_it, NAMES.open_own, NAMES.offer, NAMES.copy_offer, NAMES.remove_own, NAMES.close_offer] {
            host.ui.set_visible(button, false);
        }
    }

    /// Says what offering the file does, and asks for it.
    fn ask_to_offer(&mut self, host: &mut Host<AppState>) {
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
            Err(why) => format!("It could not be copied. {why}"),
        };
        self.say_in_offer_bar(host, &words, "");
        host.ui.set_text(NAMES.close_offer, "OK");
        host.ui.set_visible(NAMES.close_offer, true);
    }

    /// Moves the person's own file out of Claude Code's folder: this version
    /// of Storvald carries one of the same name, which Claude uses again.
    fn remove_own(&mut self, host: &mut Host<AppState>) {
        let Some(own) = &self.own else { return };
        let moved: Result<PathBuf, String> = host.app.data_folder.as_deref().ok_or("Storvald has no folder of its own to keep it in.".to_string()).and_then(|data| own.remove(data, &stamp_now()));
        match moved {
            Ok(to) => {
                let is_storvalds_back: bool = own.in_place_of().is_some();
                self.own = None;
                self.is_read_due = true;
                let again: Result<(), String> = host.app.claude_folder.as_deref().map_or(Ok(()), write_rules_again);
                let words: String = match again {
                    Err(why) => format!("Moved to `{}`. Storvald's could not be written. {why}", path_text(&to)),
                    Ok(()) if is_storvalds_back => format!("Claude uses Storvald's again. Yours is now `{}`.", path_text(&to)),
                    Ok(()) => format!("Moved to `{}`.", path_text(&to)),
                };
                self.say_in_offer_bar(host, &words, "");
            }
            Err(why) => self.say_in_offer_bar(host, &format!("It could not be moved. {why}"), ""),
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

    /// Shows `content` in its box and hides the others. A `.gogo` file's
    /// text has its page beside it, made at its first show.
    fn show_content(&mut self, host: &mut Host<AppState>, content: FileContent) {
        let is_preview: bool = matches!(content, FileContent::Text(_)) && is_gogo(&self.path);
        host.ui.set_visible(NAMES.split, is_preview);
        host.ui.set_visible(NAMES.preview, is_preview);
        if is_preview && !self.has_preview {
            self.has_preview = true;
            let (folder, path): (PathBuf, String) = (self.folder.clone(), self.path.clone());
            host.nav.show_child_page(NAMES.preview, "preview", move || PreviewPage::new(folder, path));
        }
        self.is_markdown = matches!(content, FileContent::Markdown(_));
        host.ui.set_visible(NAMES.markdown, self.is_markdown);
        host.ui.set_visible(NAMES.code, matches!(content, FileContent::Text(_)));
        self.shows_text = matches!(content, FileContent::Markdown(_) | FileContent::Text(_));
        // A file that shows no text has nothing to look in.
        if !self.shows_text {
            self.close_find(host);
        }
        host.ui.set_visible(NAMES.text, self.shows_text);
        host.ui.set_visible(NAMES.asset_side, matches!(content, FileContent::Picture(..) | FileContent::Note(..)));
        host.ui.set_visible(NAMES.picture_room, matches!(content, FileContent::Picture(..)));
        host.ui.set_visible(NAMES.note, matches!(content, FileContent::Note(..)));
        host.ui.set_visible(NAMES.import_settings, matches!(content, FileContent::Picture(_, _, Some(_)) | FileContent::Note(_, Some(_))));
        match content {
            FileContent::Markdown(read) => {
                // Its pictures lie beside it.
                let folder: PathBuf = self.folder.join(folder_of(&self.path));
                host.ui.set_read_text_in(NAMES.markdown, read, &folder);
            }
            FileContent::Text(read) => {
                host.ui.set_read_text(NAMES.code, read);
                if let Some(line) = self.line_due.take() {
                    self.show_line(host, line);
                }
            }
            FileContent::Picture(size, rgba, settings) => {
                host.ui.runtime.set_prop(NAMES.picture, prop::MAX_WIDTH, Epx(size.w as f32));
                host.ui.runtime.set_prop(NAMES.picture, prop::MAX_HEIGHT, Epx(size.h as f32));
                host.ui.set_picture(NAMES.picture, size, rgba);
                self.show_import_settings(host, settings);
            }
            FileContent::Note(words, settings) => {
                host.ui.set_text(NAMES.note, &words);
                self.show_import_settings(host, settings);
            }
        }
        // A save: the words are looked for in the text as it is now.
        if let Some(words) = self.find.as_ref().map(|find| find.words.clone()) {
            self.find_words(host, words);
        }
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
        self.follow_file(host, WAIT_FOR_FILE);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.follow_file(host, Duration::ZERO);
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        self.is_reading()
    }

    /// Ctrl+F: the find bar, over a file that shows as text.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        if key != Key::Char('f') || !mods.ctrl || mods.alt || !self.shows_text {
            return false;
        }
        self.open_find(host);
        true
    }

    /// Back (Esc) closes the find bar.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.find.is_none() {
            return Back::Leave;
        }
        self.close_find(host);
        Back::Stay
    }

    /// Gives the find bar's field the keyboard once it is laid out, with
    /// its words selected: a key typed takes their place. A picked file
    /// whose text came to show takes the keyboard (`take_keyboard`).
    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if self.is_keyboard_due && self.shows_text {
            self.take_keyboard(host);
        }
        let Some(find) = self.find.as_mut().filter(|find| find.is_focus_due) else { return };
        find.is_focus_due = false;
        host.focus(NAMES.find_text);
        host.ui.input.select_all(&host.ui.page, &mut host.ui.runtime);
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
                    host.with_parent_page(|project: &mut ProjectPage, host| project.open_link(host, path));
                }
            }
            Handler::FindTyped => {
                let words: String = host.ui.text_of(NAMES.find_text).unwrap_or_default().to_string();
                self.find_words(host, words);
            }
            Handler::FindNext => self.find_step(host, false),
            Handler::FindBack => self.find_step(host, true),
            Handler::FindKey => match event.kind {
                EventKind::Key { key: Key::Enter, mods } => self.find_step(host, mods.shift),
                EventKind::Key { key: Key::Down, .. } => self.find_step(host, false),
                EventKind::Key { key: Key::Up, .. } => self.find_step(host, true),
                _ => {}
            },
            // The field's `change` (Enter on new words, the keyboard
            // leaving): the places were found as the words were typed.
            Handler::FindText => {}
            Handler::FindClosed => self.close_find(host),
            Handler::ChangePressed => self.change_carried(host),
            Handler::OpenOwnPressed => self.open_own(host),
            Handler::OfferPressed => self.ask_to_offer(host),
            Handler::CopyPressed => self.copy_offer(host),
            Handler::RemovePressed => self.remove_own(host),
            Handler::OfferClosed => self.show_offer_bar(host),
            // The selection of the text moved: the preview outlines the
            // boxes its line makes.
            Handler::CodeSelected => {
                if self.has_preview {
                    let line: Option<u32> = FilePage::selected_line(host);
                    host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, host| preview.show_line(host, line));
                }
            }
            // A box was picked in the preview: its line, here or in the
            // widget's file it comes from.
            Handler::BoxPicked => {
                let mut pick: Option<BoxLine> = None;
                host.with_child_page(NAMES.preview, |preview: &mut PreviewPage, _| pick = preview.take_pick());
                match pick {
                    Some(BoxLine { file: None, line }) => self.show_line(host, line),
                    Some(BoxLine { file: Some(path), line }) => {
                        host.with_parent_page(|project: &mut ProjectPage, host| project.open_at_line(host, path, line));
                    }
                    None => {}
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
    fn text_is_told_by_what_a_file_holds() {
        assert_eq!(text_of(b"a\tb\r\n".to_vec()), Some("a\tb\r\n".to_string()));
        assert_eq!(text_of(vec![0xEF, 0xBB, 0xBF, b'a']), Some("a".to_string()));
        assert_eq!(text_of(vec![0xFF, 0xFE, b'a', 0, 0xE9, 0]), Some("aé".to_string()));
        assert_eq!(text_of(vec![0xFE, 0xFF, 0, b'a']), Some("a".to_string()));
        assert_eq!(text_of(vec![b'a', 0xE9]), Some("a\u{FFFD}".to_string()));
        assert_eq!(text_of(vec![b'M', b'Z', 0, 1]), None);
    }

    #[test]
    fn a_size_is_said_in_words() {
        assert_eq!([1, 900, 2048, 1_300_000].map(size_in_words), ["1 byte", "900 bytes", "2 KB", "1.2 MB"]);
    }
}
