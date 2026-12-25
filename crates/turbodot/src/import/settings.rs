//! Import settings: how each asset file of a program is imported and
//! loaded, written in `assets.toml` files in the program's `assets/`
//! folder and the folders in it.
//!
//! Needed so a setting is written once for many files (all of a level's
//! art loads with the level) and once more for the one file that differs,
//! with no list of every file to keep.
//!
//! An `assets.toml` holds settings for every file in its folder and the
//! folders in it, `[[rule]]`s for the files a pattern matches, and
//! `[file."name"]` entries for one file:
//!
//! ```toml
//! loading = "lazy"
//!
//! [[rule]]
//! files = "levels/forest/**"
//! load_group = "forest"
//!
//! [file."hero.svg"]
//! svg = "picture"
//! ```
//!
//! The whole list of settings, and what each does: `docs/assets.md` in
//! TurboDot's repository.
//!
//! Each setting of a file is decided on its own, the first of: the
//! file's own entry; the last rule that matches it and sets it; the
//! folder's settings; the same in the `assets.toml` of each folder up to
//! `assets/`; TurboDot's default. `why` gives each setting with the
//! `file:line` it came from.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gogo_ui::Diagnostic;
use gogo_ui::prop::Loading;
use toml::de::{DeTable, DeValue};

/// The settings file's name, in `assets/` and any folder in it.
pub const SETTINGS_FILE: &str = "assets.toml";

/// The files the settings are for, by their extensions: pictures, then
/// sounds.
pub const PICTURE_EXTS: &[&str] = &["png", "jpg", "jpeg", "svg"];
pub const SOUND_EXTS: &[&str] = &["mp3", "ogg", "wav", "flac"];

/// How an SVG is carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgAs {
    /// As outlines: drawn at the size shown, sharp at any size. The
    /// default.
    Outlines,
    /// As pixels drawn at the build by resvg, at `picture_scales` times
    /// its own size: for an SVG with what outlines can't hold (a filter).
    Picture,
}

/// One setting's value and where it was decided.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting<T> {
    pub value: T,
    pub from: From,
}

/// Where a setting was decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum From {
    /// A line of an `assets.toml`.
    Line { file: PathBuf, line: u32 },
    /// No `assets.toml` sets it: TurboDot's default.
    Default,
}

impl std::fmt::Display for From {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            From::Line { file, line } => write!(f, "{}:{line}", file.display().to_string().replace('\\', "/")),
            From::Default => write!(f, "TurboDot's default"),
        }
    }
}

/// Every setting of one file.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetSettings {
    pub svg: Setting<SvgAs>,
    pub picture_scales: Setting<Vec<f32>>,
    /// When a page that shows the picture before it is loaded gets its
    /// pixels, gogo's own words: `eager` (decoded in that frame) or
    /// `lazy` (on a thread, a frame or more late).
    pub loading: Setting<Loading>,
    /// The load group the file loads with, when a page asks for the
    /// group: a level's art. `None`: in no group.
    pub load_group: Setting<Option<String>>,
}

impl AssetSettings {
    /// Each setting as a line: its name, its value as `assets.toml`
    /// writes it (`None` for a setting with no value: in no load group),
    /// and where it was decided.
    pub fn lines(&self) -> Vec<(&'static str, Option<String>, &From)> {
        let svg: String = match self.svg.value {
            SvgAs::Outlines => "\"outlines\"".to_string(),
            SvgAs::Picture => "\"picture\"".to_string(),
        };
        let scales: String = format!("[{}]", self.picture_scales.value.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", "));
        let loading: String = match self.loading.value {
            Loading::Eager => "\"eager\"".to_string(),
            Loading::Lazy => "\"lazy\"".to_string(),
        };
        let group: Option<String> = self.load_group.value.as_ref().map(|name| format!("\"{name}\""));
        vec![("svg", Some(svg), &self.svg.from), ("picture_scales", Some(scales), &self.picture_scales.from), ("loading", Some(loading), &self.loading.from), ("load_group", group, &self.load_group.from)]
    }

    /// `lines`, as `cargo turbodot assets why` prints them: each
    /// `assets.toml` by its path from `folder` (the folder the command
    /// runs in) when it is inside it, else by its whole path.
    pub fn why(&self, folder: &Path) -> String {
        self.lines()
            .into_iter()
            .map(|(name, value, from)| {
                let from: String = match from {
                    From::Line { file, line } => format!("{}:{line}", file.strip_prefix(folder).unwrap_or(file).display().to_string().replace('\\', "/")),
                    From::Default => from.to_string(),
                };
                match value {
                    Some(value) => format!("{name} = {value}    ({from})\n"),
                    None => format!("{name} is not set    ({from})\n"),
                }
            })
            .collect()
    }
}

