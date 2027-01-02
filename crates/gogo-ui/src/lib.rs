//! `gogo` — the UI language, pure Rust: no wgpu, no winit, no OS (the one
//! exception is a host's choice: the `hot-reload` feature reads the
//! host's page folder and starts a thread to watch it).
//! In: `.gogo` text (at build time through `build_pages`, or at runtime
//! for hot reload, `reload`), touches, the current theme/arrangement. Out: a draw
//! list. The host program supplies what gogo cannot know (`CompileOptions`,
//! `BuildOptions`). Design: `docs/gogo-design.md`.

// A deprecated item is a build error in this crate. The arena's
// index-range accessors were fenced this way first and then removed
// (todo-bugs.md B37: a range test stood in for a subtree walk four
// times; `Node::subtree_end` is a newtype only page.rs can read, the
// walks are `Page::descendants` and `Resolved::tree`). The fence stays for the
// next item that has to go: a new use fails to build, never warns.
#![deny(deprecated)]

pub mod access;
pub mod anim;
pub mod ast;
pub mod atlas;
pub mod blocks;
mod build_files;
pub(crate) mod document;
pub mod syntax;
pub mod choice;
pub mod document_text;
pub mod text_template;
pub mod color;
pub mod compile;
pub mod completion;
#[cfg(feature = "markdown")]
mod css_color;
pub mod diag;
pub mod dock;
pub mod draw;
pub mod drop_down;
pub mod font_style;
pub mod frame;
mod gap;
pub mod emit;
pub mod example;
pub mod field;
pub mod input;
pub mod layout;
pub mod lexer;
pub mod locale;
mod longer_texts;
#[cfg(feature = "markdown")]
pub mod markdown;
pub mod menu;
mod kept_numbers;
mod new_numbers;
pub mod outlines;
pub mod own_page_transitions;
pub mod own_widgets;
pub mod page;
pub mod parser;
pub mod popup;
pub mod prop;
mod placement;
pub mod reload;
pub mod repeat;
mod reshape;
pub mod rich;
mod row_window;
pub mod runtime;
mod sample_rows;
mod saved_layout;
mod scroll_bar;
pub mod sentence;
pub mod divider;
pub mod splitter;
mod tab_drag;
pub mod surface;
pub mod tabs;
pub mod title_bar;
pub mod toolbar;
pub mod tree;
pub mod units;
pub mod widget;
pub mod written;
pub mod zoom;

pub use access::{AccessAsk, AccessCaret, AccessId, AccessLine, AccessNode, AccessPoint, AccessNumber, AccessPlace, AccessRole, AccessValue, ReadAt};
pub use choice::{Choice, PickName};
pub use text_template::{BulletItem, CodeBlock, TemplateOf, TextPlace, TextTemplate};
pub use document::{ReadText, TextReader};
pub use syntax::{CodeColors, CodeWord, ColorInLine, ColorsInLine, LineState, Syntax};
pub use compile::{CompileOptions, Compiled, PlacingLine, WordLine, WordLines, compile, compile_with};
pub use diag::{Diagnostic, Severity, has_errors};
pub use drop_down::{DropDown, PickOne};
pub use draw::{ClipText, Draw, DrawnBox, DrawnShift, Fit, GradientKind, MAX_PICTURE_PART_WORDS, Mark, PictureLook, Sampling, picture_parts, Side, TextAlign, boxes_at, cut_path, draw, drawn_box, drawn_shift, drawn_turn, hit, hit_under_splitters, input_boxes, shows_itself};
pub use font_style::{FontKey, FontWeight};
pub use frame::{Frame, KeptFrame};
pub use input::{Behavior, Buttons, CapturedMouse, Claim, Cx, DeadZone, Event, EventKind, EventList, EventListIntoIter, HoverPhase, Input, Key, KeyAction, MOUSE_ID, Mods, MouseCursor, Phase, PointerSample, Tool, Touch, takes_every_button};
pub use kept_numbers::NumbersFile;
pub use new_numbers::NewNumbers;
pub use layout::{AxisStory, FixedAdvance, FoundPicture, LayoutBuffers, ParentRoom, SizeStory, SizeWhy, StackLine, TextMeasure, layout, layout_into, size_story};
pub use locale::{KeyName, Keys, Locale};
pub use own_page_transitions::OwnPageTransition;
pub use runtime::{AnimName, PageTransitionName, ArrangementName, WidgetAnimName, WidgetArrangementName, HandlerName, HasAnims, HasArrangements, TextStyleName, ThemeName};
pub use page::{ArrangementId, BASE, BEHAVIOR_SLOTS, ChildPageBox, ChildPageName, WidgetArrangements, BUILTIN_BEHAVIORS, BehaviorSpec, ImageKey, ImageSlice, Images, Kind, KeyId, KEYS_ARROWS, KEYS_ENTER, KEYS_HOME_END, KEYS_SPACE, NO_IMAGE, NO_KEY, NO_NODE, NO_STR, NodeId, NodeName, Orientation, Page, Payload, PropKey, Color_Straight_Srgb_4xU8_RGBA, RichId, ScreenClass, Sentence, StaticPage, StyleFormat, StrId, TextPart, TextThemeDef, Value, Visibility};
pub use sentence::{SentenceError, SentenceMarks, SentencePiece, check_translation, read_sentence};
pub use anim::{Easing, Finish, Motion, MotionSetting, MotionSettings, OsMotion, PageTransitionTuning};
pub use saved_layout::{SavedBox, SavedLayout, SavedPart, SavedWindow};
pub use runtime::{EditError, ItemKey, Resolved, RowAtTop, Runtime, resolve, resolve_animated};
pub use menu::{MenuInfo, MenuKeys};
pub use popup::{PopupAlign, PopupSide};
pub use repeat::{RepeatName, RepeatNames, RowNames};
pub use tabs::{TabName, TabsName};
pub use blocks::{BlockKind, Blocks, PictureBox, SourceByte, TaskLook};
pub use rich::{FormatId, LineBox, LinkId, RichStr, RichText, Tap, TaskMark, TaskToggle, TextFormat, TextRun, picture_box_size};
pub use zoom::ZoomBy;
pub use tab_drag::{DragLabel, DragPlate};
pub use surface::{CommandSurface, GpuSurface, PictureSurface, SurfaceAsk, SurfaceCommands, SurfaceDraw, SurfacesOf};
pub use units::{Dp, EdgesEpx, EdgesPx, Epx, EpxPerDp, FINGER_MPX_PER_DP, Mpx, MpxPerPx, PointEpx, PointPx, Px, PxPerDp, PxPerEpx, RectEpx, RectPx, SizeDp, SizeEpx, SizePx, WholeSizePx};
pub use completion::{Completion, CompletionSort, Completions, FileSort, GogoWord, WordAt, WordSort};
pub use written::{ColorNames, LeadsTo, NameInText, WrittenNames, name_in_line};
/// As `Runtime::find_words` finds them in a page, for a text that shows in
/// none.
pub use gogo_edit::find_any_case;
pub use widget::{Rows, Signals, Widget, WidgetCx, WidgetEvent, WidgetSet, WidgetShape};

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use build_files::{Fences, ImportedFiles, Texts, plain_path};
pub use build_files::write_if_other;
use kept_numbers::{Kept, KeptPage, numbers_text};

