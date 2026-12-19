//! What Storvald carries for every project on the PC: its system rules and
//! its system skills, written where Claude Code reads them
//! (docs/todo-claude.md/CL32).
//!
//! The person changes one by making it their own (`copy_to_own`): a rule or a
//! skill of theirs with the same name takes its place, and Claude gets theirs
//! alone (docs/todo-claude.md/CL54).

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::ai_files::{AiFile, path_text};
use crate::offer::{OwnFile, OwnKind, own_versions};
use crate::skills::Skill;

// `RULES` and `SKILLS`: what lies in `system/`, listed by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/system_set.rs"));

/// What the path of a file Storvald carries begins with, among the paths of
/// open files (`storvald:/rules/ui-text.md`). No file's path does: `:` comes
/// after a drive's letter alone.
const PATH_START: &str = "storvald:/";

/// What lies behind the path of a file Storvald carries: a rule's name and its
/// text, or a skill's name and its `SKILL.md`.
enum Carried {
    Rule(&'static str, &'static str),
    Skill(&'static str, &'static str),
}

fn carried_at(path: &str) -> Option<Carried> {
    let (part, name): (&str, &str) = path.strip_prefix(PATH_START)?.split_once('/')?;
    match part {
        "rules" => RULES.iter().find(|(rule, _)| *rule == name).map(|(rule, text)| Carried::Rule(rule, text)),
        "skills" => SKILLS.iter().find(|(skill, _)| name.strip_suffix("/SKILL.md") == Some(skill)).map(|(skill, text)| Carried::Skill(skill, text)),
        _ => None,
    }
}

/// The path of the rule or the skill named `name` that Storvald carries.
/// `None` for a fact: it carries none.
pub fn carried_path(kind: OwnKind, name: &str) -> Option<String> {
    match kind {
        OwnKind::Rule => Some(format!("{PATH_START}rules/{name}")),
        OwnKind::Skill => Some(format!("{PATH_START}skills/{name}/SKILL.md")),
        OwnKind::Fact => None,
    }
}

/// The files of `set`, all of one `kind`, each with a path that opens it like a
/// file.
fn rows_of(kind: OwnKind, set: &[(&str, &str)]) -> Vec<AiFile> {
    set.iter().filter_map(|(name, _)| Some(AiFile { path: carried_path(kind, name)?, name: name.to_string() })).collect()
}

/// Every rule Storvald carries, as the side pane's "Skills & rules" lists
/// them.
///
/// Needed apart from the copies Claude Code reads (`write_rules`): those are
/// there only once a session was started, and a person could change them.
pub fn carried_rules() -> Vec<AiFile> {
    rows_of(OwnKind::Rule, RULES)
}

/// Every skill Storvald carries, as `carried_rules` has its rules.
pub fn carried_skills() -> Vec<AiFile> {
    rows_of(OwnKind::Skill, SKILLS)
}

/// Whether Storvald carries a file at `path` (`storvald:/rules/ui-text.md`).
pub fn is_carried(path: &str) -> bool {
    carried_at(path).is_some()
}

/// The Markdown that shows for the file at `path` of those Storvald carries. A
/// skill starts with what it is for, in the place of its head, which is written
/// for Claude Code. `None`: Storvald carries no such file.
pub fn carried_text(path: &str) -> Option<String> {
    Some(match carried_at(path)? {
        Carried::Rule(_, text) => text.to_string(),
        Carried::Skill(_, file) => match Skill::parse(file) {
            Ok(skill) => format!("> {}\n\n{}", skill.description, skill.text),
            Err(_) => file.to_string(),
        },
    })
}

/// What the line over such a file says in the place of a path. `is_replaced`:
/// the person has one of the same name (`own_version`).
pub fn carried_words(path: &str, is_replaced: bool) -> Option<String> {
    Some(match carried_at(path)? {
        _ if is_replaced => "Part of Storvald. Claude uses yours in its place.".to_string(),
        Carried::Rule(..) => "Part of Storvald. Claude follows it in every session.".to_string(),
        Carried::Skill(name, _) => format!("Part of Storvald. Claude uses it when it fits, or when you type /storvald:{name}."),
    })
}

/// The person's own file in `claude_folder` that takes the place of the one
/// Storvald carries at `path`.
pub fn own_version(claude_folder: &Path, path: &str) -> Option<OwnFile> {
    own_versions(claude_folder).into_iter().find(|own| own.in_place_of().as_deref() == Some(path))
}

