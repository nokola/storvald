//! What Storvald carries for every project on the PC: its system rules and
//! its system skills, written where Claude Code reads them
//! (docs/todo-claude.md/CL32).
//!
//! The person changes one by making it their own (`copy_to_own`): a rule or a
//! skill of theirs with the same name takes its place, and Claude gets theirs
//! alone (docs/todo-claude.md/CL54).
//!
//! A newer set comes from GitHub while Storvald runs, and takes the place of
//! the one it carries (`Sets::take`, docs/todo-updates.md/UP7).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use serde::{Deserialize, Serialize};
use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::ai_files::{AiFile, path_text};
use crate::offer::{OwnFile, OwnKind, own_versions};
use crate::skills::Skill;

// `RULES` and `SKILLS`: what lies in `system/`, listed by `build.rs`, and
// `CARRIED_VERSION`.
include!(concat!(env!("OUT_DIR"), "/system_set.rs"));

/// The path of the page that says what the set taken from GitHub changed
/// (`Sets::changes`), among the paths of open files.
pub const UPDATES_PATH: &str = "storvald:/updated.md";

/// What the path of a file Storvald carries begins with, among the paths of
/// open files (`storvald:/rules/ui-text.md`). No file's path does: `:` comes
/// after a drive's letter alone.
const PATH_START: &str = "storvald:/";

/// What lies behind the path of a file Storvald carries: a rule's name and its
/// text, a skill's name and its `SKILL.md`, or what the set taken from GitHub
/// changed (`None`: no set was taken).
enum Carried {
    Rule(&'static str, &'static str),
    Skill(&'static str, &'static str),
    Updates(Option<&'static Changes>),
}

fn carried_at(path: &str) -> Option<Carried> {
    if path == UPDATES_PATH {
        return Some(Carried::Updates(SETS.changes()));
    }
    let (part, name): (&str, &str) = path.strip_prefix(PATH_START)?.split_once('/')?;
    match part {
        "rules" => SETS.rules().iter().find(|(rule, _)| *rule == name).map(|(rule, text)| Carried::Rule(rule, text)),
        "skills" => SETS.skills().iter().find(|(skill, _)| name.strip_suffix("/SKILL.md") == Some(skill)).map(|(skill, text)| Carried::Skill(skill, text)),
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
    rows_of(OwnKind::Rule, SETS.rules())
}

/// Every skill Storvald carries, as `carried_rules` has its rules.
pub fn carried_skills() -> Vec<AiFile> {
    rows_of(OwnKind::Skill, SETS.skills())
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
        Carried::Updates(Some(changes)) => changes.text.clone(),
        Carried::Updates(None) => "# Rules and skills\n\nClaude gets the ones that came with this version of Storvald.\n".to_string(),
    })
}

