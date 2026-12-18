//! What Storvald carries for every project on the PC: its system rules and
//! its system skills, written where Claude Code reads them
//! (docs/todo-claude.md/CL32).

use std::path::{Path, PathBuf};

// `RULES` and `SKILLS`: what lies in `system/`, listed by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/system_set.rs"));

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

/// Writes the rules into `rules/storvald` of `claude_folder` (`~/.claude`):
/// every session of Claude Code on the PC then follows them, in Storvald or
/// not. A file of another name there stays.
///
/// Returns why one could not be written.
pub fn write_rules(claude_folder: &Path) -> Result<(), String> {
    RULES.iter().try_for_each(|(name, text)| write_if_changed(&claude_folder.join("rules").join("storvald").join(name), text))
}

/// Writes the skills as a plugin of Claude Code into a folder of this
/// version in `data_folder`, Storvald's own.
///
/// Needed as a plugin: its skills are called `/storvald:doc`, so one of the
/// person's own named `doc` stays theirs.
///
/// Returns the plugin's folder (`--plugin-dir`), or why it could not be
/// written.
pub fn write_plugin(data_folder: &Path) -> Result<PathBuf, String> {
    let version: &str = env!("CARGO_PKG_VERSION");
    let folder: PathBuf = data_folder.join("shipped").join(version);
    let about = serde_json::json!({ "name": "storvald", "version": version, "description": "The system skills Storvald carries." });
    write_if_changed(&folder.join(".claude-plugin").join("plugin.json"), &format!("{about:#}\n"))?;
    for (name, text) in SKILLS {
        write_if_changed(&folder.join("skills").join(name).join("SKILL.md"), text)?;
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

        let plugin: PathBuf = write_plugin(&folder.join("data")).expect("written");
        let about: serde_json::Value = serde_json::from_str(&read(plugin.join(".claude-plugin/plugin.json"))).expect("JSON");
        assert_eq!(about["name"], "storvald");
        assert!(read(plugin.join("skills/doc/SKILL.md")).starts_with("---\nname: doc\n"));
        assert_eq!(write_plugin(&folder.join("data")), Ok(plugin));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
