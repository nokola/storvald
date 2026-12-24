//! What a `.gogo` file of a project makes: its compile, with the files it
//! `uses` and its pictures and fonts, each found as the project's own build
//! finds it; and what is wrong with it, in words.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use turbodot::PageWithFiles;
use turbodot::gogo::compile::WidgetInfo;
use turbodot::gogo::{CompileOptions, Compiled, Diagnostic, Kind, NO_STR, Severity, WordLines, compile_with};

use super::{BoxLine, BoxLines};
use crate::cannot::{cannot, name_at};
use crate::gogo_names::GogoNames;
use crate::project_files::folder_of;
use crate::typed_gogo::Texts;

/// What a compile of a file brought.
pub(crate) struct Preview {
    /// The page with its pictures and fonts, when the file has no mistake.
    pub(crate) page: Option<PageWithFiles>,
    /// The first mistake in words, with its line; beside a page, the first
    /// picture or font file it names that is not there.
    pub(crate) problem: Option<String>,
    /// Every mistake of the file and of those it `uses`, as `problem` says
    /// the first (`mistakes`).
    errors: Vec<String>,
    /// The code of the mistake (`G2028`), whose entry of gogo's error
    /// catalog shows under it; `None` for a problem of no code.
    pub(super) code: Option<String>,
    /// The files the page is made from besides the file, from the project's
    /// folder: those it `uses`, and the picture and font files it names.
    /// One not found is listed where it was looked for.
    pub(crate) uses: Vec<String>,
    /// What the file and those files hold, as one number: the same files
    /// give the same page.
    pub(super) stamp: u64,
    /// Where each box of the page was written.
    pub(super) lines: BoxLines,
    /// The arrangements the page's file declares, in its order.
    pub(crate) arrangements: Vec<String>,
    /// The theme variants the page's files declare, by name.
    pub(crate) variants: Vec<String>,
    /// The page's boxes, as one number: their kinds and names, in order.
    /// Two pages of the same number have the same boxes, and a page made
    /// again keeps the state of the one before (`keeping_state`).
    pub(super) shape: u64,
    /// The page has a `repeat`: the toolbar shows how many made-up rows
    /// it gets.
    pub(super) has_repeats: bool,
    /// Where each word of the page's boxes is written (`WordLines`).
    pub(super) words: Words,
    /// Where the names the file says lead, with a mistake in it too; `None`
    /// for a file that cannot be read.
    pub(super) names: Option<Arc<GogoNames>>,
}

impl Preview {
    /// A compile that brought no page: `problem` says why.
    pub(super) fn without_page(problem: String, uses: Vec<String>, stamp: u64) -> Preview {
        Preview { page: None, problem: Some(problem), errors: Vec::new(), code: None, uses, stamp, lines: BoxLines::default(), arrangements: Vec::new(), variants: Vec::new(), shape: 0, has_repeats: false, words: Words::default(), names: None }
    }

    /// Everything that is wrong with the file at `path`, a line each, as a
    /// build prints it. Empty for a page with no mistake, for a file of styles
    /// alone, and for one of widgets that show in no page of their own: the
    /// page that places them does.
    pub(crate) fn mistakes(&self, path: &str) -> Vec<String> {
        match self.problem.as_deref() {
            _ if !self.errors.is_empty() => self.errors.clone(),
            None | Some(NOTHING_TO_SHOW) => Vec::new(),
            Some(_) if self.page.is_none() && self.code.is_some() => Vec::new(),
            // A picture that is not there, a crash.
            Some(problem) => vec![format!("{path}: {problem}")],
        }
    }

    /// This preview, its problem a mistake of code `code` (`G2028`).
    pub(super) fn with_code(mut self, code: &str) -> Preview {
        self.code = Some(code.to_string());
        self
    }

    /// This preview, of a file with the names `names`.
    pub(super) fn with_names(mut self, names: Arc<GogoNames>) -> Preview {
        self.names = Some(names);
        self
    }
}

/// Where each word of a page's boxes is written, as the file of the
/// project it is in.
#[derive(Default)]
pub(super) struct Words {
    /// The line each word is written on, each file as `uses` named it.
    pub(super) lines: WordLines,
    /// Each `uses` name with the file of the project it found.
    pub(super) asked: Vec<(String, String)>,
    /// The `.gogo` file, from the project's folder.
    pub(super) path: String,
    /// The page is the list of a file of widgets: its own lines are the
    /// preview's, in no file.
    pub(super) is_widgets: bool,
}

