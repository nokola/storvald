//! The files that one build of the pages reads and writes.
//!
//! Needed because a build runs at each save of a page while the program runs
//! live, and most of its time was once for files that were the same as before.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::{BuildOptions, Diagnostic, EmbedPaths};

/// Texts of files, each read once: a theme is a part of every page.
#[derive(Default)]
pub(crate) struct Texts(RefCell<HashMap<PathBuf, Result<Rc<str>, String>>>);

impl Texts {
    /// An error names the file.
    pub(crate) fn of(&self, path: &Path) -> Result<Rc<str>, String> {
        if let Some(known) = self.0.borrow().get(path) {
            return known.clone();
        }
        let text: Result<Rc<str>, String> = std::fs::read_to_string(path).map(Rc::from).map_err(|e| format!("{}: {e}", path.display()));
        self.0.borrow_mut().insert(path.to_path_buf(), text.clone());
        text
    }
}

/// Which folders of a build's assets are not shipped yet
/// (`BuildOptions::ignore_marker`). Each folder is looked at once.
pub(crate) struct Fences<'a> {
    marker: Option<&'a str>,
    /// As `Path::canonicalize` writes it.
    root: PathBuf,
    known: RefCell<HashMap<PathBuf, Option<PathBuf>>>,
}

impl<'a> Fences<'a> {
    pub(crate) fn new(root: &Path, marker: Option<&'a str>) -> Fences<'a> {
        Fences { marker, root: root.canonicalize().unwrap_or_else(|_| root.to_path_buf()), known: RefCell::default() }
    }

    /// The nearest marker in the file's folder or in one above it, up to the
    /// root. `file`: as `Path::canonicalize` writes it.
    pub(crate) fn above(&self, file: &Path) -> Option<PathBuf> {
        self.of_folder(self.marker?, file.parent()?)
    }

    fn of_folder(&self, marker: &str, folder: &Path) -> Option<PathBuf> {
        if let Some(known) = self.known.borrow().get(folder) {
            return known.clone();
        }
        let own: PathBuf = folder.join(marker);
        let found: Option<PathBuf> = match own.is_file() {
            true => Some(PathBuf::from(plain_path(&own))),
            false if folder == self.root => None,
            false => folder.parent().and_then(|parent| self.of_folder(marker, parent)),
        };
        self.known.borrow_mut().insert(folder.to_path_buf(), found.clone());
        found
    }
}

/// Without the `\\?\` that `Path::canonicalize` puts before a path on Windows.
pub(crate) fn plain_path(path: &Path) -> String {
    path.display().to_string().trim_start_matches("\\\\?\\").to_string()
}

/// What an import makes of pictures that gogo does not carry as they are
/// (`BuildOptions::import`), in a folder beside the built pages.
pub(crate) struct ImportedFiles<'a> {
    options: &'a BuildOptions<'a>,
    folder: PathBuf,
    /// For each file in the folder, a number that is another one once its
    /// import would make something else (`made_of`).
    kept: HashMap<String, u64>,
}

/// The file in that folder with `ImportedFiles::kept`.
///
/// Its ending is one that no program names. Needed because Rinko makes all code of a
/// running program again when a text changes whose ending is in the program's source:
/// 4 s for a large one with a `"log.txt"`, at each save of an icon.
const MADE_OF_FILE: &str = "made-of.numbers";

