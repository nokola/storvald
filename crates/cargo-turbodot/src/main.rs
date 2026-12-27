//! `cargo turbodot`: builds a TurboDot app for Android, installs it on a
//! device, draws an app's icons, and makes the release a program on a PC
//! updates itself from.
//!
//! Reads the app's facts in its `Cargo.toml`
//! (`[package.metadata.turbodot.android]`), writes the Android project
//! under cargo's target folder (`target/turbodot/<package>/`), builds the
//! app's Rust with cargo-ndk, then runs Gradle.
//!
//! Needed so an app keeps no Android project of its own: the project is
//! made again at every build from the facts and from the TurboDot crate
//! the app builds, so its Java and its Rust always come from one TurboDot.
//!
//! ```text
//! cargo turbodot android apk --variant dev [--variant before] [options] [-- <cargo build args>]
//! cargo turbodot android bundle --variant store [options] [-- <cargo build args>]
//! cargo turbodot android project [options]
//! cargo turbodot android install --variant dev [--apk <file>] [--serial <id>] [--no-start]
//! cargo turbodot icons [-p <package>] [--manifest-path <path>]
//! cargo turbodot assets why <file>
//! cargo turbodot assets motion <file>
//! cargo turbodot release-key <file>
//! cargo turbodot release --key <file> --build <n> --out <folder> <program>...
//! ```
//!
//! `icons` draws the app's icon (`[package.metadata.turbodot.icon]`, see
//! `icons.rs`) into the files an app checks in: the Windows program's
//! `.ico` and, with a `web` folder, a homepage's pictures.
//!
//! `assets why` prints each import setting of a file of a program's
//! `assets/` folder, with the `assets.toml` line it comes from.
//! `assets motion` prints what moves in an SVG, as the import reads it.
//!
//! `release` makes the folder to upload (`release.rs`), signed with the key
//! that `release-key` made.

mod facts;
mod icons;
mod project;
mod release;
mod steps;

use std::path::PathBuf;
use std::process::ExitCode;

use facts::{App, AppIcon};
use release::ReleaseOptions;

const USAGE: &str = "\
cargo turbodot: builds a TurboDot app for Android, installs it, draws its
icons, and makes the release a program on a PC updates itself from

Usage:
  cargo turbodot android apk --variant <name>... [options] [-- <cargo build args>]
  cargo turbodot android bundle --variant <name>... [options] [-- <cargo build args>]
  cargo turbodot android project [options]
  cargo turbodot android install --variant <name> [install options]
  cargo turbodot icons [-p <name>] [--manifest-path <path>]
  cargo turbodot assets why <file>
  cargo turbodot assets motion <file>
  cargo turbodot release-key <file>
  cargo turbodot release --key <file> --build <n> --out <folder> <program>...

  apk       builds an APK per variant: target/turbodot/<package>/out/<variant>.apk
  bundle    builds an app bundle per variant (for the store): out/<variant>.aab
  project   writes the Android project only: target/turbodot/<package>/
  install   installs one variant's APK on the connected device and starts
            it; builds nothing (`apk` first)
  icons     draws the app's icon ([package.metadata.turbodot.icon]) into
            the Windows .ico beside its picture, and into a homepage's
            pictures when the icon names a `web` folder; Android's
            pictures are drawn at every Android build
  assets why
            prints each import setting of a file of a program's assets/
            folder, with the assets.toml line it comes from
  assets motion
            prints what moves in an SVG, as the import reads it: how long
            it plays, and each element that moves with its animations
  release-key
            makes the key a program's releases are signed with, and prints
            its public half for the program
  release   makes the folder a program updates itself from
            (StartOptions::updates_from), to upload to any web server: a zip
            of each program, its number, its changelog and the signed list.
            <program> is target/release/<name>, or <system>=<file> for
            another system (windows-x64, linux-x64, macos-arm64). The key may
            be in TURBODOT_RELEASE_KEY in place of --key