/// Compiles one `.gogo` file; `uses` paths resolve relative to it.
pub fn compile_file(path: &Path) -> Result<Compiled, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir: PathBuf = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let loader = move |rel: &str| std::fs::read_to_string(dir.join(rel)).ok();
    Ok(compile(&source, &loader))
}

/// A file is a page when a `View`/`Panel` root opens a line at column 0;
/// fragment files (themes, widgets) and test fixtures with another root
/// are skipped with a note.
/// Every file a `.gogo` under `dir` (any depth) points at with
/// `uses "…"`, canonicalized. Needed to aim the not-a-page warning: a
/// rootless file someone `uses` is a widget/style library compiled
/// INTO its users — fine, and silent; a rootless file NOBODY uses is
/// the case worth a shout (a dead file, or a new page whose root line
/// is wrong — the build would otherwise drop that page with a green
/// result).
fn used_files(dir: &Path, texts: &Texts) -> Vec<PathBuf> {
    // Most pages use the same few.
    let mut used: BTreeSet<PathBuf> = BTreeSet::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "gogo") {
                let Ok(text) = texts.of(&p) else { continue };
                let names = text.lines().filter_map(|line| line.trim().strip_prefix("uses ")?.trim().strip_prefix('"')?.split('"').next());
                used.extend(names.map(|rel| d.join(rel)));
            }
        }
    }
    used.iter().filter_map(|path| path.canonicalize().ok()).collect()
}

/// How an error about the asset `key` starts: the line of the first of `files`
/// that names it. Empty when none does, as for an asset that code names.
fn place_of_asset(key: &str, files: &[PathBuf]) -> String {
    // A theme writes a path without quotes around all of it: `res://a.png` is
    // not `res://a.png.bak`.
    let is_named = |line: &str| line.match_indices(key).any(|(at, _)| !line[at + key.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '.'));
    let line_in = |file: &PathBuf| std::fs::read_to_string(file).ok()?.lines().position(is_named);
    files.iter().find_map(|file| Some(format!("{}:{}: error: ", file.display().to_string().trim_start_matches("\\\\?\\"), line_in(file)? + 1))).unwrap_or_default()
}

/// True when a file is a page: a root (`View`, `Panel`) or a `page` block
/// starts one of its lines.
fn is_page(source: &str) -> bool {
    source.lines().any(|l| ["View", "Panel", "page"].iter().any(|word| l == *word || l.strip_prefix(word).is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('{'))))
}

