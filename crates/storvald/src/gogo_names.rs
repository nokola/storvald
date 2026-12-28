//! What the names in a `.gogo` file of a project lead to, as places of the
//! project: where Ctrl+click and F12 on `$accent`, `.Card` or `"look.gogo"` go.
//!
//! The compile of the file's preview finds them
//! ([`PreviewPage::names`](crate::preview_page::PreviewPage::names)), and the
//! file's page shows them beside the text (`file_page`).

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use turbodot::gogo::{self, ColorNames, FileSort, GogoWord, NameInText, SourceByte, WrittenNames};

use crate::ai_files::path_text;
use crate::file_page::PlaceToShow;
use crate::project_files::{folder_of, is_in, key_of};

/// The names of one `.gogo` file, as its last compile found them.
#[derive(Debug)]
pub struct GogoNames {
    pub(crate) written: WrittenNames,
    /// Each file it names (`uses`, `page=`) with the file of the project it
    /// found.
    pub(crate) asked: Vec<(String, String)>,
    /// The project's folder, and the file from there.
    pub(crate) folder: PathBuf,
    pub(crate) path: String,
    /// The folders a `res://` path is looked for in.
    pub(crate) res_folders: Vec<PathBuf>,
    /// The file has a mistake: what its lines after it say may be missing.
    pub(crate) has_mistake: bool,
}

/// Where a name is written, or the file it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePlace {
    /// The file, from the project's folder. `None`: the one that says the name.
    pub file: Option<String>,
    /// The name on the line that writes it. `None` for a name that is a file's.
    pub line: Option<PlaceToShow>,
    /// What the name is, in words to show beside it: `widget`, `color`. Empty
    /// for a file's.
    pub sort: String,
}

/// What a name of a `.gogo` file leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeadsTo {
    /// A line of a `.gogo` file, or a file.
    Place(NamePlace),
    /// The Rust code that hears the handler of this name, which is to be
    /// looked for (`rust_handlers::find`).
    Handler(String),
    /// The docs of a word that nothing of the project writes: a kind, a
    /// property, a state. `word`: the word of gogo's it is; `None` when gogo
    /// has none for what the file says, which is `written`.
    Docs { word: Option<GogoWord>, written: String },
}

impl GogoNames {
    /// The name at `at` of `text`, the file's text now: its letters, and where
    /// it leads.
    ///
    /// Returns `None` where no name is, for one that nothing writes, and for a
    /// file that the project does not have. One of gogo's own leads to gogo's
    /// own file, which no folder has (`gogo::own_widgets::own_file_text`).
    ///
    /// WARNING: looks on the disk for a picture: not for each frame.
    pub fn at(&self, text: &str, at: SourceByte) -> Option<(Range<SourceByte>, LeadsTo)> {
        let NameInText { bytes, leads_to } = self.written.at(text, at.0)?;
        let letters: Range<SourceByte> = SourceByte(bytes.start)..SourceByte(bytes.end);
        if let gogo::LeadsTo::Line { file, line, name, sort } = &leads_to
            && gogo::own_widgets::is_own_file(file)
        {
            let place: NamePlace = NamePlace { file: Some(file.to_string()), line: Some(PlaceToShow::Name { line: *line, name: name.clone() }), sort: format!("gogo's own {sort}") };
            return Some((letters, LeadsTo::Place(place)));
        }
        let (file, line, sort): (String, Option<PlaceToShow>, &str) = match leads_to {
            gogo::LeadsTo::Line { file, line, name, sort } => (if file.is_empty() { self.path.clone() } else { self.found(file)? }, Some(PlaceToShow::Name { line, name }), sort),
            gogo::LeadsTo::File(file) => (self.found(&file)?, None, ""),
            gogo::LeadsTo::Asset(key) => (self.asset(&key)?, None, ""),
            gogo::LeadsTo::Handler(name) => return Some((letters, LeadsTo::Handler(name))),
        };
        // Two files may use each other: this one is found by its name too.
        let place: NamePlace = NamePlace { file: (file != self.path).then_some(file), line, sort: sort.to_string() };
        Some((letters, LeadsTo::Place(place)))
    }

    /// The colors its words stand for.
    pub fn colors(&self) -> &Arc<ColorNames> {
        self.written.colors()
    }

    /// The file has a mistake.
    pub fn has_mistake(&self) -> bool {
        self.has_mistake
    }

    /// The files of `sort` among `files`, every one of the project, that a
    /// line of `text`, the file's text now, can name, each as it writes them:
    /// `look.gogo`, `res://art/play.svg`.
    pub(crate) fn files_to_name(&self, sort: FileSort, text: &str, files: &HashSet<String>) -> Vec<String> {
        let (start, folder): (&str, String) = if sort == FileSort::Gogo { ("", self.pages_folder()) } else { ("res://", self.assets_folder(sort, text, files)) };
        let from_folder = |path: &String| if folder.is_empty() { path.clone() } else { path[folder.len() + 1..].to_string() };
        let mut named: Vec<String> = files.iter().filter(|path| sort.takes(path) && is_in(path, &folder) && **path != self.path).map(from_folder).collect();
        named.sort_unstable();
        named.into_iter().map(|name| format!("{start}{name}")).collect()
    }