/// Copies the file at `path` of those Storvald carries into the person's
/// `claude_folder`, for them to change: a rule into `rules/human`, a skill into
/// `skills`. Claude gets theirs alone from then on.
///
/// Needed as a copy: the next version of Storvald comes with files of its own,
/// and a change in one of them would be lost.
///
/// Returns where the copy is, as its row has it, or why there is none. A file
/// that is there already is never written over.
pub fn copy_to_own(claude_folder: &Path, path: &str) -> Result<String, String> {
    let (key, text): (String, &str) = match carried_at(path).ok_or_else(|| format!("Storvald carries no `{path}`."))? {
        Carried::Rule(name, text) => (format!("rules/human/{name}"), text),
        Carried::Skill(name, text) => (format!("skills/{name}/SKILL.md"), text),
    };
    let file: PathBuf = claude_folder.join(key);
    let folder: &Path = file.parent().unwrap_or(claude_folder);
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    std::fs::OpenOptions::new().write(true).create_new(true).open(&file).and_then(|mut file| file.write_all(text.as_bytes())).map_err(|e| format!("{}: {e}", file.display()))?;
    write_rules_again(claude_folder)?;
    Ok(path_text(&file))
}

/// Writes `text` into `file` unless that is what it holds.
fn write_if_changed(file: &Path, text: &str) -> Result<(), String> {
    if std::fs::read_to_string(file).is_ok_and(|there| there == text) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Deletes `file`, one that Storvald wrote, when it is there.
fn delete_if_there(file: &Path) -> Result<(), String> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("{}: {e}", file.display())),
        _ => Ok(()),
    }
}

/// Writes the rules into `rules/storvald` of `claude_folder` (`~/.claude`):
/// every session of Claude Code on the PC then follows them, in Storvald or
/// not. A file of another name there stays.
///
/// A rule the person has one of their own for is not written, and its copy from
/// before is deleted: Claude would read both.
///
/// Returns why one could not be written.
pub fn write_rules(claude_folder: &Path) -> Result<(), String> {
    let own: Vec<OwnFile> = own_versions(claude_folder);
    RULES.iter().try_for_each(|(name, text)| {
        let file: PathBuf = claude_folder.join("rules").join("storvald").join(name);
        if own.iter().any(|own| own.kind == OwnKind::Rule && own.name == *name) { delete_if_there(&file) } else { write_if_changed(&file, text) }
    })
}

/// Writes the rules once more (`write_rules`) after the person made one their
/// own, or took theirs away.
///
/// Needed for the sessions started elsewhere, in an editor or a terminal:
/// Storvald writes the rules when it starts one itself, and those would get two
/// of one name until then, or none.
///
/// Does nothing before Storvald's first session: it has written nothing into
/// Claude Code's folder then, and starts no sooner.
pub fn write_rules_again(claude_folder: &Path) -> Result<(), String> {
    if claude_folder.join("rules").join("storvald").is_dir() { write_rules(claude_folder) } else { Ok(()) }
}

