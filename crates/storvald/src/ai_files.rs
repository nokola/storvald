//! The rules, the memory and the skills an AI agent reads in a project,
//! read from the disk: what the side pane's "Skills & rules" lists.
//!
//! They lie where Claude Code looks for them, the same shape twice: in the
//! project's `.claude` folder, and in the person's own (`~/.claude`), which
//! every project on the PC gets. A folder in them says whose it is:
//! `rules/human`, `rules/ai`, `memory/ai/public`
//! (docs/todo-claude.md/CL31). What Storvald carries itself (`system_set`)
//! stands beside the person's own: it too is for every project
//! (docs/todo-claude.md/CL54).

use std::path::{Path, PathBuf};

use crate::offer::OwnFile;
use crate::project_files::is_in;
use crate::system_set::{SETS, UPDATES_PATH, carried_rules, carried_skills};

/// The project's own folder of them, from the project's folder.
const PROJECT_FOLDER: &str = ".claude";

/// The person's own rules of one project, in no repository: Claude Code's
/// name for the file.
const LOCAL_RULES: &str = "CLAUDE.local.md";

/// The memory that stays on this PC, from a `.claude` folder.
const PRIVATE_MEMORY: &str = "memory/ai/private";

/// The list of a memory folder's facts, no fact itself.
const MEMORY_INDEX: &str = "MEMORY.md";

/// One file an AI agent reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiFile {
    /// Where it is, with `/` between the parts: from the project's folder
    /// for one of the project, whole for one of the person's own.
    pub path: String,
    /// What its row says: its name, and before it the folders it lies in
    /// under its group's (`web/forms.md`); a skill's own name (`doc`).
    pub name: String,
}

/// The files of one folder of rules or memory, or the skills of one owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiGroup {
    /// The folder, from the `.claude` folder (`memory/ai/public`). Skills all
    /// lie in one folder, so a group of them has a name of the same shape
    /// (`skills/storvald`).
    pub folder: String,
    /// What its row says: whose the files are ("Yours"), or who gets them
    /// ("Public").
    pub title: String,
    pub files: Vec<AiFile>,
}

impl AiGroup {
    /// How many facts or rules it holds: its files but the index.
    pub fn count(&self) -> usize {
        self.files.iter().filter(|file| file.name != MEMORY_INDEX).count()
    }
}

/// Files of one kind: those in a folder that says whose they are, and those
/// beside such folders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiPart {
    pub groups: Vec<AiGroup>,
    pub files: Vec<AiFile>,
}

impl AiPart {
    /// How many files it holds in all, the indexes left out.
    pub fn count(&self) -> usize {
        self.groups.iter().map(AiGroup::count).sum::<usize>() + self.files.iter().filter(|file| file.name != MEMORY_INDEX).count()
    }
}

/// The rules, the memory and the skills of one project, or of every project on
/// the PC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiLevel {
    pub rules: AiPart,
    pub memory: AiPart,
    /// Each skill's `SKILL.md`, by the skill's name.
    pub skills: AiPart,
}

impl AiLevel {
    /// Every file of it.
    pub fn files(&self) -> impl Iterator<Item = &AiFile> {
        [&self.rules, &self.memory, &self.skills].into_iter().flat_map(|part| part.groups.iter().flat_map(|group| &group.files).chain(&part.files))
    }

    /// Whether it holds nothing at all.
    pub fn is_empty(&self) -> bool {
        self.rules.count() + self.memory.count() + self.skills.count() == 0
    }
}

/// The folders these files lie in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiFolders {
    /// The project's folder.
    pub project: PathBuf,
    /// The person's own `.claude` folder. `None`: not looked at, as in a
    /// test.
    pub system: Option<PathBuf>,
}

impl AiFolders {
    /// The folders of the person's own that hold such files: those a page
    /// asks to hear of.
    ///
    /// Needed in place of the whole `.claude` folder: Claude Code writes its
    /// transcripts there, many times a second while it works.
    pub fn system_parts(&self) -> Vec<PathBuf> {
        self.system.iter().flat_map(|system| ["rules", "memory", "skills"].map(|part| system.join(part))).collect()
    }
}

