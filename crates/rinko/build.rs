//! Gives Rinko a number for what it is made of, `RINKO_MADE_OF`: what one Rinko
//! keeps for a project's next start, another one can't read
//! (`project::kept::maker_of`). And one for the crates it is built with alone,
//! `RINKO_BUILT_WITH`.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// The versions of the crates it uses: the repository's lock file, or the one
/// that cargo puts into a package.
const LOCK_FILES: [&str; 2] = ["../../Cargo.lock", "Cargo.lock"];

fn main() {
    let lock_file = LOCK_FILES.into_iter().find(|file| Path::new(file).exists());
    let built_with: u64 = number_of(lock_file);
    println!("cargo:rustc-env=RINKO_BUILT_WITH={built_with:016x}");
    println!("cargo:rustc-env=RINKO_MADE_OF={built_with:016x}{:016x}", number_of(["src"]));
}

/// One for all files in these places.
fn number_of<'a>(places: impl IntoIterator<Item = &'a str>) -> u64 {
    let mut number = DefaultHasher::new();
    for place in places {
        println!("cargo:rerun-if-changed={place}");
        let mut files: Vec<PathBuf> = Vec::new();
        add_files(Path::new(place), &mut files);
        files.sort();
        for file in files {
            let bytes: Vec<u8> = fs::read(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
            (&file, bytes).hash(&mut number);
        }
    }
    number.finish()
}

fn add_files(place: &Path, files: &mut Vec<PathBuf>) {
    match fs::read_dir(place) {
        Ok(folder) => folder.flatten().for_each(|entry| add_files(&entry.path(), files)),
        Err(_) => files.push(place.to_path_buf()),
    }
}
