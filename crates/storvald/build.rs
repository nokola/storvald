//! Compiles the pages in `ui/`, lists the rules and the skills in
//! `system/`, and puts `storvald.manifest`, Storvald's icon
//! (`icon/storvald.ico`), its name and its version into the Windows program.
//!
//! Needed because Windows reads the last four from inside the program file,
//! and Storvald is one file with nothing beside it. What the manifest
//! says, and why, is in the manifest. The icon is drawn from
//! `icon/storvald.svg` and the color in this crate's Cargo.toml
//! (`[package.metadata.turbodot.icon]`, which says how).
//!
//! Only Microsoft's linker is told. A build for another system has none of
//! them, and a Windows build with the GNU linker keeps the console window
//! and has no icon, name or version: nothing here teaches that linker to
//! take the files.

use std::path::{Path, PathBuf};

/// Writes `system_set.rs` for `src/system_set.rs`: the name and the text of
/// every rule (`system/rules/<name>.md`) and every skill
/// (`system/skills/<name>/SKILL.md`), by name, and their version.
///
/// Needed so a file put there is all it takes: what a person offers to
/// Storvald is one file more in that folder, with no list to change.
fn list_the_system_set() {
    println!("cargo:rerun-if-changed=system");
    let folder: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo names the crate's folder")).join("system");
    let names_in = |part: &str| -> Vec<String> {
        let folder: PathBuf = folder.join(part);
        let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())).filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    let list = |name: &str, about: &str, files: Vec<(String, PathBuf)>| {
        let lines: String = files.iter().map(|(name, file)| format!("    ({name:?}, include_str!({:?})),\n", file.display().to_string())).collect();
        format!("/// {about}\npub const {name}: &[(&str, &str)] = &[\n{lines}];\n")
    };
    let rules = names_in("rules").into_iter().map(|name| (name.clone(), folder.join("rules").join(name))).collect();
    let skills = names_in("skills").into_iter().map(|name| (name.clone(), folder.join("skills").join(name).join("SKILL.md"))).collect();
    // GitHub's build gives the commit's time (scripts/publish-system.sh).
    println!("cargo:rerun-if-env-changed=STORVALD_SET_VERSION");
    let version: u64 = std::env::var("STORVALD_SET_VERSION").ok().and_then(|version| version.trim().parse().ok()).unwrap_or(0);
    let text: String = list("RULES", "Every rule this version carries, by its file's name.", rules)
        + &list("SKILLS", "The `SKILL.md` of every skill this version carries, whole, by the skill's name.", skills)
        + &format!("/// The version of `RULES` and `SKILLS`: the time of the commit GitHub built\n/// this program from, 0 for a program a person built.\npub const CARRIED_VERSION: u64 = {version};\n");
    let out: String = std::env::var("OUT_DIR").expect("cargo names the folder of what a build script writes");
    std::fs::write(Path::new(&out).join("system_set.rs"), text).expect("the list can be written");
}

fn main() {
    turbodot::build::pages("ui");
    list_the_system_set();
    turbodot::build::windows_program(turbodot::build::WindowsProgram { name: "Storvald", icon: "icon/storvald.ico" });
    println!("cargo:rerun-if-changed=build.rs");
    // GitHub's build number goes into the program (`update_check::BUILD`).
    println!("cargo:rerun-if-env-changed=STORVALD_BUILD");
    println!("cargo:rerun-if-changed=storvald.manifest");
    let target_os: String = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env: String = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }
    let manifest: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo names the crate's folder")).join("storvald.manifest");
    // For the `storvald` program only: the tests' own programs get no
    // manifest.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
}
