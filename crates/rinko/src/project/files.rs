//! The project's source files, and the numbers rust-analyzer knows them by.

use std::io;
use std::path::{Path, PathBuf};

use base_db::{Env, SourceRoot};
use paths::AbsPathBuf;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use vfs::file_set::FileSet;
use vfs::{FileId, VfsPath};

/// Every file the project's source is in, or takes text from.
#[derive(Default)]
pub struct Files {
    by_path: FxHashMap<String, FileId>,
    all: Vec<File>,
    /// Files that `include_bytes!` names, by `key`.
    taken_in: FxHashSet<String>,
}

pub struct File {
    pub path: PathBuf,
    /// Whether it belongs to a crate Rinko makes everything of: such a file
    /// changes, the others stay as they are.
    pub is_live: bool,
    /// Whether rust-analyzer has a text for it.
    has_text: bool,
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
}

impl Files {
    /// The number of a file, a new one for a new file.
    pub fn add(&mut self, path: &Path, is_live: bool) -> FileId {
        let next = FileId::from_raw(self.all.len() as u32);
        let id: FileId = *self.by_path.entry(key(path)).or_insert(next);
        if id == next {
            self.all.push(File { path: path.to_path_buf(), is_live, has_text: false });
        }
        self.all[id.index() as usize].is_live |= is_live;
        id
    }

    pub fn find(&self, path: &Path) -> Option<FileId> {
        self.by_path.get(&key(path)).copied()
    }

    /// Whether source takes the file in by name (`include_bytes!`), as
    /// something other than text.
    pub fn takes_in(&self, path: &Path) -> bool {
        self.taken_in.contains(&key(path))
    }

    pub fn add_taken_in(&mut self, paths: &[PathBuf]) {
        self.taken_in.extend(paths.iter().map(|path| key(path)));
    }

    pub fn has_text(&self, id: FileId) -> bool {
        self.all[id.index() as usize].has_text
    }

    pub fn set_has_text(&mut self, id: FileId) {
        self.all[id.index() as usize].has_text = true;
    }

    /// The files that count for what the project's own code is.
    pub fn live(&self) -> impl Iterator<Item = (FileId, &Path)> {
        self.all.iter().enumerate().filter(|(_, file)| file.is_live).map(|(index, file)| (FileId::from_raw(index as u32), file.path.as_path()))
    }

    /// The files that source takes in as something other than text.
    pub fn taken_in(&self) -> impl Iterator<Item = &Path> {
        self.taken_in.iter().map(Path::new)
    }

    pub fn get(&self, id: FileId) -> &File {
        &self.all[id.index() as usize]
    }

