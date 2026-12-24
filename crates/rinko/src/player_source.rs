//! The source of the crate `rinko-player`, which Rinko carries along: an
//! installed Rinko has no repository beside it to build the player from.

use std::fs;
use std::io;
use std::path::Path;

macro_rules! files {
    ($($path:literal)*) => { [$(($path, include_str!(concat!("../../rinko-player/", $path)))),*] };
}

/// Each file, by its path in the crate. Without its tests and license texts.
const FILES: [(&str, &str); 30] = files! {
    "Cargo.toml"
    "src/calls.rs"
    "src/calls/none.rs"
    "src/calls/unix.rs"
    "src/calls/windows.rs"
    "src/cleanup.rs"
    "src/compiled.rs"
    "src/connection.rs"
    "src/encode.rs"
    "src/helpers.rs"
    "src/lib.rs"
    "src/links.rs"
    "src/loader.rs"
    "src/loader/choice.rs"
    "src/loader/code.rs"
    "src/memory.rs"
    "src/memory/unix.rs"
    "src/memory/windows.rs"
    "src/message.rs"
    "src/panics.rs"
    "src/regions.rs"
    "src/slots.rs"
    "src/stop.rs"
    "src/threads.rs"
    "src/threads/none.rs"
    "src/threads/windows.rs"
    "src/unwind.rs"
    "src/unwind/none.rs"
    "src/unwind/unix.rs"
    "src/unwind/windows.rs"
};

/// Writes the crate into this folder. A file that is the same already stays,
/// so that cargo has nothing to build again.
pub fn write(folder: &Path) -> io::Result<()> {
    for (path, text) in files_of_crate() {
        let path = folder.join(path);
        if fs::read_to_string(&path).is_ok_and(|old| old == text) {
            continue;
        }
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        fs::write(path, text)?;
    }
    Ok(())
}

/// All of it, for a number that changes when a file does.
pub fn files_of_crate() -> impl Iterator<Item = (&'static str, String)> {
    FILES.into_iter().map(|(path, text)| (path, if path == "Cargo.toml" { manifest_alone(text) } else { text.to_owned() }))
}

/// The crate's `Cargo.toml` without what it takes from the repository's.
fn manifest_alone(text: &str) -> String {
    let lines = text.lines().filter_map(|line| match line.split_once(".workspace") {
        None => Some(line.to_owned()),
        Some(("version", _)) => Some(format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))),
        Some(("edition", _)) => Some("edition = \"2024\"".to_owned()),
        Some(_) => None,
    });
    lines.map(|line| line + "\n").collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn files_in(folder: &Path, crate_folder: &Path) -> Vec<String> {
        let inside = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
        inside.flat_map(|path| if path.is_dir() { files_in(&path, crate_folder) } else { vec![path.strip_prefix(crate_folder).unwrap().to_str().unwrap().replace('\\', "/")] }).collect()
    }

    #[test]
    fn no_file_of_the_crate_is_missing() {
        let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rinko-player");
        let mut on_disk: Vec<String> = files_in(&folder, &folder);
        on_disk.retain(|path| !path.ends_with("tests.rs") && path != "src/test_code.rs" && !path.starts_with("LICENSE"));
        on_disk.sort();
        let carried: Vec<&str> = FILES.iter().map(|(path, _)| *path).collect();
        assert_eq!(on_disk, carried);
    }

    /// The crate says it has this Rinko's version (`manifest_alone`), and takes
    /// its own from the repository.
    #[test]
    fn both_halves_have_one_version() {
        let repository: String = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).unwrap();
        assert!(repository.lines().any(|line| line == format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))), "`version` in `crates/rinko/Cargo.toml` is not the repository's");
    }

    #[test]
    fn the_crate_needs_no_repository_around_it() {
        let (_, manifest) = files_of_crate().next().unwrap();
        assert!(!manifest.contains("workspace"), "{manifest}");
        assert!(manifest.contains(&format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))), "{manifest}");
    }
}
