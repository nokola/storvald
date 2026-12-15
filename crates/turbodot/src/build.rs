//! What a client's `build.rs` calls.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gogo_ui::{BuildOptions, EmbedPaths};

/// File `pages` writes into build's output folder. `built_pages!` includes
/// it.
pub const BUILT_PAGES_FILE: &str = "turbodot_pages.rs";

/// Compiles every `.gogo` page in `folder` (folder of the crate being
/// built) into that crate's `ui` module. One line in `build.rs`:
///
/// ```text
/// fn main() { turbodot::build::pages("ui"); }
/// ```
///
/// Needed so a page costs nothing at program start, and a mistake in a
/// page stops build with file and line.
///
/// Path a page writes as `res://assets/x.ttf` is read from crate's own
/// folder: `<crate>/assets/x.ttf`.
///
/// WARNING: stops build script with exit code 1 when a page does not
/// compile, after printing gogo's errors.
pub fn pages(folder: &str) {
    if let Err(why) = write_pages(folder) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

/// Writes built pages into a file to check in, for a crate with no build
/// script. A test of that crate calls it:
///
/// ```text
/// turbodot::build::pages_to_check_in(Path::new(env!("CARGO_MANIFEST_DIR")), "tests/pages", &out)
/// ```
///
/// Needed for a crate that is published: Storvald's published crates have
/// no build script, so pages their own tests show are built here, checked
/// in, and a test fails when the checked-in file differs from what this
/// writes now.
///
/// Each font and picture is named from the crate's folder
/// (`EmbedPaths::FromCrate`), so the file reads the same on every PC and in
/// the crate's package. Path a page writes as `res://tests/x.ttf` is
/// `<crate_dir>/tests/x.ttf`.
///
/// Returns gogo's errors, or that a file could not be read or written.
pub fn pages_to_check_in(crate_dir: &Path, folder: &str, out: &Path) -> Result<(), String> {
    write_built(crate_dir, folder, out, EmbedPaths::FromCrate)
}

/// Writes built pages for a build script, then `BUILT`.
///
/// Returns gogo's errors, or that cargo named no crate folder or no output
/// folder.
fn write_pages(folder: &str) -> Result<(), String> {
    let crate_dir: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no crate folder here")?);
    let out: PathBuf = PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no output folder here")?).join(BUILT_PAGES_FILE);
    // Page added to folder: cargo builds program again.
    println!("cargo:rerun-if-changed={}", crate_dir.join(folder).display());
    write_built(&crate_dir, folder, &out, EmbedPaths::Absolute)
}

/// Writes built pages into `out`, then `BUILT`, which a `Program` starts
/// from. `embed_paths` names files the same way in both: each font and
/// picture, and `BUILT`'s page folder.
///
/// Returns gogo's errors, or that a file could not be read or written.
fn write_built(crate_dir: &Path, folder: &str, out: &Path, embed_paths: EmbedPaths) -> Result<(), String> {
    let dir: PathBuf = crate_dir.join(folder);
    gogo_ui::build_pages(&dir, out, BuildOptions { gogo_path: "turbodot::gogo", embed_paths, ..BuildOptions::new(crate_dir) })?;
    let mut source: String = std::fs::read_to_string(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let bar: &str = gogo_ui::EDIT_BAR_MODULE;
    let folder_as_code: String = match embed_paths {
        EmbedPaths::Absolute => format!("{:?}", dir.display().to_string().replace('\\', "/")),
        EmbedPaths::FromCrate => format!("concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?})", format!("/{}", folder.replace('\\', "/"))),
    };
    let _ = write!(source, "/// What `turbodot::Program` starts from: this build's fonts and tables, the folder its pages came from, and gogo's edit bar as this build compiled it.\npub static BUILT: turbodot::Built = turbodot::Built {{ fonts: FONTS, tables: &BUILD, release_unused: RELEASE_UNUSED, folder: {folder_as_code}, has_depth_surface: HAS_DEPTH_SURFACE, edit_bar: turbodot::EditBarPage {{ page: &{bar}::PAGE, bar: {bar}::NAMES.bar, cut: {bar}::NAMES.cut, copy: {bar}::NAMES.copy, paste: {bar}::NAMES.paste, all: {bar}::NAMES.all }} }};\n");
    std::fs::write(out, source).map_err(|e| format!("{}: {e}", out.display()))
}

/// File `windows_icon` writes into build's output folder: the program's
/// icon as a Windows resource file.
const ICON_RESOURCE_FILE: &str = "turbodot_icon.res";

/// Resource types a Windows program's icon is made of: one resource per
/// picture, and one group that lists them.
const RESOURCE_ICON: u16 = 3;
const RESOURCE_ICON_GROUP: u16 = 14;

/// Number of the icon group `windows_icon` writes. TurboDot loads the
/// window's icon by it, and Explorer shows the lowest one.
pub const ICON_GROUP: u16 = 1;

/// Puts an `.ico` file (path from the crate's folder) into a Windows
/// program as its icon. One line in `build.rs`, beside `pages`:
///
/// ```text
/// fn main() {
///     turbodot::build::pages("ui");
///     turbodot::build::windows_icon("icon/app.ico");
/// }
/// ```
///
/// Needed because Explorer, Start, a shortcut and a pinned taskbar button
/// read a program's icon from inside its file. TurboDot shows the same icon
/// on the program's window: its title bar and Alt+Tab.
///
/// Only Microsoft's linker (a `windows-msvc` target) is told; for every
/// other target this does nothing. Each program of the crate gets the
/// icon, its tests and examples do not.
///
/// Mechanism: writes a resource file of the `.ico`'s pictures and hands it
/// to the linker, which takes one as it is. `rc.exe` would write the same
/// file from a one-line `.rc`; this way needs no Windows SDK tool and no
/// crate.
///
/// WARNING: stops build script with exit code 1 when the file cannot be
/// read or is not an `.ico`.
pub fn windows_icon(path: &str) {
    if let Err(why) = write_windows_icon(path) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

/// Writes the resource file for a `windows-msvc` target and names it to
/// the linker.
///
/// Returns a message naming the file when it cannot be read, is not an
/// `.ico`, or the resource file cannot be written.
fn write_windows_icon(path: &str) -> Result<(), String> {
    let target_os: String = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env: String = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return Ok(());
    }
    let crate_dir: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "`turbodot::build::windows_icon` is called from a build script: cargo names no crate folder here")?);
    let out: PathBuf = PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "`turbodot::build::windows_icon` is called from a build script: cargo names no output folder here")?).join(ICON_RESOURCE_FILE);
    let ico_path: PathBuf = crate_dir.join(path);
    println!("cargo:rerun-if-changed={}", ico_path.display());
    let ico: Vec<u8> = std::fs::read(&ico_path).map_err(|e| format!("{}: {e}", ico_path.display()))?;
    let resources: Vec<u8> = icon_resources(&ico).map_err(|why| format!("{}: {why}", ico_path.display()))?;
    std::fs::write(&out, resources).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("cargo:rustc-link-arg-bins={}", out.display());
    Ok(())
}