impl<'a> ImportedFiles<'a> {
    /// `out`: where the built pages go.
    pub(crate) fn beside(out: &Path, options: &'a BuildOptions<'a>) -> ImportedFiles<'a> {
        let folder: PathBuf = out.with_file_name("gogo_imported");
        let lines: String = std::fs::read_to_string(folder.join(MADE_OF_FILE)).unwrap_or_default();
        let kept = lines.lines().filter_map(|line| line.split_once('\t')).filter_map(|(name, number)| Some((name.to_string(), number.parse().ok()?)));
        ImportedFiles { options, folder, kept: kept.collect() }
    }

    /// The file the program carries for the picture `key`, as `include_bytes!`
    /// takes it. `None`: the picture's own file.
    ///
    /// Returns the import's error as a line of the build's errors, in the
    /// shape `assets/x.svg:12: error A0002: …`.
    pub(crate) fn of(&mut self, key: &str) -> Result<Option<String>, String> {
        let rel: &str = key.strip_prefix("res://").unwrap_or(key);
        let file: PathBuf = self.options.res_root.join(rel);
        let is_svg: bool = rel.to_ascii_lowercase().ends_with(".svg");
        let Some(import) = self.options.import else {
            return match is_svg {
                true => Err(format!("{rel}: an SVG is carried as outlines, which the build makes with an import — with TurboDot, add `features = [\"import\"]` to its line under `[build-dependencies]`\n")),
                false => Ok(None),
            };
        };
        let name: String = rel.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect::<String>() + ".imported";
        let written: PathBuf = self.folder.join(&name);
        // Of a large photo, which most often is carried as it is, nobody reads
        // all bytes.
        let made_of: Option<u64> = if is_svg { self.made_of(&file) } else { None };
        if made_of.is_none() || made_of != self.kept.get(&name).copied() || !written.is_file() {
            let bytes: Vec<u8> = match import(&file) {
                None if is_svg => return Err(format!("{rel}: the import carries no SVG\n")),
                None => return Ok(None),
                Some(Ok(bytes)) => bytes,
                Some(Err(d)) => return Err(format!("{}\n", Diagnostic { file: rel.to_string(), ..d }.to_text(rel))),
            };
            if self.options.embed_paths == EmbedPaths::FromCrate {
                return Err(format!("{rel}: a built file that is checked in carries files as they are, and this one needs an import — build its pages with a build script\n"));
            }
            std::fs::create_dir_all(&self.folder).map_err(|e| format!("{}: {e}\n", self.folder.display()))?;
            write_if_other(&written, &bytes).map_err(|e| format!("{}: {e}\n", written.display()))?;
            self.kept.remove(&name);
            self.kept.extend(made_of.map(|number| (name, number)));
        }
        // The import reads the file: a change to it builds the program again.
        println!("cargo:rerun-if-changed={}", file.display());
        Ok(Some(format!("{:?}", plain_path(&written.canonicalize().unwrap_or(written)))))
    }

    /// Whether the picture `key` moves: the import made outlines with
    /// motion for it. Call it after `of`, which writes what it reads.
    pub(crate) fn has_motion(&self, key: &str) -> bool {
        let rel: &str = key.strip_prefix("res://").unwrap_or(key);
        let name: String = rel.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect::<String>() + ".imported";
        let Ok(bytes) = std::fs::read(self.folder.join(name)) else { return false };
        matches!(crate::outlines::Outlines::motion_end_of(&bytes), Ok(Some(_)))
    }

    /// The `id`s of the parts of the picture `key`: the elements of its
    /// SVG that a page can name (`part.<id>.<word>`). Call it after
    /// `of`, which writes what it reads.
    ///
    /// Returns `None` for a picture the import made no outlines of, such
    /// as a PNG: it has no parts.
    pub(crate) fn parts(&self, key: &str) -> Option<Vec<String>> {
        let rel: &str = key.strip_prefix("res://").unwrap_or(key);
        let name: String = rel.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect::<String>() + ".imported";
        let outlines = crate::outlines::Outlines::from_bytes(&std::fs::read(self.folder.join(name)).ok()?).ok()?;
        Some(outlines.motion.parts.into_iter().map(|part| part.id).filter(|id| !id.is_empty()).collect())
    }

    /// `None`: nobody knows whether the import still makes the same.
    fn made_of(&self, file: &Path) -> Option<u64> {
        let mut number = DefaultHasher::new();
        (self.options.import_version?, std::fs::read(file).ok()?).hash(&mut number);
        Some(number.finish())
    }

    /// Keeps the numbers for the next build.
    pub(crate) fn finish(self) -> Result<(), String> {
        let file: PathBuf = self.folder.join(MADE_OF_FILE);
        if self.kept.is_empty() && !file.exists() {
            return Ok(());
        }
        let mut lines: Vec<String> = self.kept.iter().map(|(name, number)| format!("{name}\t{number}\n")).collect();
        lines.sort();
        write_if_other(&file, lines.concat().as_bytes()).map_err(|e| format!("{}: {e}", file.display()))
    }
}

/// Writes a file, unless it holds these bytes already.
///
/// Needed because one that stays the same keeps its time: cargo builds nothing
/// again for it, and a program that runs live is not told of it.
pub fn write_if_other(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(file).ok().as_deref() == Some(bytes) { Ok(()) } else { std::fs::write(file, bytes) }
}
