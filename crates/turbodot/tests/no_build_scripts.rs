//! No crate of Storvald's has a build script but the steering app
//! (`crates/storvald`) and Rinko (`crates/rinko`), which is a part of it.
//!
//! Needed so building an app on TurboDot runs no code of Storvald's but
//! what the app's own build script calls (`turbodot::build::pages`): a
//! library's build script runs on the PC of everyone who builds an app with
//! it. For this the loop's test page is built and checked in
//! (`tests/loop_page/`) instead of built by a build script.
//!
//! The steering app is a program, not a library: its build script builds
//! its own pages when it is installed. Rinko's reads its own source, and no app
//! on TurboDot builds Rinko.
//!
//! Reads every crate's folder, so it stays out of the crate's package.

use std::path::{Path, PathBuf};

/// Crates allowed a build script: programs, never what an app is built with.
const PROGRAMS: [&str; 2] = ["storvald", "rinko"];

#[test]
fn no_library_crate_has_a_build_script() {
    let crates: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen: Vec<String> = Vec::new();
    let mut hits: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&crates).expect("the crates folder").flatten() {
        let dir: PathBuf = entry.path();
        let manifest: PathBuf = dir.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let name: String = entry.file_name().to_string_lossy().into_owned();
        seen.push(name.clone());
        if PROGRAMS.contains(&name.as_str()) {
            continue;
        }
        let text: String = std::fs::read_to_string(&manifest).expect("Cargo.toml");
        // A build script is `build.rs` beside Cargo.toml, or the file a
        // `build = "..."` line names.
        let names_one: bool = text.lines().any(|line| {
            let line: &str = line.trim_start();
            line.starts_with("build ") || line.starts_with("build=")
        });
        if dir.join("build.rs").exists() || names_one {
            hits.push(name);
        }
    }
    assert!(seen.iter().any(|n| n == "turbodot") && seen.iter().any(|n| n == "gogo-ui"), "the crates folder holds none of Storvald's crates: {seen:?}");
    assert!(hits.is_empty(), "a library crate has a build script; build what it needs in a test and check it in (`turbodot::build::pages_to_check_in`): {hits:?}");
}