/// Every file an AI agent reads in a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiFiles {
    pub project: AiLevel,
    /// What every project on the PC has: the person's own, and what Storvald
    /// carries itself (`system_set`).
    pub system: AiLevel,
    /// The project's files that stay on this PC, by their paths: its private
    /// memory and `CLAUDE.local.md`. Empty for a project in no Git
    /// repository: nothing of it is committed, so nothing is kept from it.
    pub private: Vec<String>,
    /// What a row says beside a file's name, by the file's path, where the
    /// person's own and one that this version of Storvald carries have one
    /// name (`said_beside`).
    pub beside: Vec<(String, &'static str)>,
    /// What the rules and skills Storvald took from GitHub changed: a row
    /// over every project's ("2 skills updated"). `None`: it took none.
    pub updated: Option<AiFile>,
}

impl AiFiles {
    /// Reads the names of the files in `folders`; what is in them is read
    /// when one opens.
    pub fn read(folders: &AiFolders) -> AiFiles {
        let mut project: AiLevel = read_level(&folders.project.join(PROJECT_FOLDER), PROJECT_FOLDER);
        for (at, name) in ["CLAUDE.md", LOCAL_RULES].into_iter().filter(|name| folders.project.join(name).is_file()).enumerate() {
            project.rules.files.insert(at, AiFile { path: name.to_string(), name: name.to_string() });
        }
        let private_folder: String = format!("{PROJECT_FOLDER}/{PRIVATE_MEMORY}");
        let private: Vec<String> = if is_in_git(&folders.project) {
            let of_memory = project.memory.groups.iter().flat_map(|group| &group.files).filter(|file| is_in(&file.path, &private_folder) && file.name != MEMORY_INDEX);
            project.rules.files.iter().filter(|file| file.name == LOCAL_RULES).chain(of_memory).map(|file| file.path.clone()).collect()
        } else {
            Vec::new()
        };
        let mut system: AiLevel = folders.system.as_deref().map(persons_level).unwrap_or_default();
        let beside: Vec<(String, &'static str)> = folders.system.as_deref().map(|claude_folder| said_beside(claude_folder, &system)).unwrap_or_default();
        add_carried(&mut system);
        let updated: Option<AiFile> = SETS.changes().map(|changes| AiFile { path: UPDATES_PATH.to_string(), name: changes.title.clone() });
        AiFiles { project, system, private, beside, updated }
    }

    /// Whether a change of `key`, a path from the project's folder, can
    /// change what `read` finds.
    ///
    /// Needed finer than the `.claude` folder: Claude Code keeps whole copies
    /// of the project there (`.claude/worktrees`), and a build in one writes
    /// thousands of files.
    pub fn is_one(key: &str) -> bool {
        [".claude", ".claude/CLAUDE.md", "CLAUDE.md", LOCAL_RULES, ".git"].contains(&key) || [".claude/rules", ".claude/memory", ".claude/skills"].iter().any(|part| is_in(key, part))
    }
}

/// The person's own rules, memory and skills in their `claude_folder`
/// (`~/.claude`).
pub(crate) fn persons_level(claude_folder: &Path) -> AiLevel {
    read_level(claude_folder, &path_text(claude_folder))
}

/// What the rows of files with one name say, the person's own among `own` and
/// the one Storvald carries: which of the two Claude uses, and that they say
/// the same, so the person's may go. A fact never takes the place of a rule
/// (`OwnFile::in_place_of`), so Claude reads those two twice.
///
/// Needed because nothing else leads the person to the file, where they can
/// take theirs away (`offer`).
fn said_beside(claude_folder: &Path, own: &AiLevel) -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for own in own.files().filter_map(|file| OwnFile::of(claude_folder, &file.path)).filter(|own| own.carried().is_some()) {
        let Some(storvalds) = own.in_place_of() else {
            out.push((own.path(), "twice"));
            continue;
        };
        out.push((storvalds, "yours is used"));
        if own.is_carried_whole() {
            out.push((own.path(), "as Storvald's"));
        }
    }
    out
}

