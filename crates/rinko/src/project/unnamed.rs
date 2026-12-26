//! Dev-dependencies that a program with tests does not name.
//!
//! rustc loads a crate only where code names it, rust-analyzer each one that
//! `Cargo.toml` lists, with all that it implements. Many libraries list
//! `criterion`, which brings `serde_json` and with it
//! `i32: PartialEq<serde_json::Value>`: nobody could say any more what
//! `assert_eq!(count, number.into())` makes of the number.

use std::fs;
use std::path::{Path, PathBuf};

use rustc_hash::FxHashSet;

use super::crates::Crates;

/// Which of these crates no file names of the program that begins with `root`.
/// None where it takes in files from anywhere, by `#[path = "…"]` or `include!`.
///
/// Each file in a folder beside `root` counts as the program's, because a macro can
/// make it a module: `automod::dir!("tests/regression")`.
pub fn unnamed_in(root: &Path, mut crates: Vec<String>) -> Vec<String> {
    let mut files: Vec<PathBuf> = vec![root.to_path_buf()];
    // Read last: most programs have named all their crates by then.
    let mut folders: Vec<PathBuf> = root.parent().map(folders_in).unwrap_or_default();
    let mut seen: FxHashSet<PathBuf> = FxHashSet::default();
    while !crates.is_empty() {
        let Some(file) = files.pop() else {
            let Some(folder) = folders.pop() else { break };
            folders.extend(folders_in(&folder));
            files.extend(all_in(&folder).filter(|file| file.extension().is_some_and(|end| end == "rs") && seen.insert(file.clone())));
            continue;
        };
        let Ok(text) = fs::read_to_string(&file) else { continue };
        if text.contains("path = \"") || text.contains("include!") {
            return Vec::new();
        }
        let mut last: &str = "";
        for word in words_of(&text) {
            if last == "mod" {
                files.extend(places_of(word, &file).filter(|place| seen.insert(place.clone())));
            }
            crates.retain(|name| name != word);
            last = word;
        }
    }
    crates
}

fn all_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path())
}

/// The folders in this one that can hold a program's files. Not cargo's `target`, a
/// hidden folder, a link or another package: a program that begins in its package's own
/// folder is beside them.
fn folders_in(folder: &Path) -> Vec<PathBuf> {
    let is_hidden = |one: &Path| one.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b"."));
    all_in(folder).filter(|one| one.is_dir() && !one.is_symlink() && !is_hidden(one) && !one.join("CACHEDIR.TAG").exists() && !one.join("Cargo.toml").exists()).collect()
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !one.is_alphanumeric() && one != '_').filter(|word| !word.is_empty())
}

/// Where the module can be that this file has a `mod` for. It may be written there
/// itself, and then none of them exists.
fn places_of(module: &str, file: &Path) -> impl Iterator<Item = PathBuf> {
    let folders: [PathBuf; 2] = [file.with_file_name(module), file.with_extension("").join(module)];
    folders.into_iter().flat_map(|folder| [folder.with_extension("rs"), folder.join("mod.rs")])
}

impl Crates {
    /// Whether a program can name a crate now that it was read without.
    pub fn may_be_named_in(&self, file: &Path) -> bool {
        let unnamed: Vec<&String> = self.all.iter().flat_map(|one| &one.unnamed).collect();
        !unnamed.is_empty() && fs::read_to_string(file).is_ok_and(|text| words_of(&text).any(|word| unnamed.iter().any(|name| *name == word)))
    }

    /// Whether each program names the same dev-dependencies as when it was read.
    pub fn name_the_same(&self) -> bool {
        self.all.iter().all(|one| unnamed_in(Path::new(&one.root_file), [&one.named[..], &one.unnamed[..]].concat()) == one.unnamed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a program is read without a crate that it names, which then is a
    /// mistake in right code.
    #[test]
    fn modules_of_a_program_count_and_other_programs_do_not() {
        let place: PathBuf = std::env::temp_dir().join(format!("rinko-unnamed-{}", std::process::id()));
        let unnamed = |name: &str, files: &[(&str, &str)]| {
            let folder: PathBuf = place.join(name);
            for (file, text) in files {
                let file: PathBuf = folder.join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            unnamed_in(&folder.join("one.rs"), ["near", "far", "low"].map(str::to_string).to_vec())
        };
        // Each module names itself too: that is no reason to read it for ever.
        assert_eq!(unnamed("modules", &[("one.rs", "mod shared;\nmod deep;"), ("two.rs", "use far;"), ("shared.rs", "// mod shared\nuse near;"), ("deep/mod.rs", "mod part;"), ("deep/part/mod.rs", "low::down()")]), ["far"]);
        assert_eq!(unnamed("macro", &[("one.rs", "automod::dir!(\"some\");"), ("some/inner/file.rs", "use near;")]), ["far", "low"]);
        assert_eq!(unnamed("others", &[("one.rs", "use near;"), ("target/CACHEDIR.TAG", ""), ("target/two.rs", "use far;"), ("other/Cargo.toml", ""), ("other/src/lib.rs", "use low;")]), ["far", "low"]);
        assert!(unnamed("path", &[("one.rs", "#[path = \"x.rs\"]\nmod other;")]).is_empty());
        fs::remove_dir_all(&place).unwrap();
    }
}
