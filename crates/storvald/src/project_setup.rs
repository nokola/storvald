//! What Storvald sets up once in a project for Claude Code: Claude's memory
//! of it kept inside it, and what must stay on this PC left out of Git
//! (docs/todo-claude.md/CL33).

use std::path::{Path, PathBuf};

use crate::ai_files::is_in_git;
use crate::claude_code::as_on_disk;

/// Claude Code's settings for one PC, from the project's folder.
const LOCAL_SETTINGS: &str = ".claude/settings.local.json";

/// The setting that says where Claude Code keeps what it learned of a
/// project. Its path is whole, so it cannot lie in a file that Git has.
const MEMORY_SETTING: &str = "autoMemoryDirectory";

/// Where it is kept inside the project: the private side, as Claude Code
/// writes what it likes there.
const PRIVATE_MEMORY: &str = ".claude/memory/ai/private";

/// Whether the project's own `.gitignore` files leave `key`, a path from its
/// folder, out of Git: the one in its folder, and those in the folders over
/// it up to the repository's.
///
/// Needed apart from what Git says on this PC: the person's own list of
/// ignored files may have it, and then every other clone commits it.
fn is_left_out(project: &Path, key: &str, is_folder: bool) -> bool {
    for folder in project.ancestors() {
        let (ignored, _) = ignore::gitignore::Gitignore::new(folder.join(".gitignore"));
        if ignored.matched_path_or_any_parents(project.join(key), is_folder).is_ignore() {
            return true;
        }
        if folder.join(".git").exists() {
            break;
        }
    }
    false
}

/// Adds `line` to the project's `.gitignore`, under `comment`, unless the
/// project leaves that path out already. Nothing for a project in no
/// repository.
///
/// Returns why the file could not be written.
fn leave_out(project: &Path, line: &str, comment: &str) -> Result<(), String> {
    if !is_in_git(project) || is_left_out(project, line.trim_end_matches('/'), line.ends_with('/')) {
        return Ok(());
    }
    let file: PathBuf = project.join(".gitignore");
    let mut text: String = std::fs::read_to_string(&file).unwrap_or_default();
    let end: &str = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str(end);
    }
    if !text.is_empty() {
        text.push_str(end);
    }
    text.push_str(&format!("# {comment}{end}{line}{end}"));
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Has Git leave out Claude Code's settings for this PC.
///
/// Needed in the project's own `.gitignore`: without it another clone
/// commits a path of one PC.
pub fn leave_out_local_settings(project: &Path) -> Result<(), String> {
    leave_out(project, LOCAL_SETTINGS, "Claude Code's settings for this PC only.")
}

/// Whether the project says already where Claude Code keeps its memory of
/// it.
pub fn says_where_memory_is(project: &Path) -> bool {
    let settings: Option<serde_json::Value> = std::fs::read_to_string(project.join(LOCAL_SETTINGS)).ok().and_then(|json| serde_json::from_str(&json).ok());
    settings.is_some_and(|settings| settings.get(MEMORY_SETTING).is_some())
}

/// `json`, the text of a settings file ("": none yet), with Claude's memory
/// kept in `folder`. Every other line stays as the person wrote it.
///
/// Returns why not, when the file holds no settings.
fn with_memory_in(json: &str, folder: &Path) -> Result<String, String> {
    let line: String = format!("\"{MEMORY_SETTING}\": {}", serde_json::to_string(&folder.display().to_string()).map_err(|e| e.to_string())?);
    if json.trim().is_empty() {
        return Ok(format!("{{\n  {line}\n}}\n"));
    }
    let settings: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let is_empty: bool = settings.as_object().ok_or("it holds no settings")?.is_empty();
    let start: usize = json.find('{').ok_or("it holds no settings")? + 1;
    Ok(format!("{}\n  {line}{}{}", &json[..start], if is_empty { "\n" } else { "," }, &json[start..]))
}