    /// The files as rust-analyzer takes them: what changes apart from what
    /// does not, so that a change leaves everything known about the latter.
    pub fn source_roots(&self) -> Vec<SourceRoot> {
        let set = |is_live: bool| {
            let mut set = FileSet::default();
            for (index, file) in self.all.iter().enumerate().filter(|(_, file)| file.is_live == is_live) {
                set.insert(FileId::from_raw(index as u32), VfsPath::from(absolute(&file.path)));
            }
            set
        };
        vec![SourceRoot::new_local(set(true)), SourceRoot::new_library(set(false))]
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

/// One spelling for each file. Windows takes `D:\x` and `d:/X` for the same.
pub fn key(path: &Path) -> String {
    let words: String = path.to_string_lossy().replace('\\', "/");
    match cfg!(windows) {
        true => words.trim_start_matches("//?/").to_lowercase(),
        false => words,
    }
}

/// Texts of live files that count in the place of what is on disk now.
#[derive(Clone, Debug, Default)]
pub struct LiveTexts(FxHashMap<String, (PathBuf, String)>);

impl LiveTexts {
    pub fn get(&self, path: &Path) -> Option<String> {
        self.0.get(&key(path)).map(|(_, text)| text.clone())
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
    /// The files in fixed folders that count (`Asked::library_files`). Empty:
    /// not known.
    pub library: &'a [String],
}

/// What `read` found.
#[derive(Default)]
pub struct Texts {
    /// Path, whether it is live, text.
    pub texts: Vec<(PathBuf, bool, String)>,
    /// Files that live source takes in as bytes.
    pub no_texts: Vec<PathBuf>,
}

/// Reads folders, and the files their source takes in by name.
///
/// `env_of`: what `env!` gives, by a live crate's folder.
pub fn read(folders: &[Folder], known: &Known<'_>, env_of: impl Fn(&Path) -> Env + Sync) -> Texts {
    let mut seen: FxHashSet<String> = FxHashSet::default();
    let is_listed = |folder: &&Folder| match folder.is_live {
        true => known.live.is_none(),
        false => known.library.is_empty() || folder.has_any_text || !folder.is_fixed,
    };
    let mut waiting: Vec<(PathBuf, bool)> = folders.par_iter().filter(is_listed).flat_map_iter(|folder| list(folder).into_iter().map(|path| (path, folder.is_live))).collect();
    waiting.extend(known.live.iter().flat_map(|known| known.0.values()).map(|(path, _)| (path.clone(), true)));
    waiting.extend(known.library.iter().map(|path| (PathBuf::from(path), false)));
    let read_text = |path: &Path| known.live.and_then(|known| known.get(path)).or_else(|| read_text(path));
    let mut found = Texts::default();
    while !waiting.is_empty() {
        waiting.retain(|(path, _)| seen.insert(key(path)));
        let read: Vec<(PathBuf, bool, String)> = waiting.par_drain(..).filter_map(|(path, is_live)| Some((read_text(&path)?, path, is_live))).map(|(text, path, is_live)| (path, is_live, text)).collect();
        waiting = read.par_iter().flat_map_iter(|(path, is_live, text)| taken_in(path, text, &env_of).into_iter().map(|taken| (taken, *is_live))).collect();
        found.no_texts.par_extend(read.par_iter().filter(|(_, is_live, _)| *is_live).flat_map_iter(|(path, _, text)| named_in(path, text, &["include_bytes!"], &env_of)));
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

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|it| it == "rs")
}

/// Whether `path` is `folder`, or in it.
pub fn is_in(path: &Path, folder: &Path) -> bool {
    let (path, folder): (String, String) = (key(path), key(folder));
    path.strip_prefix(folder.trim_end_matches('/')).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Every text in a folder.
pub fn texts_in(folder: &Path) -> Vec<(PathBuf, String)> {
    let folder = Folder { path: folder.to_path_buf(), is_live: true, has_any_text: true, is_fixed: false };
    list(&folder).into_iter().filter_map(|path| Some((read_text(&path)?, path))).map(|(text, path)| (path, text)).collect()
}

/// The files with source in a folder.
pub fn list(folder: &Folder) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut waiting: Vec<PathBuf> = vec![folder.path.clone()];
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

/// The files `text` names in `include!`, `include_str!` and `#[path = …]`.
///
/// Needed because rust-analyzer takes the text of a file it was not given for
/// empty, and says nothing.
fn taken_in(path: &Path, text: &str, env_of: &(impl Fn(&Path) -> Env + Sync)) -> Vec<PathBuf> {
    named_in(path, text, &["include_str!", "include!", "#[path"], env_of)
}

fn named_in(path: &Path, text: &str, starts: &[&str], env_of: &(impl Fn(&Path) -> Env + Sync)) -> Vec<PathBuf> {
    let folder: &Path = path.parent().unwrap_or(path);
    let mut found: Vec<PathBuf> = Vec::new();
    for start in starts {
        for (at, _) in text.match_indices(*start) {
            let rest: &str = text[at + start.len()..].trim_start_matches([' ', '(', '[', '{', '=', '\n']);
            found.extend(path_in(rest, || env_of(path)).map(|it| folder.join(it)));
        }
    }
    found.retain(|path| path.is_file());
    found
}

/// `"text"`, or `concat!(env!("NAME"), "text")`.
fn path_in(words: &str, env: impl FnOnce() -> Env) -> Option<String> {
    if let Some(rest) = words.strip_prefix('"') {
        return Some(rest[..rest.find('"')?].to_string());
    }
    let inner: &str = words.strip_prefix("concat!")?.split_once(')').map(|_| words)?;
    let end: usize = inner.find("))").map_or(inner.len(), |it| it.max(inner.rfind(')').unwrap_or(0).min(400)));
    let env: Env = env();
    let mut path = String::new();
    let mut rest: &str = &inner[..end];
    while let Some(open) = rest.find('"') {
        let close: usize = open + 1 + rest[open + 1..].find('"')?;
        let word: &str = &rest[open + 1..close];
        let is_name: bool = rest[..open].trim_end().ends_with("env!(");
        path.push_str(&match is_name {
            true => env.get(word)?,
            false => word.to_string(),
        });
        rest = &rest[close + 1..];
        // The `concat!` ends at its own bracket.
        if !is_name && rest.trim_start().trim_start_matches(',').trim_start().starts_with(')') {
            break;
        }
    }
    Some(path)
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
        assert_eq!(path_in("$path)", env), None);
    }

    #[test]
    fn a_file_has_one_number_however_it_is_written() {
        let mut files = Files::default();
        let first = files.add(Path::new("D:\\App\\src\\main.rs"), true);
        assert_eq!(files.find(Path::new("D:/App/src/main.rs")), Some(first));
        assert_eq!(files.find(Path::new("d:/app/SRC/main.rs")).is_some(), cfg!(windows));
    }
}