/// What `build_pages` needs from the host beyond the folders.
#[derive(Clone, Copy)]
pub struct BuildOptions<'a> {
    /// The folder `res://` resolves against: `source="res://x/y.png"` =
    /// `res_root/x/y.png` (the scheme is gogo's, required on every asset
    /// path — G0071). A missing file fails the build.
    pub res_root: &'a Path,
    /// The face of a text that names no font: the first named font whose key
    /// contains this text goes first in `FONTS`. `None` = the font that most
    /// pages have in their `theme { font = … }`, of a family its regular
    /// file; with no such page, the first font in key order.
    pub default_font: Option<&'a str>,
    /// A marker file name: a folder holding one (or any folder above it,
    /// under `res_root`) is fenced off — a page naming an asset inside it
    /// is a build ERROR, so unshipped art is never embedded silently.
    /// `None` = no fence. Default `Some(".ignore")`.
    pub ignore_marker: Option<&'a str>,
    /// Passed to every page's compile.
    pub compile: CompileOptions<'a>,
    /// Keys CODE looks up at runtime that no page may declare — (name,
    /// English), joined to `KEYS` AFTER every page compiled: a page's
    /// English for the same key wins without a word (the page literal is
    /// what the shipped screen showed; this list is the translators'
    /// reference text). Needed for captions that come from data tables (a
    /// filter's property and preset names), which are translatable only as
    /// keys.
    pub runtime_keys: &'a [(&'a str, &'a str)],
    /// `res://` images CODE shows (`gogo_image!("res://…")` sites the
    /// host's build.rs scanned): they join the ONE image table — the same
    /// `ImageKey` space and embed as a page's `source=` — and the
    /// generated `code_image(path)` hands a site its key. One registry:
    /// a PNG a page also names is embedded and decoded once.
    pub code_images: &'a [&'a str],
    /// Path built file reaches gogo by. Default `::gogo_ui`: program has
    /// gogo-ui among its own dependencies.
    ///
    /// Needed for program that takes gogo through another crate: that
    /// crate hands gogo on under its own name (`engine::gogo`), and
    /// `gogo_ui::` alone names a crate the program does not have.
    pub gogo_path: &'a str,
    /// How the built file names each file it embeds. Default
    /// `EmbedPaths::Absolute`.
    pub embed_paths: EmbedPaths,
    /// Turns a picture's file into what the program carries, for a file
    /// gogo does not carry as it is: an SVG becomes outlines
    /// (`outlines`). Called with each picture file a page names; `None`
    /// carries the file as it is. Default: none, and a page that names an
    /// `.svg` fails the build.
    ///
    /// Needed because the import is the host's (TurboDot's, with its
    /// `import` feature): gogo draws outlines, and reads no SVG.
    pub import: Option<&'a PictureImport<'a>>,
    /// A number that is another one once `import` would make something else of
    /// the same file: of its settings, and of its own code. With it a build
    /// imports only the SVGs that changed since the last one. Default `None`:
    /// all of them, each time.
    ///
    /// Needed because the imports of a program's icons can take longer than all
    /// its pages, and a save of a page while the program runs live waits for
    /// both.
    pub import_version: Option<u64>,
    /// Assets the program's code names by Rust names: each `(name,
    /// asset)`, `name` a path of modules and a constant
    /// (`icons::FOLDER_OPEN`). A picture joins the picture table as
    /// `code_images` do; other files are embedded as bytes. The built file
    /// gets `pub mod assets { pub mod icons { pub const FOLDER_OPEN:
    /// ImageKey = …; } }`, a sound `pub static NAME: &[u8]`.
    ///
    /// Needed so code names an asset by a name the compiler checks: a
    /// renamed or misspelled file is a build error where code names it,
    /// not an empty place on the screen. The host picks the files and
    /// their names (TurboDot: every picture and sound under `assets/`).
    pub asset_names: &'a [(String, AssetName)],
    /// The file this build keeps the numbers of its pictures, slices and
    /// texts in, for a build after it that a running program gets. Default:
    /// none.
    pub numbers: Option<NumbersFile<'a>>,
}

/// What a build calls with each picture file a page names
/// (`BuildOptions::import`): `None` carries the file as it is, else the
/// bytes to carry, or why the file can't be carried.
pub type PictureImport<'a> = dyn Fn(&Path) -> Option<Result<Vec<u8>, Diagnostic>> + 'a;

/// An asset a Rust name stands for (`BuildOptions::asset_names`), by its
/// `res://` path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssetName {
    /// A picture: the name is its `ImageKey`.
    Picture(String),
    /// Any other file: the name is its bytes.
    Bytes(String),
}

impl<'a> BuildOptions<'a> {
    /// The defaults with `res_root` set: `.ignore` fence, no default
    /// font, no host options, files named by their full paths.
    pub fn new(res_root: &'a Path) -> Self {
        BuildOptions { res_root, default_font: None, ignore_marker: Some(".ignore"), compile: CompileOptions::default(), runtime_keys: &[], code_images: &[], gogo_path: "::gogo_ui", embed_paths: EmbedPaths::Absolute, import: None, import_version: None, asset_names: &[], numbers: None }
    }
}

/// `pub mod assets`: a module for each folder of `named` (each `(name,
/// res path, item)`, `name` as `icons::FOLDER_OPEN`, `item` its line with
/// `{}` where the name goes), an item for each asset.
fn emit_asset_names(named: &[(&str, &str, String)]) -> String {
    let mut sorted: Vec<(Vec<&str>, &str, &str, &str)> = named.iter().map(|(name, path, item)| {
        let mut parts: Vec<&str> = name.split("::").collect();
        let last: &str = parts.pop().unwrap_or("");
        (parts, last, *path, item.as_str())
    }).collect();
    sorted.sort();
    let mut out: String = String::from("/// The program's assets by name, one module for each folder: `assets::icons::FOLDER_OPEN` is `res://assets/icons/folder-open.svg`. A renamed or deleted file is a build error where code names it.\n#[allow(dead_code)]\npub mod assets {\n    #[allow(unused_imports)]\n    use super::gogo_ui;\n");
    let mut open: Vec<&str> = Vec::new();
    for (modules, name, path, item) in &sorted {
        let same: usize = open.iter().zip(modules.iter()).take_while(|(a, b)| a == b).count();
        while open.len() > same {
            open.pop();
            out.push_str(&format!("{}}}\n", "    ".repeat(open.len() + 1)));
        }
        for module in &modules[same..] {
            let indent: String = "    ".repeat(open.len() + 2);
            out.push_str(&format!("{}pub mod {module} {{\n{indent}#[allow(unused_imports)]\n{indent}use super::gogo_ui;\n", "    ".repeat(open.len() + 1)));
            open.push(module);
        }
        let indent: String = "    ".repeat(open.len() + 1);
        out.push_str(&format!("{indent}/// `{path}`\n{indent}pub {}\n", item.replacen("{}", name, 1)));
    }
    while !open.is_empty() {
        open.pop();
        out.push_str(&format!("{}}}\n", "    ".repeat(open.len() + 1)));
    }
    out.push_str("}\n\n");
    out
}

/// How a built file names the files it embeds (`BuildOptions::embed_paths`):
/// each font and picture a page names goes in through `include_bytes!`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedPaths {
    /// Each file's full path on the PC that built it: for a file a build
    /// script writes again at every build.
    Absolute,
    /// Each file's path from the folder of the crate that includes the
    /// built file (`CARGO_MANIFEST_DIR`), which must be `res_root`.
    ///
    /// Needed for a built file that is checked in: it reads the same on
    /// every PC, and in the crate's package.
    FromCrate,
}

