//! Gives Rinko a number for what it is made of, `RINKO_MADE_OF`: what one Rinko
//! keeps for a project's next start, another one can't read
//! (`project::kept::maker_of`).

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// Its own source, that of its half in the player, the versions of the crates it
/// uses, and what is changed in one of them.
const MADE_OF: [&str; 4] = ["src", "../rinko-player/src", "../../Cargo.lock", "vendor/ra_ap_hir_ty.patch"];

fn main() {
    let mut number = DefaultHasher::new();
    for place in MADE_OF {
        println!("cargo:rerun-if-changed={place}");
        let mut files: Vec<PathBuf> = Vec::new();
        add_files(Path::new(place), &mut files);
        files.sort();
        for file in files {
            let bytes: Vec<u8> = fs::read(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
            (&file, bytes).hash(&mut number);
        }
    }
    println!("cargo:rustc-env=RINKO_MADE_OF={:016x}", number.finish());
}

fn add_files(place: &Path, files: &mut Vec<PathBuf>) {
    match fs::read_dir(place) {
        Ok(folder) => folder.flatten().for_each(|entry| add_files(&entry.path(), files)),
        Err(_) => files.push(place.to_path_buf()),
    }
}
