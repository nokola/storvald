//! What a client's `build.rs` calls.

use std::fmt::Write as _;
#[cfg(feature = "import")]
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use gogo_ui::{BuildOptions, EmbedPaths, NumbersFile, write_if_other};

/// File `pages` writes into build's output folder. `built_pages!` includes
/// it, and it includes a file for each page, in the folder `turbodot_pages`.
pub const BUILT_PAGES_FILE: &str = "turbodot_pages.rs";

/// File beside it, which keeps the numbers of the pages' nodes, pictures and
/// texts for the next build.
const NUMBERS_FILE: &str = "turbodot_pages.numbers";

/// Set by Rinko where it runs a build script again and hands what the script
/// writes to the program that runs: everything then keeps the number that
/// program knows it by.
const IS_PROGRAM_RUNNING: &str = "RINKO_IS_PROGRAM_RUNNING";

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
    write_built(crate_dir, folder, out, None)
}

/// `pages_to_check_in`, with the file its numbers are kept in: for TurboDot's
/// own tests of a program whose pages are built again while it runs.
#[doc(hidden)]
pub fn numbered_pages_to_check_in(crate_dir: &Path, folder: &str, out: &Path, numbers: NumbersFile<'_>) -> Result<(), String> {
    write_built(crate_dir, folder, out, Some(numbers))
}

fn write_built(crate_dir: &Path, folder: &str, out: &Path, numbers: Option<NumbersFile<'_>>) -> Result<(), String> {
    let source: String = built_source(crate_dir, folder, out, EmbedPaths::FromCrate, numbers)?;
    std::fs::write(out, source).map_err(|e| format!("{}: {e}", out.display()))
}

/// Writes built pages for a build script, then `BUILT`.
///
/// Returns gogo's errors, or that cargo named no crate folder or no output
/// folder.
fn write_pages(folder: &str) -> Result<(), String> {
    let crate_dir: PathBuf = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no crate folder here")?);
    let out_dir: PathBuf = PathBuf::from(std::env::var("OUT_DIR").map_err(|_| "`turbodot::build::pages` is called from a build script: cargo names no output folder here")?);
    // Page added to folder: cargo builds program again.
    println!("cargo:rerun-if-changed={}", crate_dir.join(folder).display());
    let numbers: PathBuf = out_dir.join(NUMBERS_FILE);
    let numbers = NumbersFile { path: &numbers, is_program_running: std::env::var_os(IS_PROGRAM_RUNNING).is_some() };
    let out: PathBuf = out_dir.join(BUILT_PAGES_FILE);
    let source: String = built_source(&crate_dir, folder, &out, EmbedPaths::Absolute, Some(numbers))?;
    write_split(&source, &out).map_err(|why| format!("{}: {why}", out.display()))
}