impl Words {
    /// Line `line` of `file`, a file as the compile names it (`""`: the
    /// file compiled), as a place in the project. `None` for a line of
    /// the list the preview makes of a file of widgets, for a file not
    /// found, and for line 0 (a widget's default pose).
    pub(super) fn place(&self, file: &str, line: u32) -> Option<BoxLine> {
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
const ERROR_CATALOG: &str = include_str!("../../assets/gogo-errors.md");

/// TurboDot's catalog of the import's errors, `docs/asset-errors.md` (a
/// copy the program carries, as `ERROR_CATALOG`): the entries of `A`
/// codes, an SVG a page names that the import refused.
const ASSET_ERROR_CATALOG: &str = include_str!("../../assets/asset-errors.md");

/// The entry of gogo's error catalog for the code `code` (`G2028`), or of
/// the asset error catalog for an `A` code (`A0002`), as
/// Markdown: `Explanation of Error G2028` in bold, the entry's name, then
/// what it says, up to the next entry. `None` for a code the catalog has
/// no entry for.
///
/// Needed so the preview explains a mistake where it shows it, with no
/// search in the docs.
pub(super) fn error_card(code: &str) -> Option<String> {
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
pub(crate) fn compile_or_crash(compile: impl FnOnce() -> Preview) -> Preview {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(compile)).unwrap_or_else(|crash| {
        let why: &str = crash.downcast_ref::<&str>().copied().or_else(|| crash.downcast_ref::<String>().map(String::as_str)).unwrap_or("a crash with no message");
        Preview::without_page(internal_error(why), Vec::new(), 0)
    })
}

/// The words the preview shows for a fault of gogo's or of the OS, not of
/// the file: `why` is the crash's or the OS's message.
pub(super) fn internal_error(why: &str) -> String {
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
    let Some(workspace) = workspace_of(&start) else {
        return ResFolders { folders: vec![folder.to_path_buf()], workspace_above: None };
    };
    let is_above: bool = !workspace.starts_with(folder);
    let top: &Path = if is_above { folder } else { workspace };
    let mut folders: Vec<PathBuf> = vec![top.to_path_buf()];
    folders.extend(crates_above(&start).into_iter().rev().filter(|at| at.starts_with(top) && *at != top).map(Path::to_path_buf));
    ResFolders { folders, workspace_above: is_above.then(|| workspace.to_path_buf()) }
}

/// Each folder with a `Cargo.toml`, from `folder` up, nearest first.
fn crates_above(folder: &Path) -> Vec<&Path> {
    folder.ancestors().filter(|at| at.join("Cargo.toml").is_file()).collect()
}

/// The folder of the Cargo workspace that `folder` is in, or of its crate when
/// that is in none (`res_folders_of`). `None`: it is in no crate.
pub(crate) fn workspace_of(folder: &Path) -> Option<&Path> {
    let crates: Vec<&Path> = crates_above(folder);
    crates.iter().copied().find(|at| declares_workspace(at)).or_else(|| crates.first().copied())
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
pub(crate) fn compile_file(folder: &Path, path: &str, typed: &Texts, has_longer_texts: bool) -> Preview {
    let read = |path: &str| -> std::io::Result<String> {
        let file: PathBuf = folder.join(path);
        typed.get(&file).map_or_else(|| std::fs::read_to_string(&file), |text| Ok(text.to_string()))
    };
    let text: String = match read(path) {
        Ok(text) => text,
        Err(why) => return Preview::without_page(cannot(format!("read file `{}`", name_at(Path::new(path))), why), Vec::new(), 0),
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
    let errors = || compiled.diags.iter().filter(|diag| diag.severity == Severity::Error);
    let mistake: Option<String> = errors().next().map(|diag| diag.code.clone());
    let errors: Vec<String> = errors().map(|diag| problem_text(diag, path, &asked.borrow())).collect();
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
        compiled = compile_with(&shown, &loader, CompileOptions { source_name: "", shows_widgets: true, ..options() });
        // A mistake of the page made here: the widget that cannot show.
        if let Some(diag) = compiled.diags.iter().find(|diag| diag.severity == Severity::Error) {
            let problem: String = widget_problem(diag, &parts, path, name, &text, &asked.borrow());
            return Preview::without_page(problem, uses.into_inner(), stamp.into_inner().finish()).with_code(&diag.code).with_names(names);
        }
    }
    let mut uses: Vec<String> = uses.into_inner();
    let mut stamp: DefaultHasher = stamp.into_inner();
    if let Some(code) = mistake {
        return Preview { errors: errors.clone(), ..Preview::without_page(errors[0].clone(), uses, stamp.finish()).with_code(&code).with_names(names) };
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
    Preview { page: Some(page), problem, errors: Vec::new(), code, uses, stamp: stamp.finish(), lines, arrangements, variants, shape, has_repeats, words, names: Some(names) }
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
        let widget = |name: &str| WidgetInfo { name: name.to_string(), code: None, signals: Vec::new(), root: Some(Kind::Panel), host: None, is_own: false };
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
        let widget = |name: &str, root: Option<Kind>, host: Option<Kind>| WidgetInfo { name: name.to_string(), code: None, signals: Vec::new(), root, host, is_own: false };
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
}