/// What the line over such a file says in the place of a path. `is_replaced`:
/// the person has one of the same name (`own_version`).
pub fn carried_words(path: &str, is_replaced: bool) -> Option<String> {
    Some(match carried_at(path)? {
        Carried::Updates(Some(_)) => "Storvald took these from GitHub. Claude gets them in its next session.".to_string(),
        Carried::Updates(None) => "Part of Storvald.".to_string(),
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
        Carried::Updates(_) => return Err("Storvald's list of updates is no rule and no skill.".to_string()),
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
    SETS.rules().iter().try_for_each(|(name, text)| {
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

/// The skill for an app that runs live.
const LIVE_SKILL: &str = "see-live";

/// Writes the skills as a plugin of Claude Code into a folder of this
/// version and of the set in use in `data_folder`, Storvald's own. A skill the
/// person has one of their own for, in `claude_folder`, is left out.
///
/// `can_run_live`: whether the session's project has a program Rinko runs. Else
/// `LIVE_SKILL` is left out, which would cost each session words for nothing.
///
/// A folder of each set, so a session that runs keeps the skills it started
/// with.
///
/// Needed as a plugin: its skills are called `/storvald:doc`, so nobody takes
/// them for the person's.
///
/// Returns the plugin's folder (`--plugin-dir`), or why it could not be
/// written.
pub fn write_plugin(data_folder: &Path, claude_folder: Option<&Path>, can_run_live: bool) -> Result<PathBuf, String> {
    let own: Vec<OwnFile> = claude_folder.map(own_versions).unwrap_or_default();
    let version: &str = env!("CARGO_PKG_VERSION");
    let part: &str = if can_run_live { "-live" } else { "" };
    let folder: PathBuf = data_folder.join("shipped").join(format!("{version}-{}{part}", SETS.version()));
    let about = serde_json::json!({ "name": "storvald", "version": version, "description": "The system skills Storvald carries." });
    write_if_changed(&folder.join(".claude-plugin").join("plugin.json"), &format!("{about:#}\n"))?;
    for (name, text) in SETS.skills().iter().filter(|(name, _)| can_run_live || *name != LIVE_SKILL) {
        let file: PathBuf = folder.join("skills").join(name).join("SKILL.md");
        if own.iter().any(|own| own.kind == OwnKind::Skill && own.name == *name) {
            delete_if_there(&file)?;
        } else {
            write_if_changed(&file, text)?;
        }
    }
    Ok(folder)
}

/// A set of rules and skills as a release's list holds it
/// (`latest.jsonl`, scripts/release-list.py): each rule's text and each
/// skill's `SKILL.md`, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Published {
    /// How often the rules and skills had changed on Storvald's main branch
    /// (scripts/system-version.sh): a set with a larger one is newer.
    pub version: u64,
    pub rules: BTreeMap<String, String>,
    pub skills: BTreeMap<String, String>,
}

impl Published {
    /// The set this program carries.
    fn carried() -> Published {
        Published { version: CARRIED_VERSION, rules: map_of(RULES), skills: map_of(SKILLS) }
    }

    /// The set Storvald kept in `file`, when it holds one newer than the set
    /// this program carries.
    fn read_kept(file: &Path) -> Option<Published> {
        let kept: Published = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        (CARRIED_VERSION < kept.version && kept.version < FIRST_TIME).then_some(kept)
    }

    fn write(&self, file: &Path) -> Result<(), String> {
        let text: Vec<u8> = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
    }
}

fn map_of(part: &[(&str, &str)]) -> BTreeMap<String, String> {
    part.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect()
}

/// A set in use in place of the one this program carries.
struct Taken {
    version: u64,
    rules: Vec<(&'static str, &'static str)>,
    skills: Vec<(&'static str, &'static str)>,
    changes: Changes,
}

impl Taken {
    /// `set` in use, with what it changed against `before`.
    ///
    /// Leaked: every page reads the set in use as `&'static str`, as it reads
    /// the one the program carries, and holds no lock while it does. A set
    /// comes a few times a day at most.
    fn leak(set: Published, before: &Published) -> &'static Taken {
        let changes: Changes = Changes::between(before, &set);
        let leak = |part: BTreeMap<String, String>| -> Vec<(&'static str, &'static str)> { part.into_iter().map(|(name, text)| (&*name.leak(), &*text.leak())).collect() };
        Box::leak(Box::new(Taken { version: set.version, rules: leak(set.rules), skills: leak(set.skills), changes }))
    }

    fn published(&self) -> Published {
        Published { version: self.version, rules: map_of(&self.rules), skills: map_of(&self.skills) }
    }
}

/// What a set taken from GitHub changed against the set before it.
#[derive(Debug)]
pub struct Changes {
    /// What its row in the side pane says: "2 skills updated".
    pub title: String,
    /// The Markdown its page shows: the lines of each rule and each skill
    /// that changed.
    pub text: String,
}

impl Changes {
    fn between(before: &Published, now: &Published) -> Changes {
        let mut text: String = String::new();
        let rules: usize = write_changes(&mut text, "Rule", &before.rules, &now.rules);
        let skills: usize = write_changes(&mut text, "Skill", &before.skills, &now.skills);
        let count = |count: usize, one: &str| match count {
            0 => None,
            1 => Some(format!("1 {one}")),
            _ => Some(format!("{count} {one}s")),
        };
        let counted: Vec<String> = [count(rules, "rule"), count(skills, "skill")].into_iter().flatten().collect();
        let title: String = if counted.is_empty() { "Rules and skills updated".to_string() } else { format!("{} updated", counted.join(" and ")) };
        Changes { text: format!("# {title}\n{text}"), title }
    }
}

/// Writes into `text` what changed in one part of a set from `before` to
/// `now`: a heading for each rule or skill (`kind`) that changed, with its
/// lines.
///
/// Returns how many changed.
fn write_changes(text: &mut String, kind: &str, before: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> usize {
    let names: BTreeSet<&String> = before.keys().chain(now.keys()).collect();
    let mut count: usize = 0;
    for name in names {
        let (old, new): (Option<&String>, Option<&String>) = (before.get(name), now.get(name));
        if old == new {
            continue;
        }
        count += 1;
        text.push_str(&format!("\n## {kind} `{name}`\n\n"));
        match (old, new) {
            (Some(old), Some(new)) => text.push_str(&format!("```diff\n{}```\n", changed_lines(old, new))),
            (None, _) => text.push_str("New.\n"),
            (_, None) => text.push_str("Removed.\n"),
        }
    }
    count
}

/// The lines that differ between `old` and `new`: `- ` before each line `new`
/// takes out, `+ ` before each one it puts in.
fn changed_lines(old: &str, new: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let mut out: String = String::new();
    for op in capture_diff_slices(Algorithm::Myers, &old, &new) {
        let (taken_out, put_in): (&[&str], &[&str]) = match op {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete { old_index, old_len, .. } => (&old[old_index..old_index + old_len], &[]),
            DiffOp::Insert { new_index, new_len, .. } => (&[], &new[new_index..new_index + new_len]),
            DiffOp::Replace { old_index, old_len, new_index, new_len } => (&old[old_index..old_index + old_len], &new[new_index..new_index + new_len]),
        };
        for (mark, lines) in [("- ", taken_out), ("+ ", put_in)] {
            for line in lines {
                out.push_str(mark);
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// The rules and the skills Claude gets: the ones this program carries, or a
/// newer set it took from GitHub while it ran (`take`).
///
/// Needed as one value that the thread that looks for updates and every page
/// share: the thread takes a set, and the pages read the one in use.
pub struct Sets {
    taken: RwLock<Option<&'static Taken>>,
}

/// The program's rules and skills.
pub static SETS: Sets = Sets::new();

/// The newest version the person took back, kept in `kept`; 0 for none.
fn refused(kept: &Path) -> u64 {
    std::fs::read_to_string(kept.join("refused")).ok().and_then(|text| text.trim().parse().ok()).filter(|version| *version < FIRST_TIME).unwrap_or(0)
}

/// The sets published up to 2026-12-20 had the time of their commit for a
/// version, in seconds: a version from here on is one.
///
/// Needed so a Storvald that kept such a set takes the ones that are counted:
/// each of those is newer, with a smaller number.
const FIRST_TIME: u64 = 1_000_000_000;

/// Where Storvald keeps a set it took, in its data folder: the one in use
/// (`now.json`), the one before it (`before.json`), and the version the person
/// took back (`refused`).
const KEPT: &str = "system-set";

impl Default for Sets {
    fn default() -> Sets {
        Sets::new()
    }
}

impl Sets {
    /// The set this program carries.
    pub const fn new() -> Sets {
        Sets { taken: RwLock::new(None) }
    }

    fn taken(&self) -> Option<&'static Taken> {
        *self.taken.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, taken: Option<&'static Taken>) {
        *self.taken.write().unwrap_or_else(PoisonError::into_inner) = taken;
    }

    /// Every rule in use, by its file's name.
    pub fn rules(&self) -> &'static [(&'static str, &'static str)] {
        self.taken().map_or(RULES, |taken| &taken.rules)
    }

    /// The `SKILL.md` of every skill in use, by the skill's name.
    pub fn skills(&self) -> &'static [(&'static str, &'static str)] {
        self.taken().map_or(SKILLS, |taken| &taken.skills)
    }

    /// The version of the set in use. Another one once a set is taken, or
    /// taken back: a page that shows the set looks at it again then.
    pub fn version(&self) -> u64 {
        self.taken().map_or(CARRIED_VERSION, |taken| taken.version)
    }

    /// What the set in use changed, when it came from GitHub.
    pub fn changes(&self) -> Option<&'static Changes> {
        self.taken().map(|taken| &taken.changes)
    }

    /// Uses the set taken from GitHub at a start before, kept in
    /// `data_folder`, when it is newer than the one this program carries.
    ///
    /// WARNING: reads two files: call it once, after the first frame.
    pub fn read_kept(&self, data_folder: &Path) {
        let kept: PathBuf = data_folder.join(KEPT);
        let Some(now) = Published::read_kept(&kept.join("now.json")) else { return };
        let before: Published = Published::read_kept(&kept.join("before.json")).unwrap_or_else(Published::carried);
        self.put(Some(Taken::leak(now, &before)));
    }

    /// Whether a set of `version` would be taken: newer than the set in use,
    /// and than the one the person took back, kept in `data_folder`.
    ///
    /// Needed so a look for updates downloads a set only when it would take
    /// it (`update`).
    pub fn would_take(&self, data_folder: &Path, version: u64) -> bool {
        version > self.version() && version > refused(&data_folder.join(KEPT))
    }

    /// Takes `set` in place of the set in use, when it is newer and not one
    /// the person took back, and keeps it in `data_folder` with the set
    /// before it.
    ///
    /// Returns whether it was taken, or why it could not be kept.
    pub fn take(&self, data_folder: &Path, set: Published) -> Result<bool, String> {
        if !self.would_take(data_folder, set.version) {
            return Ok(false);
        }
        let kept: PathBuf = data_folder.join(KEPT);
        std::fs::create_dir_all(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
        let before: Published = self.taken().map_or_else(Published::carried, Taken::published);
        if before.version > CARRIED_VERSION {
            before.write(&kept.join("before.json"))?;
        } else {
            delete_if_there(&kept.join("before.json"))?;
        }
        set.write(&kept.join("now.json"))?;
        self.put(Some(Taken::leak(set, &before)));
        Ok(true)
    }

    /// Goes back to the set before the one taken from GitHub, and never
    /// takes that one again: a newer one is taken as before.
    ///
    /// Returns why it could not.
    pub fn take_back(&self, data_folder: &Path) -> Result<(), String> {
        let Some(taken) = self.taken() else { return Ok(()) };
        let kept: PathBuf = data_folder.join(KEPT);
        std::fs::create_dir_all(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
        let refused: u64 = taken.version.max(refused(&kept));
        std::fs::write(kept.join("refused"), refused.to_string()).map_err(|e| format!("{}: {e}", kept.display()))?;
        match Published::read_kept(&kept.join("before.json")) {
            Some(before) => {
                before.write(&kept.join("now.json"))?;
                delete_if_there(&kept.join("before.json"))?;
                self.put(Some(Taken::leak(before, &Published::carried())));
            }
            None => {
                delete_if_there(&kept.join("now.json"))?;
                self.put(None);
            }
        }
        Ok(())
    }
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

        let plugin: PathBuf = write_plugin(&folder.join("data"), None, true).expect("written");
        let about: serde_json::Value = serde_json::from_str(&read(plugin.join(".claude-plugin/plugin.json"))).expect("JSON");
        assert_eq!(about["name"], "storvald");
        assert!(read(plugin.join("skills/doc/SKILL.md")).starts_with("---\nname: doc\n"));
        assert_eq!(write_plugin(&folder.join("data"), None, true), Ok(plugin.clone()));
        // A project with nothing to run live has no use for one of them.
        let without: PathBuf = write_plugin(&folder.join("data"), None, false).expect("written");
        assert!(without != plugin && plugin.join("skills/see-live/SKILL.md").is_file());
        assert!(without.join("skills/doc/SKILL.md").is_file() && !without.join("skills/see-live").exists());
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
        let plugin: PathBuf = write_plugin(&data, Some(&claude), true).expect("written");
        let are_storvalds = || (claude.join("rules/storvald/ui-text.md").is_file(), plugin.join("skills/doc/SKILL.md").is_file());
        assert_eq!((are_storvalds(), own_version(&claude, rule)), ((true, true), None));

        copy_to_own(&claude, rule).expect("copied");
        assert_eq!(are_storvalds(), (false, true), "a session in an editor gets one of the two at once");
        assert!(claude.join("rules/storvald/treat-repos-as-public.md").is_file());
        let own_skill: String = copy_to_own(&claude, skill).expect("copied");
        assert_eq!(std::fs::read_to_string(&own_skill).expect("there"), SKILLS.iter().find(|(name, _)| *name == "doc").expect("carried").1, "its head too: Claude Code reads it");
        assert_eq!(write_plugin(&data, Some(&claude), true), Ok(plugin.clone()));
        assert_eq!(are_storvalds(), (false, false));
        assert_eq!(own_version(&claude, skill).map(|own| own.path()), Some(own_skill.clone()));

        std::fs::write(&own_rule, "# Mine").expect("written");
        assert!(copy_to_own(&claude, rule).is_err() && std::fs::read_to_string(&own_rule).is_ok_and(|text| text == "# Mine"));
        for own in [&own_rule, &own_skill] {
            std::fs::remove_file(own).expect("the person's to delete");
        }
        write_rules_again(&claude).expect("written");
        write_plugin(&data, Some(&claude), true).expect("written");
        assert_eq!(are_storvalds(), (true, true));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A newer set is taken, says what it changed, and comes back at the next
    /// start. A set no newer, or one the person took back, is not taken;
    /// taking back goes to the set before, then to the one the program
    /// carries.
    #[test]
    fn a_newer_set_is_taken_kept_and_taken_back() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_sets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let mut set: Published = Published::carried();
        set.version = CARRIED_VERSION + 10;
        let ui_text: String = set.rules["ui-text.md"].replace("Active voice, one person", "Use the active voice, one person");
        set.rules.insert("ui-text.md".to_string(), ui_text);
        set.rules.insert("plain-words.md".to_string(), "# Plain words\n".to_string());
        set.skills.remove("make-todo");
        let sets: Sets = Sets::new();
        assert_eq!((sets.version(), sets.rules().len()), (CARRIED_VERSION, RULES.len()));
        assert_eq!(sets.take(&data, set.clone()), Ok(true));
        assert_eq!(sets.version(), set.version);
        assert!(sets.rules().iter().any(|(name, _)| *name == "plain-words.md") && !sets.skills().iter().any(|(name, _)| *name == "make-todo"));
        let changes: &Changes = sets.changes().expect("what it changed");
        assert_eq!(changes.title, "2 rules and 1 skill updated");
        for part in ["# 2 rules and 1 skill updated\n", "\n## Rule `plain-words.md`\n\nNew.\n", "\n## Skill `make-todo`\n\nRemoved.\n", "\n```diff\n- Active voice, one person to another.", "\n+ Use the active voice, one person to another."] {
            assert!(changes.text.contains(part), "{part:?} in {}", changes.text);
        }
        assert_eq!(sets.take(&data, set.clone()), Ok(false), "the set in use");
        let next_start: Sets = Sets::new();
        next_start.read_kept(&data);
        assert_eq!((next_start.version(), next_start.changes().map(|changes| changes.title.as_str())), (set.version, Some("2 rules and 1 skill updated")));

        let mut newer: Published = set.clone();
        newer.version += 10;
        newer.rules.remove("plain-words.md");
        assert_eq!(sets.take(&data, newer.clone()), Ok(true));
        assert_eq!(sets.changes().map(|changes| changes.title.as_str()), Some("1 rule updated"), "against the set before");
        sets.take_back(&data).expect("taken back");
        assert_eq!(sets.version(), set.version);
        assert_eq!(sets.take(&data, newer.clone()), Ok(false), "the person took it back");
        sets.take_back(&data).expect("taken back");
        assert_eq!((sets.version(), sets.changes().is_none(), sets.rules().len()), (CARRIED_VERSION, true, RULES.len()));
        assert_eq!(sets.take(&data, newer), Ok(false), "still taken back");
        let next_start: Sets = Sets::new();
        next_start.read_kept(&data);
        assert_eq!(next_start.version(), CARRIED_VERSION);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A set kept, or taken back, while versions were times gives way to the
    /// next one that is counted.
    ///
    /// Red when a Storvald of 2026-12-20 keeps its rules for good.
    #[test]
    fn a_set_kept_with_a_time_for_a_version_gives_way() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_sets_of_times_{}", std::process::id()));
        let kept: PathBuf = data.join(KEPT);
        std::fs::create_dir_all(&kept).expect("the folder can be made");
        let mut set: Published = Published::carried();
        set.version = 1_797_823_346;
        set.write(&kept.join("now.json")).expect("written");
        set.write(&kept.join("before.json")).expect("written");
        std::fs::write(kept.join("refused"), "1797823346").expect("written");
        let sets: Sets = Sets::new();
        sets.read_kept(&data);
        assert_eq!(sets.version(), CARRIED_VERSION, "the ones this program carries");
        set.version = CARRIED_VERSION + 1;
        assert_eq!(sets.take(&data, set), Ok(true));
        let _ = std::fs::remove_dir_all(&data);
    }
}
