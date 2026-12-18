//! The window's tabs, and how each project's page was left (`OpenTabs`),
//! kept between runs in one JSON file a person can read.
//!
//! Needed apart from the settings (`settings`): this is written each time
//! the window loses the keyboard, and a person's settings are not touched
//! by it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use turbodot::gogo::SavedLayout;

/// The file's name in Storvald's folder for app data.
pub(crate) const FILE_NAME: &str = "tabs.json";

/// The window's tabs beside Home.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenTabs {
    /// Folder of the project whose tab is picked. `None`: Home is.
    pub picked: Option<PathBuf>,
    /// The projects that have a tab, in the order they were opened, each
    /// once.
    pub projects: Vec<OpenProject>,
}

/// A project that has a tab, as its page was left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenProject {
    pub folder: PathBuf,
    /// The folders that are open among its files, from the project's
    /// folder (`docs/cards`).
    pub open_folders: Vec<String>,
    /// The other rows that are open in its side pane, by their keys
    /// (`side_rows::RowKey`): its lists and what they group. `None`: a
    /// project opened the first time, whose files alone show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_lists: Option<Vec<String>>,
    /// The row that is selected in the side pane, by its key.
    ///
    /// Gotcha: a text that is no key is the path of a file.
    pub selected: Option<String>,
    /// The todo files it had.
    ///
    /// Needed so Todos, left open, has its rows in the first frame: they
    /// are known for sure once the whole project was looked through, a
    /// moment later, and would push what is under them down.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub todo_files: Vec<String>,
    /// The files that are open, in the order they were opened. Where each
    /// is and which one shows is the layout's.
    pub open_files: Vec<String>,
    /// The open file that the next one takes the place of: it was looked
    /// at, not kept. `None`: every open file is kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temporary_file: Option<String>,
    /// Where the side pane was scrolled to. `None`: to its top.
    pub top_row: Option<TopRow>,
    /// What the person changed of the page's layout: where each pane is,
    /// how large, and which tabs are picked.
    #[serde(skip_serializing_if = "SavedLayout::is_empty")]
    pub layout: SavedLayout,
}

/// The first row in the side pane's view.
///
/// Needed in place of a distance: files come and go between two runs, and
/// the same distance is then another file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopRow {
    /// Its key, as `OpenProject::selected` is.
    #[serde(alias = "path")]
    pub key: String,
    /// How much of the row is over the tree's top edge.
    pub hidden_epx: f32,
}

impl OpenProject {
    /// The project in `folder`, opened the first time.
    pub fn new(folder: PathBuf) -> OpenProject {
        OpenProject { folder, ..OpenProject::default() }
    }
}

impl OpenTabs {
    /// Reads `file`.
    ///
    /// Gotcha: a file that is not there, cannot be read or holds
    /// something else reads as Home alone. A folder listed twice is taken
    /// once: a project has one tab.
    pub fn read(file: &Path) -> OpenTabs {
        let mut tabs: OpenTabs = std::fs::read_to_string(file).ok().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        let mut seen: Vec<PathBuf> = Vec::new();
        tabs.projects.retain(|project| {
            let is_new: bool = !seen.contains(&project.folder);
            seen.push(project.folder.clone());
            is_new
        });
        tabs
    }

    /// The project in `folder`, if it has a tab.
    pub fn project(&self, folder: &Path) -> Option<&OpenProject> {
        self.projects.iter().find(|project| project.folder == folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panes a person arranged are short words in the file, and nothing
    /// is written for a page nobody changed.
    #[test]
    fn a_layout_is_written_by_the_panes_name() {
        use turbodot::gogo::{SavedBox, SavedPart};

        let mut project = OpenProject::new("a".into());
        assert!(!serde_json::to_string(&project).expect("a project is written").contains("layout"));
        let pane = |width: Option<f32>, fill: Option<f32>, tabs: &[&str]| SavedBox { width, fill, tabs: tabs.iter().map(|tab| tab.to_string()).collect(), ..SavedBox::default() };
        project.layout.parts.insert("panes".to_string(), SavedPart::Row(vec![pane(Some(312.0), None, &["sidePane"]), SavedBox { name: Some("editors".to_string()), picked: Some(1), ..pane(None, Some(1.0), &["file:a.md", "file:src/b.rs"]) }]));
        let json: String = serde_json::to_string(&project).expect("a project is written");
        assert!(json.ends_with(r#""layout":{"panes":{"row":[{"width":312.0,"tabs":["sidePane"]},{"fill":1.0,"name":"editors","tabs":["file:a.md","file:src/b.rs"],"picked":1}]}}}"#), "{json}");
        assert_eq!(serde_json::from_str::<OpenProject>(&json).expect("and read"), project);
    }

    /// A broken file and a missing one read as Home alone, an older one
    /// with what it has, and a folder listed twice once.
    #[test]
    fn a_file_that_is_not_whole_reads_as_far_as_it_goes() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_open_tabs_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let file: PathBuf = folder.join(FILE_NAME);
        assert_eq!(OpenTabs::read(&folder.join("none.json")), OpenTabs::default());
        std::fs::write(&file, "{ \"projects\": [").expect("the file is written");
        assert_eq!(OpenTabs::read(&file), OpenTabs::default());
        std::fs::write(&file, "{ \"projects\": [{ \"folder\": \"a\" }, { \"folder\": \"b\", \"open_folders\": [\"docs\"] }, { \"folder\": \"a\" }] }").expect("the file is written");
        assert_eq!(OpenTabs::read(&file).projects, [OpenProject::new("a".into()), OpenProject { open_folders: vec!["docs".to_string()], ..OpenProject::new("b".into()) }]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
