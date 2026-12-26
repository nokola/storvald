//! The project's source files, and the numbers rust-analyzer knows them by.

use std::cell::LazyCell;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use base_db::{Env, SourceRoot};
use paths::AbsPathBuf;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use vfs::file_set::FileSet;
use vfs::{FileId, VfsPath};

use super::crates::Crates;
use crate::written::Stamp;

/// Every file the project's source is in, or takes text from.
#[derive(Default)]
pub struct Files {
    by_path: FxHashMap<String, FileId>,
    all: Vec<File>,
    /// Files that `include_bytes!` names, and those of `named_by_macro`, by `key`: each
    /// as it was when it was looked at last. `None`: it is not there.
    taken_in: FxHashMap<String, Option<Stamp>>,
    /// Files that live source names and that were not there, by `key`.
    awaited: FxHashSet<String>,
    /// Those of `taken_in` whose names only a macro knows: `pages/` and `$name`.
    named_by_macro: FxHashSet<String>,
    /// How many files there were when rust-analyzer got the library's.
    told: usize,
}

pub struct File {
    pub path: PathBuf,
    /// Whether it belongs to a crate Rinko makes everything of: such a file
    /// changes, the others stay as they are.
    pub is_live: bool,
    /// Whether rust-analyzer has a text for it. It panics when asked about a
    /// file without one.
    has_text: bool,
    /// It was deleted, and may come back.
    is_gone: bool,
}

/// A folder to read source from.
pub struct Folder {
    pub path: PathBuf,
    pub is_live: bool,
    /// Whether text other than Rust is read too: the files a build script
    /// wrote, which code takes in by any name.
    pub has_any_text: bool,
    /// Nothing in it changes from start to start: it came with Rust, from a
    /// registry or from a repository.
    pub is_fixed: bool,
    /// rust-analyzer has all that counts of it.
    pub is_known: bool,
}

impl Files {
    /// The number of a file, a new one for a new file.
    pub fn add(&mut self, path: &Path, is_live: bool) -> FileId {
        let next = FileId::from_raw(self.all.len() as u32);
        let id: FileId = *self.by_path.entry(key(path)).or_insert(next);
        if id == next {
            self.all.push(File { path: path.to_path_buf(), is_live, has_text: false, is_gone: false });
        }
        self.all[id.index() as usize].is_live |= is_live;
        id
    }

    /// The file with this path, if rust-analyzer has a text for it.
    pub fn find(&self, path: &Path) -> Option<FileId> {
        self.by_path.get(&key(path)).copied().filter(|id| self.has_text(*id))
    }