/// The settings one place of an `assets.toml` writes: each with its line.
#[derive(Clone, Debug, Default)]
struct Written {
    svg: Option<(SvgAs, u32)>,
    picture_scales: Option<(Vec<f32>, u32)>,
    loading: Option<(Loading, u32)>,
    /// `Some(None)`: `load_group = ""`, in no group.
    load_group: Option<(Option<String>, u32)>,
}

/// A `[[rule]]`: its pattern, its line and what it sets.
#[derive(Debug)]
struct Rule {
    files: globset::GlobMatcher,
    pattern: String,
    line: u32,
    written: Written,
}

/// One `assets.toml`, read.
#[derive(Debug)]
struct SettingsFile {
    /// The folder it is in, from `assets/`: `""` for `assets/` itself,
    /// `levels/forest`.
    folder: String,
    path: PathBuf,
    all: Written,
    rules: Vec<Rule>,
    /// `[file."name"]`, by the file's path from `folder`, with its line.
    files: BTreeMap<String, (Written, u32)>,
}

/// An `assets.toml`, or its errors; `None` where there is none.
type SettingsRead = Option<Result<SettingsFile, Vec<Diagnostic>>>;

impl SettingsFile {
    /// Reads the `assets.toml` at `path`, in `folder` from `assets/`.
    ///
    /// Returns its errors, or `None` when there is no file.
    fn read(path: &Path, folder: &str) -> SettingsRead {
        match std::fs::read_to_string(path) {
            Ok(text) => Some(read_settings(&text, path, folder)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(Err(vec![Diagnostic::error("A0101", 0, format!("the file can't be read: {e}")).in_file(&path.display().to_string())])),
        }
    }
}

/// A program's `assets/` folder: its files and its `assets.toml` files.
#[derive(Debug)]
pub struct AssetFolder {
    root: PathBuf,
    settings: Vec<SettingsFile>,
    /// Every picture and sound in it, by its path from `assets/`, `/`
    /// between folders, in order.
    files: Vec<String>,
}

impl AssetFolder {
    /// Reads the folder `root` (a program's `assets/`): every picture and
    /// sound in it, and every `assets.toml`. A folder that holds an
    /// `.ignore` file is left out, with all in it: art not shipped yet.
    ///
    /// Returns the folder, or every error of its `assets.toml` files: a
    /// `Diagnostic` with an `A01xx` code, named with the file.
    pub fn read(root: &Path) -> Result<AssetFolder, Vec<Diagnostic>> {
        let mut files: Vec<String> = Vec::new();
        let mut settings: Vec<SettingsFile> = Vec::new();
        let mut errors: Vec<Diagnostic> = Vec::new();
        let mut folders: Vec<PathBuf> = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            let mut entries: Vec<(PathBuf, bool)> = entries.flatten().map(|entry| (entry.path(), is_folder(&entry))).collect();
            if entries.iter().any(|(path, is_folder)| !is_folder && path.file_name().is_some_and(|name| name == ".ignore")) {
                continue;
            }
            entries.sort();
            for (path, is_folder) in entries {
                if is_folder {
                    folders.push(path);
                    continue;
                }
                let inside: String = inside_of(root, &path);
                let name: &str = inside.rsplit('/').next().unwrap_or(&inside);
                if name == SETTINGS_FILE {
                    match SettingsFile::read(&path, folder_of(&inside)) {
                        Some(Ok(file)) => settings.push(file),
                        Some(Err(mut e)) => errors.append(&mut e),
                        // Deleted since the folder was listed.
                        None => {}
                    }
                } else if kind_of(name).is_some() {
                    files.push(inside);
                }
            }
        }
        files.sort();
        settings.sort_by(|a, b| a.folder.cmp(&b.folder));
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(AssetFolder { root: root.to_path_buf(), settings, files })
    }

    /// The folder: a program's `assets/`.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Another text once any `assets.toml` in it says something else.
    pub(crate) fn settings_text(&self) -> String {
        format!("{:?}", self.settings)
    }

