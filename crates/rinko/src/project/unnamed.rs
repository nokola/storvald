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
pub fn unnamed_in(root: &Path, mut crates: Vec<String>) -> Vec<String> {
    let mut files: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut seen: FxHashSet<PathBuf> = FxHashSet::default();
    while let Some(file) = files.pop()
        && !crates.is_empty()
    {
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

    /// Whether nobody names those that a program was read without.
    pub fn are_unnamed_still(&self) -> bool {
        self.all.iter().all(|one| unnamed_in(Path::new(&one.root_file), one.unnamed.clone()) == one.unnamed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_of_a_program_count_and_other_programs_do_not() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-unnamed-{}", std::process::id()));
        fs::create_dir_all(folder.join("deep/part")).unwrap();
        // Each module names itself too: that is no reason to read it for ever.
        let files = [("one.rs", "mod shared;\nmod deep;"), ("two.rs", "use far;"), ("shared.rs", "// mod shared\nuse near;"), ("deep/mod.rs", "mod part;"), ("deep/part/mod.rs", "low::down()"), ("three.rs", "#[path = \"x.rs\"]\nmod other;")];
        files.iter().for_each(|(file, text)| fs::write(folder.join(file), text).unwrap());
        let unnamed = |root: &str| unnamed_in(&folder.join(root), ["near", "far", "low"].map(str::to_string).to_vec());
        assert_eq!(unnamed("one.rs"), ["far"]);
        assert_eq!(unnamed("two.rs"), ["near", "low"]);
        assert!(unnamed("three.rs").is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }
}
