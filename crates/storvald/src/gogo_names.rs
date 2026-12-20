//! What the names in a `.gogo` file of a project lead to, as places of the
//! project: where Ctrl+click and F12 on `$accent`, `.Card` or `"look.gogo"` go.
//!
//! The compile of the file's preview finds them
//! ([`PreviewPage::names`](crate::preview_page::PreviewPage::names)), and the
//! file's page shows them beside the text (`file_page`).

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use turbodot::gogo::{ColorNames, LeadsTo, NameInText, SourceByte, WrittenNames};

use crate::ai_files::path_text;
use crate::file_page::LineToShow;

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

/// Where a name leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePlace {
    /// The file, from the project's folder. `None`: the one that says the name.
    pub file: Option<String>,
    /// The name on the line that writes it. `None` for a name that is a file's.
    pub line: Option<LineToShow>,
}

impl GogoNames {
    /// The name at `at` of `text`, the file's text now: its letters, and where
    /// it leads.
    ///
    /// Returns `None` where no name is, for one that nothing writes, and for a
    /// file that the project does not have.
    ///
    /// WARNING: looks on the disk for a picture: not for each frame.
    pub fn at(&self, text: &str, at: SourceByte) -> Option<(Range<SourceByte>, NamePlace)> {
        let NameInText { bytes, leads_to } = self.written.at(text, at.0)?;
        let (file, line): (String, Option<LineToShow>) = match leads_to {
            LeadsTo::Line { file: "", line, name } => (self.path.clone(), Some(LineToShow::name_on(line, name))),
            LeadsTo::Line { file, line, name } => (self.found(file)?, Some(LineToShow::name_on(line, name))),
            LeadsTo::File(file) => (self.found(&file)?, None),
            LeadsTo::Asset(key) => (self.asset(&key)?, None),
        };
        // Two files may use each other: this one is found by its name too.
        let place: NamePlace = NamePlace { file: (file != self.path).then_some(file), line };
        Some((SourceByte(bytes.start)..SourceByte(bytes.end), place))
    }

    /// The colors its words stand for.
    pub fn colors(&self) -> &Arc<ColorNames> {
        self.written.colors()
    }

    /// The file has a mistake.
    pub fn has_mistake(&self) -> bool {
        self.has_mistake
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