    pub fn add_taken_in<'a>(&mut self, paths: impl IntoIterator<Item = &'a PathBuf>) {
        for path in paths {
            // One that is known keeps its stamp: source can name it twice, and
            // what was made of it before is out of date then.
            self.taken_in.entry(key(path)).or_insert_with(|| Stamp::of(path));
        }
    }

    /// Whether source takes the file in by name (`include_bytes!`), and it is
    /// there.
    pub fn takes_in(&self, path: &Path) -> bool {
        self.taken_in.get(&key(path)).is_some_and(Option::is_some)
    }

    /// Looks at some of the files that source takes in by name. Returns those,
    /// by `key`, that are others than when they were looked at last.
    pub fn new_bytes(&mut self, is_one: impl Fn(&Path) -> bool) -> Vec<String> {
        let mut new: Vec<String> = Vec::new();
        for (path, stamp) in self.taken_in.iter_mut().filter(|(path, _)| is_one(Path::new(path))) {
            let now: Option<Stamp> = Stamp::of(Path::new(path));
            if std::mem::replace(stamp, now) != now {
                new.push(path.clone());
            }
        }
        new
    }

    pub fn has_text(&self, id: FileId) -> bool {
        self.all[id.index() as usize].has_text
    }

    /// The file is there. Returns whether it was not.
    pub fn set_has_text(&mut self, id: FileId) -> bool {
        let file: &mut File = &mut self.all[id.index() as usize];
        let was_there: bool = file.has_text && !file.is_gone;
        (file.has_text, file.is_gone) = (true, false);
        !was_there
    }

    pub fn is_gone(&self, id: FileId) -> bool {
        self.all[id.index() as usize].is_gone
    }

    /// The file was deleted. Returns whether it was there.
    pub fn set_gone(&mut self, id: FileId) -> bool {
        !std::mem::replace(&mut self.all[id.index() as usize].is_gone, true)
    }

    /// The files that count for what the project's own code is.
    pub fn live(&self) -> impl Iterator<Item = (FileId, &Path)> {
        self.all.iter().enumerate().filter(|(_, file)| file.is_live && file.has_text && !file.is_gone).map(|(index, file)| (FileId::from_raw(index as u32), file.path.as_path()))
    }

    /// The files a change at this place can have made, changed or deleted.
    /// For a folder, those are what was in it and what is in it now.
    ///
    /// `folders`: where the live crates have their source.
    pub fn touched_at(&self, path: &Path, folders: &[Folder]) -> Vec<PathBuf> {
        if path.is_file() || self.find(path).is_some() {
            return vec![path.to_path_buf()];
        }
        let known = self.live().map(|(_, file)| file).filter(|file| is_in(file, path) && !file.is_file()).map(Path::to_path_buf);
        let new = folders.iter().filter(|folder| path.is_dir() && is_in(path, &folder.path)).flat_map(|folder| list_in(folder, path)).filter(|file| self.find(file).is_none_or(|id| self.is_gone(id)));
        known.chain(new).collect()
    }

    /// Live source names the file, and rust-analyzer was not given it.
    pub fn is_awaited(&self, path: &Path) -> bool {
        self.awaited.contains(&key(path)) || self.is_named_by_macro(path)
    }

    /// Code takes the file in, and no source says where.
    pub fn is_named_by_macro(&self, path: &Path) -> bool {
        self.named_by_macro.contains(&key(path))
    }

    /// WARNING: for a file of `include_bytes!`, `add_taken_in` too.
    pub fn add_awaited(&mut self, absent: &Absent) {
        if !absent.is_bytes {
            self.awaited.insert(key(&absent.path));
        }
    }

    /// Notes those of these files that the source itself did not name. Code takes them
    /// all in.
    pub fn add_included<'a>(&mut self, paths: impl IntoIterator<Item = &'a PathBuf>) {
        for path in paths {
            if self.find(path).is_none() && !self.taken_in.contains_key(&key(path)) {
                self.named_by_macro.insert(key(path));
                self.add_taken_in([path]);
            }
        }
    }

    /// The files that live source names and that have no text: what is taken
    /// in as something else, and what is not there.
    pub fn without_text(&self) -> impl Iterator<Item = &Path> {
        self.taken_in.keys().chain(&self.awaited).map(Path::new)
    }

    pub fn get(&self, id: FileId) -> &File {
        &self.all[id.index() as usize]
    }

    /// The files as rust-analyzer takes them: what changes apart from what
    /// does not, so that a change leaves everything known about the latter.
    ///
    /// Without the deleted ones: `mod sea;` means `sea/mod.rs` once `sea.rs` is
    /// gone.
    pub fn source_roots(&mut self) -> Vec<SourceRoot> {
        self.told = self.all.len();
        vec![self.live_root(), SourceRoot::new_library(self.set_of(false))]
    }

    /// Whether there are files of the library since the last `source_roots`.
    pub fn has_new_library(&self) -> bool {
        self.told == 0 || self.all[self.told..].iter().any(|file| !file.is_live)
    }

    /// The first of `source_roots`: what changes. The library's stay: to
    /// rust-analyzer the same ones would be new.
    pub fn live_root(&self) -> SourceRoot {
        SourceRoot::new_local(self.set_of(true))
    }

    fn set_of(&self, is_live: bool) -> FileSet {
        let mut set = FileSet::default();
        for (index, file) in self.all.iter().enumerate().filter(|(_, file)| file.is_live == is_live && !file.is_gone) {
            set.insert(FileId::from_raw(index as u32), VfsPath::from(absolute(&file.path)));
        }
        set
    }
}