/// Puts what Storvald carries beside the person's own in `system`, in a group
/// "Storvald's" of the rules and one of the skills.
///
/// The files are those inside Storvald. Their copies that Claude Code reads
/// (`system_set::write_rules`) are left out; a file of another name beside
/// those copies stays.
fn add_carried(system: &mut AiLevel) {
    let mut group_of_rules: AiGroup = AiGroup { folder: "rules/storvald".to_string(), title: "Storvald's".to_string(), files: carried_rules() };
    if let Some(at) = system.rules.groups.iter().position(|group| group.folder == group_of_rules.folder) {
        let copies: AiGroup = system.rules.groups.remove(at);
        group_of_rules.files.extend(copies.files.into_iter().filter(|file| !SETS.rules().iter().any(|(name, _)| *name == file.name)));
    }
    system.rules.groups.push(group_of_rules);
    sort_groups(&mut system.rules.groups);
    let own: Vec<AiFile> = std::mem::take(&mut system.skills.files);
    if !own.is_empty() {
        system.skills.groups.push(AiGroup { folder: "skills/human".to_string(), title: "Yours".to_string(), files: own });
    }
    system.skills.groups.push(AiGroup { folder: "skills/storvald".to_string(), title: "Storvald's".to_string(), files: carried_skills() });
}

/// `path` as a row and a pane name it: with `/` between its parts.
pub(crate) fn path_text(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// Whether `folder` lies in a Git repository: it has a `.git`, or a folder
/// over it has.
pub(crate) fn is_in_git(folder: &Path) -> bool {
    folder.ancestors().any(|above| above.join(".git").exists())
}

/// The `.claude` folder at `folder`, whose files are named from `key` on.
fn read_level(folder: &Path, key: &str) -> AiLevel {
    let mut rules: AiPart = grouped(&folder.join("rules"), key, "rules");
    if folder.join("CLAUDE.md").is_file() {
        rules.files.insert(0, AiFile { path: format!("{key}/CLAUDE.md"), name: if key == PROJECT_FOLDER { format!("{PROJECT_FOLDER}/CLAUDE.md") } else { "CLAUDE.md".to_string() } });
    }
    let mut skills: Vec<AiFile> = names_in(&folder.join("skills"))
        .into_iter()
        .filter(|name| folder.join("skills").join(name).join("SKILL.md").is_file())
        .map(|name| AiFile { path: format!("{key}/skills/{name}/SKILL.md"), name })
        .collect();
    skills.sort_by_key(|skill| skill.name.to_lowercase());
    AiLevel { rules, memory: grouped(&folder.join("memory"), key, "memory"), skills: AiPart { files: skills, ..AiPart::default() } }
}

/// The names of what lies in `folder`; none when it cannot be read.
fn names_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder).map(|entries| entries.filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Reads the Markdown files under `folder`, at any depth, into `found`, each
/// named from `folder` (`human/code.md`).
///
/// Gotcha: passes a folder that is a link to another, as it may lead back
/// here.
fn find_markdown(folder: &Path, under: &str, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.filter_map(Result::ok) {
        let name: String = entry.file_name().to_string_lossy().into_owned();
        let key: String = if under.is_empty() { name.clone() } else { format!("{under}/{name}") };
        // What the folder's own list says of it: a look at each file would
        // cost more than all the rest, and the first frame waits for this.
        let Ok(is) = entry.file_type() else { continue };
        if is.is_dir() {
            find_markdown(&entry.path(), &key, found);
        } else if name.to_lowercase().ends_with(".md") && (is.is_file() || entry.path().is_file()) {
            found.push(key);
        }
    }
}

/// The group a file of `part` ("rules", "memory") named `name` from that
/// part's folder goes in: its folder from there, and what its row says.
/// `None`: it lies in the part's folder itself.
fn group_of<'a>(part: &str, name: &'a str) -> Option<(&'a str, String)> {
    let (first, rest): (&str, &str) = name.split_once('/')?;
    if part == "memory" && first == "ai" && let Some((second, _)) = rest.split_once('/') {
        let title: String = match second {
            "public" => "Public".to_string(),
            "private" => "Private".to_string(),
            other => format!("Claude's, {other}"),
        };
        return Some((&name[..first.len() + 1 + second.len()], title));
    }
    let title: String = match first {
        "human" => "Yours".to_string(),
        "ai" => "Claude's".to_string(),
        "storvald" => "Storvald's".to_string(),
        other => other.to_string(),
    };
    Some((first, title))
}

