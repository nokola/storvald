//! The window's tabs, and how each project's page was left (`OpenTabs`),
//! kept between runs in one JSON file a person can read.
//!
//! Needed apart from the settings (`settings`): this is written each time
//! the window loses the keyboard, and a person's settings are not touched
//! by it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use turbodot::gogo::SavedLayout;

use crate::kept_terminals::OpenTerminal;
use crate::new_project::ProjectKind;
use crate::pane_kind::PaneKind;
use crate::session_watch::Look;
use crate::settings::read_kept;

/// The file's name in Storvald's folder for app data.
pub(crate) const FILE_NAME: &str = "tabs.json";

/// How many projects with no tab are kept as their pages were left
/// (`OpenTabs::closed`): as many as Home lists as recent.
pub const CLOSED_PROJECT_LIMIT: usize = crate::settings::RECENT_PROJECT_LIMIT;

/// The folder the tab of the file at `path` says beside its name: the last
/// one it lies in, or as many of them as tell it from the other files of one
/// name in `open`. "": it says none, as a file at the project's top.
///
/// `always`: the person wants it on every tab ("Folder names in tabs"). Else
/// only a file that shares its name with another open one says it, where the
/// name alone would not tell the two apart.
pub fn folder_beside<'a>(path: &'a str, open: &[&str], always: bool) -> &'a str {
    let parts = |path: &'a str| path.rsplit_once('/').unwrap_or(("", path));
    let (folder, name): (&str, &str) = parts(path);
    let others: Vec<&str> = open.iter().filter(|other| **other != path).map(|other| other.rsplit_once('/').unwrap_or(("", other))).filter(|(_, other)| *other == name).map(|(folder, _)| folder).collect();
    if others.is_empty() && !always {
        return "";
    }
    let is_anothers = |last: &str| others.iter().any(|other| other.strip_suffix(last).is_some_and(|before| before.is_empty() || before.ends_with('/')));
    let starts = folder.rmatch_indices('/').map(|(at, _)| at + 1).chain([0]);
    starts.map(|at| &folder[at..]).find(|last| !is_anothers(last)).unwrap_or(folder)
}

/// The tabs beside Home, in every window of Storvald's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenTabs {
    /// Folder of the project the person is in: the one pressed in or picked
    /// last. `None`: that is Home.
    pub picked: Option<PathBuf>,
    /// The projects that show now: one a group of tabs, in the window and in
    /// those that tabs were dragged out into. The window's page writes them
    /// (`shell_page`), and the next start finds them by `layout`.
    #[serde(skip)]
    pub shown: Vec<PathBuf>,
    /// Where the person put the tabs: side by side, in windows of their own.
    /// Empty: all beside Home, in the order of `projects`.
    #[serde(skip_serializing_if = "SavedLayout::is_empty")]
    pub layout: SavedLayout,
    /// The projects that have a tab, in the order they were opened, each
    /// once.
    pub projects: Vec<OpenProject>,
    /// The projects whose tabs were closed, each as its page was left, the
    /// one closed last at the end. No more than `CLOSED_PROJECT_LIMIT`.
    ///
    /// Needed so a project opened again shows as it did when its tab was
    /// closed (`OpenTabs::open`): its files, its tree, its panes and their
    /// windows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<OpenProject>,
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
    /// The person hid its tree.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_tree_hidden: bool,
    /// The todo files it had.
    ///
    /// Needed so Todos, left open, has its rows in the first frame: they
    /// are known for sure once the whole project was looked through, a
    /// moment later, and would push what is under them down.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub todo_files: Vec<String>,
    /// Those of `todo_files` with nothing left to do.
    ///
    /// Needed so each has its row under "Done", or over it, in the first
    /// frame: how much is done is known once the file was read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub done_todo_files: Vec<String>,
    /// The files that are open, in the order they were opened. Where each
    /// is and which one shows is the layout's. A pane of another project that
    /// lies in this one's page is among them (`pane_kind::guest_path`), and
    /// one of this project that lies in another's is too: it opens here when
    /// that page does not have it any more.
    pub open_files: Vec<String>,
    /// The open files that were looked at, not kept: the next file opened
    /// takes the place of the one it would lie beside. In the order they
    /// were opened.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub temporary_files: Vec<String>,
    /// The open `.gogo` files that show their text alone: "Preview" over each
    /// is off. Every other open `.gogo` file shows its page beside its text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files_without_preview: Vec<String>,
    /// Its terminals. The pane of one is among `open_files`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<OpenTerminal>,
    /// Where the side pane was scrolled to. `None`: to its top.
    pub top_row: Option<TopRow>,
    /// What the person changed of the page's layout: where each pane is,
    /// how large, and which tabs are picked.
    #[serde(skip_serializing_if = "SavedLayout::is_empty")]
    pub layout: SavedLayout,
    /// What its tab "Create" was left with, open or closed.
    #[serde(skip_serializing_if = "CreateLeft::is_first")]
    pub create: CreateLeft,
    /// What the last look at its sessions found: those that ran, and the
    /// conversations used last (`ProjectPage::look_to_keep`).
    ///
    /// Needed so "Working on" has its rows in the first frame: a look comes
    /// from a thread, a moment after it, and then replaces this one.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "look_or_none")]
    pub last_look: Option<Look>,
}