/// A folder as cargo names it when it is started there: on Linux and macOS
/// each link in the path is followed. `/tmp/app` is `/private/tmp/app` on a Mac.
pub fn followed(folder: &Path) -> io::Result<PathBuf> {
    if cfg!(windows) { std::path::absolute(folder) } else { folder.canonicalize() }
}

pub fn absolute(path: &Path) -> AbsPathBuf {
    AbsPathBuf::assert_utf8(path.to_path_buf())
}

/// One spelling for each file. Windows takes `D:\x` and `d:/X` for the same, and
/// rust-analyzer `/app/../x` and `/x`: of two such files it would have only one.
pub fn key(path: &Path) -> String {
    let words: String = path.to_string_lossy().replace('\\', "/");
    let words: String = if words.contains("/..") { without_parents(&words) } else { words };
    match cfg!(windows) {
        true => words.trim_start_matches("//?/").to_lowercase(),
        false => words,
    }
}

/// `/target/build` for `/crates/../target/build`.
fn without_parents(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            ".." if parts.len() > 1 => _ = parts.pop(),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Texts of live files that count in the place of what is on disk now.
#[derive(Clone, Debug, Default)]
pub struct LiveTexts(FxHashMap<String, (PathBuf, String)>);

impl LiveTexts {
    pub fn get(&self, path: &Path) -> Option<String> {
        self.0.get(&key(path)).map(|(_, text)| text.clone())
    }

    /// Whether every one of them is on disk as it is here.
    pub fn are_on_disk(&self) -> bool {
        self.0.values().all(|(path, text)| read_text(path).as_ref() == Some(text))
    }

    /// Whether some of the Rust here is something else on disk now, or gone.
    pub fn is_other_rust_on_disk(&self) -> bool {
        self.0.values().any(|(path, text)| is_rust(path) && read_text(path).as_ref() != Some(text))
    }
}

impl FromIterator<(PathBuf, String)> for LiveTexts {
    fn from_iter<T: IntoIterator<Item = (PathBuf, String)>>(texts: T) -> LiveTexts {
        LiveTexts(texts.into_iter().map(|(path, text)| (key(&path), (path, text))).collect())
    }
}

/// What an earlier start found out about the files.
#[derive(Default)]
pub struct Known<'a> {
    /// The live source, not to be read again.
    pub live: Option<&'a LiveTexts>,
    /// Whether there can be live files that `live` lacks.
    pub has_new_live: bool,
    /// The files in fixed folders that count (`Answers::library_files`). Empty:
    /// not known.
    pub library: &'a [String],
    /// The crates whose files rust-analyzer has.
    pub crates: Option<&'a Crates>,
}

/// What `read` found.
#[derive(Default)]
pub struct Texts {
    /// Path, whether it is live, text.
    pub texts: Vec<(PathBuf, bool, String)>,
    /// Files that live source takes in as bytes.
    pub no_texts: Vec<PathBuf>,
    /// Files that live source names and that are not there.
    pub absent: Vec<Absent>,
}

/// A file that `include_str!`, `include_bytes!`, `include!` or `#[path = …]`
/// names and that is not there. rust-analyzer says nothing of it: to it, the
/// text is empty.
#[derive(Clone, Debug)]
pub struct Absent {
    /// Where it is named, from the first byte of that file.
    pub by: PathBuf,
    pub at: u32,
    pub path: PathBuf,
    /// `include_bytes!` names it.
    pub is_bytes: bool,
}