    /// Every picture and sound in the folder, by its path from it
    /// (`icons/folder.svg`), in order.
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// The settings of the file at `inside` (its path from `assets/`,
    /// `/` between folders): each decided on its own, as the module says.
    pub fn settings_of(&self, inside: &str) -> AssetSettings {
        decided(&self.settings, inside)
    }

    /// The warnings of the settings: a rule, or a file's entry, that
    /// matches no file (a file renamed, a pattern mistyped).
    pub fn warnings(&self) -> Vec<Diagnostic> {
        let mut out: Vec<Diagnostic> = Vec::new();
        for file in &self.settings {
            let under: Vec<&str> = self.files.iter().filter_map(|f| relative_to(&file.folder, f)).collect();
            for rule in &file.rules {
                if !under.iter().any(|f| rule.files.is_match(f)) {
                    out.push(Diagnostic::warning("A0105", rule.line, format!("`files = \"{}\"` matches no file in {}", rule.pattern, if file.folder.is_empty() { "assets/".to_string() } else { format!("assets/{}/", file.folder) })).in_file(&file.path.display().to_string()));
                }
            }
            for (name, (_, line)) in &file.files {
                if !under.contains(&name.as_str()) {
                    out.push(Diagnostic::warning("A0105", *line, format!("`[file.\"{name}\"]` names no file of this folder")).in_file(&file.path.display().to_string()));
                }
            }
        }
        out
    }
}

/// Every setting of the file at `inside` (its path from `assets/`), by
/// `settings`: the `assets.toml` files of its folder and of those above it,
/// others among them or not.
fn decided(settings: &[impl Borrow<SettingsFile>], inside: &str) -> AssetSettings {
    AssetSettings {
        svg: decide(settings, inside, |w| w.svg, SvgAs::Outlines),
        picture_scales: decide(settings, inside, |w| w.picture_scales.clone(), vec![1.0, 2.0]),
        loading: decide(settings, inside, |w| w.loading, Loading::Eager),
        load_group: decide(settings, inside, |w| w.load_group.clone(), None),
    }
}

/// One setting of `inside`: the first place that writes it, nearest
/// folder first, else `default`.
fn decide<T>(settings: &[impl Borrow<SettingsFile>], inside: &str, get: impl Fn(&Written) -> Option<(T, u32)>, default: T) -> Setting<T> {
    for folder in folders_up(inside) {
        let Some(file) = settings.iter().map(Borrow::borrow).find(|file| file.folder == folder) else { continue };
        let rel: &str = relative_to(folder, inside).unwrap_or(inside);
        let at = |line: u32| From::Line { file: file.path.clone(), line };
        if let Some((value, line)) = file.files.get(rel).and_then(|(w, _)| get(w)) {
            return Setting { value, from: at(line) };
        }
        for rule in file.rules.iter().rev() {
            if rule.files.is_match(rel)
                && let Some((value, line)) = get(&rule.written)
            {
                return Setting { value, from: at(line) };
            }
        }
        if let Some((value, line)) = get(&file.all) {
            return Setting { value, from: at(line) };
        }
    }
    Setting { value: default, from: From::Default }
}

/// The folder of `inside` and each one above it, nearest first; the last is
/// `assets/` itself, "".
fn folders_up(inside: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(folder_of(inside)), |folder| (!folder.is_empty()).then(|| folder_of(folder)))
}

/// Whether `entry` is a folder, or a link to one.
///
/// Needed because the list of a folder says so already: a question to the
/// disk for each file takes a tenth of a millisecond on Windows, half a
/// second for the pictures of a large game.
fn is_folder(entry: &std::fs::DirEntry) -> bool {
    entry.file_type().map_or_else(|_| entry.path().is_dir(), |kind| if kind.is_symlink() { entry.path().is_dir() } else { kind.is_dir() })
}

/// The settings of files anywhere on the disk, each by the `assets.toml`
/// files above it, up to the top of the `assets/` folder it is in. Each of
/// those is read once.
///
/// Needed by a tool that imports a project's files one by one (Storvald's
/// previews, at each letter typed in a page): `AssetFolder::read` lists
/// every file of the folder.
#[derive(Default)]
pub struct SettingsOfFiles {
    /// Each folder a file was asked about in, and the `assets/` it is in.
    assets: Vec<(PathBuf, Option<PathBuf>)>,
    /// The `assets.toml` of each folder that was looked in.
    read: Vec<(PathBuf, SettingsRead)>,
}