/// The folder Claude Code has kept its memory of the project in until now,
/// among its own files in `claude_folder`: of the project's folder, else of
/// the repository it lies in. `None`: it has learned nothing yet.
fn memory_until_now(project: &Path, claude_folder: &Path) -> Option<PathBuf> {
    // Claude Code's name for a project: its path, a dash for each sign that
    // is no letter and no number.
    let name_of = |folder: &Path| -> String { folder.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect() };
    let folder: PathBuf = as_on_disk(project);
    let repository: Option<&Path> = folder.ancestors().find(|above| above.join(".git").exists());
    let known: Vec<(String, PathBuf)> = std::fs::read_dir(claude_folder.join("projects")).ok()?.filter_map(Result::ok).map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path().join("memory"))).collect();
    // `d:\games` and `D:\Games` are two names there.
    [Some(folder.as_path()), repository].into_iter().flatten().find_map(|of| known.iter().find(|(name, memory)| name.eq_ignore_ascii_case(&name_of(of)) && memory.is_dir())).map(|(_, memory)| memory.clone())
}

/// Copies the files in `from`, and in its folders, into `to`; one that is
/// there already stays as it is.
///
/// Returns why it could not, in words for the person.
pub(crate) fn copy_missing(from: &Path, to: &Path) -> Result<(), String> {
    let said = |path: &Path| { let path: String = path.display().to_string(); move |e: std::io::Error| format!("{path}: {e}") };
    std::fs::create_dir_all(to).map_err(said(to))?;
    for entry in std::fs::read_dir(from).map_err(said(from))?.filter_map(Result::ok) {
        let target: PathBuf = to.join(entry.file_name());
        if entry.file_type().is_ok_and(|is| is.is_dir()) {
            copy_missing(&entry.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(entry.path(), &target).map_err(said(&target))?;
        }
    }
    Ok(())
}

/// Keeps Claude's memory of the project inside the project, from its next
/// session on. What it has learned until now is copied there, so nothing is
/// forgotten; the files it lay in stay. `claude_folder`: Claude Code's own
/// (`~/.claude`).
///
/// Gotcha: Git leaves the folder out first, then the memory goes in: no
/// moment has it open to a commit.
///
/// Returns why it could not be done, in words for the person.
pub fn keep_memory_inside(project: &Path, claude_folder: &Path) -> Result<(), String> {
    leave_out_local_settings(project)?;
    leave_out(project, &format!("{PRIVATE_MEMORY}/"), "Claude's private memory stays on this PC.")?;
    let memory: PathBuf = as_on_disk(project).join(PRIVATE_MEMORY.replace('/', std::path::MAIN_SEPARATOR_STR));
    match memory_until_now(project, claude_folder) {
        Some(until_now) => copy_missing(&until_now, &memory)?,
        None => std::fs::create_dir_all(&memory).map_err(|e| format!("{}: {e}", memory.display()))?,
    }
    let file: PathBuf = project.join(LOCAL_SETTINGS);
    let json: String = std::fs::read_to_string(&file).unwrap_or_default();
    let json: String = with_memory_in(&json, &memory).map_err(|why| format!("{}: {why}", file.display()))?;
    std::fs::write(&file, json).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project in a repository, in a folder of the test's own, and Claude
    /// Code's folder beside it.
    fn project(name: &str) -> (PathBuf, PathBuf) {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_setup_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("game/.git")).expect("the folder can be made");
        std::fs::create_dir_all(folder.join("claude/projects")).expect("the folder can be made");
        (folder.join("game"), folder.join("claude"))
    }

    fn read(file: PathBuf) -> String {
        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
    }

    /// A line is added once, after what is there, with the file's own line
    /// ends, and not when a `.gitignore` of the repository has it.
    #[test]
    fn local_settings_are_left_out_of_git_once() {
        let (game, _) = project("ignore");
        leave_out_local_settings(&game).expect("written");
        let once: String = read(game.join(".gitignore"));
        assert_eq!(once, "# Claude Code's settings for this PC only.\n.claude/settings.local.json\n");
        leave_out_local_settings(&game).expect("nothing to do");
        assert_eq!(read(game.join(".gitignore")), once);

        std::fs::write(game.join(".gitignore"), "target/\r\n*.tmp").expect("written");
        leave_out_local_settings(&game).expect("written");
        assert_eq!(read(game.join(".gitignore")), "target/\r\n*.tmp\r\n\r\n# Claude Code's settings for this PC only.\r\n.claude/settings.local.json\r\n");

        // A project in a folder of that repository, which the file covers
        // only with a pattern for every folder.
        let inner: PathBuf = game.join("apps/web");
        std::fs::create_dir_all(&inner).expect("the folder can be made");
        std::fs::write(game.join(".gitignore"), "settings.local.json\n").expect("written");
        leave_out_local_settings(&inner).expect("nothing to do");
        assert!(!inner.join(".gitignore").exists(), "the repository leaves it out");
        std::fs::write(game.join(".gitignore"), "/.claude/settings.local.json\n").expect("written");
        leave_out_local_settings(&inner).expect("written");
        assert!(inner.join(".gitignore").exists());

        // No repository: no file.
        std::fs::remove_dir_all(game.join(".git")).expect("deleted");
        std::fs::remove_file(inner.join(".gitignore")).expect("deleted");
        leave_out_local_settings(&inner).expect("nothing to do");
        assert!(!inner.join(".gitignore").exists());
        let _ = std::fs::remove_dir_all(game.parent().expect("the test's folder"));
    }

    /// What Claude has learned comes along, the settings the person wrote
    /// stay, and Git sees none of it.
    #[test]
    fn claudes_memory_moves_in_with_what_it_learned() {
        let (game, claude) = project("memory");
        let name: String = as_on_disk(&game).display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let until_now: PathBuf = claude.join("projects").join(name.to_uppercase()).join("memory");
        std::fs::create_dir_all(until_now.join("deep")).expect("the folder can be made");
        std::fs::write(until_now.join("MEMORY.md"), "- [Fuel](fuel.md)").expect("written");
        std::fs::write(until_now.join("deep/fuel.md"), "It leaks").expect("written");
        std::fs::create_dir_all(game.join(".claude/memory/ai/private")).expect("the folder can be made");
        std::fs::write(game.join(".claude/memory/ai/private/MEMORY.md"), "- mine").expect("written");
        std::fs::write(game.join(LOCAL_SETTINGS), "{\n  // none\n}").expect("written");
        assert!(!says_where_memory_is(&game));
        assert!(keep_memory_inside(&game, &claude).expect_err("no JSON: left as it is").contains("settings.local.json"));
        assert_eq!(read(game.join(LOCAL_SETTINGS)), "{\n  // none\n}");

        std::fs::write(game.join(LOCAL_SETTINGS), "{\n  \"zoom\": 2,\n  \"a\": [1]\n}\n").expect("written");
        keep_memory_inside(&game, &claude).expect("done");
        assert!(says_where_memory_is(&game));
        let settings: String = read(game.join(LOCAL_SETTINGS));
        assert!(settings.ends_with(",\n  \"zoom\": 2,\n  \"a\": [1]\n}\n"), "{settings}");
        let memory: PathBuf = PathBuf::from(serde_json::from_str::<serde_json::Value>(&settings).expect("JSON")[MEMORY_SETTING].as_str().expect("a path"));
        assert!(memory.is_absolute());
        assert_eq!((read(memory.join("deep/fuel.md")), read(memory.join("MEMORY.md"))), ("It leaks".to_string(), "- mine".to_string()), "a file that is there stays");
        assert!(until_now.join("deep/fuel.md").exists(), "the old files stay");
        assert!(is_left_out(&game, ".claude/memory/ai/private/deep/fuel.md", false) && is_left_out(&game, LOCAL_SETTINGS, false));
        assert!(!is_left_out(&game, ".claude/memory/ai/public/fuel.md", false));
        let _ = std::fs::remove_dir_all(game.parent().expect("the test's folder"));
    }

    #[test]
    fn a_settings_file_is_made_when_there_is_none() {
        let folder: &Path = Path::new("/games/\"moon\"");
        assert_eq!(with_memory_in("", folder).expect("made"), "{\n  \"autoMemoryDirectory\": \"/games/\\\"moon\\\"\"\n}\n");
        let empty: String = with_memory_in("{}", folder).expect("made");
        assert!(serde_json::from_str::<serde_json::Value>(&empty).is_ok(), "{empty}");
        assert!(with_memory_in("[1]", folder).is_err());
    }
}