/// Writes the skills as a plugin of Claude Code into a folder of this
/// version in `data_folder`, Storvald's own. A skill the person has one of
/// their own for, in `claude_folder`, is left out.
///
/// Needed as a plugin: its skills are called `/storvald:doc`, so nobody takes
/// them for the person's.
///
/// Returns the plugin's folder (`--plugin-dir`), or why it could not be
/// written.
pub fn write_plugin(data_folder: &Path, claude_folder: Option<&Path>) -> Result<PathBuf, String> {
    let own: Vec<OwnFile> = claude_folder.map(own_versions).unwrap_or_default();
    let version: &str = env!("CARGO_PKG_VERSION");
    let folder: PathBuf = data_folder.join("shipped").join(version);
    let about = serde_json::json!({ "name": "storvald", "version": version, "description": "The system skills Storvald carries." });
    write_if_changed(&folder.join(".claude-plugin").join("plugin.json"), &format!("{about:#}\n"))?;
    for (name, text) in SKILLS {
        let file: PathBuf = folder.join("skills").join(name).join("SKILL.md");
        if own.iter().any(|own| own.kind == OwnKind::Skill && own.name == *name) {
            delete_if_there(&file)?;
        } else {
            write_if_changed(&file, text)?;
        }
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file in `system/` is all it takes for Storvald to carry it.
    #[test]
    fn every_file_of_the_set_is_carried() {
        let names_in = |part: &str| {
            let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("system").join(part);
            let mut names: Vec<String> = std::fs::read_dir(folder).expect("the set's folder").filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        };
        let names_of = |set: &[(&str, &str)]| set.iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>();
        assert_eq!(names_of(RULES), names_in("rules"));
        assert_eq!(names_of(SKILLS), names_in("skills"));
        assert!(RULES.iter().all(|(name, text)| name.ends_with(".md") && text.starts_with("# ")), "Claude Code reads Markdown files alone");
    }

    /// Each file Storvald carries can be opened by its path; a skill shows what
    /// it is for and not its head. No other path is taken for one.
    #[test]
    fn every_carried_file_has_a_text_to_read() {
        let (rules, skills): (Vec<AiFile>, Vec<AiFile>) = (carried_rules(), carried_skills());
        assert_eq!((rules.len(), skills.len()), (RULES.len(), SKILLS.len()));
        for file in rules.iter().chain(&skills) {
            assert!(is_carried(&file.path) && carried_words(&file.path, false).is_some(), "{file:?}");
            let text: String = carried_text(&file.path).expect("its text");
            assert!(text.starts_with("# ") || text.starts_with("> ") && !text.contains("\nname: "), "{file:?}: {}", &text[..60]);
        }
        assert_eq!(carried_words("storvald:/skills/doc/SKILL.md", false).as_deref(), Some("Part of Storvald. Claude uses it when it fits, or when you type /storvald:doc."));
        for other in ["storvald/rules/ui-text.md", "storvald:/rules/other.md", "storvald:/skills/doc", "storvald:/memory/a.md", "rules/ui-text.md", ""] {
            assert!(!is_carried(other) && carried_text(other).is_none(), "{other}");
        }
    }

    /// Both are written where Claude Code looks, a changed one is put back,
    /// and what is not Storvald's stays.
    #[test]
    fn the_set_is_written_where_claude_code_reads_it() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_system_set_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let rules: PathBuf = folder.join("claude/rules/storvald");
        std::fs::create_dir_all(&rules).expect("the folder can be made");
        std::fs::write(rules.join("treat-repos-as-public.md"), "old").expect("written");
        std::fs::write(rules.join("another.md"), "kept").expect("written");
        write_rules(&folder.join("claude")).expect("written");
        let read = |file: PathBuf| std::fs::read_to_string(file).expect("there");
        assert!(read(rules.join("treat-repos-as-public.md")).starts_with("# Treat every repository as public"));
        assert_eq!(read(rules.join("another.md")), "kept");

        let plugin: PathBuf = write_plugin(&folder.join("data"), None).expect("written");
        let about: serde_json::Value = serde_json::from_str(&read(plugin.join(".claude-plugin/plugin.json"))).expect("JSON");
        assert_eq!(about["name"], "storvald");
        assert!(read(plugin.join("skills/doc/SKILL.md")).starts_with("---\nname: doc\n"));
        assert_eq!(write_plugin(&folder.join("data"), None), Ok(plugin));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// One made the person's own is the only one of its name Claude gets, in
    /// every place Claude reads, and Storvald's is back once theirs is gone.
    /// Theirs is never written over.
    #[test]
    fn the_persons_own_takes_the_place_of_storvalds() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_own_version_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (claude, data): (PathBuf, PathBuf) = (folder.join("claude"), folder.join("data"));
        let (rule, skill): (&str, &str) = ("storvald:/rules/ui-text.md", "storvald:/skills/doc/SKILL.md");
        let own_rule: String = copy_to_own(&claude, rule).expect("copied");
        assert!(!claude.join("rules/storvald").exists(), "nothing is written there before a first session");
        assert_eq!(own_rule, path_text(&claude.join("rules/human/ui-text.md")));
        std::fs::remove_file(&own_rule).expect("the person's to delete");

        write_rules(&claude).expect("written");
        let plugin: PathBuf = write_plugin(&data, Some(&claude)).expect("written");
        let are_storvalds = || (claude.join("rules/storvald/ui-text.md").is_file(), plugin.join("skills/doc/SKILL.md").is_file());
        assert_eq!((are_storvalds(), own_version(&claude, rule)), ((true, true), None));

        copy_to_own(&claude, rule).expect("copied");
        assert_eq!(are_storvalds(), (false, true), "a session in an editor gets one of the two at once");
        assert!(claude.join("rules/storvald/treat-repos-as-public.md").is_file());
        let own_skill: String = copy_to_own(&claude, skill).expect("copied");
        assert_eq!(std::fs::read_to_string(&own_skill).expect("there"), SKILLS.iter().find(|(name, _)| *name == "doc").expect("carried").1, "its head too: Claude Code reads it");
        assert_eq!(write_plugin(&data, Some(&claude)), Ok(plugin.clone()));
        assert_eq!(are_storvalds(), (false, false));
        assert_eq!(own_version(&claude, skill).map(|own| own.path()), Some(own_skill.clone()));

        std::fs::write(&own_rule, "# Mine").expect("written");
        assert!(copy_to_own(&claude, rule).is_err() && std::fs::read_to_string(&own_rule).is_ok_and(|text| text == "# Mine"));
        for own in [&own_rule, &own_skill] {
            std::fs::remove_file(own).expect("the person's to delete");
        }
        write_rules_again(&claude).expect("written");
        write_plugin(&data, Some(&claude)).expect("written");
        assert_eq!(are_storvalds(), (true, true));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