impl SettingsOfFiles {
    /// The settings of the file at `path`, when it is in a program's
    /// `assets/` folder that has an `assets.toml` at its top.
    ///
    /// Returns `None` for a file in no such folder (TurboDot's defaults
    /// then), or the errors of the `assets.toml` files above it.
    pub fn settings_of(&mut self, path: &Path) -> Option<Result<AssetSettings, Vec<Diagnostic>>> {
        let own_folder: &Path = path.parent()?;
        let root: PathBuf = match self.assets.iter().find(|(folder, _)| folder == own_folder) {
            Some((_, root)) => root.clone(),
            None => {
                let root: Option<PathBuf> = assets_folder_of(path);
                self.assets.push((own_folder.to_path_buf(), root.clone()));
                root
            }
        }?;
        let inside: String = inside_of(&root, path);
        let places: Vec<PathBuf> = folders_up(&inside).map(|folder| root.join(folder)).collect();
        for (place, folder) in places.iter().zip(folders_up(&inside)) {
            if !self.read.iter().any(|(of, _)| of == place) {
                self.read.push((place.clone(), SettingsFile::read(&place.join(SETTINGS_FILE), folder)));
            }
        }
        let (mut settings, mut errors): (Vec<&SettingsFile>, Vec<Diagnostic>) = (Vec::new(), Vec::new());
        for (_, file) in self.read.iter().filter(|(of, _)| places.contains(of)) {
            match file {
                Some(Ok(file)) => settings.push(file),
                Some(Err(e)) => errors.extend(e.iter().cloned()),
                None => {}
            }
        }
        Some(if errors.is_empty() { Ok(decided(&settings, &inside)) } else { Err(errors) })
    }
}

/// The program's `assets/` folder `path` is in: the nearest folder above
/// it named `assets` with an `assets.toml` at its top.
pub fn assets_folder_of(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find(|folder| folder.file_name().is_some_and(|n| n == "assets") && folder.join(SETTINGS_FILE).is_file()).map(Path::to_path_buf)
}

/// What the import does with a file of `name`: a picture or a sound, or
/// `None` for a file that is no asset (a README).
pub fn kind_of(name: &str) -> Option<AssetKind> {
    let ext: String = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    if PICTURE_EXTS.contains(&ext.as_str()) {
        Some(AssetKind::Picture)
    } else if SOUND_EXTS.contains(&ext.as_str()) {
        Some(AssetKind::Sound)
    } else {
        None
    }
}

/// The kinds of asset a program's `assets/` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Picture,
    Sound,
}

/// `path`'s path from `root`, `/` between folders.
fn inside_of(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// The folder of `inside` (`a/b` of `a/b/c.svg`; `""` at the top).
fn folder_of(inside: &str) -> &str {
    inside.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// `inside`'s path from `folder`, when it is in it.
fn relative_to<'a>(folder: &str, inside: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(inside);
    }
    inside.strip_prefix(folder)?.strip_prefix('/')
}

/// The line of byte `at` of `text`, from 1.
fn line_at(text: &str, at: usize) -> u32 {
    text[..at.min(text.len())].bytes().filter(|b| *b == b'\n').count() as u32 + 1
}

