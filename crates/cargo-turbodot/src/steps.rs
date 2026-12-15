//! The steps that run other programs: `cargo metadata`, cargo-ndk,
//! Gradle, and for an install the Android SDK's aapt2 and adb.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::facts::{App, Signing, Variant};

/// A GNU build id in every native library, which the linker Android's
/// NDK ships writes none of by default.
///
/// Needed because the store matches a crash's stack to the bundle's
/// symbols by that id.
const BUILD_ID_FLAG: &str = "-C link-arg=-Wl,--build-id=sha1";

/// The Rust target of an Android ABI.
///
/// Returns the target, or a message naming the ABIs there are.
pub fn triple_of(abi: &str) -> Result<&'static str, String> {
    match abi {
        "arm64-v8a" => Ok("aarch64-linux-android"),
        "armeabi-v7a" => Ok("armv7-linux-androideabi"),
        "x86_64" => Ok("x86_64-linux-android"),
        "x86" => Ok("i686-linux-android"),
        other => Err(format!("unknown Android ABI `{other}`: arm64-v8a, armeabi-v7a, x86_64 or x86")),
    }
}

/// The cargo that runs this tool (`CARGO`, which cargo sets for its
/// commands), else the one on the PATH.
fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")))
}

/// What `cargo metadata --no-deps` prints for the workspace: its own
/// packages and their facts, no dependency resolved.
///
/// Needed for `cargo turbodot icons`, which reads the icon's facts alone:
/// with nothing to resolve, it needs no network and answers at once.
pub fn workspace_metadata(manifest_path: Option<&Path>) -> Result<serde_json::Value, String> {
    let mut command: Command = cargo();
    command.args(["metadata", "--format-version", "1", "--no-deps"]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    let output = command.output().map_err(|e| format!("running cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("reading cargo metadata's answer: {e}"))
}

/// What `cargo metadata` prints for the workspace, its dependencies
/// resolved for `triple`.
pub fn cargo_metadata(manifest_path: Option<&Path>, triple: &str) -> Result<serde_json::Value, String> {
    let mut command: Command = cargo();
    command.args(["metadata", "--format-version", "1", "--filter-platform", triple]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    let output = command.output().map_err(|e| format!("running cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("reading cargo metadata's answer: {e}"))
}

/// TurboDot's features in the app's own build for `triple`: the ones
/// `cargo build -p <package>` turns on, with the feature flags among
/// `cargo_args`.
///
/// Needed because `cargo metadata` gives each crate the features of the
/// whole workspace; the parts an app's project carries must be the ones
/// its Rust has.
///
/// Returns the features' names, or what cargo said when it could not
/// tell.
pub fn turbodot_features(manifest_path: Option<&Path>, package: &str, triple: &str, cargo_args: &[String]) -> Result<Vec<String>, String> {
    let mut command: Command = cargo();
    // TurboDot as the tree's root (`-i`), alone (`--depth 0`), printed as
    // its features (`{f}`), for the app's own build: no build or dev
    // dependencies (`-e normal`).
    command.args(["tree", "-p", package, "--target", triple, "-e", "normal", "-i", "turbodot", "--depth", "0", "--prefix", "none", "-f", "{f}"]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    command.args(feature_args(cargo_args));
    let output = command.output().map_err(|e| format!("running cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo tree could not say which TurboDot features `{package}` builds:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    let mut features: Vec<String> = Vec::new();
    for feature in String::from_utf8_lossy(&output.stdout).lines().flat_map(|line| line.split(',')) {
        let feature: &str = feature.trim();
        if !feature.is_empty() && !features.iter().any(|f| f == feature) {
            features.push(feature.to_string());
        }
    }
    Ok(features)
}

/// The flags among `cargo_args` that choose features (`--features`, `-F`,
/// `--no-default-features`, `--all-features`), with their values.
fn feature_args(cargo_args: &[String]) -> Vec<String> {
    let mut picked: Vec<String> = Vec::new();
    let mut args = cargo_args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--no-default-features" | "--all-features" => picked.push(arg.clone()),
            "--features" | "-F" => {
                picked.push(arg.clone());
                if let Some(value) = args.next() {
                    picked.push(value.clone());
                }
            }
            _ if arg.starts_with("--features=") || (arg.starts_with("-F") && arg.len() > 2) => picked.push(arg.clone()),
            _ => {}
        }
    }
    picked
}

/// The version of the NDK in `ANDROID_NDK_HOME` (its `source.properties`).
pub fn ndk_version() -> Result<String, String> {
    let home: PathBuf = std::env::var_os("ANDROID_NDK_HOME").map(PathBuf::from).ok_or("ANDROID_NDK_HOME is not set: the NDK folder cargo-ndk builds with, e.g. <sdk>/ndk/30.0.14904198")?;
    let properties: String = fs::read_to_string(home.join("source.properties")).map_err(|e| format!("ANDROID_NDK_HOME ({}) holds no NDK: {e}", home.display()))?;
    properties
        .lines()
        .find_map(|line| line.split_once('=').filter(|(key, _)| key.trim() == "Pkg.Revision").map(|(_, value)| value.trim().to_string()))
        .ok_or_else(|| format!("{}: no Pkg.Revision", home.join("source.properties").display()))
}

/// Refuses a variant whose key is named by environment variables that are
/// not set.
///
/// Needed so a store build stops before the Rust build with the
/// variable's name, not at Gradle's signing step minutes later.
pub fn check_signing_env(app: &App, variants: &[String]) -> Result<(), String> {
    for variant in app.android.variants.iter().filter(|v| variants.contains(&v.name)) {
        if let Signing::Env { keystore_env, password_env, alias_env, key_password_env } = &variant.signing {
            for name in [keystore_env, password_env, alias_env, key_password_env] {
                if std::env::var_os(name).is_none() {
                    return Err(format!("variant `{}` is signed with a key named by environment variables, and {name} is not set", variant.name));
                }
            }
        }
    }
    Ok(())
}

/// `rustflags` with the build id flag added, once.
fn with_build_id(rustflags: Option<String>) -> String {
    match rustflags {
        Some(flags) if flags.contains("--build-id") => flags,
        Some(flags) if !flags.trim().is_empty() => format!("{flags} {BUILD_ID_FLAG}"),
        _ => BUILD_ID_FLAG.to_string(),
    }
}

/// Builds the app's native library for each ABI into `jni_dir`, emptied
/// first.
///
/// Needed empty so a library of an ABI not asked this time does not ship.
pub fn cargo_ndk(app: &App, manifest_path: Option<&Path>, abis: &[String], cargo_args: &[String], jni_dir: &Path) -> Result<(), String> {
    if jni_dir.exists() {
        fs::remove_dir_all(jni_dir).map_err(|e| format!("emptying {}: {e}", jni_dir.display()))?;
    }
    let mut command: Command = cargo();
    command.arg("ndk");
    for abi in abis {
        command.args(["-t", abi]);
    }
    command.arg("-o").arg(jni_dir).args(["build", "-p", &app.package]);
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    command.args(cargo_args);
    // cargo reads CARGO_ENCODED_RUSTFLAGS over RUSTFLAGS when both are set.
    match std::env::var("CARGO_ENCODED_RUSTFLAGS") {
        Ok(encoded) if !encoded.contains("--build-id") => {
            command.env("CARGO_ENCODED_RUSTFLAGS", format!("{encoded}\u{1f}-C\u{1f}link-arg=-Wl,--build-id=sha1"));
        }
        Ok(_) => {}
        Err(_) => {
            command.env("RUSTFLAGS", with_build_id(std::env::var("RUSTFLAGS").ok()));
        }
    }
    println!("== cargo ndk -t {} build -p {} {}", abis.join(" -t "), app.package, cargo_args.join(" "));
    let status = command.status().map_err(|e| format!("running cargo ndk (`cargo install cargo-ndk`): {e}"))?;
    if !status.success() {
        return Err(format!("cargo ndk failed ({status})"));
    }
    Ok(())
}

/// Gradle's task for a variant: `assembleDevRelease` or `bundleDevRelease`.
fn task_of(variant: &str, is_bundle: bool) -> String {
    let mut name: String = variant.to_string();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    format!("{}{name}Release", if is_bundle { "bundle" } else { "assemble" })
}

/// Runs Gradle in the project for each variant's APK, or app bundle when
/// `is_bundle`, and copies each to `out/<variant>.apk` (or `.aab`).
///
/// Returns the copies' paths.
pub fn gradle(dir: &Path, variants: &[String], is_bundle: bool) -> Result<Vec<PathBuf>, String> {
    if std::env::var_os("ANDROID_HOME").is_none() && std::env::var_os("ANDROID_SDK_ROOT").is_none() {
        return Err("ANDROID_HOME is not set: the Android SDK's folder, which Gradle builds with".to_string());
    }
    let extension: &str = if is_bundle { "aab" } else { "apk" };
    let out_dir: PathBuf = dir.join("out");
    fs::create_dir_all(&out_dir).map_err(|e| format!("making {}: {e}", out_dir.display()))?;
    for variant in variants {
        // A failed build must not leave the last build's file looking new.
        let _ = fs::remove_file(out_dir.join(format!("{variant}.{extension}")));
    }
    let tasks: Vec<String> = variants.iter().map(|variant| task_of(variant, is_bundle)).collect();
    let wrapper: PathBuf = if cfg!(windows) { dir.join("gradlew.bat") } else { dir.join("gradlew") };
    println!("== gradle {}", tasks.join(" "));
    let status = Command::new(&wrapper).arg("--no-daemon").args(&tasks).current_dir(dir).status().map_err(|e| format!("running {}: {e}", wrapper.display()))?;
    if !status.success() {
        return Err(format!("gradle failed ({status})"));
    }
    let mut outputs: Vec<PathBuf> = Vec::new();
    for variant in variants {
        let built_dir: PathBuf = if is_bundle { dir.join(format!("app/build/outputs/bundle/{variant}Release")) } else { dir.join(format!("app/build/outputs/apk/{variant}/release")) };
        let built: PathBuf = fs::read_dir(&built_dir)
            .map_err(|e| format!("{}: {e}", built_dir.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|e| e == extension))
            .ok_or_else(|| format!("Gradle made no .{extension} in {}", built_dir.display()))?;
        let copy: PathBuf = out_dir.join(format!("{variant}.{extension}"));
        fs::copy(&built, &copy).map_err(|e| format!("copying {} to {}: {e}", built.display(), copy.display()))?;
        outputs.push(copy);
    }
    Ok(outputs)
}

/// The Android SDK's folder: `ANDROID_HOME`, else `ANDROID_SDK_ROOT`.
fn sdk_dir() -> Result<PathBuf, String> {
    std::env::var_os("ANDROID_HOME").or_else(|| std::env::var_os("ANDROID_SDK_ROOT")).map(PathBuf::from).ok_or_else(|| "ANDROID_HOME is not set: the Android SDK's folder, which holds adb and aapt2".to_string())
}

/// A program's file name on this OS: `adb.exe` on Windows.
fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

/// The newest of the SDK's build-tools versions, by their numbers:
/// "36.0.0" is newer than "9.0.0", which a sort by letters puts last.
///
/// Returns `None` when no name is a version.
fn newest_version<'a>(names: &[&'a str]) -> Option<&'a str> {
    let numbers = |name: &str| -> Option<Vec<u32>> { name.split('.').map(|part| part.parse::<u32>().ok()).collect() };
    names.iter().copied().filter_map(|name| numbers(name).map(|key| (key, name))).max_by(|a, b| a.0.cmp(&b.0)).map(|(_, name)| name)
}

/// aapt2 of the SDK's newest build-tools.
fn aapt2(sdk: &Path) -> Result<PathBuf, String> {
    let tools: PathBuf = sdk.join("build-tools");
    let names: Vec<String> = fs::read_dir(&tools).map_err(|e| format!("{}: {e}", tools.display()))?.filter_map(Result::ok).filter_map(|entry| entry.file_name().into_string().ok()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let newest: &str = newest_version(&names).ok_or_else(|| format!("{} holds no build-tools version: install one with the SDK manager", tools.display()))?;
    Ok(tools.join(newest).join(exe("aapt2")))
}

/// The application id inside an APK, as aapt2 reads it.
fn apk_id(aapt2: &Path, apk: &Path) -> Result<String, String> {
    let output = Command::new(aapt2).args(["dump", "packagename"]).arg(apk).output().map_err(|e| format!("running {}: {e}", aapt2.display()))?;
    if !output.status.success() {
        return Err(format!("aapt2 could not read {}:\n{}", apk.display(), String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// What `am start -n` takes to start the app: the variant's id, then
/// the launcher activity's class by its full name. The class keeps its
/// name in every variant; the id is the variant's own.
fn component_of(variant: &Variant, activity: &str) -> String {
    format!("{}/{activity}", variant.id)
}

/// Installs `variant`'s APK on the connected device (the one named
/// `serial`, when several are), and starts the app when `is_started`. The
/// APK is `apk`, else the one `apk` built: `out/<variant>.apk`.
///
/// Needed so an app keeps no install script of its own that knows the
/// project's folders, the variant's id and the activity's name: they are
/// the app's facts, which this tool reads.
///
/// Refuses an APK that is not the variant's app: an install over another
/// app of the phone (a store build's id) is never what `--variant dev`
/// asked for.
///
/// Returns the APK it installed, or a message naming what stopped it.
pub fn install(app: &App, variant: &Variant, apk: Option<&Path>, serial: Option<&str>, is_started: bool) -> Result<PathBuf, String> {
    let apk: PathBuf = match apk {
        Some(path) => path.to_path_buf(),
        None => app.project_dir().join("out").join(format!("{}.apk", variant.name)),
    };
    if !apk.is_file() {
        return Err(format!("no APK at {}: build it first (`cargo turbodot android apk --variant {}`)", apk.display(), variant.name));
    }
    let sdk: PathBuf = sdk_dir()?;
    let found: String = apk_id(&aapt2(&sdk)?, &apk)?;
    if found != variant.id {
        return Err(format!("{} is the app `{found}`, and variant `{}` is `{}`: not installed", apk.display(), variant.name, variant.id));
    }
    let adb: PathBuf = sdk.join("platform-tools").join(exe("adb"));
    let adb_for_device = || -> Command {
        let mut command: Command = Command::new(&adb);
        if let Some(serial) = serial {
            command.args(["-s", serial]);
        }
        command
    };
    println!("== adb install {} ({found})", apk.display());
    let status = adb_for_device().args(["install", "-r"]).arg(&apk).status().map_err(|e| format!("running {}: {e}", adb.display()))?;
    if !status.success() {
        return Err(format!("adb install failed ({status})"));
    }
    if is_started {
        let status = adb_for_device().args(["shell", "am", "start", "-n", &component_of(variant, &app.android.activity)]).status().map_err(|e| format!("running {}: {e}", adb.display()))?;
        if !status.success() {
            return Err(format!("the app is installed, and adb could not start it ({status})"));
        }
    }
    Ok(apk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_build_tools_are_picked_by_number() {
        assert_eq!(newest_version(&["9.0.0", "36.0.0", "34.0.0"]), Some("36.0.0"));
        assert_eq!(newest_version(&["35.0.0", "35.0.1", "notes.txt"]), Some("35.0.1"));
        assert_eq!(newest_version(&["notes.txt"]), None);
    }

    #[test]
    fn a_variant_starts_by_its_own_id_and_the_apps_activity() {
        let before = Variant { name: "before".to_string(), id: "com.example.notes.before".to_string(), app_name: "Notes before".to_string(), signing: Signing::Debug, ads: None };
        assert_eq!(component_of(&before, "com.example.notes.MainActivity"), "com.example.notes.before/com.example.notes.MainActivity");
    }

    #[test]
    fn the_build_id_goes_in_once() {
        assert_eq!(with_build_id(None), BUILD_ID_FLAG);
        assert_eq!(with_build_id(Some("-C debuginfo=1".into())), format!("-C debuginfo=1 {BUILD_ID_FLAG}"));
        assert_eq!(with_build_id(Some(BUILD_ID_FLAG.into())), BUILD_ID_FLAG, "a script that sets it already keeps one");
    }

    #[test]
    fn a_variant_names_its_gradle_task() {
        assert_eq!(task_of("dev", false), "assembleDevRelease");
        assert_eq!(task_of("store", true), "bundleStoreRelease");
    }

    #[test]
    fn the_feature_flags_go_to_cargo_tree() {
        let args: Vec<String> = ["--profile", "release-dev", "--no-default-features", "--features", "turbodot/ads", "-F", "x", "--features=y", "-Fz", "--locked"].iter().map(|a| a.to_string()).collect();
        assert_eq!(feature_args(&args), ["--no-default-features", "--features", "turbodot/ads", "-F", "x", "--features=y", "-Fz"]);
    }

    #[test]
    fn every_abi_has_its_target() {
        assert_eq!(triple_of("arm64-v8a"), Ok("aarch64-linux-android"));
        assert_eq!(triple_of("armeabi-v7a"), Ok("armv7-linux-androideabi"));
        assert!(triple_of("arm64").is_err());
    }
}
