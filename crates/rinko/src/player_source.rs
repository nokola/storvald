//! The source of the crate `rinko-player`, which Rinko carries along: an
//! installed Rinko has no repository beside it to build the player from.

use std::path::{Path, PathBuf};
use std::{fs, io};

use rinko_player::SOURCE;

use crate::written::number_of;

/// The crate's folder where cargo works for players: another one for each
/// source.
///
/// Needed as one for all players that share cargo's folder. Cargo takes a crate
/// inside of each player's own folder for the same crate, and builds it anew for
/// each: while one player's build reads it, the next one's writes over it.
pub fn folder_in(target_dir: &Path) -> PathBuf {
    target_dir.join("rinko-player").join(format!("{:016x}", number()))
}

/// Another one for each source.
pub fn number() -> u64 {
    number_of(&files_of_crate().collect::<Vec<_>>())
}

/// Writes the crate into this folder. A file that is there stays, so that cargo
/// has nothing to build again. Two Rinkos may write at once.
pub fn write(folder: &Path) -> io::Result<()> {
    for (path, text) in files_of_crate() {
        let path: PathBuf = folder.join(path);
        let is_there = || fs::read_to_string(&path).is_ok_and(|old| old == text);
        if is_there() {
            continue;
        }
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        // In one step, so that nobody reads half a file.
        let coming: PathBuf = path.with_extension(format!("{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::write(&coming, &text)?;
        if let Err(why) = fs::rename(&coming, &path) {
            _ = fs::remove_file(&coming);
            // Windows does not let one take the place of a file another reads.
            if !is_there() {
                return Err(why);
            }
        }
    }
    Ok(())
}

fn files_of_crate() -> impl Iterator<Item = (&'static str, String)> {
    SOURCE.iter().map(|(path, text)| (*path, if *path == "Cargo.toml" { manifest_alone(text) } else { text.to_string() }))
}

/// Whether the crate of this version in this folder has the same source, whatever its
/// lines end with. Of its `Cargo.toml` nothing but the version counts.
pub fn is_same(version: &str, folder: &Path) -> bool {
    let has = |(path, text): &(&str, &str)| *path == "Cargo.toml" || fs::read_to_string(folder.join(path)).is_ok_and(|own| own.lines().eq(text.lines()));
    version == self::version() && SOURCE.iter().all(has)
}

/// The crate's own version.
pub fn version() -> &'static str {
    let (_, manifest) = SOURCE[0];
    manifest.lines().find_map(|line| line.strip_prefix("version = ")).unwrap_or_default().trim_matches('"')
}

/// The crate's `Cargo.toml` without what it takes from the repository's, and
/// without the tests that cargo lists in the one for crates.io.
fn manifest_alone(text: &str) -> String {
    let mut is_test: bool = false;
    let lines = text.lines().filter_map(|line| {
        if line.starts_with('[') {
            is_test = line == "[[test]]";
        }
        match line.split_once(".workspace") {
            _ if is_test => None,
            None => Some(line),
            Some(("edition", _)) => Some("edition = \"2024\""),
            Some(_) => None,
        }
    });
    lines.map(|line| format!("{line}\n")).collect()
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
    fn many_write_the_crate_at_once() {
        let target_dir: PathBuf = std::env::temp_dir().join(format!("rinko-source-{}", std::process::id()));
        let folder: PathBuf = folder_in(&target_dir);
        let written: Vec<io::Result<()>> = std::thread::scope(|scope| (0..8).map(|_| scope.spawn(|| write(&folder))).collect::<Vec<_>>().into_iter().map(|one| one.join().unwrap()).collect());
        assert!(written.iter().all(Result::is_ok), "{written:?}");
        let mut on_disk: Vec<String> = files_in(&folder, &folder);
        on_disk.sort();
        assert!(on_disk.iter().eq(SOURCE.iter().map(|(path, _)| path)), "{on_disk:?}");
        fs::remove_dir_all(&target_dir).unwrap();
    }

    #[test]
    fn the_crate_needs_nothing_around_it() {
        let (_, manifest) = files_of_crate().next().unwrap();
        assert!(!manifest.contains(".workspace"), "{manifest}");
        assert!(semver::Version::parse(version()).is_ok(), "{manifest}");
        // As cargo writes it for crates.io.
        let of_package: &str = "[package]\nedition = \"2024\"\nversion = \"0.1.1\"\n\n[lib]\npath = \"src/lib.rs\"\n\n[[test]]\nname = \"for_libraries\"\npath = \"tests/for_libraries.rs\"\n\n[dependencies]\n";
        assert_eq!(manifest_alone(of_package), "[package]\nedition = \"2024\"\nversion = \"0.1.1\"\n\n[lib]\npath = \"src/lib.rs\"\n\n[dependencies]\n");
    }
}