/// The settings `assets.toml` at `path` writes; `folder` is its folder
/// from `assets/`.
fn read_settings(text: &str, path: &Path, folder: &str) -> Result<SettingsFile, Vec<Diagnostic>> {
    let named = |d: Diagnostic| d.in_file(&path.display().to_string());
    let table = DeTable::parse(text).map_err(|e| vec![named(Diagnostic::error("A0101", e.span().map_or(0, |s| line_at(text, s.start)), format!("not TOML: {}", e.message())))])?;
    let mut errors: Vec<Diagnostic> = Vec::new();
    let mut file = SettingsFile { folder: folder.to_string(), path: path.to_path_buf(), all: Written::default(), rules: Vec::new(), files: BTreeMap::new() };
    for (key, value) in table.get_ref() {
        let line: u32 = line_at(text, key.span().start);
        match key.get_ref().as_ref() {
            "rule" => {
                let Some(rules) = value.get_ref().as_array() else {
                    errors.push(named(Diagnostic::error("A0104", line, "`rule` is a list of rules: write each as `[[rule]]`")));
                    continue;
                };
                for rule in rules {
                    let rule_line: u32 = line_at(text, rule.span().start);
                    let Some(rule_table) = rule.get_ref().as_table() else {
                        errors.push(named(Diagnostic::error("A0104", rule_line, "a rule is a table: `[[rule]]`, then `files = \"…\"` and its settings")));
                        continue;
                    };
                    let mut pattern: Option<(String, u32)> = None;
                    let mut written: Written = Written::default();
                    for (k, v) in rule_table {
                        let l: u32 = line_at(text, k.span().start);
                        if k.get_ref().as_ref() == "files" {
                            match v.get_ref().as_str() {
                                Some(p) => pattern = Some((p.to_string(), l)),
                                None => errors.push(named(Diagnostic::error("A0104", l, "`files` is a pattern in quotes: `files = \"icons/*.svg\"`"))),
                            }
                            continue;
                        }
                        if let Err(e) = write_setting(&mut written, k.get_ref(), v.get_ref(), l) {
                            errors.push(named(e));
                        }
                    }
                    let Some((p, l)) = pattern else {
                        errors.push(named(Diagnostic::error("A0104", rule_line, "a rule without `files = \"…\"`: say which files it is for (`icons/*.svg`, `levels/forest/**`)")));
                        continue;
                    };
                    match globset::GlobBuilder::new(&p).literal_separator(true).build() {
                        Ok(glob) => file.rules.push(Rule { files: glob.compile_matcher(), pattern: p, line: l, written }),
                        Err(e) => errors.push(named(Diagnostic::error("A0104", l, format!("`files = \"{p}\"` is not a pattern: {e}")))),
                    }
                }
            }
            "file" => {
                let Some(entries) = value.get_ref().as_table() else {
                    errors.push(named(Diagnostic::error("A0104", line, "`file` holds one table a file: `[file.\"hero.svg\"]`")));
                    continue;
                };
                for (name, settings) in entries {
                    let l: u32 = line_at(text, name.span().start);
                    let Some(settings) = settings.get_ref().as_table() else {
                        errors.push(named(Diagnostic::error("A0104", l, format!("`file.\"{}\"` is a table of settings: `[file.\"{}\"]`", name.get_ref(), name.get_ref()))));
                        continue;
                    };
                    let mut written: Written = Written::default();
                    for (k, v) in settings {
                        if let Err(e) = write_setting(&mut written, k.get_ref(), v.get_ref(), line_at(text, k.span().start)) {
                            errors.push(named(e));
                        }
                    }
                    file.files.insert(name.get_ref().replace('\\', "/"), (written, l));
                }
            }
            other => {
                if let Err(e) = write_setting(&mut file.all, other, value.get_ref(), line) {
                    errors.push(named(e));
                }
            }
        }
    }
    if errors.is_empty() {
        return Ok(file);
    }
    // The table's keys come in their own order: the file's is the line's.
    errors.sort_by_key(|e| e.line);
    Err(errors)
}

/// Writes the setting `key = value` (on `line`) into `written`.
///
/// Returns an error for a name that is no setting, or a value it does
/// not take.
fn write_setting(written: &mut Written, key: &str, value: &DeValue, line: u32) -> Result<(), Diagnostic> {
    match key {
        "svg" => {
            written.svg = Some((
                match value.as_str() {
                    Some("outlines") => SvgAs::Outlines,
                    Some("picture") => SvgAs::Picture,
                    _ => return Err(Diagnostic::error("A0103", line, "`svg` is `\"outlines\"` (drawn at the size shown, the default) or `\"picture\"` (pixels drawn at the build)")),
                },
                line,
            ))
        }
        "picture_scales" => {
            let scales: Option<Vec<f32>> = value.as_array().and_then(|items| {
                items
                    .iter()
                    .map(|item| match item.get_ref() {
                        DeValue::Integer(i) => i.as_str().parse::<f32>().ok(),
                        DeValue::Float(f) => f.as_str().parse::<f32>().ok(),
                        _ => None,
                    })
                    .map(|s| s.filter(|s| *s > 0.0 && *s <= 16.0))
                    .collect()
            });
            match scales {
                Some(scales) if !scales.is_empty() => written.picture_scales = Some((scales, line)),
                _ => return Err(Diagnostic::error("A0103", line, "`picture_scales` is a list of numbers above 0 and up to 16: `[1, 2]` draws the SVG at its own size and twice it")),
            }
        }
        "loading" => {
            let loading: Loading = match value.as_str() {
                Some("eager") => Loading::Eager,
                Some("lazy") => Loading::Lazy,
                _ => return Err(Diagnostic::error("A0103", line, "`loading` is `\"eager\"` (decoded in the first frame that shows it, the default) or `\"lazy\"` (on a thread from its first show, a frame or more late), as an Image's `loading=`")),
            };
            written.loading = Some((loading, line));
        }
        "load_group" => match value.as_str() {
            Some("") => written.load_group = Some((None, line)),
            Some(group) if is_group_name(group) => written.load_group = Some((Some(group.to_string()), line)),
            _ => return Err(Diagnostic::error("A0103", line, "`load_group` is a group's name in lowercase letters, digits and `_`, a letter first (`\"forest\"`): the file loads with the group when a page asks for it. `\"\"` puts it in no group")),
        },
        other => return Err(Diagnostic::error("A0102", line, format!("`{other}` is no setting: the settings are `svg`, `picture_scales`, `loading` and `load_group`, and `[[rule]]` and `[file.\"name\"]` hold them"))),
    }
    Ok(())
}

