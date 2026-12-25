//! The settings that a person has for single packages:
//!
//! ```toml
//! [profile.dev.package.sqlx-macros]
//! opt-level = 3
//! ```
//!
//! Needed because cargo takes one such table for a package. With a second one, by
//! another of its names (`sqlx-macros@0.8.6`), it builds nothing.

use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// What the packages are called in them.
#[derive(Clone, Debug, Default)]
pub struct OwnTables(Vec<String>);

impl OwnTables {
    /// Those that count for a cargo that is started in `folder`: in the workspace's
    /// `Cargo.toml`, and in cargo's own settings there, in each folder above it and in
    /// the person's `~/.cargo`.
    pub fn of(workspace_root: &Path, folder: &Path) -> OwnTables {
        let of_person: Option<PathBuf> = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cargo")));
        // `.`, where nobody names a folder.
        let folder: PathBuf = std::path::absolute(folder).unwrap_or_default();
        let folders = folder.ancestors().map(|folder| folder.join(".cargo")).chain(of_person);
        let files = folders.flat_map(|folder| [folder.join("config.toml"), folder.join("config")]);
        let names = [workspace_root.join("Cargo.toml")].into_iter().chain(files).flat_map(|file| names_in(&file));
        OwnTables(names.collect())
    }

    /// The name that this package, such as `serde_derive@1.0.228`, has in a table of
    /// its own.
    pub fn name_of(&self, package: &str) -> Option<&str> {
        let (name, version) = package.split_once('@')?;
        let is_it = |own: &&String| {
            let (own_name, own_version) = name_and_version(own);
            own_name == name && (own_version.is_empty() || version.strip_prefix(own_version).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
        };
        self.0.iter().find(is_it).map(String::as_str)
    }
}

fn names_in(file: &Path) -> Vec<String> {
    // Cargo says what is wrong with one that is no TOML.
    let table: Table = std::fs::read_to_string(file).ok().and_then(|text| text.parse().ok()).unwrap_or_default();
    // `test` has all that `dev` has.
    let packages = |profile: &str| table.get("profile")?.get(profile)?.get("package").and_then(Value::as_table);
    ["dev", "test"].into_iter().filter_map(packages).flat_map(Table::keys).cloned().collect()
}

/// Of `syn`, `syn@2`, `https://github.com/dtolnay/syn` and `…/syn#2.0.117`. The
/// version can be a part of one, or nothing.
fn name_and_version(own: &str) -> (&str, &str) {
    let (place, words): (&str, &str) = own.split_once('#').unwrap_or(if own.contains("://") { (own, "") } else { ("", own) });
    match words.split_once(['@', ':']) {
        Some(both) => both,
        None if words.is_empty() || words.starts_with(|first: char| first.is_ascii_digit()) => (place.rsplit('/').next().unwrap_or_default(), words),
        None => (words, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_known_by_each_of_its_names() {
        let root: PathBuf = std::env::temp_dir().join(format!("rinko-own-tables-{}", std::process::id()));
        let folder: PathBuf = root.join("crates/app");
        for (file, text) in [
            (root.join("Cargo.toml"), "[profile.dev.build-override]\nopt-level = 3\n[profile.dev.package.\"*\"]\nopt-level = 3\n[profile.dev.package.app]\nopt-level = 1\n[profile.test.package]\n\"syn@2\" = { opt-level = 3 }\n[profile.release.package.quote]\nopt-level = 3\n"),
            (root.join(".cargo/config.toml"), "[profile.dev]\npackage.serde_derive.opt-level = 3\n"),
            (folder.join(".cargo/config.toml"), "[profile.dev.package.\"https://github.com/me/engine#0.2.1\"]\nopt-level = 3\n"),
        ] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let own = OwnTables::of(&root, &folder);
        std::fs::remove_dir_all(&root).unwrap();
        for (package, name) in [("app@0.1.0", "app"), ("syn@2.0.117", "syn@2"), ("serde_derive@1.0.228", "serde_derive"), ("engine@0.2.1", "https://github.com/me/engine#0.2.1")] {
            assert_eq!(own.name_of(package), Some(name));
        }
        for package in ["syn@20.0.0", "syn@1.0.109", "serde@1.0.228", "quote@1.0.40", "engine@0.3.0"] {
            assert_eq!(own.name_of(package), None);
        }
    }
}