/// Writes built pages into `out`, and each module of them into a file of its
/// own, which `out` includes. Deletes the file of a page that is gone.
///
/// Needed for a save of a page while its program runs live: Rinko reads each
/// file that changed again as a whole, and the pages of one program can be
/// megabytes.
fn write_split(source: &str, out: &Path) -> std::io::Result<()> {
    let folder: PathBuf = out.with_extension("");
    let (rest, files) = split_modules(source, &folder.file_name().unwrap_or_default().to_string_lossy());
    std::fs::create_dir_all(&folder)?;
    for (name, text) in &files {
        write_if_other(&folder.join(name), text.as_bytes())?;
    }
    write_if_other(out, rest.as_bytes())?;
    for entry in std::fs::read_dir(&folder)? {
        let entry = entry?;
        if !files.iter().any(|(name, _)| entry.file_name().to_str() == Some(name)) {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Returns `whole` with an `include!` in each `pub mod` at its top, and those
/// files: the name of each in `folder`, and its text.
fn split_modules<'a>(whole: &'a str, folder: &str) -> (String, Vec<(String, &'a str)>) {
    let mut rest = String::new();
    let mut files: Vec<(String, &str)> = Vec::new();
    let mut left: &str = whole;
    while let Some(line) = left.split_inclusive('\n').next() {
        rest.push_str(line);
        left = &left[line.len()..];
        let module: Option<&str> = line.strip_prefix("pub mod ").and_then(|line| line.trim_end().strip_suffix(" {"));
        // The first line that is a `}` and nothing else ends it.
        let Some((module, end)) = module.zip(left.find("\n}\n")) else { continue };
        // Windows and macOS have one file for `Menu.rs` and `menu.rs`.
        let mut name: String = format!("{module}.rs");
        while files.iter().any(|(other, _)| other.eq_ignore_ascii_case(&name)) {
            name.insert(0, '_');
        }
        let _ = writeln!(rest, "    include!(concat!(env!(\"OUT_DIR\"), \"/{folder}/{name}\"));");
        files.push((name, &left[..end + 1]));
        left = &left[end + 1..];
    }
    (rest, files)
}

/// The text of built pages, then `BUILT`, which a `Program` starts from. `out`:
/// where it goes, for the files beside it. `embed_paths` names files the same
/// way in both: each font and picture, and `BUILT`'s page folder. `numbers`:
/// `BuildOptions::numbers`.
///
/// Returns gogo's errors, or that a file could not be read or written.
fn built_source(crate_dir: &Path, folder: &str, out: &Path, embed_paths: EmbedPaths, numbers: Option<NumbersFile<'_>>) -> Result<String, String> {
    let dir: PathBuf = crate_dir.join(folder);
    #[cfg(feature = "import")]
    let assets: Option<crate::import::settings::AssetFolder> = read_assets(crate_dir)?;
    #[cfg(feature = "import")]
    let asset_names: Vec<(String, gogo_ui::AssetName)> = match &assets {
        Some(assets) => crate::import::asset_names(assets).map_err(|errors| errors.iter().map(|e| e.to_text("")).collect::<Vec<_>>().join("\n"))?,
        None => Vec::new(),
    };
    #[cfg(not(feature = "import"))]
    let asset_names: Vec<(String, gogo_ui::AssetName)> = Vec::new();
    #[cfg(feature = "import")]
    let import_with_settings = |file: &Path| -> Option<Result<Vec<u8>, gogo_ui::Diagnostic>> {
        let settings = assets.as_ref().and_then(|assets| file.strip_prefix(assets.root()).ok().map(|inside| assets.settings_of(&inside.to_string_lossy().replace('\\', "/"))));
        crate::import::import_picture(file, settings.as_ref())
    };
    #[cfg(feature = "import")]
    let (import, import_version): (Option<&gogo_ui::PictureImport<'_>>, Option<u64>) = (Some(&import_with_settings), import_version(assets.as_ref()));
    #[cfg(not(feature = "import"))]
    let (import, import_version): (Option<&gogo_ui::PictureImport<'_>>, Option<u64>) = (None, None);
    let mut source: String = gogo_ui::pages_source(&dir, out, BuildOptions { gogo_path: "turbodot::gogo", embed_paths, import, import_version, asset_names: &asset_names, numbers, ..BuildOptions::new(crate_dir) })?;
    #[cfg(feature = "import")]
    let loads: Option<String> = assets.as_ref().map(crate::import::picture_loads_code);
    #[cfg(not(feature = "import"))]
    let loads: Option<String> = None;
    source.push_str(&loads.unwrap_or_else(|| "/// When pictures load: each at its first show, as no `assets.toml` says otherwise.\npub static PICTURE_LOADS: turbodot::PictureLoads = turbodot::PictureLoads::NONE;\n\n".to_string()));
    let bar: &str = gogo_ui::EDIT_BAR_MODULE;
    let folder_as_code: String = match embed_paths {
        EmbedPaths::Absolute => format!("{:?}", dir.display().to_string().replace('\\', "/")),
        EmbedPaths::FromCrate => format!("concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?})", format!("/{}", folder.replace('\\', "/"))),
    };
    let _ = write!(source, "/// What `turbodot::Program` starts from: this build's fonts and tables, the folder its pages came from, and gogo's edit bar as this build compiled it.\npub static BUILT: turbodot::Built = turbodot::Built {{ fonts: FONTS, tables: &BUILD, release_unused: RELEASE_UNUSED, loads: PICTURE_LOADS, folder: {folder_as_code}, has_depth_surface: HAS_DEPTH_SURFACE, edit_bar: turbodot::EditBarPage {{ page: &{bar}::PAGE, bar: {bar}::NAMES.bar, cut: {bar}::NAMES.cut, copy: {bar}::NAMES.copy, paste: {bar}::NAMES.paste, all: {bar}::NAMES.all }} }};\n");
    Ok(source)
}

/// `BuildOptions::import_version`: another number for another `assets.toml`, and
/// for another build of this code.
#[cfg(feature = "import")]
fn import_version(assets: Option<&crate::import::settings::AssetFolder>) -> Option<u64> {
    let own: std::fs::Metadata = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
    let mut version = DefaultHasher::new();
    (own.len(), own.modified().ok()?, assets.map(|assets| assets.settings_text())).hash(&mut version);
    Some(version.finish())
}

/// The program's `assets/` folder, when an `assets.toml` at its top
/// makes it one (`turbodot::import::settings`): its pictures and sounds,
/// each named in `assets::`, and its settings. Its warnings go to cargo.
///
/// Needed as a switch a program turns on: every picture and sound in
/// the folder goes into the program, and a folder of art not shipped
/// would make the program bigger with no word.
///
/// Returns `None` with no `assets/assets.toml`, or the settings' errors.
#[cfg(feature = "import")]
fn read_assets(crate_dir: &Path) -> Result<Option<crate::import::settings::AssetFolder>, String> {
    let root: PathBuf = crate_dir.join("assets");
    // A file added, renamed or set otherwise: its name and settings change.
    println!("cargo:rerun-if-changed={}", root.display());
    if !root.join(crate::import::settings::SETTINGS_FILE).is_file() {
        return Ok(None);
    }
    let assets = crate::import::settings::AssetFolder::read(&root).map_err(|errors| errors.iter().map(|e| e.to_text("")).collect::<Vec<_>>().join("\n"))?;
    for warning in assets.warnings() {
        println!("cargo:warning={}", warning.to_text(""));
    }
    Ok(Some(assets))
}

/// File `windows_program` writes into build's output folder: the
/// program's icon and its name and version, as a Windows resource file.
const PROGRAM_RESOURCE_FILE: &str = "turbodot_program.res";

/// Resource types `windows_program` writes: one per picture of the icon,
/// one group that lists them, and the version (Microsoft's `RT_ICON`,
/// `RT_GROUP_ICON`, `RT_VERSION`).
const RESOURCE_ICON: u16 = 3;
const RESOURCE_ICON_GROUP: u16 = 14;
const RESOURCE_VERSION: u16 = 16;

/// Number of the icon group `windows_program` writes. TurboDot loads the
/// window's icon by it, and Explorer shows the lowest one.
pub const ICON_GROUP: u16 = 1;

/// Sizes Windows shows a program's icon at on common screens: 16 (a list,
/// a title bar), 20 and 24 (the same at 125 % and 150 %), 32 (the
/// taskbar), 48 (Explorer's icons) and 256 (Explorer's largest).
///
/// Needed so a build warns about a size an `.ico` lacks: Windows shrinks a
/// larger picture for it, which blurs.
const WINDOWS_ICON_SIZES: [u32; 6] = [16, 20, 24, 32, 48, 256];

/// File `windows_program` writes the manifest into, in the build's output
/// folder.
const PROGRAM_MANIFEST_FILE: &str = "turbodot_program.manifest";

/// Tells Windows to give the program no console of its own.
///
/// Needed for a console program, as each debug build is: Windows opens a
/// console window beside the program's own when nothing with a console started
/// it, as a double click does. With `detached` a start from a terminal still
/// uses that terminal, which waits for it and shows what it prints.
///
/// Gotcha: Windows 11 24H2 (build 26100) and later read it. An older Windows
/// opens the console as before: a release says
/// `#![windows_subsystem = "windows"]` too.
const PROGRAM_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application>
    <windowsSettings>
      <consoleAllocationPolicy xmlns="http://schemas.microsoft.com/SMI/2024/WindowsSettings">detached</consoleAllocationPolicy>
    </windowsSettings>
  </application>
</assembly>
"#;

/// Has the linker leave `opengl32.dll` out of what Windows loads with the
/// program: it is loaded when wgpu first draws with OpenGL.
///
/// Needed because a program on Direct3D 12 never does, and Windows takes 56 ms
/// longer to end one that has the file loaded: each call of a command, and each
/// start again after an update.
///
/// `/IGNORE:4199`: a program without wgpu takes nothing from the file, which the
/// linker would warn of.
const LOADS_OPENGL_LATER: [&str; 3] = ["/DELAYLOAD:opengl32.dll", "delayimp.lib", "/IGNORE:4199"];

/// What `windows_program` puts into a Windows program beside its code.
pub struct WindowsProgram {
    /// The program's name as people read it, e.g. "Storvald": Task Manager
    /// shows it, and the Details of the file's Properties.
    pub name: &'static str,
    /// The program's `.ico`, a path from the crate's folder.
    /// `cargo turbodot icons` draws one from the app's icon
    /// (`[package.metadata.turbodot.icon]`).
    pub icon: &'static str,
}

/// Puts a Windows program's icon, name and version into its file, and that it
/// opens no console window. One call in `build.rs`, beside `pages`:
///
/// ```text
/// fn main() {
///     turbodot::build::pages("ui");
///     turbodot::build::windows_program(turbodot::build::WindowsProgram { name: "Notes", icon: "icon/notes.ico" });
/// }
/// ```
///
/// Needed because Windows reads all of it from inside a program's file:
/// Explorer, Start, a shortcut and a pinned taskbar button its icon, Task
/// Manager its name (the file's name, "notes", without one), the file's
/// Properties its version. TurboDot shows the same icon on the program's
/// window: its title bar and Alt+Tab. The version is the crate's, from
/// its Cargo.toml. The console window: `PROGRAM_MANIFEST`.
///
/// Only Microsoft's linker (a `windows-msvc` target) is told; for every
/// other target this does nothing. Each program of the crate gets them,
/// its tests and examples do not.
///
/// Mechanism: writes a resource file and hands it to the linker, which
/// takes one as it is. `rc.exe` would write the same file from an `.rc`;
/// this way needs no Windows SDK tool and no crate.
///
/// WARNING: stops build script with exit code 1 when the icon cannot be
/// read or is not an `.ico`. An `.ico` that lacks a size of
/// `WINDOWS_ICON_SIZES` builds, with a warning that names the sizes.
pub fn windows_program(program: WindowsProgram) {
    if let Err(why) = write_windows_program(&program) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

/// Writes the resource file and the manifest for a `windows-msvc` target and
/// names them to the linker.
///
/// Returns a message naming the file when it cannot be read, is not an
/// `.ico`, or cannot be written.
fn write_windows_program(program: &WindowsProgram) -> Result<(), String> {
    let target_os: String = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env: String = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return Ok(());
    }
    let cargo = |name: &str| std::env::var(name).map_err(|_| format!("`turbodot::build::windows_program` is called from a build script: cargo sets no {name} here"));
    let crate_dir: PathBuf = PathBuf::from(cargo("CARGO_MANIFEST_DIR")?);
    let out_dir: PathBuf = PathBuf::from(cargo("OUT_DIR")?);
    let out: PathBuf = out_dir.join(PROGRAM_RESOURCE_FILE);
    let ico_path: PathBuf = crate_dir.join(program.icon);
    println!("cargo:rerun-if-changed={}", ico_path.display());
    let ico: Vec<u8> = std::fs::read(&ico_path).map_err(|e| format!("{}: {e}", ico_path.display()))?;
    let number = |name: &str| -> Result<u16, String> { cargo(name)?.parse::<u16>().map_err(|_| format!("{name}: a Windows version number is 0 to 65535")) };
    let version = Version { text: cargo("CARGO_PKG_VERSION")?, numbers: [number("CARGO_PKG_VERSION_MAJOR")?, number("CARGO_PKG_VERSION_MINOR")?, number("CARGO_PKG_VERSION_PATCH")?] };
    let info: Vec<u8> = version_info(program.name, &cargo("CARGO_PKG_NAME")?, &version);
    let (resources, sizes) = program_resources(&ico, &info).map_err(|why| format!("{}: {why}", ico_path.display()))?;
    if let Some(warning) = missing_sizes_warning(program.icon, &sizes) {
        println!("cargo:warning={warning}");
    }
    write_if_other(&out, &resources).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("cargo:rustc-link-arg-bins={}", out.display());
    let manifest: PathBuf = out_dir.join(PROGRAM_MANIFEST_FILE);
    write_if_other(&manifest, PROGRAM_MANIFEST.as_bytes()).map_err(|e| format!("{}: {e}", manifest.display()))?;
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
    LOADS_OPENGL_LATER.iter().for_each(|arg| println!("cargo:rustc-link-arg-bins={arg}"));
    Ok(())
}

/// Returns the build's warning for an `.ico` that lacks sizes of
/// `WINDOWS_ICON_SIZES`, given the sides of its pictures; none when it
/// has them all.
fn missing_sizes_warning(icon: &str, sizes: &[u32]) -> Option<String> {
    let missing: Vec<String> = WINDOWS_ICON_SIZES.iter().filter(|size| !sizes.contains(size)).map(u32::to_string).collect();
    if missing.is_empty() {
        return None;
    }
    Some(format!("{icon}: no {} px picture; Windows shrinks a larger one for that size, which blurs", missing.join(", ")))
}

/// A crate's version: as its Cargo.toml writes it ("0.6.0"), and as three
/// numbers.
struct Version {
    text: String,
    numbers: [u16; 3],
}

/// Returns a Windows resource file with the pictures of an `.ico` file and
/// a version resource (`version_info`), and the side of each picture.
///
/// Returns a message when the bytes are not an `.ico`, or one holds no
/// picture.
fn program_resources(ico: &[u8], version_info: &[u8]) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut out: Vec<u8> = Vec::with_capacity(ico.len() + version_info.len() + 512);
    // A resource file starts with an empty resource.
    push_resource(&mut out, 0, 0, 0, &[]);
    let sizes: Vec<u32> = push_icon(&mut out, ico)?;
    // Flags as `rc.exe` writes them; Windows reads none of them.
    push_resource(&mut out, RESOURCE_VERSION, 1, 0x0030, version_info);
    Ok((out, sizes))
}

/// Appends the pictures of an `.ico` file: each one as an icon resource
/// numbered from 1, and icon group `ICON_GROUP` that lists them.
///
/// Needed because a program keeps an icon differently from an `.ico`: an
/// `.ico`'s list says where each picture's bytes start in the file, a
/// program's group names each picture by its resource number instead
/// (Microsoft's "Icons" page: `ICONDIRENTRY`, `GRPICONDIRENTRY`). The
/// first 12 bytes of each line, the picture's size and kind, are the same
/// in both.
///
/// Returns each picture's side, or a message when the bytes are not an
/// `.ico`, or one holds no picture.
fn push_icon(out: &mut Vec<u8>, ico: &[u8]) -> Result<Vec<u32>, String> {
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
    let mut sizes: Vec<u32> = Vec::with_capacity(count as usize);
    let mut group: Vec<u8> = Vec::with_capacity(6 + 14 * count as usize);
    group.extend_from_slice(&ico[..6]);
    for i in 0..count as usize {
        let line: usize = 6 + 16 * i;
        let size: usize = u32_at(line + 8).ok_or(NOT_ICO)? as usize;
        let start: usize = u32_at(line + 12).ok_or(NOT_ICO)? as usize;
        let picture: &[u8] = start.checked_add(size).and_then(|end| ico.get(start..end)).ok_or("an .ico file whose picture runs past its end")?;
        let number: u16 = i as u16 + 1;
        push_resource(out, RESOURCE_ICON, number, 0x1010, picture);
        group.extend_from_slice(&ico[line..line + 12]);
        group.extend_from_slice(&number.to_le_bytes());
        // 0 stands for 256: the field is one byte.
        sizes.push(if ico[line] == 0 { 256 } else { ico[line] as u32 });
    }
    push_resource(out, RESOURCE_ICON_GROUP, ICON_GROUP, 0x1030, &group);
    Ok(sizes)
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

/// Returns a program's version resource: its numbers for Windows, and its
/// texts in US English (Microsoft's `VS_VERSIONINFO`).
///
/// Needed because Task Manager names a program by its `FileDescription`,
/// and the file's Properties show its texts and version.
///
/// Mechanism: blocks inside blocks, each with its length, its value's
/// length, its kind, its key as UTF-16 text and its value
/// (`version_block`). The numbers come first (`VS_FIXEDFILEINFO`), then
/// the texts under the language "040904B0" (US English, UTF-16), then the
/// list of languages the texts come in.
fn version_info(name: &str, package: &str, version: &Version) -> Vec<u8> {
    let [major, minor, patch] = version.numbers.map(u32::from);
    let mut fixed: Vec<u8> = Vec::with_capacity(52);
    for word in [
        // Signature, layout version.
        0xFEEF_04BD,
        0x0001_0000,
        // The file's version and the product's, high and low halves.
        (major << 16) | minor,
        patch << 16,
        (major << 16) | minor,
        patch << 16,
        // Flags' mask, flags: none set.
        0x3F,
        0,
        // For Windows NT, an app, no subtype, no date.
        0x0004_0004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend_from_slice(&u32::to_le_bytes(word));
    }
    let texts: Vec<Vec<u8>> = [("FileDescription", name), ("FileVersion", version.text.as_str()), ("InternalName", package), ("ProductName", name), ("ProductVersion", version.text.as_str())]
        .into_iter()
        .map(|(key, value)| version_block(key, BlockValue::Text(value), &[]))
        .collect();
    let table: Vec<u8> = version_block("040904B0", BlockValue::None, &texts);
    let string_info: Vec<u8> = version_block("StringFileInfo", BlockValue::None, &[table]);
    // US English (0x0409), UTF-16 (1200, 0x04B0).
    let languages: Vec<u8> = version_block("Translation", BlockValue::Bytes(&[0x09, 0x04, 0xB0, 0x04]), &[]);
    let var_info: Vec<u8> = version_block("VarFileInfo", BlockValue::None, &[languages]);
    version_block("VS_VERSION_INFO", BlockValue::Bytes(&fixed), &[string_info, var_info])
}

/// A version block's value.
enum BlockValue<'a> {
    /// Bytes; the block's value length counts bytes.
    Bytes(&'a [u8]),
    /// UTF-16 text with its ending 0; the value length counts its 16-bit
    /// units.
    Text(&'a str),
    /// No value: a block that only holds blocks.
    None,
}

/// Returns one block of a version resource: its length, its value's
/// length, its kind (0 bytes, 1 text), its key as UTF-16 text ending in 0,
/// then its value and each child, each started at a multiple of 4 bytes
/// from the block's start.
///
/// Needed in that shape because Windows walks the blocks by their lengths
/// and that alignment; a length that is off hides every block after it.
fn version_block(key: &str, value: BlockValue, children: &[Vec<u8>]) -> Vec<u8> {
    let utf16 = |out: &mut Vec<u8>, text: &str| -> u16 {
        let mut units: u16 = 0;
        for unit in text.encode_utf16().chain([0]) {
            out.extend_from_slice(&unit.to_le_bytes());
            units += 1;
        }
        units
    };
    // Length, value length and kind, written once they are known.
    let mut out: Vec<u8> = vec![0; 6];
    utf16(&mut out, key);
    out.resize(out.len().next_multiple_of(4), 0);
    let (value_length, kind): (u16, u16) = match value {
        BlockValue::Bytes(bytes) => {
            out.extend_from_slice(bytes);
            (bytes.len() as u16, 0)
        }
        BlockValue::Text(text) => (utf16(&mut out, text), 1),
        BlockValue::None => (0, 1),
    };
    for child in children {
        out.resize(out.len().next_multiple_of(4), 0);
        out.extend_from_slice(child);
    }
    let length: u16 = out.len() as u16;
    out[0..2].copy_from_slice(&length.to_le_bytes());
    out[2..4].copy_from_slice(&value_length.to_le_bytes());
    out[4..6].copy_from_slice(&kind.to_le_bytes());
    out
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

    const BUILT: &str = "use turbodot::gogo as gogo_ui;\n#[allow(dead_code)]\npub mod menu {\n    pub enum Theme {\n        Ink = 5,\n    }\n}\n\npub mod Menu {\n    pub static PAGE: u32 = 1;\n}\n\npub static BUILT: u32 = 2;\n";

    #[test]
    fn each_page_gets_a_file_of_its_own() {
        let (rest, files) = split_modules(BUILT, "pages");
        let texts: Vec<(&str, &str)> = files.iter().map(|(name, text)| (name.as_str(), *text)).collect();
        assert_eq!(texts, [("menu.rs", "    pub enum Theme {\n        Ink = 5,\n    }\n"), ("_Menu.rs", "    pub static PAGE: u32 = 1;\n")]);
        let include = |name: &str| format!("    include!(concat!(env!(\"OUT_DIR\"), \"/pages/{name}\"));\n");
        assert_eq!(rest, format!("use turbodot::gogo as gogo_ui;\n#[allow(dead_code)]\npub mod menu {{\n{}}}\n\npub mod Menu {{\n{}}}\n\npub static BUILT: u32 = 2;\n", include("menu.rs"), include("_Menu.rs")));
        // Put together again it is what it was.
        let whole: String = files.iter().fold(rest, |rest, (name, text)| rest.replace(&include(name), text));
        assert_eq!(whole, BUILT);
    }

    #[test]
    fn a_page_that_is_gone_leaves_no_file() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot-split-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let out: PathBuf = folder.join(BUILT_PAGES_FILE);
        let files = || {
            let mut names: Vec<String> = std::fs::read_dir(folder.join("turbodot_pages")).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        write_split(BUILT, &out).unwrap();
        assert_eq!(files(), ["_Menu.rs", "menu.rs"]);
        write_split("pub mod score {\n    pub static PAGE: u32 = 1;\n}\n", &out).unwrap();
        assert_eq!(files(), ["score.rs"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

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
        let (file, sizes) = program_resources(&two_picture_ico(), &[7, 7, 7, 7]).expect("an .ico");
        assert_eq!(sizes, [16, 256], "0 in the file is 256");
        let found = resources(&file);
        assert_eq!(found.len(), 5, "the empty one, two pictures, the group, the version");
        assert_eq!(found[0], (0, 0, Vec::new()));
        assert_eq!(found[1], (RESOURCE_ICON, 1, vec![1, 2, 3]));
        assert_eq!(found[2], (RESOURCE_ICON, 2, vec![4, 5, 6, 7, 8]));
        let mut group: Vec<u8> = vec![0, 0, 1, 0, 2, 0];
        group.extend_from_slice(&[16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 1, 0]);
        group.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0, 5, 0, 0, 0, 2, 0]);
        assert_eq!(found[3], (RESOURCE_ICON_GROUP, ICON_GROUP, group));
        assert_eq!(found[4], (RESOURCE_VERSION, 1, vec![7, 7, 7, 7]));
    }

    #[test]
    fn an_ico_without_a_size_windows_shows_warns_with_the_sizes() {
        assert_eq!(missing_sizes_warning("icon/a.ico", &[16, 20, 24, 32, 40, 48, 64, 256]), None);
        assert_eq!(
            missing_sizes_warning("icon/a.ico", &[16, 32, 256]),
            Some("icon/a.ico: no 20, 24, 48 px picture; Windows shrinks a larger one for that size, which blurs".to_string())
        );
    }

    #[test]
    fn a_file_that_is_no_ico_is_named_so() {
        let is_refused = |ico: &[u8]| program_resources(ico, &[]).is_err();
        let mut pointer: Vec<u8> = two_picture_ico();
        pointer[2] = 2;
        assert!(is_refused(&pointer), "a mouse pointer's file");
        let mut short: Vec<u8> = two_picture_ico();
        short.truncate(40);
        assert!(is_refused(&short), "a picture past the end");
        assert!(is_refused(&[0, 0, 1, 0, 0, 0]), "no picture");
        assert!(is_refused(&[]), "no bytes");
    }

    /// A version block read back as Windows walks it.
    struct Block {
        key: String,
        kind: u16,
        value: Vec<u8>,
        children: Vec<Block>,
    }

    /// Reads the block at the start of `data`, its children by their
    /// lengths, each from the next multiple of 4.
    fn read_block(data: &[u8]) -> Block {
        let word = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
        let length: usize = word(0) as usize;
        let kind: u16 = word(4);
        let mut at: usize = 6;
        let mut key: Vec<u16> = Vec::new();
        while word(at) != 0 {
            key.push(word(at));
            at += 2;
        }
        at = (at + 2).next_multiple_of(4);
        let value_bytes: usize = if kind == 1 { word(2) as usize * 2 } else { word(2) as usize };
        let value: Vec<u8> = data[at..at + value_bytes].to_vec();
        at += value_bytes;
        let mut children: Vec<Block> = Vec::new();
        while at.next_multiple_of(4) < length {
            at = at.next_multiple_of(4);
            let child_length: usize = word(at) as usize;
            children.push(read_block(&data[at..at + child_length]));
            at += child_length;
        }
        assert_eq!(at, length, "a block ends where its length says");
        Block { key: String::from_utf16(&key).unwrap(), kind, value, children }
    }

    #[test]
    fn the_version_resource_names_the_program_as_windows_reads_it() {
        let info: Vec<u8> = version_info("Storvald", "storvald", &Version { text: "0.6.0".to_string(), numbers: [0, 6, 0] });
        let root: Block = read_block(&info);
        assert_eq!((root.key.as_str(), root.kind), ("VS_VERSION_INFO", 0));
        assert_eq!(root.value[0..4], 0xFEEF_04BDu32.to_le_bytes());
        // Major 0 in the high half, minor 6 in the low.
        assert_eq!(root.value[8..12], 6u32.to_le_bytes(), "the file's version, 0.6");
        let strings: &Block = &root.children[0];
        let table: &Block = &strings.children[0];
        assert_eq!((strings.key.as_str(), table.key.as_str()), ("StringFileInfo", "040904B0"));
        let text = |key: &str| -> String {
            let block: &Block = table.children.iter().find(|b| b.key == key).unwrap_or_else(|| panic!("no {key}"));
            let units: Vec<u16> = block.value.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
            assert_eq!(units.last(), Some(&0), "{key} ends in 0");
            String::from_utf16(&units[..units.len() - 1]).unwrap()
        };
        assert_eq!(text("FileDescription"), "Storvald", "the name Task Manager shows");
        assert_eq!(text("ProductName"), "Storvald");
        assert_eq!(text("ProductVersion"), "0.6.0");
        assert_eq!(text("InternalName"), "storvald");
        let languages: &Block = &root.children[1];
        assert_eq!((languages.key.as_str(), languages.children[0].key.as_str()), ("VarFileInfo", "Translation"));
        assert_eq!(languages.children[0].value, [0x09, 0x04, 0xB0, 0x04], "US English, UTF-16");
    }
}