/// Reads folders, and the files their source takes in by name.
///
/// `env_of`: what `env!` gives, by a live crate's folder.
pub fn read(folders: &[Folder], known: &Known<'_>, env_of: impl Fn(&Path) -> Env + Sync) -> Texts {
    let mut seen: FxHashSet<String> = FxHashSet::default();
    let is_listed = |folder: &&Folder| match folder.is_live {
        true => known.live.is_none() || known.has_new_live,
        false => !folder.is_known && (known.library.is_empty() || folder.has_any_text || !folder.is_fixed),
    };
    let mut waiting: Vec<(PathBuf, bool)> = folders.par_iter().filter(is_listed).flat_map_iter(|folder| list(folder).into_iter().map(|path| (path, folder.is_live))).collect();
    waiting.extend(known.live.iter().flat_map(|known| known.0.values()).map(|(path, _)| (path.clone(), true)));
    let fixed: FxHashSet<String> = folders.iter().filter(|folder| folder.is_fixed && !folder.is_known).map(|folder| key(&folder.path)).collect();
    // Some belong to crates that are left out, and some are known.
    let is_in_one = |path: &&String| {
        let path: String = key(Path::new(path));
        path.match_indices('/').any(|(end, _)| fixed.contains(&path[..end]))
    };
    waiting.extend(known.library.iter().filter(is_in_one).map(|path| (PathBuf::from(path), false)));
    let read_text = |path: &Path| known.live.and_then(|known| known.get(path)).or_else(|| read_text(path));
    let mut found = Texts::default();
    let mut is_listed: bool = true;
    while !waiting.is_empty() {
        waiting.retain(|(path, _)| seen.insert(key(path)));
        let read: Vec<(PathBuf, bool, String)> = waiting.par_drain(..).filter_map(|(path, is_live)| Some((read_text(&path)?, path, is_live))).map(|(text, path, is_live)| (path, is_live, text)).collect();
        let named: Vec<(bool, TakenIn)> = read.par_iter().map(|(path, is_live, text)| (*is_live, taken_in(path, text, &env_of))).collect();
        // Those of a listed file are in the list.
        if !mem::replace(&mut is_listed, false) {
            waiting.extend(read.iter().flat_map(|(path, is_live, text)| files_of_modules(path, text).into_iter().map(|path| (path, *is_live))));
        }
        for (is_live, TakenIn { there, absent, bytes }) in named {
            waiting.extend(there.into_iter().map(|path| (path, is_live)));
            if is_live {
                found.absent.extend(absent);
                found.no_texts.extend(bytes.into_iter().map(|(_, named)| named));
            }
        }
        found.texts.extend(read);
    }
    found
}

/// A file's text. `None`: it is gone, or no text.
pub fn read_text(path: &Path) -> Option<String> {
    let text: String = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    // As rustc reads source: a line's end is one character.
    Some(match is_rust(path) && text.contains('\r') {
        true => text.replace("\r\n", "\n"),
        false => text,
    })
}

