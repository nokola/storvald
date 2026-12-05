//! The tool agrees with TurboDot's Android libraries
//! (`crates/turbodot/android*`), which an app's project is built with.
//!
//! Reads files beside this crate, so it stays out of the crate's package.

use std::fs;
use std::path::{Path, PathBuf};

/// This crate's folder.
fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The number a `const <name>: u32 = <n>;` line of `src/project.rs`
/// gives.
fn project_const(name: &str) -> u32 {
    let source: String = fs::read_to_string(crate_dir().join("src/project.rs")).unwrap();
    let line: &str = source.lines().find(|l| l.starts_with(&format!("const {name}: u32 = "))).unwrap_or_else(|| panic!("src/project.rs has no `const {name}: u32`"));
    line.trim_end_matches(';').rsplit(' ').next().unwrap().parse().unwrap()
}

/// The tool's SDK numbers are TurboDot's library's: an app compiled
/// against an older Android than its library would not build.
#[test]
fn the_sdk_numbers_are_turbodots_librarys() {
    let library: String = fs::read_to_string(crate_dir().join("../turbodot/android/build.gradle")).unwrap();
    let compile_sdk: u32 = project_const("COMPILE_SDK");
    let min_sdk: u32 = project_const("MIN_SDK");
    assert!(library.contains(&format!("compileSdk {compile_sdk}")), "TurboDot's library compiles against another Android than {compile_sdk}");
    assert!(library.contains(&format!("minSdk {min_sdk}")), "TurboDot's library runs on another oldest Android than {min_sdk}");
}

/// Needed because the manifest merger adds READ_EXTERNAL_STORAGE for
/// every Android to an app whose library asks to write storage: a
/// library names no target Android, so it counts as a very old app.
#[test]
fn turbodots_libraries_ask_for_no_storage() {
    let turbodot: PathBuf = crate_dir().join("../turbodot");
    let mut read: Vec<String> = Vec::new();
    for entry in fs::read_dir(&turbodot).unwrap() {
        let library: String = entry.unwrap().file_name().to_string_lossy().into_owned();
        let path: PathBuf = turbodot.join(&library).join("src/main/AndroidManifest.xml");
        if !library.starts_with("android") || !path.exists() {
            continue;
        }
        let manifest: String = fs::read_to_string(&path).unwrap();
        assert!(!manifest.contains("WRITE_EXTERNAL_STORAGE"), "{}: the app's manifest asks for it (project.rs `manifest`)", path.display());
        read.push(library);
    }
    assert!(read.contains(&"android".to_string()) && read.contains(&"android-ads".to_string()), "read only {read:?}");
}