/// Whether `name` is a load group's name: lowercase letters, digits and
/// `_`, a letter first.
///
/// Needed because the build names each group in Rust, in capitals
/// (`load_groups::FOREST`): two names that differ by case alone would be
/// one constant.
fn is_group_name(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An `assets` folder of one test, deleted at its end.
    struct Root(PathBuf);

    impl std::ops::Deref for Root {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().expect("a folder of this test"));
        }
    }

    fn folder(files: &[(&str, &str)]) -> Root {
        let root: PathBuf = std::env::temp_dir().join(format!("turbodot_asset_settings_{}_{}", files.len(), std::process::id())).join("assets");
        let _ = std::fs::remove_dir_all(&root);
        for (name, text) in files {
            let path: PathBuf = root.join(name);
            std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
            std::fs::write(path, text).expect("written");
        }
        Root(root)
    }

    #[test]
    fn a_setting_comes_from_the_nearest_place_that_writes_it() {
        let root: Root = folder(&[
            ("assets.toml", "loading = \"lazy\"\n\n[[rule]]\nfiles = \"icons/*.svg\"\nloading = \"eager\"\n"),
            ("icons/save.svg", "<svg/>"),
            ("icons/big/sky.svg", "<svg/>"),
            ("levels/forest/assets.toml", "load_group = \"forest\"\n\n[file.\"tree.png\"]\nsvg = \"picture\"\nload_group = \"\"\n"),
            ("levels/forest/tree.png", ""),
            ("levels/forest/bush.png", ""),
            ("README.md", ""),
        ]);
        let assets: AssetFolder = AssetFolder::read(&root).expect("reads");
        assert_eq!(assets.files(), ["icons/big/sky.svg", "icons/save.svg", "levels/forest/bush.png", "levels/forest/tree.png"]);
        let top: PathBuf = root.join("assets.toml");
        let forest: PathBuf = root.join("levels/forest/assets.toml");
        assert_eq!(assets.settings_of("icons/save.svg").loading, Setting { value: Loading::Eager, from: From::Line { file: top.clone(), line: 5 } }, "the rule");
        assert_eq!(assets.settings_of("icons/big/sky.svg").loading, Setting { value: Loading::Lazy, from: From::Line { file: top.clone(), line: 1 } }, "`*` stays in its folder: the folder's own setting");
        let bush: AssetSettings = assets.settings_of("levels/forest/bush.png");
        assert_eq!(bush.load_group.value.as_deref(), Some("forest"), "the nearer file's");
        assert_eq!(bush.loading, Setting { value: Loading::Lazy, from: From::Line { file: top.clone(), line: 1 } }, "each setting on its own: from the folder up");
        let tree: AssetSettings = assets.settings_of("levels/forest/tree.png");
        assert_eq!(tree.load_group, Setting { value: None, from: From::Line { file: forest.clone(), line: 5 } }, "the file's own entry: `\"\"` is in no group");
        assert_eq!(tree.svg.from, From::Line { file: forest, line: 4 });
        assert!(tree.why(&root).contains("load_group is not set    (levels/forest/assets.toml:5)\n"), "from the folder the command runs in: {}", tree.why(&root));
        assert_eq!(tree.picture_scales.from, From::Default);
        assert!(assets.warnings().is_empty(), "{:?}", assets.warnings());
    }

    /// The settings of one file, read with no list of its folder, are those of
    /// the whole folder.
    ///
    /// Red when a folder above it is passed, or when a mistake in a folder the
    /// file is not in hides its picture.
    #[test]
    fn the_settings_of_one_file_are_those_of_its_folder() {
        let root: Root = folder(&[
            ("assets.toml", "loading = \"lazy\"\n\n[[rule]]\nfiles = \"levels/**\"\nsvg = \"picture\"\n"),
            ("icons/save.svg", ""),
            ("levels/assets.toml", "load_group = \"levels\"\n"),
            ("levels/forest/deep/assets.toml", "[file.\"tree.svg\"]\npicture_scales = [3]\n"),
            ("levels/forest/deep/tree.svg", ""),
            ("levels/forest/deep/bush.svg", ""),
        ]);
        let assets: AssetFolder = AssetFolder::read(&root).expect("reads");
        let mut of_files: SettingsOfFiles = SettingsOfFiles::default();
        for file in assets.files() {
            assert_eq!(of_files.settings_of(&root.join(file)).expect("in `assets/`").expect("no mistake"), assets.settings_of(file), "{file}");
        }
        assert_eq!(assets.settings_of("levels/forest/deep/tree.svg").picture_scales.value, [3.0]);
        assert!(of_files.settings_of(&root.with_file_name("elsewhere.svg")).is_none());

        std::fs::write(root.join("levels/assets.toml"), "colour = 1\n").expect("written");
        assert!(AssetFolder::read(&root).is_err());
        let mut of_files: SettingsOfFiles = SettingsOfFiles::default();
        assert!(of_files.settings_of(&root.join("icons/save.svg")).expect("in `assets/`").is_ok());
        for file in ["levels/forest/deep/tree.svg", "levels/forest/deep/bush.svg"] {
            let errors: Vec<Diagnostic> = of_files.settings_of(&root.join(file)).expect("in `assets/`").expect_err("the mistake above it");
            assert_eq!(errors.iter().map(|e| e.code.as_str()).collect::<Vec<_>>(), ["A0102"], "{file}");
        }
    }

    /// Two rules that match one file: the later one wins, and `why`
    /// names its line.
    #[test]
    fn of_two_rules_that_match_a_file_the_later_one_wins() {
        let root: Root = folder(&[("assets.toml", "[[rule]]\nfiles = \"*.png\"\nloading = \"lazy\"\n\n[[rule]]\nfiles = \"sky*\"\nloading = \"eager\"\n"), ("sky.png", ""), ("sea.png", "")]);
        let assets: AssetFolder = AssetFolder::read(&root).expect("reads");
        let top: PathBuf = root.join("assets.toml");
        assert_eq!(assets.settings_of("sky.png").loading, Setting { value: Loading::Eager, from: From::Line { file: top.clone(), line: 7 } }, "both match: the later");
        assert_eq!(assets.settings_of("sea.png").loading, Setting { value: Loading::Lazy, from: From::Line { file: top, line: 3 } }, "the first alone matches");
    }

    #[test]
    fn a_wrong_setting_is_an_error_with_its_line_and_a_rule_for_nothing_a_warning() {
        let root: Root = folder(&[("assets.toml", "loading = \"eager\"\nsvgg = \"picture\"\n\n[[rule]]\nfiles = \"*.png\"\nload_group = \"Forest\"\n")]);
        let errors: Vec<Diagnostic> = AssetFolder::read(&root).expect_err("refused");
        let found: Vec<(&str, u32)> = errors.iter().map(|e| (e.code.as_str(), e.line)).collect();
        assert_eq!(found, [("A0102", 2), ("A0103", 6)], "{errors:?}");
        let root: Root = folder(&[("assets.toml", "[[rule]]\nfiles = \"*.png\"\nloading = \"lazy\"\n"), ("a.svg", "")]);
        let warnings: Vec<Diagnostic> = AssetFolder::read(&root).expect("reads").warnings();
        assert_eq!(warnings.iter().map(|w| (w.code.as_str(), w.line)).collect::<Vec<_>>(), [("A0105", 2)]);
    }
}