/// What a file that was just written has. `None`: it is gone.
///
/// Many programs empty a file before they write it, and some keep all others
/// from reading it until they are done: such a one gets a moment. An error: it
/// is there and no text can be read from it.
pub fn read_saved(path: &Path) -> Result<Option<String>, String> {
    const LONGEST: Duration = Duration::from_millis(100);
    let started: Instant = Instant::now();
    loop {
        let read = std::fs::read(path);
        let is_written: bool = read.as_ref().is_ok_and(|bytes| !bytes.is_empty()) || !path.is_file() || started.elapsed() > LONGEST;
        match read {
            Ok(bytes) if is_written && std::str::from_utf8(&bytes).is_err() => return Err(format!("{}: its text is not UTF-8", path.display())),
            Ok(_) if is_written => return Ok(read_text(path)),
            Err(why) if is_written && path.is_file() => return Err(format!("can't read {}: {why}", path.display())),
            Err(_) if is_written => return Ok(None),
            _ => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

pub fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|it| it == "rs")
}

/// Whether `path` is `folder`, or in it.
pub fn is_in(path: &Path, folder: &Path) -> bool {
    let (path, folder): (String, String) = (key(path), key(folder));
    path.strip_prefix(folder.trim_end_matches('/')).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Every text in a folder that was written since then.
pub fn texts_in(folder: &Path, since: SystemTime) -> Vec<(PathBuf, String)> {
    let folder = Folder { path: folder.to_path_buf(), is_live: true, has_any_text: true, is_fixed: false, is_known: false };
    let is_new = |path: &PathBuf| std::fs::metadata(path).and_then(|about| about.modified()).is_ok_and(|time| time >= since);
    list(&folder).into_iter().filter(is_new).filter_map(|path| Some((read_text(&path)?, path))).map(|(text, path)| (path, text)).collect()
}

impl Folder {
    /// Whether a file at this place is source of the folder.
    pub fn has(&self, path: &Path) -> bool {
        let within = path.ancestors().skip(1).take_while(|above| key(above) != key(&self.path));
        is_in(path, &self.path) && (self.has_any_text || is_rust(path)) && !within.into_iter().any(|above| is_left_out(above, self))
    }
}

/// The files with source in a folder.
pub fn list(folder: &Folder) -> Vec<PathBuf> {
    list_in(folder, &folder.path)
}

/// Those in a part of it.
fn list_in(folder: &Folder, part: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut waiting: Vec<PathBuf> = vec![part.to_path_buf()];
    while let Some(next) = waiting.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path: PathBuf = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if !is_left_out(&path, folder) {
                        waiting.push(path);
                    }
                }
                Ok(_) if folder.has_any_text || is_rust(&path) => found.push(path),
                _ => {}
            }
        }
    }
    found
}

/// Folders without a part of the crate: another package, tests, build output.
fn is_left_out(path: &Path, folder: &Folder) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let is_other: bool = matches!(name, ".git" | "target" | "node_modules") || (!folder.is_live && matches!(name, "tests" | "benches" | "examples"));
    is_other || (folder.is_live && !folder.has_any_text && path.join("Cargo.toml").exists())
}

/// The files that a text names (`taken_in`).
pub struct TakenIn {
    /// Those that are taken in as text, and are there.
    pub there: Vec<PathBuf>,
    pub absent: Vec<Absent>,
    /// Those of `include_bytes!`, there or not, each with where the macro is.
    pub bytes: Vec<(u32, PathBuf)>,
}

const CFG_ATTR: &str = "#[cfg_attr(";

/// The files `text` names in `include!`, `include_str!`, `#[path = …]`,
/// `#[cfg_attr(…, path = …)]` and `include_bytes!`.
///
/// Needed because rust-analyzer takes the text of a file it was not given for
/// empty, and says nothing.
pub fn taken_in(path: &Path, text: &str, env_of: &impl Fn(&Path) -> Env) -> TakenIn {
    let named = |starts: &[&str]| named_in(path, text, starts, env_of).into_iter().partition(|(_, named)| named.is_file());
    let (there, no_text): (Vec<_>, Vec<_>) = named(&["include_str!", "include!", "#[path", CFG_ATTR]);
    let (bytes, no_bytes): (Vec<_>, Vec<_>) = named(&["include_bytes!"]);
    let absent = no_text.into_iter().map(|one| (one, false)).chain(no_bytes.iter().cloned().map(|one| (one, true)));
    TakenIn {
        there: there.into_iter().map(|(_, named)| named).collect(),
        absent: absent.map(|((at, named), is_bytes)| Absent { by: path.to_path_buf(), at, path: named, is_bytes }).collect(),
        bytes: bytes.into_iter().chain(no_bytes).collect(),
    }
}