/// `compile_file` with the host's options.
pub fn compile_file_with(path: &Path, options: CompileOptions<'_>) -> Result<Compiled, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir: PathBuf = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let loader = move |rel: &str| std::fs::read_to_string(dir.join(rel)).ok();
    let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(compile_with(&source, &loader, CompileOptions { source_name: &name, ..options }))
}

/// For `build.rs`: compiles every `*.gogo` in `dir` into one Rust file at
/// `out` (one `pub mod <file stem>` each), plus `PAGES` (name → page), the
/// translation keys (`KEYS`, `enum Key` — one table for every page, see
/// `emit::emit_keys`) and the asset tables: every image/font path a page
/// names, embedded from `options.res_root`. Errors are returned as one
/// string for `panic!` — a bad page fails the build with file:line.
/// The built-in edit bar's source (`edit_bar.gogo`, embedded) —
/// `build_pages` compiles it into every app as module `gogo_edit_bar`,
/// so a host composes the bar as a page (see the file's header).
pub const EDIT_BAR_GOGO: &str = include_str!("edit_bar.gogo");
/// The module/page name `build_pages` gives the built-in edit bar.
pub const EDIT_BAR_MODULE: &str = "gogo_edit_bar";

pub fn build_pages(dir: &Path, out: &Path, options: BuildOptions<'_>) -> Result<(), String> {
    let source: String = pages_source(dir, out, options)?;
    std::fs::write(out, source).map_err(|e| format!("{}: {e}", out.display()))
}