/// Where a group with `title` stands among the others: the person's first,
/// then Claude's, then Storvald's, then every other by name.
fn place_of(title: &str) -> usize {
    ["Yours", "Claude's", "Public", "Private", "Storvald's"].iter().position(|known| *known == title).unwrap_or(usize::MAX)
}

/// Puts the groups of one part in the order their rows have (`place_of`).
fn sort_groups(groups: &mut [AiGroup]) {
    groups.sort_by_cached_key(|group| (place_of(&group.title), group.title.to_lowercase()));
}

/// The Markdown files under `folder`, which is `part` of the `.claude`
/// folder named `key`, by whose they are.
fn grouped(folder: &Path, key: &str, part: &str) -> AiPart {
    let mut names: Vec<String> = Vec::new();
    find_markdown(folder, "", &mut names);
    // By name, a folder's index before its facts.
    names.sort_by_cached_key(|name| (!name.ends_with(MEMORY_INDEX), name.to_lowercase()));
    let mut out: AiPart = AiPart::default();
    for name in names {
        let path: String = format!("{key}/{part}/{name}");
        let Some((group, title)) = group_of(part, &name) else {
            out.files.push(AiFile { path, name });
            continue;
        };
        let file: AiFile = AiFile { path, name: name[group.len() + 1..].to_string() };
        let folder: String = format!("{part}/{group}");
        match out.groups.iter_mut().find(|known| known.folder == folder) {
            Some(known) => known.files.push(file),
            None => out.groups.push(AiGroup { folder, title, files: vec![file] }),
        }
    }
    // A folder with an empty index alone holds nothing yet.
    out.groups.retain(|group| group.count() > 0);
    sort_groups(&mut out.groups);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system_set::RULES;

    /// Writes empty `files` into a folder of the test's own.
    fn folder_with(name: &str, files: &[&str]) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_ai_files_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        for file in files {
            let path: PathBuf = folder.join(file);
            std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
            std::fs::write(path, "").expect("the file can be written");
        }
        folder
    }

    /// A part as its rows read: a group's title and its files' names, then
    /// the files beside the groups.
    fn says(part: &AiPart) -> Vec<String> {
        part.groups.iter().map(|group| format!("{}: {}", group.title, group.files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>().join(" "))).chain(part.files.iter().map(|file| file.name.clone())).collect()
    }

    /// Rules and memory are listed by whose they are, the person's first;
    /// a folder nobody knows keeps its own name, and an index alone is
    /// nothing.
    #[test]
    fn files_are_listed_by_whose_they_are() {
        let folder: PathBuf = folder_with("whose", &[
            "game/CLAUDE.md",
            "game/.claude/CLAUDE.md",
            "game/.claude/rules/human/code.md",
            "game/.claude/rules/human/web/forms.md",
            "game/.claude/rules/ai/levels.md",
            "game/.claude/rules/team/review.md",
            "game/.claude/rules/loose.md",
            "game/.claude/rules/notes.txt",
            "game/.claude/memory/human/MEMORY.md",
            "game/.claude/memory/ai/public/a-fact.md",
            "game/.claude/memory/ai/public/MEMORY.md",
            "game/.claude/skills/level-design/SKILL.md",
            "game/.claude/skills/not-a-skill/readme.md",
            "home/CLAUDE.md",
            "home/rules/storvald/treat.md",
            "home/rules/storvald/ui-text.md",
        ]);
        let home: PathBuf = folder.join("home");
        let files: AiFiles = AiFiles::read(&AiFolders { project: folder.join("game"), system: Some(home.clone()) });
        assert_eq!(says(&files.project.rules), ["Yours: code.md web/forms.md", "Claude's: levels.md", "team: review.md", "CLAUDE.md", ".claude/CLAUDE.md", "loose.md"]);
        assert_eq!(says(&files.project.memory), ["Public: MEMORY.md a-fact.md"], "the person's has an index alone");
        assert_eq!((files.project.memory.count(), files.project.rules.count()), (1, 7));
        assert_eq!(files.project.skills.files, [AiFile { path: ".claude/skills/level-design/SKILL.md".to_string(), name: "level-design".to_string() }]);
        assert_eq!(files.project.rules.groups[0].files[0].path, ".claude/rules/human/code.md");
        assert_eq!(says(&files.system.rules), ["Storvald's: bool-names.md docs-text.md todo-trackers.md treat-repos-as-public.md ui-text.md treat.md", "CLAUDE.md"], "a rule Storvald carries has one row, its copy in the person's folder none");
        assert_eq!(files.system.rules.groups[0].files[4].path, "storvald:/rules/ui-text.md");
        assert_eq!(files.system.rules.files[0].path, format!("{}/CLAUDE.md", path_text(&home)), "a whole path: it lies in no project");
        let nowhere: AiFiles = AiFiles::read(&AiFolders { project: folder.join("nowhere"), system: None });
        assert!(nowhere.project.is_empty());
        assert_eq!(says(&nowhere.system.skills), ["Storvald's: doc explain-comments make-todo new-project noise-free-copy see-live see-pages"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The person's own rule or skill is used in place of Storvald's of the same
    /// name, and both rows say what that means. A fact of that name changes
    /// nothing: it is read as well.
    #[test]
    fn a_name_of_storvalds_is_told_beside_both() {
        let folder: PathBuf = folder_with("beside", &["rules/human/ui-text.md", "rules/ai/mine.md", "skills/doc/SKILL.md", "skills/land/SKILL.md", "memory/ai/public/treat-repos-as-public.md"]);
        let files = || AiFiles::read(&AiFolders { project: folder.join("nowhere"), system: Some(folder.clone()) });
        let home: String = path_text(&folder);
        let beside = |path: &str, words: &'static str| (path.to_string(), words);
        let (rule, skill, fact) = (beside("storvald:/rules/ui-text.md", "yours is used"), beside("storvald:/skills/doc/SKILL.md", "yours is used"), beside(&format!("{home}/memory/ai/public/treat-repos-as-public.md"), "twice"));
        let read: AiFiles = files();
        assert_eq!(read.beside, [rule.clone(), fact.clone(), skill.clone()]);
        assert_eq!(says(&read.system.skills), ["Yours: doc land", "Storvald's: doc explain-comments make-todo new-project noise-free-copy see-live see-pages"]);
        assert_eq!(says(&read.system.rules), ["Yours: ui-text.md", "Claude's: mine.md", "Storvald's: bool-names.md docs-text.md todo-trackers.md treat-repos-as-public.md ui-text.md"]);
        std::fs::write(folder.join("rules/human/ui-text.md"), RULES.iter().find(|(name, _)| *name == "ui-text.md").expect("carried").1).expect("the file can be written");
        assert_eq!(files().beside, [rule, beside(&format!("{home}/rules/human/ui-text.md"), "as Storvald's"), fact, skill]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// What stays on this PC: the facts in the private folder, not its
    /// index, and `CLAUDE.local.md`. A project in no repository has none.
    #[test]
    fn private_files_are_those_of_a_project_in_git() {
        let files: [&str; 4] = [".claude/memory/ai/private/MEMORY.md", ".claude/memory/ai/private/my-phone.md", "CLAUDE.local.md", ".claude/memory/ai/public/fact.md"];
        let folder: PathBuf = folder_with("private", &files);
        let read = |project: PathBuf| AiFiles::read(&AiFolders { project, system: None }).private;
        assert!(read(folder.clone()).is_empty(), "no repository");
        std::fs::create_dir(folder.join(".git")).expect("the folder can be made");
        assert_eq!(read(folder.clone()), ["CLAUDE.local.md", ".claude/memory/ai/private/my-phone.md"]);
        // A project in a folder of a repository.
        let inner: PathBuf = folder.join("apps/game");
        std::fs::create_dir_all(inner.join(".claude/memory/ai/private")).expect("the folder can be made");
        assert!(read(inner.clone()).is_empty());
        std::fs::write(inner.join(".claude/memory/ai/private/one.md"), "").expect("the file can be written");
        assert_eq!(read(inner), [".claude/memory/ai/private/one.md"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_change_that_matters_is_told_from_any_other() {
        for key in [".claude", ".claude/rules/ai/a.md", "CLAUDE.md", "CLAUDE.local.md", ".git"] {
            assert!(AiFiles::is_one(key), "{key}");
        }
        for key in ["docs/CLAUDE.md", ".git/index", "src/main.rs", ".claudex/a.md", ".claude/worktrees/a/target/b.rs"] {
            assert!(!AiFiles::is_one(key), "{key}");
        }
    }
}