/// The files of `mod name;` in `text`, wherever such a file may be: beside
/// `path`, or in the folder with its name.
///
/// Needed because a file that `#[path = …]` names outside of its crate's folder
/// has modules out there too.
pub fn files_of_modules(path: &Path, text: &str) -> Vec<PathBuf> {
    if !is_rust(path) {
        return Vec::new();
    }
    let named = |at: usize| -> Option<&str> {
        let name: &str = text[at..].split_once(';')?.0.trim();
        let is_name: bool = !name.is_empty() && name.chars().all(|one| one.is_alphanumeric() || one == '_');
        (is_name && !text[..at - "mod ".len()].ends_with(|one: char| one.is_alphanumeric() || one == '_')).then_some(name)
    };
    let folders: [PathBuf; 2] = [path.with_file_name(""), path.with_extension("")];
    let names = text.match_indices("mod ").filter_map(|(at, word)| named(at + word.len()));
    let places = names.flat_map(|name| folders.iter().flat_map(move |folder| [folder.join(format!("{name}.rs")), folder.join(name).join("mod.rs")]));
    places.filter(|path| path.is_file()).collect()
}

/// The file that source in `file` calls `named`, without a `..` in its path: one
/// name for each file. `None`: there can be no such file. Windows takes the
/// `a:` of `a::b` for a drive.
fn beside(file: &Path, named: &str) -> Option<PathBuf> {
    let path: PathBuf = file.parent().unwrap_or(file).join(named);
    path.is_absolute().then(|| absolute(&path).normalize().into())
}

/// Each file named after one of `starts`, and where that is in `text`.
fn named_in(path: &Path, text: &str, starts: &[&str], env_of: &impl Fn(&Path) -> Env) -> Vec<(u32, PathBuf)> {
    let mut found: Vec<(u32, PathBuf)> = Vec::new();
    for start in starts {
        for (at, _) in text.match_indices(*start) {
            let rest: &str = &text[at + start.len()..];
            let rest: &str = if *start == CFG_ATTR { path_attribute(rest).unwrap_or_default() } else { rest };
            let rest: &str = rest.trim_start_matches([' ', '(', '[', '{', '=', '\n']);
            found.extend(path_in(rest, || env_of(path)).and_then(|it| Some((at as u32, beside(path, &it)?))));
        }
    }
    found
}

/// What follows `path` in `windows, path = "a.rs")]`.
fn path_attribute(words: &str) -> Option<&str> {
    words.split(']').next()?.split(',').find_map(|part| part.trim_start().strip_prefix("path"))
}

/// `"text"`, or `concat!(env!("NAME"), "text")`. `None`: only a macro knows a part of
/// it (`$name`). `Files::add_included` gets such a file.
fn path_in(words: &str, env: impl FnOnce() -> Env) -> Option<String> {
    Some(text_at(words, &LazyCell::new(env))?.0)
}