/// Returns a Windows resource file with the pictures of an `.ico` file:
/// each picture as an icon resource numbered from 1, and icon group
/// `ICON_GROUP` that lists them.
///
/// Needed because a program keeps an icon differently from an `.ico`: an
/// `.ico`'s list says where each picture's bytes start in the file, a
/// program's group names each picture by its resource number instead
/// (Microsoft's "Icons" page: `ICONDIRENTRY`, `GRPICONDIRENTRY`). The
/// first 12 bytes of each line, the picture's size and kind, are the same
/// in both.
///
/// Returns a message when the bytes are not an `.ico`, or one holds no
/// picture.
fn icon_resources(ico: &[u8]) -> Result<Vec<u8>, String> {
    const NOT_ICO: &str = "not an .ico file";
    let u16_at = |at: usize| ico.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| ico.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // 0, then 1 for an icon (2 is a mouse pointer), then the count.
    if u16_at(0) != Some(0) || u16_at(2) != Some(1) {
        return Err(NOT_ICO.into());
    }
    let count: u16 = u16_at(4).ok_or(NOT_ICO)?;
    if count == 0 {
        return Err("an .ico file with no picture".into());
    }
    let mut out: Vec<u8> = Vec::with_capacity(ico.len() + 64 * count as usize);
    // A resource file starts with an empty resource.
    push_resource(&mut out, 0, 0, 0, &[]);
    let mut group: Vec<u8> = Vec::with_capacity(6 + 14 * count as usize);
    group.extend_from_slice(&ico[..6]);
    for i in 0..count as usize {
        let line: usize = 6 + 16 * i;
        let size: usize = u32_at(line + 8).ok_or(NOT_ICO)? as usize;
        let start: usize = u32_at(line + 12).ok_or(NOT_ICO)? as usize;
        let picture: &[u8] = start.checked_add(size).and_then(|end| ico.get(start..end)).ok_or("an .ico file whose picture runs past its end")?;
        let number: u16 = i as u16 + 1;
        // Flags as `rc.exe` writes them; Windows reads none of them.
        push_resource(&mut out, RESOURCE_ICON, number, 0x1010, picture);
        group.extend_from_slice(&ico[line..line + 12]);
        group.extend_from_slice(&number.to_le_bytes());
    }
    push_resource(&mut out, RESOURCE_ICON_GROUP, ICON_GROUP, 0x1030, &group);
    Ok(out)
}