    /// The folder that `uses` and `page=` name a file from: the project's
    /// nearest `ui` around the file, as its build reads its pages from there.
    /// With none, the highest that a name of the file was found from, else the
    /// file's own.
    pub(crate) fn pages_folder(&self) -> String {
        let own: &str = folder_of(&self.path);
        let around = std::iter::successors(Some(own), |folder| (!folder.is_empty()).then(|| folder_of(folder)));
        if let Some(ui) = around.into_iter().find(|folder| folder.rsplit('/').next() == Some("ui")) {
            return ui.to_string();
        }
        let of_names = self.asked.iter().filter_map(|(name, found)| Some(found.strip_suffix(name.as_str())?.trim_end_matches('/')));
        of_names.min_by_key(|folder| folder.len()).filter(|folder| folder.len() < own.len()).unwrap_or(own).to_string()
    }

    /// The folder that the `res://` names of `text` start from: that of the
    /// first one whose file is there. With none, the nearest around the file
    /// that has a file of `sort`.
    fn assets_folder(&self, sort: FileSort, text: &str, files: &HashSet<String>) -> String {
        let folders: Vec<String> = self.res_folders.iter().filter_map(|folder| key_of(&self.folder, folder)).collect();
        let is_there = |folder: &str, name: &str| if folder.is_empty() { files.contains(name) } else { files.contains(&format!("{folder}/{name}")) };
        let mut names = text.split("\"res://").skip(1).filter_map(|rest| rest.split('"').next());
        let of_names: Option<&String> = names.find_map(|name| folders.iter().find(|folder| is_there(folder, name)));
        let nearest = || folders.iter().rev().find(|folder| files.iter().any(|path| sort.takes(path) && is_in(path, folder)));
        of_names.or_else(nearest).or(folders.first()).cloned().unwrap_or_default()
    }

    /// The file of the project that the compile found for `name`.
    fn found(&self, name: &str) -> Option<String> {
        self.asked.iter().find(|(asked, _)| asked == name).map(|(_, found)| found.clone())
    }

    /// The file of the project that the picture or font `key`
    /// (`res://art/play.svg`) is.
    fn asset(&self, key: &str) -> Option<String> {
        let name: &str = key.strip_prefix("res://")?;
        let file: PathBuf = self.res_folders.iter().map(|folder| folder.join(name)).find(|file| file.is_file())?;
        Some(path_text(file.strip_prefix(&self.folder).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a page at `path` can write, of a workspace with a crate in it
    /// and a picture in each.
    fn named(path: &str, sort: FileSort, text: &str, asked: &[(&str, &str)]) -> Vec<String> {
        let files = ["ui/look.gogo", "ui/menus/main.gogo", "ui/menus/side.gogo", "pages/own.gogo", "pages/deep/part.gogo", "art/play.svg", "crates/app/art/stop.png", "crates/app/ui/page.gogo", "crates/app/ui/look.gogo", "Light.TTF"];
        let files: HashSet<String> = files.iter().map(|file| file.to_string()).collect();
        let folder: PathBuf = PathBuf::from("project");
        let names: GogoNames = GogoNames {
            written: WrittenNames::default(),
            asked: asked.iter().map(|(name, found)| (name.to_string(), found.to_string())).collect(),
            path: path.to_string(),
            res_folders: if path.starts_with("crates/app") { vec![folder.clone(), folder.join("crates/app")] } else { vec![folder.clone()] },
            folder,
            has_mistake: false,
        };
        names.files_to_name(sort, text, &files)
    }

    /// A pick must write a name that the program's build finds: pages from the
    /// `ui` folder, pictures from the folder that the file's other ones are
    /// in.
    #[test]
    fn files_are_named_from_where_the_build_reads_them() {
        assert_eq!(named("ui/menus/main.gogo", FileSort::Gogo, "", &[]), ["look.gogo", "menus/side.gogo"], "not the file itself");
        assert_eq!(named("crates/app/ui/page.gogo", FileSort::Gogo, "", &[]), ["look.gogo"]);
        assert_eq!(named("pages/deep/part.gogo", FileSort::Gogo, "", &[]), Vec::<String>::new());
        assert_eq!(named("pages/deep/part.gogo", FileSort::Gogo, "", &[("own.gogo", "pages/own.gogo")]), ["own.gogo"], "as another name of it starts");
        assert_eq!(named("ui/look.gogo", FileSort::Picture, "", &[]), ["res://art/play.svg", "res://crates/app/art/stop.png"]);
        assert_eq!(named("ui/look.gogo", FileSort::Font, "", &[]), ["res://Light.TTF"]);
        assert_eq!(named("crates/app/ui/page.gogo", FileSort::Picture, "", &[]), ["res://art/stop.png"], "its crate's");
        assert_eq!(named("crates/app/ui/page.gogo", FileSort::Picture, "Image a source=\"res://gone.png\"\nImage b source=\"res://art/play.svg\"", &[]), ["res://art/play.svg", "res://crates/app/art/stop.png"], "as its others start");
    }
}