/// `build_pages` for a host that adds to the file: returns its text, and does
/// not write it. `out`: where the text goes, for the files beside it.
pub fn pages_source(dir: &Path, out: &Path, options: BuildOptions<'_>) -> Result<String, String> {
    let res_root: &Path = options.res_root;
    // Beside the pages: long documents take as long as they do.
    #[cfg(feature = "markdown")]
    let in_markdown = {
        let (root, marker) = (res_root.to_path_buf(), options.ignore_marker.map(str::to_string));
        std::thread::spawn(move || markdown_pictures(&root, marker.as_deref()))
    };
    // One key table for the whole build (`options.compile.keys` from the
    // host is honored; else this one).
    let kept: Option<String> = options.numbers.filter(|numbers| numbers.is_program_running).and_then(|numbers| std::fs::read_to_string(numbers.path).ok());
    let mut kept: Kept = Kept::of(&kept.unwrap_or_default());
    let own_keys = std::cell::RefCell::new(std::mem::take(&mut kept.keys));
    // One image table too: `source=` paths are one `ImageKey` space.
    let own_images = std::cell::RefCell::new(std::mem::take(&mut kept.images));
    let mut options = options;
    if options.compile.keys.is_none() {
        options.compile.keys = Some(&own_keys);
    }
    if options.compile.images.is_none() {
        options.compile.images = Some(&own_images);
    }
    // What an `atlas` line reads (its picture's header, a packer's JSON):
    // a `res://` file under the resource root, refused under an `.ignore`
    // fence like every embedded asset.
    let fences: Fences<'_> = Fences::new(res_root, options.ignore_marker);
    let read_asset = |key: &str| -> Result<Vec<u8>, String> {
        let rel = key.strip_prefix("res://").ok_or_else(|| format!("`{key}` is not a `res://` path"))?;
        let file = res_root.join(rel);
        if let Some(ignore) = file.canonicalize().ok().and_then(|full| fences.above(&full)) {
            return Err(format!("it sits under {} — delete the marker to ship that folder", ignore.display()));
        }
        std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))
    };
    let compile_options: CompileOptions<'_> = CompileOptions { assets: options.compile.assets.or(Some(&read_asset)), ..options.compile };
    let texts = Texts::default();
    let used: Vec<PathBuf> = used_files(dir, &texts);
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map(|x| x == "gogo").unwrap_or(false)).collect();
    entries.sort();
    let mut source = String::from("// Generated by gogo_ui::build_pages — do not edit.\n");
    // Every `gogo_ui::` below, and in each module through
    // `use super::gogo_ui`, is this one name.
    source.push_str(&format!("#[allow(unused_imports)]\nuse {} as gogo_ui;\n", options.gogo_path));
    let mut errors = String::new();
    let mut modules: Vec<String> = Vec::new();
    let mut fonts: Vec<String> = Vec::new();
    // The font of each page's theme, for the pages that have one.
    let mut theme_fonts: Vec<String> = Vec::new();
    // Every compiled page, for the build-wide `<Widget>Names` structs.
    let mut compiled_pages: Vec<(String, Page)> = Vec::new();
    // Each page's module with the signals its `page` block declares.
    let mut page_signals: Vec<(String, Vec<compile::SignalDecl>)> = Vec::new();
    // Every widget a compile declared, with its code and its signals.
    let mut widgets: Vec<compile::WidgetInfo> = Vec::new();
    // (module, compiled page, path) to emit once every page compiled.
    let mut to_emit: Vec<(String, std::path::PathBuf)> = Vec::new();
    // For each compiled page, the file each of its `page_transition`
    // blocks is written in.
    let mut transition_files: Vec<Vec<String>> = Vec::new();
    // Every page with its file, the files it `uses` and what they all say:
    // the `BUILD` table a hot reload compares the files with.
    let mut built: Vec<emit::BuiltPageRow> = Vec::new();
    // Each Image line no anim plays, with the file it is in: a warning
    // once the import says its picture moves.
    let mut unplayed_pictures: Vec<(std::path::PathBuf, compile::UnplayedPicture)> = Vec::new();
    // Each part of a picture that a page names, with the file that names
    // it: a warning once the import says the picture has no such part.
    let mut named_parts: Vec<(std::path::PathBuf, compile::NamedPart)> = Vec::new();
    for path in &entries {
        let module = path.file_stem().and_then(|s| s.to_str()).unwrap_or("page").replace('-', "_");
        let text: std::rc::Rc<str> = texts.of(path)?;
        if !is_page(&text) {
            // A widget/style library (something `uses` it): compiled
            // into its users, no standalone page to emit — quiet.
            let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
            if !used.contains(&canon) {
                println!("cargo:warning={}: file is unused and not a View/Panel page — point a page at it with `uses \"{}\"`, give it a View/Panel root to make it a page, or delete it", path.display(), path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
            }
            continue;
        }
        let file: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text_of = |used: &str| texts.of(&dir.join(used)).ok();
        let compiled = compile_with(&text, &|used: &str| Some(text_of(used)?.to_string()), CompileOptions { source_name: &file, ..compile_options });
        {
            let mut stamp = reload::TextStamp::of(&text);
            for used in &compiled.uses {
                stamp.used(used, text_of(used).as_deref());
            }
            built.push(emit::BuiltPageRow { module: module.clone(), file, uses: compiled.uses.clone(), text: stamp.finish() });
        }
        // Fonts: every `res://` string naming one (G0071 makes the scheme
        // mandatory, so a label whose TEXT ends in ".ttf" never reaches
        // the embed table). Images come from the shared `Images` table —
        // the compiler interns every `source=` there.
        for s in &compiled.page.strings {
            let s: &str = s;
            if !s.starts_with("res://") {
                continue;
            }
            let lower = s.to_ascii_lowercase();
            if compile::FONT_EXTS.iter().any(|e| lower.ends_with(e)) && !fonts.iter().any(|f| f == s) {
                fonts.push(s.to_string());
            }
        }
        theme_fonts.extend(compiled.page.theme_font_file().map(str::to_string));
        modules.push(module.clone());
        for unplayed in &compiled.unplayed_pictures {
            let in_file: std::path::PathBuf = if unplayed.file.is_empty() { path.to_path_buf() } else { dir.join(&unplayed.file) };
            unplayed_pictures.push((in_file, unplayed.clone()));
        }
        for named in &compiled.named_parts {
            let in_file: std::path::PathBuf = if named.file.is_empty() { path.to_path_buf() } else { dir.join(&named.file) };
            named_parts.push((in_file, named.clone()));
        }
        for d in &compiled.diags {
            // A line of a `uses` file is named with that file.
            let in_file: std::path::PathBuf = if d.file.is_empty() { path.to_path_buf() } else { dir.join(&d.file) };
            let line: String = format!("{}\n", Diagnostic { file: in_file.display().to_string(), ..d.clone() }.to_text(""));
            if d.severity == Severity::Error {
                errors.push_str(&line);
            } else {
                println!("cargo:warning={}", line.trim_end());
            }
        }
        println!("cargo:rerun-if-changed={}", path.display());
        for info in &compiled.widgets {
            match widgets.iter().find(|w| w.name == info.name) {
                None => widgets.push(info.clone()),
                // Two files declaring one name differently: one enum per
                // widget could not stand for both.
                Some(have) if have.is_own != info.is_own => errors.push_str(&format!("{}: `{}` is a widget of your own here, and gogo's own on another page, which does not read your file — write `uses` there too, or rename yours\n", path.display(), info.name)),
                Some(have) if have != info => errors.push_str(&format!("{}: widget `{}` is declared here unlike another file's `{}` (its `code` or `signal` line) — one name, one widget: rename one\n", path.display(), info.name, info.name)),
                Some(_) => {}
            }
        }
        to_emit.push((module.clone(), path.clone()));
        page_signals.push((module.clone(), compiled.page_signals));
        transition_files.push(compiled.page_transition_files);
        compiled_pages.push((module, compiled.page));
    }
    // The built-in edit bar page, compiled with the app's key table so
    // its labels join the app's translation keys (`cut`, `copy`,
    // `paste`, `selectAll`) — an app page never has to author it.
    {
        let compiled = compile_with(EDIT_BAR_GOGO, &|_: &str| None::<String>, CompileOptions { source_name: "edit_bar.gogo (built-in)", ..compile_options });
        for d in &compiled.diags {
            let line: String = format!("{}\n", d.to_text("edit_bar.gogo (built-in)"));
            if d.severity == Severity::Error {
                errors.push_str(&line);
            } else {
                println!("cargo:warning={}", line.trim_end());
            }
        }
        modules.push(EDIT_BAR_MODULE.to_string());
        // The edit bar's text is inside gogo: it has no file to follow.
        built.push(emit::BuiltPageRow { module: EDIT_BAR_MODULE.to_string(), file: String::new(), uses: Vec::new(), text: 0 });
        transition_files.push(Vec::new());
        compiled_pages.push((EDIT_BAR_MODULE.to_string(), compiled.page));
    }
    // A box flies between two pages that carry one label: a label only
    // one page carries pairs with nothing, and its box never flies.
    {
        let mut carried: Vec<(&str, usize, &str)> = Vec::new();
        let mut labels: Vec<page::StrId> = Vec::new();
        for (module, page) in &compiled_pages {
            page.page_shared_labels(&mut labels);
            for label in &labels {
                let name: &str = page.str(*label);
                match carried.iter_mut().find(|(carried, _, _)| *carried == name) {
                    Some((_, pages, _)) => *pages += 1,
                    None => carried.push((name, 1, module)),
                }
            }
        }
        for (label, _, module) in carried.iter().filter(|(_, pages, _)| *pages == 1) {
            let shown: String = to_emit.iter().find(|(m, _)| m == module).map_or(module.to_string(), |(_, path)| path.display().to_string());
            errors.push_str(&format!("{shown}: `page_shared_as={label}` is on this page only. A box flies between two pages that carry the same label: write `page_shared_as={label}` on a box of the other page too, or take it out here\n"));
        }
    }
    // Every page's code, now that every widget's code and signals are known.
    widgets.sort_by(|a, b| a.name.cmp(&b.name));
    let code: emit::WidgetCode<'_> = emit::WidgetCode { widgets: &widgets };
    let mut kept_pages: Vec<(String, KeptPage)> = match options.numbers {
        Some(_) => compiled_pages.iter().map(|(module, page)| (module.clone(), kept.numbers_of(module, page))).collect(),
        None => Vec::new(),
    };
    let emitted: Vec<Result<String, String>> = emit_side_by_side(&mut compiled_pages, &mut kept_pages, &code, &page_signals, &transition_files);
    for ((module, _), emitted) in compiled_pages.iter().zip(emitted) {
        let shown: String = match to_emit.iter().find(|(m, _)| m == module) {
            Some((_, path)) => path.display().to_string(),
            None => "edit_bar.gogo (built-in)".to_string(),
        };
        match emitted {
            Ok(text) => source.push_str(&text),
            Err(e) => errors.push_str(&format!("{shown}: {e}")),
        }
        source.push('\n');
    }
    // One module for each file that writes `page_transition` blocks and
    // is no page: `enum PageTransition` of its blocks. Code names a block
    // by it on every page that uses the file. A page's own blocks are in
    // the page's module.
    {
        let mut files: Vec<(&str, Vec<&str>)> = Vec::new();
        for ((_, page), of_blocks) in compiled_pages.iter().zip(&transition_files) {
            // One of gogo's own is in no file of the program: it has no
            // module, and code names it by `OwnPageTransition`.
            for (block, file) in page.page_transitions.iter().zip(of_blocks).filter(|(_, file)| !file.is_empty() && !own_widgets::is_own_file(file)) {
                let name: &str = page.str(block.name);
                match files.iter_mut().find(|(known, _)| *known == file.as_str()) {
                    Some((_, names)) if !names.contains(&name) => names.push(name),
                    Some(_) => {}
                    None => files.push((file.as_str(), vec![name])),
                }
            }
        }
        for (file, names) in &files {
            let module: String = file.strip_suffix(".gogo").unwrap_or(file).chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '_' }).collect();
            // A page that another page uses: its module has the enum.
            if to_emit.iter().any(|(_, path)| path.as_path() == dir.join(file).as_path()) {
                continue;
            }
            if modules.contains(&module) {
                errors.push_str(&format!("{}: its `page_transition` blocks go into module `{module}`, which is a page's — rename the file or the page\n", dir.join(file).display()));
                continue;
            }
            match emit::page_transition_enum(names) {
                Ok(code) => source.push_str(&format!("/// The `page_transition` blocks of `{file}`.\n#[allow(unused_imports, clippy::all)]\npub mod {module} {{\n    use super::gogo_ui;\n\n{code}}}\n\n")),
                Err(e) => errors.push_str(&format!("{}: {e}", dir.join(file).display())),
            }
        }
    }
    // One `<Widget>Names` struct per widget the build instances.
    {
        let pages: Vec<(&str, &Page)> = compiled_pages.iter().map(|(m, p)| (m.as_str(), p)).collect();
        let own: Vec<&str> = widgets.iter().filter(|widget| widget.is_own).map(|widget| widget.name.as_str()).collect();
        match emit::emit_widget_names(&pages, &own) {
            Ok(code) => source.push_str(&code),
            Err(e) => errors.push_str(&e),
        }
        match emit::emit_widget_code(&pages, &code) {
            Ok(code) => source.push_str(&code),
            Err(e) => errors.push_str(&e),
        }
    }
    // Every page by file stem, for a `--page <stem>` pick at runtime.
    source.push_str("/// (file stem, page) for every page in `ui/`.\npub static PAGES: &[(&str, &gogo_ui::page::StaticPage)] = &[\n");
    for m in &modules {
        source.push_str(&format!("    ({m:?}, &{m}::PAGE),\n"));
    }
    source.push_str("];\n\n");
    // Whether any page has a `Surface draw=gpu, depth=true`: a host makes
    // a depth buffer for its frames when one has, and none otherwise.
    let has_depth_surface: bool = compiled_pages.iter().any(|(_, page)| page.has_depth_surface());
    source.push_str(&format!("/// True when a page of this build has a `Surface draw=gpu, depth=true`: the host gives every frame a depth buffer and makes its renderer with the depth format. False: no depth buffer is made.\npub const HAS_DEPTH_SURFACE: bool = {has_depth_surface};\n\n"));
    // The translation keys every page named, as code — after the runtime
    // keys join (a page's English stands where both name a key).
    {
        for (name, english) in options.runtime_keys {
            let _ = options.compile.keys.expect("set above").borrow_mut().intern(name, english, "runtime");
        }
        let keys = options.compile.keys.expect("set above").borrow();
        match emit::emit_keys(&keys) {
            Ok(code) => source.push_str(&code),
            Err(e) => errors.push_str(&e),
        }
    }
    // An asset's file: the `res://` path resolved against `res_root` and
    // checked, as the path `include_bytes!` takes
    // (`BuildOptions::embed_paths`).
    let place = |key: &str| -> String { place_of_asset(key, &[entries.as_slice(), used.as_slice()].concat()) };
    let asset_file = |key: &str| -> Result<String, String> {
        let rel = key.strip_prefix("res://").unwrap_or(key);
        let file = res_root.join(rel);
        if !file.is_file() {
            // The file that is made next is the one to build again for.
            println!("cargo:rerun-if-changed={}", file.display());
            return Err(format!("{}asset `{key}` not found: there is no file at {}\n", place(key), file.display()));
        }
        let full: PathBuf = file.canonicalize().unwrap_or(file);
        // The fence (`BuildOptions::ignore_marker`): only named assets
        // embed anyway, so a fenced asset is an ERROR on the page that
        // names it — the marker says "not yet"; a silent embed would ship
        // art nobody decided on.
        if let Some(ignore) = fences.above(&full) {
            return Err(format!("{}asset `{key}` sits under {} — delete the marker to ship that folder\n", place(key), ignore.display()));
        }
        Ok(match options.embed_paths {
            EmbedPaths::Absolute => format!("{:?}", plain_path(&full)),
            EmbedPaths::FromCrate => format!("concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?})", format!("/{rel}")),
        })
    };
    // The font table: the key is the path as the file wrote it; the
    // default face first (the first entry is what text falls back to).
    // By name alone a program with a bold file would show each text that
    // names no font in it: "Body-Bold" comes before "Body-Regular".
    fonts.sort();
    fonts.sort_by_key(|font| std::cmp::Reverse(theme_fonts.iter().filter(|theme_font| *theme_font == font).count()));
    if let Some(name) = options.default_font {
        fonts.sort_by_key(|f| !f.contains(name));
    }
    // A `static`, not a `const`: a const is copied into every crate that
    // names it, and with it the bytes of every file it points at. A
    // program that named `IMAGES` from four crates held each of its
    // pictures four times.
    source.push_str("/// (key, TTF bytes) for every font a page names; the first is the default face. A `static`: the program holds each font's bytes once, however many crates name this.\npub static FONTS: &[(&str, &[u8])] = &[\n");
    for key in &fonts {
        match asset_file(key) {
            Ok(path) => source.push_str(&format!("    ({key:?}, include_bytes!({path})),\n")),
            Err(e) => errors.push_str(&e),
        }
    }
    source.push_str("];\n\n");
    // Code images (`gogo_image!` sites) join the table after the pages: a
    // path a page named keeps its id, a new one takes the next.
    for path in options.code_images {
        if !path.starts_with("res://") {
            errors.push_str(&format!("gogo_image!({path:?}): a code image is a `res://` asset path\n"));
            continue;
        }
        let mut images = options.compile.images.expect("set above").borrow_mut();
        let key = images.intern(path);
        images.release_lines.push((key, false)); // a code site never says `release=unused`
    }
    // Pictures code names by Rust names: in the table as code images are.
    for path in options.asset_names.iter().filter_map(|(_, asset)| match asset {
        AssetName::Picture(path) => Some(path),
        AssetName::Bytes(_) => None,
    }) {
        let mut images = options.compile.images.expect("set above").borrow_mut();
        let key = images.intern(path);
        images.release_lines.push((key, false)); // code never says `release=unused`
    }
    // The build's pictures a Markdown file under the resource root names
    // (`![words](res://…)`) join the table too: code shows the file
    // (`set_markdown`), and its pictures show in the file's first frame.
    #[cfg(feature = "markdown")]
    for (path, file) in in_markdown.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)) {
        let rel: &str = path.strip_prefix("res://").unwrap_or(&path);
        if !res_root.join(rel).is_file() {
            println!("cargo:rerun-if-changed={}", res_root.join(rel).display());
            errors.push_str(&format!("{}asset `{path}` not found: there is no file at {}\n", place_of_asset(&path, &[file]), res_root.join(rel).display()));
            continue;
        }
        let mut images = options.compile.images.expect("set above").borrow_mut();
        let key = images.intern(&path);
        images.release_lines.push((key, false)); // a Markdown file never says `release=unused`
    }
    // The image table, dense by `ImageKey`: every path a `source=` named,
    // with the file's bytes for a `res://` asset and `None` for a picture
    // the host shows at runtime (`preview://brush`).
    {
        let images = options.compile.images.expect("set above").borrow();
        let mut imported: ImportedFiles<'_> = ImportedFiles::beside(out, &options);
        source.push_str("/// (path, encoded bytes) for every image a page names, by `ImageKey`; `None` = the host shows it. A `static`: the program holds each picture's bytes once, however many crates name this.\npub static IMAGES: &[(&str, Option<&[u8]>)] = &[\n");
        for (index, key) in images.names.iter().enumerate() {
            if !key.starts_with("res://") || images.is_gone(ImageKey::from_index(index)) {
                source.push_str(&format!("    ({key:?}, None),\n"));
                continue;
            }
            match asset_file(key).and_then(|path| Ok(imported.of(key)?.unwrap_or(path))) {
                Ok(path) => source.push_str(&format!("    ({key:?}, Some(include_bytes!({path}))),\n")),
                Err(e) => errors.push_str(&e),
            }
            let naming = named_parts.iter().filter(|(_, named)| named.picture.index() == index);
            if naming.clone().next().is_some() {
                let rel: &str = key.strip_prefix("res://").unwrap_or(key);
                let parts: Option<Vec<String>> = imported.parts(key);
                for (file, named) in naming {
                    let Some(why) = compile::no_such_part(rel, &named.part, parts.as_deref()) else { continue };
                    let warning = Diagnostic { file: file.display().to_string(), ..Diagnostic::warning("G4008", named.line, why) };
                    println!("cargo:warning={}", warning.to_text(""));
                }
            }
            if imported.has_motion(key) {
                let rel: &str = key.strip_prefix("res://").unwrap_or(key);
                for (file, unplayed) in unplayed_pictures.iter().filter(|(_, unplayed)| unplayed.picture.index() == index) {
                    let node: &str = unplayed.node.as_deref().map_or("<its name>", |node| node.rsplit('/').next().unwrap_or(node));
                    let warning = Diagnostic { file: file.display().to_string(), ..Diagnostic::warning("G4006", unplayed.line, format!("`{rel}` moves, and nothing plays it on this Image: it shows still — add `is_playing=true` to this line. To play it once, or from code, write `anim <name> for={node}`")) };
                    println!("cargo:warning={}", warning.to_text(""));
                }
            }
        }
        imported.finish()?;
        source.push_str("];\n\n");
        // `code_image(path)`: the key for a `gogo_image!` site — a match
        // over exactly the scanned literals, so an unscanned path is a
        // compile error at the macro, never a runtime miss.
        source.push_str("/// The image key for a `gogo_image!(\"res://…\")` site (generated over the build's scan).\npub fn code_image(path: &str) -> gogo_ui::ImageKey {\n    match path {\n");
        for path in options.code_images {
            if let Some(key) = images.get(path) {
                source.push_str(&format!("        {path:?} => gogo_ui::ImageKey::from_index({}),\n", key.index()));
            }
        }
        source.push_str("        other => panic!(\"gogo_image!({other:?}) is not in the build's image table — the build scans src/**/*.rs for the literal; a path built at runtime cannot be embedded\"),\n    }\n}\n\n");
        if !options.asset_names.is_empty() {
            let mut named: Vec<(&str, &str, String)> = Vec::with_capacity(options.asset_names.len());
            for (name, asset) in options.asset_names {
                match asset {
                    AssetName::Picture(path) => {
                        if let Some(key) = images.get(path) {
                            named.push((name, path, format!("const {{}}: gogo_ui::ImageKey = gogo_ui::ImageKey::new({});", key.index())));
                        }
                    }
                    AssetName::Bytes(path) => match asset_file(path) {
                        Ok(file) => named.push((name, path, format!("static {{}}: &[u8] = include_bytes!({file});"))),
                        Err(e) => errors.push_str(&e),
                    },
                }
            }
            source.push_str(&emit_asset_names(&named));
        }
        // The pictures the host may free while no page names them.
        source.push_str("/// The pictures every declaring line marks `release=unused`: the host frees them while no live page names them.\npub static RELEASE_UNUSED: &[gogo_ui::ImageKey] = &[");
        for key in images.release_unused() {
            source.push_str(&format!("gogo_ui::ImageKey::new({}), ", key.index()));
        }
        source.push_str("];\n\n");
        // The slice table every page points at, and the atlases as code.
        source.push_str(&emit::emit_slices(&images.slices));
        match emit::emit_atlases(&images.atlases) {
            Ok(code) => source.push_str(&code),
            Err(e) => errors.push_str(&e),
        }
        source.push_str(&emit::emit_build(&built, &images.atlases, options.compile.behaviors, options.compile.require_keys, &widgets));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if let Some(numbers) = options.numbers {
        let text: String = numbers_text(&options.compile.keys.expect("set above").borrow(), &options.compile.images.expect("set above").borrow(), &kept_pages);
        std::fs::write(numbers.path, text).map_err(|e| format!("{}: {e}", numbers.path.display()))?;
    }
    Ok(source)
}

