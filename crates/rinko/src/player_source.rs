//! The source of the crate `rinko-player`, which Rinko carries along: an
//! installed Rinko has no repository beside it to build the player from.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::written::number_of;

macro_rules! files {
    ($($path:literal)*) => { [$(($path, include_str!(concat!("../../rinko-player/", $path)))),*] };
}

/// Each file, by its path in the crate. Without its tests, license texts and README.
const FILES: [(&str, &str); 44] = files! {
    "Cargo.toml"
    "src/allocator.rs"
    "src/alone.rs"
    "src/calls.rs"
    "src/calls/none.rs"
    "src/calls/unix.rs"
    "src/calls/windows.rs"
    "src/chosen.rs"
    "src/cleanup.rs"
    "src/compiled.rs"
    "src/connection.rs"
    "src/connection/test_runs.rs"
    "src/encode.rs"
    "src/handles.rs"
    "src/helpers.rs"
    "src/lib.rs"
    "src/libraries.rs"
    "src/links.rs"
    "src/loader.rs"
    "src/loader/choice.rs"
    "src/loader/code.rs"
    "src/memory.rs"
    "src/memory/unix.rs"
    "src/memory/windows.rs"
    "src/message.rs"
    "src/missing.rs"
    "src/name.rs"
    "src/own_start.rs"
    "src/panics.rs"
    "src/part.rs"
    "src/regions.rs"
    "src/slots.rs"
    "src/stop.rs"
    "src/threads.rs"
    "src/threads/linux.rs"
    "src/threads/mac.rs"
    "src/threads/none.rs"
    "src/threads/windows.rs"
    "src/too_late.rs"
    "src/turn.rs"
    "src/unwind.rs"
    "src/unwind/none.rs"
    "src/unwind/unix.rs"
    "src/unwind/windows.rs"
};

/// The crate's folder where cargo works for players: another one for each
/// source.
///
/// Needed as one for all players that share cargo's folder. Cargo takes a crate
/// inside of each player's own folder for the same crate, and builds it anew for
/// each: while one player's build reads it, the next one's writes over it.
pub fn folder_in(target_dir: &Path) -> PathBuf {
    let files: Vec<(&str, String)> = files_of_crate().collect();
    target_dir.join("rinko-player").join(format!("{:016x}", number_of(&files)))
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
    FILES.into_iter().map(|(path, text)| (path, if path == "Cargo.toml" { manifest_alone(text) } else { text.to_owned() }))
}

/// The crate's own version.
pub fn version() -> &'static str {
    let manifest: &str = FILES[0].1;
    manifest.lines().find_map(|line| line.strip_prefix("version = ")).unwrap_or_default().trim_matches('"')
}

/// The crate's `Cargo.toml` without what it takes from the repository's.
fn manifest_alone(text: &str) -> String {
    let lines = text.lines().filter_map(|line| match line.split_once(".workspace") {
        None => Some(line.to_owned()),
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
        on_disk.retain(|path| !path.ends_with("tests.rs") && path != "src/test_code.rs" && !path.starts_with("tests/") && !path.starts_with("LICENSE") && path != "README.md");
        on_disk.sort();
        let carried: Vec<&str> = FILES.iter().map(|(path, _)| *path).collect();
        assert_eq!(on_disk, carried);
    }

    #[test]
    fn many_write_the_crate_at_once() {
        let target_dir: PathBuf = std::env::temp_dir().join(format!("rinko-source-{}", std::process::id()));
        let folder: PathBuf = folder_in(&target_dir);
        let written: Vec<io::Result<()>> = std::thread::scope(|scope| (0..8).map(|_| scope.spawn(|| write(&folder))).collect::<Vec<_>>().into_iter().map(|one| one.join().unwrap()).collect());
        assert!(written.iter().all(Result::is_ok), "{written:?}");
        let mut on_disk: Vec<String> = files_in(&folder, &folder);
        on_disk.sort();
        assert_eq!(on_disk, FILES.map(|(path, _)| path));
        fs::remove_dir_all(&target_dir).unwrap();
    }

    #[test]
    fn the_crate_needs_no_repository_around_it() {
        let (_, manifest) = files_of_crate().next().unwrap();
        assert!(!manifest.contains(".workspace"), "{manifest}");
        assert!(semver::Version::parse(version()).is_ok(), "{manifest}");
    }
}
