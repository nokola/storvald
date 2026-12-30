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

/// One of Storvald's windows with tabs: its first window, or one a tab was
/// moved out into (`tabs_window_page`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TabsWindowId(u32);

impl TabsWindowId {
    /// Storvald's first window, which has Home.
    pub const FIRST: TabsWindowId = TabsWindowId(0);

    /// Whether this is the first window: a tab there is written with no
    /// window.
    fn is_first(&self) -> bool {
        *self == TabsWindowId::FIRST
    }

    /// The name TurboDot knows the window by (`Nav::show_window`). The first
    /// window has none: it is the program's.
    pub fn name(self) -> turbodot::WindowName {
        turbodot::WindowName::from(format!("tabs-{}", self.0))
    }
}

/// The tabs beside Home, of all of Storvald's windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenTabs {
    /// Folder of the project whose tab is picked in the first window.
    /// `None`: Home is.
    pub picked: Option<PathBuf>,
    /// The projects that have a tab, in the order they were opened, each
    /// once. Those of one window are in the order of its strip.
    pub projects: Vec<OpenProject>,
    /// The folder of the project whose tab is picked in each window but the
    /// first: one a window.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub picked_elsewhere: Vec<PathBuf>,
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
    /// The window its tab is in.
    #[serde(skip_serializing_if = "TabsWindowId::is_first")]
    pub window: TabsWindowId,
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
    /// What the last look at its sessions found: those that ran, and the
    /// conversations used last (`ProjectPage::look_to_keep`).
    ///
    /// Needed so "Working on" has its rows in the first frame: a look comes
    /// from a thread, a moment after it, and then replaces this one.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "look_or_none")]
    pub last_look: Option<Look>,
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

    /// Gives the project in `folder` a tab in the first window, after the
    /// tabs there. One whose tab was closed is as its page was left then
    /// (`OpenTabs::close`); any other is new.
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
        self.picked_elsewhere.retain(|picked| picked != folder);
        self.closed.retain(|closed| closed.folder != folder);
        self.closed.push(OpenProject { window: TabsWindowId::FIRST, terminals: Vec::new(), ..left });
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

    /// Whether the tab of the project in `folder` is picked in its window: the
    /// window shows its page.
    pub fn is_picked(&self, folder: &Path) -> bool {
        self.project(folder).is_some_and(|project| if project.window == TabsWindowId::FIRST { self.picked.as_deref() == Some(folder) } else { self.picked_in(project.window) == Some(folder) })
    }

    /// The projects whose tabs are in `window`, in its strip's order.
    pub fn in_window(&self, window: TabsWindowId) -> impl Iterator<Item = &OpenProject> {
        self.projects.iter().filter(move |project| project.window == window)
    }

    /// The windows but the first that have a tab, each once, in the order
    /// of their first tabs.
    pub fn windows(&self) -> Vec<TabsWindowId> {
        let mut windows: Vec<TabsWindowId> = Vec::new();
        for project in &self.projects {
            if project.window != TabsWindowId::FIRST && !windows.contains(&project.window) {
                windows.push(project.window);
            }
        }
        windows
    }

    /// Puts the tab of `folder` into a window of its own: the one with the
    /// lowest number that no tab is in. A number is used again, so the
    /// places TurboDot keeps under the windows' names stay few.
    ///
    /// Returns that window; `None` when `folder` has no tab.
    pub fn move_into_new_window(&mut self, folder: &Path) -> Option<TabsWindowId> {
        let at: usize = self.projects.iter().position(|project| project.folder == folder)?;
        let free: u32 = (1..).find(|number| !self.projects.iter().any(|project| project.window == TabsWindowId(*number))).expect("a number is free");
        self.projects[at].window = TabsWindowId(free);
        self.note_picked_in(TabsWindowId(free), folder);
        Some(TabsWindowId(free))
    }

    /// The folder of the project whose tab is picked in `window`, which is
    /// not the first.
    pub fn picked_in(&self, window: TabsWindowId) -> Option<&Path> {
        self.picked_elsewhere.iter().map(PathBuf::as_path).find(|folder| self.project(folder).is_some_and(|project| project.window == window))
    }

    /// Writes down that the tab of `folder` is the one picked in `window`,
    /// which is not the first.
    pub fn note_picked_in(&mut self, window: TabsWindowId, folder: &Path) {
        let is_elsewhere = |tabs: &OpenTabs, picked: &Path| tabs.project(picked).is_some_and(|project| project.window != window && project.window != TabsWindowId::FIRST);
        let mut picked: Vec<PathBuf> = std::mem::take(&mut self.picked_elsewhere);
        picked.retain(|other| is_elsewhere(self, other));
        if window != TabsWindowId::FIRST {
            picked.push(folder.to_path_buf());
        }
        self.picked_elsewhere = picked;
    }

    /// Puts every tab of `window` into the first window, after the tabs
    /// there.
    ///
    /// Returns the folders of those projects, in their strip's order.
    pub fn give_back_to_first(&mut self, window: TabsWindowId) -> Vec<PathBuf> {
        self.move_all_into(window, TabsWindowId::FIRST, usize::MAX)
    }

    /// Puts every tab of window `from` into window `to`, before the tab that
    /// is at `place` in `to`'s strip, or after `to`'s tabs when it has none
    /// there. None of them is written down as its window's picked tab after
    /// it: the page that takes them says which one is.
    ///
    /// Returns the folders of those projects, in their strip's order: none
    /// when `from` is `to`, or the first window, whose tabs stay.
    pub fn move_all_into(&mut self, from: TabsWindowId, to: TabsWindowId, place: usize) -> Vec<PathBuf> {
        if from == to || from == TabsWindowId::FIRST {
            return Vec::new();
        }
        let (mut moved, mut stay): (Vec<OpenProject>, Vec<OpenProject>) = std::mem::take(&mut self.projects).into_iter().partition(|project| project.window == from);
        let folders: Vec<PathBuf> = moved.iter().map(|project| project.folder.clone()).collect();
        moved.iter_mut().for_each(|project| project.window = to);
        let at: usize = stay.iter().enumerate().filter(|(_, open)| open.window == to).map(|(at, _)| at).nth(place).unwrap_or(stay.len());
        stay.splice(at..at, moved);
        self.projects = stay;
        self.picked_elsewhere.retain(|picked| !folders.contains(picked));
        folders
    }

    /// Puts the tab of `folder` into the first window, after the tabs there.
    ///
    /// Returns false when `folder` has no tab, or its tab is there already.
    pub fn give_one_back_to_first(&mut self, folder: &Path) -> bool {
        let Some(from) = self.projects.iter().position(|project| project.folder == folder && project.window != TabsWindowId::FIRST) else { return false };
        let mut project: OpenProject = self.projects.remove(from);
        project.window = TabsWindowId::FIRST;
        self.projects.push(project);
        true
    }

    /// Puts the tab of `folder` at `place` among the tabs of its window.
    ///
    /// Returns false when `folder` has no tab.
    pub fn move_in_its_window(&mut self, folder: &Path, place: usize) -> bool {
        let Some(from) = self.projects.iter().position(|open| open.folder == folder) else { return false };
        let project: OpenProject = self.projects.remove(from);
        // Before the tab that is at `place` in that window now; after all of
        // them when there is none.
        let at: usize = self.projects.iter().enumerate().filter(|(_, open)| open.window == project.window).map(|(at, _)| at).nth(place).unwrap_or(self.projects.len());
        self.projects.insert(at, project);
        true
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

    /// A project whose tab was closed opens as its page was left, in the
    /// first window, and only so many closed projects are kept.
    ///
    /// Red when a project opened again has lost its open files and its
    /// panes, or when `tabs.json` grows with every project ever opened.
    #[test]
    fn a_closed_project_opens_as_it_was_left() {
        let mut tabs: OpenTabs = OpenTabs::default();
        let (lander, rover): (PathBuf, PathBuf) = ("lander".into(), "rover".into());
        assert!(tabs.open(&lander) && tabs.open(&rover) && !tabs.open(&rover));
        let window: TabsWindowId = tabs.move_into_new_window(&rover).expect("Rover has a tab");
        tabs.projects[1].open_files = vec!["src/main.rs".to_string()];
        tabs.close(&rover);
        assert_eq!((tabs.projects.len(), tabs.picked_in(window)), (1, None));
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