/// Each page's module as Rust code, in the order of the pages.
/// `kept_numbers`: empty, or one for each page.
///
/// Needed because it takes longer than all else of a build, and no page waits
/// for another one.
fn emit_side_by_side(pages: &mut [(String, Page)], kept_numbers: &mut [(String, KeptPage)], code: &emit::WidgetCode<'_>, page_signals: &[(String, Vec<compile::SignalDecl>)], transition_files: &[Vec<String>]) -> Vec<Result<String, String>> {
    let mut numbers = kept_numbers.iter_mut().map(|(_, numbers)| numbers);
    std::thread::scope(|scope| {
        let mut begun = Vec::with_capacity(pages.len());
        // `&mut`: a page has cells in it, so two threads can't both read one.
        for ((module, page), of_blocks) in pages.iter_mut().zip(transition_files) {
            let numbers: Option<&mut KeptPage> = numbers.next();
            begun.push(scope.spawn(move || emit::emit_rust_numbered(page, numbers.as_deref().filter(|numbers| !numbers.is_in_file_order()), module, code, page_signals, of_blocks)));
        }
        begun.into_iter().map(|one| one.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    })
}

/// Every `res://` picture a Markdown file (`.md`) under `root` names
/// (`![words](res://…)`), with the first file that names it, sorted by
/// path. A folder fenced by `marker`, a folder whose name starts with a
/// dot and a `target` folder are not read.
///
/// Needed so a Markdown file code shows finds its pictures in the build
/// (`BuildOptions::res_root`). The skipped folders hold no file a
/// program ships, and a build's `target` folder holds gigabytes.
#[cfg(feature = "markdown")]
fn markdown_pictures(root: &Path, marker: Option<&str>) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    let mut folders: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if marker.is_some_and(|marker| folder.join(marker).is_file()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            // Of a link it says only that it is one.
            let is_folder: bool = entry.file_type().is_ok_and(|kind| if kind.is_symlink() { path.is_dir() } else { kind.is_dir() });
            if is_folder {
                let name: String = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.') && name != "target" {
                    folders.push(path);
                }
                continue;
            }
            if !path.extension().is_some_and(|extension| extension == "md") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            // Most files name none, and to read one as Markdown takes far
            // longer than to look.
            if !text.contains("res://") {
                continue;
            }
            for event in pulldown_cmark::Parser::new_ext(&text, pulldown_cmark::Options::ENABLE_TABLES) {
                if let pulldown_cmark::Event::Start(pulldown_cmark::Tag::Image { dest_url, .. }) = event
                    && dest_url.starts_with("res://")
                    && !found.iter().any(|(picture, _)| *picture == *dest_url)
                {
                    found.push((dest_url.to_string(), path.clone()));
                }
            }
        }
    }
    found.sort();
    found
}