Options:
  --variant <name>         a variant of the app's facts (repeat for more)
  -p, --package <name>     the app's package (default: the one with
                           [package.metadata.turbodot.android], for
                           `icons` the one with
                           [package.metadata.turbodot.icon])
  --manifest-path <path>   the Cargo.toml of the app's workspace
  -t, --target <abi>       arm64-v8a (default), armeabi-v7a, x86_64, x86;
                           repeat for more
  --version-code <n>       the version code (default: major*10000 +
                           minor*100 + patch of the package's version)
  --version-name <text>    the version name (default: the package's version)
  --test-ads               Google's test ad units in place of the app's
  -h, --help               this text

Install options (with -p and --manifest-path):
  --apk <file>             the APK to install (default: the variant's
                           out/<variant>.apk); refused when it is not the
                           variant's app
  --serial <id>            the device, when more than one is connected
  --no-start               install only

Everything after `--` goes to `cargo build` (for example
`-- --profile release-dev --no-default-features`).

Needs ANDROID_HOME, ANDROID_NDK_HOME, a JDK for Gradle, and cargo-ndk
(`cargo install cargo-ndk`). `install` needs ANDROID_HOME alone: its
platform-tools (adb) and a build-tools folder (aapt2).
";

/// What the tool is asked to make.
#[derive(Debug, PartialEq)]
enum Command {
    Apk,
    Bundle,
    Project,
    Install,
}

/// The command line, read.
#[derive(Debug, PartialEq)]
struct Options {
    command: Command,
    variants: Vec<String>,
    package: Option<String>,
    manifest_path: Option<PathBuf>,
    abis: Vec<String>,
    version_code: Option<u32>,
    version_name: Option<String>,
    is_test_ads: bool,
    cargo_args: Vec<String>,
    /// `install`: the APK to install, when it is not the variant's
    /// `out/<variant>.apk`.
    apk: Option<PathBuf>,
    /// `install`: the device's serial number, as `adb devices` lists it.
    serial: Option<String>,
    /// `install`: whether the app is started after it is installed.
    is_started: bool,
}

/// What a command line asks for: the work, or the help text.
#[derive(Debug, PartialEq)]
enum Parsed {
    Run(Options),
    /// `icons`: the app's package when named, and the workspace's
    /// Cargo.toml when not the one in this folder.
    Icons { package: Option<String>, manifest_path: Option<PathBuf> },
    /// `assets why`: the file whose import settings it prints.
    AssetsWhy(PathBuf),
    /// `assets motion`: the SVG whose motion it prints.
    AssetsMotion(PathBuf),
    /// `release-key`: the file the key goes into.
    ReleaseKey(PathBuf),
    Release(ReleaseOptions),
    Help,
}

/// Reads the command line after the program's name.
///
/// Needed because cargo runs `cargo-turbodot turbodot android ...` for
/// `cargo turbodot android ...`, and a direct run has no `turbodot`: a
/// leading `turbodot` is skipped.
///
/// Returns the work asked for, or a message naming what is wrong.
fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut rest: &[String] = args;
    if rest.first().map(String::as_str) == Some("turbodot") {
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return Ok(Parsed::Help);
    }
    let (ours, cargo_args): (&[String], &[String]) = match rest.iter().position(|a| a == "--") {
        Some(at) => (&rest[..at], &rest[at + 1..]),
        None => (rest, &[]),
    };
    if ours.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(Parsed::Help);
    }
    let mut words = ours.iter();
    match words.next().map(String::as_str) {
        Some("android") => {}
        Some("icons") => return parse_icons(words, cargo_args),
        Some("release") => return ReleaseOptions::parse(words).map(Parsed::Release),
        Some("release-key") => {
            return match (words.next(), words.next()) {
                (Some(file), None) => Ok(Parsed::ReleaseKey(PathBuf::from(file))),
                _ => Err("`cargo turbodot release-key <file>`: the file the key goes into".to_string()),
            };
        }
        Some("assets") => {
            return match (words.next().map(String::as_str), words.next(), words.next()) {
                (Some("why"), Some(file), None) => Ok(Parsed::AssetsWhy(PathBuf::from(file))),
                (Some("motion"), Some(file), None) => Ok(Parsed::AssetsMotion(PathBuf::from(file))),
                _ => Err("`cargo turbodot assets why <file>`: one file of a program's assets/ folder; `cargo turbodot assets motion <file>`: one SVG".to_string()),
            };
        }
        Some(other) => return Err(format!("unknown command `{other}`: android, icons, assets, release or release-key")),
        None => return Err("no platform: `cargo turbodot android ...`".to_string()),
    }
    let command: Command = match words.next().map(String::as_str) {
        Some("apk") => Command::Apk,
        Some("bundle") => Command::Bundle,
        Some("project") => Command::Project,
        Some("install") => Command::Install,
        Some(other) => return Err(format!("unknown command `{other}`: apk, bundle, project or install")),
        None => return Err("no command: apk, bundle, project or install".to_string()),
    };
    let is_install: bool = command == Command::Install;
    let mut options = Options {
        command,
        variants: Vec::new(),
        package: None,
        manifest_path: None,
        abis: Vec::new(),
        version_code: None,
        version_name: None,
        is_test_ads: false,
        cargo_args: cargo_args.to_vec(),
        apk: None,
        serial: None,
        is_started: true,
    };
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().cloned().ok_or_else(|| format!("`{name}` needs a value"));
        match word.as_str() {
            "--variant" => options.variants.push(value("--variant")?),
            "-p" | "--package" => options.package = Some(value("--package")?),
            "--manifest-path" => options.manifest_path = Some(PathBuf::from(value("--manifest-path")?)),
            "-t" | "--target" => options.abis.push(value("--target")?),
            "--version-code" => {
                let text: String = value("--version-code")?;
                options.version_code = Some(text.parse::<u32>().map_err(|_| format!("`--version-code {text}`: not a whole number"))?);
            }
            "--version-name" => options.version_name = Some(value("--version-name")?),
            "--test-ads" => options.is_test_ads = true,
            "--apk" if is_install => options.apk = Some(PathBuf::from(value("--apk")?)),
            "--serial" if is_install => options.serial = Some(value("--serial")?),
            "--no-start" if is_install => options.is_started = false,
            "--apk" | "--serial" | "--no-start" => return Err(format!("`{word}` is an option of `install`")),
            other => return Err(format!("unknown option `{other}` (cargo's own go after `--`)")),
        }
    }
    if is_install {
        // An install builds nothing: a build's option here would be read
        // by nobody.
        if !options.abis.is_empty() || options.version_code.is_some() || options.version_name.is_some() || options.is_test_ads || !options.cargo_args.is_empty() {
            return Err("`install` builds nothing: it takes --variant, -p, --manifest-path, --apk, --serial and --no-start".to_string());
        }
        if options.variants.len() != 1 {
            return Err("`install` installs one variant: one `--variant <name>`".to_string());
        }
    }
    if options.abis.is_empty() {
        options.abis.push("arm64-v8a".to_string());
    }
    for abi in &options.abis {
        steps::triple_of(abi)?;
    }
    if options.command != Command::Project && options.variants.is_empty() {
        return Err("no variant: `--variant <name>`, one of the app's [package.metadata.turbodot.android.variants]".to_string());
    }
    if options.command == Command::Project && !options.variants.is_empty() {
        return Err("`project` writes every variant: no `--variant`".to_string());
    }
    Ok(Parsed::Run(options))
}

