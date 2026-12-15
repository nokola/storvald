//! Compiles the pages in `ui/`, and puts `storvald.manifest`, Storvald's
//! icon (`icon/storvald.ico`), its name and its version into the Windows
//! program.
//!
//! Needed because Windows reads all of them from inside the program file,
//! and Storvald is one file with nothing beside it. What the manifest
//! says, and why, is in the manifest. The icon is drawn from
//! `icon/storvald.svg` and the color in this crate's Cargo.toml
//! (`[package.metadata.turbodot.icon]`, which says how).
//!
//! Only Microsoft's linker is told. A build for another system has none of
//! them, and a Windows build with the GNU linker keeps the console window
//! and has no icon, name or version: nothing here teaches that linker to
//! take the files.

use std::path::PathBuf;

fn main() {
    turbodot::build::pages("ui");
    turbodot::build::windows_program(turbodot::build::WindowsProgram { name: "Storvald", icon: "icon/storvald.ico" });
    println!("cargo:rerun-if-changed=build.rs");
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