/// What the tab "Create" of a project says (`create_page`).
///
/// Needed so words the person typed there are not lost when the tab or Storvald
/// closes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreateLeft {
    /// What to make, as typed so far.
    pub words: String,
    /// Whose things are on top under it: a game's or an app's.
    pub kind: ProjectKind,
}

impl CreateLeft {
    /// Whether it is as a first tab "Create" is: nothing to keep.
    fn is_first(&self) -> bool {
        *self == CreateLeft::default()
    }
}

/// Reads `OpenProject::last_look`, and forgets one that is not as this
/// version of Storvald writes it.
///
/// Needed because such a look would leave the whole file unread, and every
/// tab with it.
fn look_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Look>, D::Error> {
    let value: serde_json::Value = serde_json::Value::deserialize(from)?;
    Ok(Look::deserialize(value).ok())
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
    /// Gotcha: a file that is not there or holds something else reads as Home
    /// alone (`read_kept`). A folder listed twice is taken
    /// once: a project has one tab.
    pub fn read(file: &Path) -> OpenTabs {
        let mut tabs: OpenTabs = read_kept(file);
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

    /// Gives the project in `folder` a tab. One whose tab was closed is as its
    /// page was left then (`OpenTabs::close`); any other is new.
    ///
    /// Returns false when `folder` has a tab already: nothing changes.
    pub fn open(&mut self, folder: &Path) -> bool {
        if self.project(folder).is_some() {
            return false;
        }
        let left: Option<OpenProject> = self.closed.iter().position(|closed| closed.folder == folder).map(|at| self.closed.remove(at));
        self.projects.push(left.unwrap_or_else(|| OpenProject::new(folder.to_path_buf())));
        true
    }

    /// Takes the tab of the project in `folder` away, and keeps how its page
    /// was left for the next `OpenTabs::open` of it.
    ///
    /// Gotcha: its terminals are not kept. Those at rest end with the tab,
    /// and one at work is found again by the program, not by this file. Nor
    /// are the panes of other projects in its page, which go home, and its
    /// own in other projects' pages, which close there.
    pub fn close(&mut self, folder: &Path) {
        let Some(at) = self.projects.iter().position(|project| project.folder == folder) else { return };
        let mut left: OpenProject = self.projects.remove(at);
        left.open_files.retain(|path| !matches!(PaneKind::of(path), PaneKind::Guest { .. }));
        for other in &mut self.projects {
            other.open_files.retain(|path| !matches!(PaneKind::of(path), PaneKind::Guest { project, .. } if Path::new(project) == folder));
        }
        self.shown.retain(|shown| shown != folder);
        self.closed.retain(|closed| closed.folder != folder);
        self.closed.push(OpenProject { terminals: Vec::new(), ..left });
        let over: usize = self.closed.len().saturating_sub(CLOSED_PROJECT_LIMIT);
        self.closed.drain(..over);
    }

    /// The panes of the project in `folder` that lie in other projects'
    /// pages, as those pages were left: the path of each in its own project,
    /// and the folder of the project whose page has it.
    ///
    /// Needed at a start: the page a pane lies in keeps its place there, and
    /// the project the pane is of must know that it is open.
    pub fn shown_elsewhere(&self, folder: &Path) -> Vec<(String, PathBuf)> {
        let mut shown: Vec<(String, PathBuf)> = Vec::new();
        for other in self.projects.iter().filter(|other| other.folder != folder) {
            for path in &other.open_files {
                if let PaneKind::Guest { path, project } = PaneKind::of(path)
                    && Path::new(project) == folder
                {
                    shown.push((path.to_string(), other.folder.clone()));
                }
            }
        }
        shown
    }

    /// Whether the page of the project in `folder` shows: its tab is the
    /// picked one of its group.
    pub fn is_shown(&self, folder: &Path) -> bool {
        self.shown.iter().any(|shown| shown == folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A look at the sessions kept in another shape is forgotten; the tabs
    /// are read all the same.
    #[test]
    fn a_look_in_another_shape_costs_no_tab() {
        let file: PathBuf = std::env::temp_dir().join(format!("storvald_tabs_{}.json", std::process::id()));
        std::fs::write(&file, r#"{"picked":null,"projects":[{"folder":"a","open_files":["x.rs"],"last_look":{"live":5}},{"folder":"b","last_look":{"live":[],"kept":[{"id":"t","name":null,"last_used":1,"is_a_programs":false}]}}]}"#).expect("the file can be written");
        let tabs: OpenTabs = OpenTabs::read(&file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(tabs.projects.iter().map(|project| (project.open_files.len(), project.last_look.as_ref().map(|look| look.kept.len()))).collect::<Vec<_>>(), [(1, None), (0, Some(1))]);
    }

    /// A name alone is enough until two open files share it; then each says as
    /// many of its folders as tell them apart.
    #[test]
    fn a_tab_says_its_folder_when_the_name_is_not_enough() {
        let beside = |open: &[&str], always: bool| -> Vec<String> { open.iter().map(|path| folder_beside(path, open, always).to_string()).collect() };
        assert_eq!(beside(&["docs/plan.md", "src/main.rs", "readme.md"], false), ["", "", ""]);
        assert_eq!(beside(&["docs/plan.md", "src/main.rs", "readme.md"], true), ["docs", "src", ""]);
        assert_eq!(beside(&["docs/plan.md", "web/plan.md", "src/main.rs", "plan.md"], false), ["docs", "web", "", ""]);
        for always in [false, true] {
            assert_eq!(beside(&["a/docs/plan.md", "b/docs/plan.md", "docs/plan.md", "x/old/plan.md"], always), ["a/docs", "b/docs", "docs", "old"]);
            assert_eq!(beside(&["adocs/plan.md", "x/docs/plan.md"], always), ["adocs", "docs"], "`docs` is no part of `adocs`");
        }
        assert_eq!(beside(&["storvald:/skills/doc/SKILL.md", ".claude/skills/doc/SKILL.md"], false), ["storvald:/skills/doc", ".claude/skills/doc"]);
    }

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

    /// Each project knows which of its panes lie in other projects' pages. A
    /// project that closes has none of another's after it, and leaves none in
    /// another's page.
    ///
    /// Red when a pane is open in two projects after a start, or in one whose
    /// own project is closed.
    #[test]
    fn a_project_knows_its_panes_in_other_projects_until_it_closes() {
        use crate::pane_kind::guest_path;

        let [lander, rover, probe]: [PathBuf; 3] = ["lander", "rover", "probe"].map(PathBuf::from);
        let mut tabs: OpenTabs = OpenTabs::default();
        assert!([&lander, &rover, &probe].into_iter().all(|folder| tabs.open(folder)));
        let own = |path: &str| path.to_string();
        tabs.projects[1].open_files = vec![own("notes.md"), guest_path(&lander, "main.rs"), guest_path(&probe, "a.rs")];
        tabs.projects[2].open_files = vec![guest_path(&lander, "terminal:1")];
        assert_eq!(tabs.shown_elsewhere(&lander), [(own("main.rs"), rover.clone()), (own("terminal:1"), probe.clone())]);
        assert_eq!((tabs.shown_elsewhere(&probe), tabs.shown_elsewhere(&rover)), (vec![(own("a.rs"), rover.clone())], Vec::new()));
        tabs.close(&lander);
        assert_eq!(tabs.projects.iter().map(|project| project.open_files.clone()).collect::<Vec<_>>(), [vec![own("notes.md"), guest_path(&probe, "a.rs")], Vec::new()]);
        tabs.close(&rover);
        assert_eq!(tabs.closed.last().map(|project| project.open_files.clone()), Some(vec![own("notes.md")]));
    }

    /// A project whose tab was closed opens as its page was left, and only so
    /// many closed projects are kept.
    ///
    /// Red when a project opened again has lost its open files and its
    /// panes, or when `tabs.json` grows with every project ever opened.
    #[test]
    fn a_closed_project_opens_as_it_was_left() {
        let mut tabs: OpenTabs = OpenTabs::default();
        let (lander, rover): (PathBuf, PathBuf) = ("lander".into(), "rover".into());
        assert!(tabs.open(&lander) && tabs.open(&rover) && !tabs.open(&rover));
        tabs.projects[1].open_files = vec!["src/main.rs".to_string()];
        tabs.close(&rover);
        assert_eq!(tabs.projects.len(), 1);
        // Closed a second time, as after another open: kept once.
        assert!(tabs.open(&rover));
        tabs.close(&rover);
        assert_eq!(tabs.closed.len(), 1);
        assert!(tabs.open(&rover));
        assert_eq!(tabs.projects[1], OpenProject { open_files: vec!["src/main.rs".to_string()], ..OpenProject::new(rover) });
        assert!(tabs.closed.is_empty());

        for at in 0..CLOSED_PROJECT_LIMIT + 3 {
            let folder: PathBuf = format!("project {at}").into();
            assert!(tabs.open(&folder));
            tabs.close(&folder);
        }
        assert_eq!(tabs.closed.len(), CLOSED_PROJECT_LIMIT);
        assert_eq!((tabs.closed[0].folder.clone(), tabs.closed.last().map(|last| last.folder.clone())), (PathBuf::from("project 3"), Some(PathBuf::from(format!("project {}", CLOSED_PROJECT_LIMIT + 2)))), "the ones closed first are forgotten");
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