/// Reads `icons`' options: the words after `icons`.
///
/// Returns the work, or a message naming what is wrong.
fn parse_icons<'a>(mut words: impl Iterator<Item = &'a String>, cargo_args: &[String]) -> Result<Parsed, String> {
    if !cargo_args.is_empty() {
        return Err("`icons` builds nothing: no cargo arguments after `--`".to_string());
    }
    let mut package: Option<String> = None;
    let mut manifest_path: Option<PathBuf> = None;
    while let Some(word) = words.next() {
        let mut value = |name: &str| words.next().cloned().ok_or_else(|| format!("`{name}` needs a value"));
        match word.as_str() {
            "-p" | "--package" => package = Some(value("--package")?),
            "--manifest-path" => manifest_path = Some(PathBuf::from(value("--manifest-path")?)),
            other => return Err(format!("unknown option `{other}`: `icons` takes -p and --manifest-path")),
        }
    }
    Ok(Parsed::Icons { package, manifest_path })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: Options = match parse_args(&args) {
        Ok(Parsed::Run(options)) => options,
        Ok(Parsed::Icons { package, manifest_path }) => return finish(draw_icons(package.as_deref(), manifest_path.as_deref())),
        Ok(Parsed::AssetsWhy(file)) => return finish(assets_why(&file)),
        Ok(Parsed::AssetsMotion(file)) => return finish(assets_motion(&file)),
        Ok(Parsed::ReleaseKey(file)) => return finish(make_release_key(&file)),
        Ok(Parsed::Release(options)) => return finish(make_release(&options)),
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("cargo-turbodot: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    finish(run(&options))
}

/// Makes the key of a program's releases and prints what to do with it.
fn make_release_key(file: &std::path::Path) -> Result<(), String> {
    let public_key: String = release::make_key(file)?;
    println!("const PUBLIC_KEY: [u8; 32] = {public_key};\n");
    println!("Put this line in your program, for StartOptions::updates_from.");
    println!("Keep {} out of the repository, with a copy somewhere safe: only a release", file.display());
    println!("signed with it reaches the programs that carry this line.");
    Ok(())
}

/// Makes a release's folder, and prints each file: `== TURBODOT RELEASE
/// <path>`.
fn make_release(options: &ReleaseOptions) -> Result<(), String> {
    let metadata: serde_json::Value = steps::workspace_metadata(options.manifest_path.as_deref())?;
    for path in release::make(options, &metadata)? {
        println!("== TURBODOT RELEASE {}", path.display());
    }
    Ok(())
}

/// Prints each import setting of `file` with where it was decided: a line
/// of an `assets.toml`, or TurboDot's default.
///
/// Returns that the file is in no program's `assets/` (no `assets.toml`
/// at its top), or the settings' errors.
fn assets_why(file: &std::path::Path) -> Result<(), String> {
    let file: PathBuf = std::path::absolute(file).map_err(|e| format!("{}: {e}", file.display()))?;
    match turbodot::import::settings::SettingsOfFiles::default().settings_of(&file) {
        None => Err(format!("{} is in no program's assets/ folder: an `assets.toml` at the top of a crate's `assets/` makes one", file.display())),
        Some(Err(errors)) => Err(errors.iter().map(|e| e.to_text("")).collect::<Vec<_>>().join("\n")),
        Some(Ok(settings)) => {
            let here: PathBuf = std::env::current_dir().unwrap_or_default();
            print!("{}", settings.why(&here));
            Ok(())
        }
    }
}

/// Prints what moves in the SVG `file`, as the import reads it
/// (`turbodot::import::svg_motion_story`).
///
/// Returns that the file can't be read, or the import's error with the
/// file and its line.
fn assets_motion(file: &std::path::Path) -> Result<(), String> {
    let svg: Vec<u8> = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let story: String = turbodot::import::svg_motion_story(&svg).map_err(|e| e.to_text(&file.display().to_string()))?;
    print!("{story}");
    Ok(())
}

/// The tool's exit code for a run's result, after printing its error.
fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("cargo-turbodot: error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Draws the app's icon into the files an app checks in, and prints each
/// one: `== TURBODOT ICON <path>`.
fn draw_icons(package: Option<&str>, manifest_path: Option<&std::path::Path>) -> Result<(), String> {
    let metadata: serde_json::Value = steps::workspace_metadata(manifest_path)?;
    let (name, icon) = AppIcon::from_metadata(&metadata, package)?;
    for path in icons::write(&icon).map_err(|why| format!("`{name}`'s icon: {why}"))? {
        println!("== TURBODOT ICON {}", path.display());
    }
    Ok(())
}

/// Makes what `options` asks for: the project, then, unless `project` was
/// asked, the Rust and the APKs or bundles. `install` makes nothing: it
/// reads the app's facts and installs the variant's APK.
fn run(options: &Options) -> Result<(), String> {
    let first_triple: &str = steps::triple_of(&options.abis[0])?;
    let metadata: serde_json::Value = steps::cargo_metadata(options.manifest_path.as_deref(), first_triple)?;
    let app: App = App::from_metadata(&metadata, options.package.as_deref(), |package| steps::turbodot_features(options.manifest_path.as_deref(), package, first_triple, &options.cargo_args))?;
    let tool_version: &str = env!("CARGO_PKG_VERSION");
    if app.turbodot_version != tool_version {
        return Err(format!(
            "cargo-turbodot {tool_version} makes projects for TurboDot {tool_version}, and `{}` builds TurboDot {}: install that one (`cargo install cargo-turbodot --version {}`)",
            app.package, app.turbodot_version, app.turbodot_version
        ));
    }
    for name in &options.variants {
        if !app.android.variants.iter().any(|variant| &variant.name == name) {
            let known: Vec<&str> = app.android.variants.iter().map(|variant| variant.name.as_str()).collect();
            return Err(format!("`{}` has no variant `{name}`; it has: {}", app.package, known.join(", ")));
        }
    }
    if options.command == Command::Install {
        let variant: &facts::Variant = app.android.variants.iter().find(|variant| variant.name == options.variants[0]).expect("checked above");
        let installed: PathBuf = steps::install(&app, variant, options.apk.as_deref(), options.serial.as_deref(), options.is_started)?;
        println!("== TURBODOT INSTALLED {} from {}", variant.id, installed.display());
        return Ok(());
    }
    let version_code: u32 = match options.version_code {
        Some(code) => code,
        None => app.version.code()?,
    };
    let version_name: String = options.version_name.clone().unwrap_or_else(|| app.version.to_string());
    let ndk_version: String = steps::ndk_version()?;
    let settings = project::Settings { version_code, version_name: &version_name, ndk_version: &ndk_version, is_test_ads: options.is_test_ads };
    let files: Vec<project::File> = project::files(&app, &settings)?;
    let dir: PathBuf = app.project_dir();
    project::write(&dir, &files).map_err(|e| format!("writing the Android project in {}: {e}", dir.display()))?;
    println!("== TURBODOT PROJECT {}", dir.display());
    if options.command == Command::Project {
        return Ok(());
    }
    steps::check_signing_env(&app, &options.variants)?;
    steps::cargo_ndk(&app, options.manifest_path.as_deref(), &options.abis, &options.cargo_args, &dir.join(project::JNI_LIBS))?;
    let is_bundle: bool = options.command == Command::Bundle;
    let outputs: Vec<PathBuf> = steps::gradle(&dir, &options.variants, is_bundle)?;
    for output in outputs {
        println!("== TURBODOT OUT {}", output.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn a_cargo_run_and_a_direct_run_read_the_same() {
        let through_cargo = parse_args(&args("turbodot android apk --variant dev")).unwrap();
        let direct = parse_args(&args("android apk --variant dev")).unwrap();
        assert_eq!(through_cargo, direct);
        let Parsed::Run(options) = direct else { panic!("not a run") };
        assert_eq!(options.command, Command::Apk);
        assert_eq!(options.variants, ["dev"]);
        assert_eq!(options.abis, ["arm64-v8a"], "arm64 when no target is named");
    }

    #[test]
    fn everything_after_the_dashes_goes_to_cargo() {
        let Parsed::Run(options) = parse_args(&args("android bundle --variant store -t arm64-v8a -t x86_64 --version-code 30006000 --version-name 60.0 -- --release --no-default-features")).unwrap() else {
            panic!("not a run")
        };
        assert_eq!(options.command, Command::Bundle);
        assert_eq!(options.abis, ["arm64-v8a", "x86_64"]);
        assert_eq!(options.version_code, Some(30006000));
        assert_eq!(options.version_name.as_deref(), Some("60.0"));
        assert_eq!(options.cargo_args, ["--release", "--no-default-features"]);
    }

    #[test]
    fn a_wrong_line_says_what_is_wrong() {
        assert!(parse_args(&args("android apk")).unwrap_err().contains("no variant"));
        assert!(parse_args(&args("android apk --variant dev -t mips")).unwrap_err().contains("mips"));
        assert!(parse_args(&args("android apk --variant dev --release")).unwrap_err().contains("after `--`"));
        assert!(parse_args(&args("ios apk")).unwrap_err().contains("ios"));
        assert!(parse_args(&args("android project --variant dev")).unwrap_err().contains("every variant"));
        assert!(parse_args(&args("android apk --variant")).unwrap_err().contains("needs a value"));
    }

    #[test]
    fn install_takes_one_variant_and_no_build_option() {
        let Parsed::Run(options) = parse_args(&args("android install --variant dev --apk build/app.apk --serial abc123 --no-start")).unwrap() else {
            panic!("not a run")
        };
        assert_eq!(options.command, Command::Install);
        assert_eq!(options.variants, ["dev"]);
        assert_eq!(options.apk.as_deref(), Some(std::path::Path::new("build/app.apk")));
        assert_eq!(options.serial.as_deref(), Some("abc123"));
        assert!(!options.is_started);
        let Parsed::Run(plain) = parse_args(&args("android install --variant dev")).unwrap() else { panic!("not a run") };
        assert!(plain.is_started && plain.apk.is_none() && plain.serial.is_none(), "the variant's own APK, started");
        assert!(parse_args(&args("android install")).unwrap_err().contains("one variant"));
        assert!(parse_args(&args("android install --variant dev --variant before")).unwrap_err().contains("one variant"));
        assert!(parse_args(&args("android install --variant dev -t arm64-v8a")).unwrap_err().contains("builds nothing"));
        assert!(parse_args(&args("android install --variant dev -- --release")).unwrap_err().contains("builds nothing"));
        assert!(parse_args(&args("android apk --variant dev --serial abc123")).unwrap_err().contains("option of `install`"));
    }

    #[test]
    fn icons_takes_the_package_and_nothing_to_build() {
        assert_eq!(parse_args(&args("turbodot icons")).unwrap(), Parsed::Icons { package: None, manifest_path: None });
        assert_eq!(
            parse_args(&args("icons -p storvald --manifest-path ws/Cargo.toml")).unwrap(),
            Parsed::Icons { package: Some("storvald".to_string()), manifest_path: Some(PathBuf::from("ws/Cargo.toml")) }
        );
        assert!(parse_args(&args("icons --variant dev")).unwrap_err().contains("`--variant`"));
        assert!(parse_args(&args("icons -- --release")).unwrap_err().contains("builds nothing"));
        assert!(parse_args(&args("icons -p")).unwrap_err().contains("needs a value"));
    }

    #[test]
    fn help_is_help() {
        assert_eq!(parse_args(&[]).unwrap(), Parsed::Help);
        assert_eq!(parse_args(&args("turbodot --help")).unwrap(), Parsed::Help);
        assert_eq!(parse_args(&args("android apk -h")).unwrap(), Parsed::Help);
        assert!(matches!(parse_args(&args("android apk --variant dev -- -h")).unwrap(), Parsed::Run(_)), "a cargo -h after the dashes is cargo's");
    }
}