/// What a text, an `env!` or a `concat!` at the start of `words` gives, and what
/// follows it.
fn text_at<'a, F: FnOnce() -> Env>(words: &'a str, env: &LazyCell<Env, F>) -> Option<(String, &'a str)> {
    if let Some(name) = words.strip_prefix("env!(") {
        let (name, rest) = text_at(name.trim_start(), env)?;
        return Some((env.get(&name)?, rest.split_once(')')?.1));
    }
    if let Some(mut rest) = words.strip_prefix("concat!(") {
        let mut whole = String::new();
        loop {
            rest = rest.trim_start_matches(|one: char| one.is_whitespace() || one == ',');
            if let Some(rest) = rest.strip_prefix(')') {
                return Some((whole, rest));
            }
            let (part, after) = text_at(rest, env)?;
            whole.push_str(&part);
            rest = after;
        }
    }
    // `r#"text"#` too.
    let (text, rest) = words.trim_start_matches(['r', '#']).strip_prefix('"')?.split_once('"')?;
    Some((text.to_string(), rest.trim_start_matches('#')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        let mut env = Env::default();
        env.set("OUT_DIR", "D:/out");
        env
    }

    #[test]
    fn the_path_in_a_macro_is_found() {
        assert_eq!(path_in("\"../a.md\");", env).as_deref(), Some("../a.md"));
        assert_eq!(path_in("concat!(env!(\"OUT_DIR\"), \"/set.rs\"));\nlet x = \"no\";", env).as_deref(), Some("D:/out/set.rs"));
        assert_eq!(path_in("concat!(env!(\"NOT_SET\"), \"/set.rs\"))", env), None);
        assert_eq!(path_in("concat!(\"in/\", r#\"a\"#,\n \".md\",))", env).as_deref(), Some("in/a.md"));
        assert_eq!(path_in("env!(\"OUT_DIR\", \"no script ran\"))", env).as_deref(), Some("D:/out"));
        // Red when a file is missing whose name is `../.md`.
        for of_macro in ["$path)", "concat!(\"../\", $name, \".md\"))", "concat!(stringify!($name), \".md\"))"] {
            assert_eq!(path_in(of_macro, env), None, "{of_macro}");
        }
    }

    #[test]
    fn the_file_of_a_module_is_found_beside_the_one_that_names_it() {
        let folder: PathBuf = std::env::current_dir().unwrap();
        let named = |text: &str| -> Vec<PathBuf> { named_in(&folder.join("lib.rs"), text, &["#[path", CFG_ATTR], &|_| env()).into_iter().map(|(_, path)| path).collect() };
        assert_eq!(named("#[path = \"a.rs\"]\nmod a;"), [folder.join("a.rs")]);
        assert_eq!(named("#[cfg_attr(windows, path = \"a.rs\")]\nmod a;"), [folder.join("a.rs")]);
        assert_eq!(named("#[cfg_attr(\n    all(windows, test),\n    path = \"a.rs\"\n)]\nmod a;"), [folder.join("a.rs")]);
        assert!(named("#[cfg_attr(windows, inline)]\nfn a() { b(\"path\") }").is_empty());
        // Red when Windows' own form of a path, a drive without a folder, ends Rinko.
        assert_eq!(named("//! #[path = \"a::b::c\"]").is_empty(), cfg!(windows));
    }

    /// Red when a module that is shared by two crates loses the modules in it.
    #[test]
    fn a_file_outside_of_the_folder_brings_its_modules() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-modules-{}", std::process::id()));
        let write = |file: &str, text: &str| {
            let path: PathBuf = folder.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("app/src/lib.rs", "#[path = \"../../shared/mod.rs\"]\nmod shared;\n");
        write("shared/mod.rs", "pub mod one;\nmod two;\n/// `mod` of no file.\nfn a() {}\n");
        write("shared/one.rs", "mod inner;\n");
        write("shared/one/inner.rs", "");
        write("shared/two/mod.rs", "");
        write("shared/other.rs", "");
        let app = Folder { path: folder.join("app/src"), is_live: true, has_any_text: false, is_fixed: false, is_known: false };
        let found: Texts = read(&[app], &Known { live: None, has_new_live: false, library: &[], crates: None }, |_| env());
        let mut read: Vec<String> = found.texts.iter().map(|(path, ..)| path.strip_prefix(&folder).unwrap().display().to_string().replace('\\', "/")).collect();
        read.sort();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read, ["app/src/lib.rs", "shared/mod.rs", "shared/one.rs", "shared/one/inner.rs", "shared/two/mod.rs"]);
    }

    #[test]
    fn a_file_has_one_number_however_it_is_written() {
        let mut files = Files::default();
        let first = files.add(Path::new("D:\\App\\src\\main.rs"), true);
        assert_eq!(files.find(Path::new("D:/App/src/main.rs")), None, "rust-analyzer has no text for it");
        files.set_has_text(first);
        assert_eq!(files.find(Path::new("D:/App/src/main.rs")), Some(first));
        assert_eq!(files.find(Path::new("d:/app/SRC/main.rs")).is_some(), cfg!(windows));
        // Red when a build folder with `..` in its path, as `RINKO_BUILD` may have
        // on Linux, gives the files of a build script twice: the text of only one
        // follows the next run of the script.
        assert_eq!(files.find(Path::new("D:/App/build/../src/main.rs")), Some(first));
        assert!(is_in(Path::new("D:/App/src/main.rs"), Path::new("D:/App/build/..")));
    }
}