/// Appends one resource to a resource file: a 32-byte header that names
/// its type and its number by number, then its bytes, padded to 4.
///
/// Its language is neutral, so Windows finds it whatever language the PC
/// is set to.
fn push_resource(out: &mut Vec<u8>, kind: u16, number: u16, flags: u16, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    // Header size.
    out.extend_from_slice(&32u32.to_le_bytes());
    // 0xFFFF before a type or a name: a number follows, not a text.
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&number.to_le_bytes());
    // Data version, flags, language, version, characteristics.
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(bytes);
    out.resize(out.len().next_multiple_of(4), 0);
}

/// Declares module `ui` with pages built by `turbodot::build::pages`. One
/// line at top of a crate's `lib.rs` or `main.rs`:
///
/// ```text
/// turbodot::built_pages!();
/// ```
///
/// Each page is a module named after its file:
/// `ui::home_page::{PAGE, NAMES, Handler}` for `home_page.gogo`.
#[macro_export]
macro_rules! built_pages {
    () => {
        #[allow(dead_code, unused_imports, clippy::all)]
        pub mod ui {
            include!(concat!(env!("OUT_DIR"), "/turbodot_pages.rs"));
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An `.ico` of two pictures, 3 and 5 bytes long: a 6-byte header, two
    /// 16-byte lines, then the pictures.
    fn two_picture_ico() -> Vec<u8> {
        let mut ico: Vec<u8> = vec![0, 0, 1, 0, 2, 0];
        let lines: [(u8, u32, u32); 2] = [(16, 3, 38), (0, 5, 41)];
        for (side, size, start) in lines {
            ico.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
            ico.extend_from_slice(&size.to_le_bytes());
            ico.extend_from_slice(&start.to_le_bytes());
        }
        ico.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        ico
    }

    /// Returns each resource of a resource file as (type, number, bytes).
    fn resources(file: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
        let mut out: Vec<(u16, u16, Vec<u8>)> = Vec::new();
        let mut at: usize = 0;
        while at < file.len() {
            let size: usize = u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
            let kind: u16 = u16::from_le_bytes(file[at + 10..at + 12].try_into().unwrap());
            let number: u16 = u16::from_le_bytes(file[at + 14..at + 16].try_into().unwrap());
            out.push((kind, number, file[at + 32..at + 32 + size].to_vec()));
            at = (at + 32 + size).next_multiple_of(4);
        }
        out
    }

    #[test]
    fn an_ico_becomes_a_resource_per_picture_and_a_group_that_names_them() {
        let file: Vec<u8> = icon_resources(&two_picture_ico()).expect("an .ico");
        let found = resources(&file);
        assert_eq!(found.len(), 4, "the empty one, two pictures, the group");
        assert_eq!(found[0], (0, 0, Vec::new()));
        assert_eq!(found[1], (RESOURCE_ICON, 1, vec![1, 2, 3]));
        assert_eq!(found[2], (RESOURCE_ICON, 2, vec![4, 5, 6, 7, 8]));
        let mut group: Vec<u8> = vec![0, 0, 1, 0, 2, 0];
        group.extend_from_slice(&[16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 1, 0]);
        group.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0, 5, 0, 0, 0, 2, 0]);
        assert_eq!(found[3], (RESOURCE_ICON_GROUP, ICON_GROUP, group));
    }

    #[test]
    fn a_file_that_is_no_ico_is_named_so() {
        let mut pointer: Vec<u8> = two_picture_ico();
        pointer[2] = 2;
        assert!(icon_resources(&pointer).is_err(), "a mouse pointer's file");
        let mut short: Vec<u8> = two_picture_ico();
        short.truncate(40);
        assert!(icon_resources(&short).is_err(), "a picture past the end");
        assert!(icon_resources(&[0, 0, 1, 0, 0, 0]).is_err(), "no picture");
        assert!(icon_resources(&[]).is_err(), "no bytes");
    }
}
