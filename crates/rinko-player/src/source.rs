//! This crate's own source. Rinko carries it along and builds it into each
//! project's player: an installed Rinko has no other place to take it from.

macro_rules! files {
    ($($path:literal)*) => { [$(($path, include_str!(concat!("../", $path)))),*] };
}

/// This crate's files, by their path in it, `Cargo.toml` first. Without tests,
/// license texts and `README.md`. This file is one of them: a project may name
/// this crate with `source`, as Rinko itself does.
///
/// `Cargo.toml` is the one of the repository, or the one that cargo made of it
/// for crates.io.
pub const SOURCE: &[(&str, &str)] = &files! {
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
    "src/source.rs"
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn files_in(folder: &Path, of: &Path) -> Vec<String> {
        let inside = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
        inside.flat_map(|path| if path.is_dir() { files_in(&path, of) } else { vec![path.strip_prefix(of).unwrap().to_str().unwrap().replace('\\', "/")] }).collect()
    }

    #[test]
    fn no_file_is_missing() {
        let folder: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut on_disk: Vec<String> = files_in(&folder.join("src"), folder);
        on_disk.push("Cargo.toml".into());
        on_disk.retain(|path| !path.ends_with("tests.rs") && path != "src/test_code.rs");
        on_disk.sort();
        let carried: Vec<&str> = SOURCE.iter().map(|(path, _)| *path).collect();
        assert_eq!(on_disk, carried);
    }
}
