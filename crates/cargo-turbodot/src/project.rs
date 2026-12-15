//! The Android project the tool writes from the app's facts: Gradle's
//! files, the manifest, the launcher activity and the resources.
//!
//! Every value TurboDot fixes for every app is a line here, with its
//! reason; what differs between apps comes from the facts (`facts.rs`).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::facts::{AdIds, AndroidIcon, App, Signing, Variant};
use crate::icons::{AndroidPictures, Icons};

/// Where cargo-ndk puts the app's native libraries, in the project.
pub const JNI_LIBS: &str = "app/src/main/jniLibs";

/// The Android API the app compiles against and targets: TurboDot's
/// library compiles against the same one (`tests/turbodot_library.rs`
/// compares them).
const COMPILE_SDK: u32 = 36;
const TARGET_SDK: u32 = 36;

/// The oldest Android the app runs on: GameActivity's native glue aborts
/// at start below API 24 (it looks up `Configuration.getLocales`).
/// TurboDot's library says the same (`tests/turbodot_library.rs`).
const MIN_SDK: u32 = 24;

/// The Android Gradle plugin; the Gradle it needs is in
/// `gradle/gradle-wrapper.properties`.
const ANDROID_GRADLE_PLUGIN: &str = "9.4.0";

/// Google's test ad units, which serve test ads to any app
/// (developers.google.com/admob/android/test-ads): `--test-ads` puts them
/// in place of the app's own, for a phone that must show an ad without
/// asking for real ones.
const TEST_BANNER_UNIT: &str = "ca-app-pub-3940256099942544/9214589741";
const TEST_FULL_SCREEN_UNIT: &str = "ca-app-pub-3940256099942544/1033173712";

const GRADLEW: &[u8] = include_bytes!("../gradle/gradlew");
const GRADLEW_BAT: &[u8] = include_bytes!("../gradle/gradlew.bat");
const GRADLE_WRAPPER_JAR: &[u8] = include_bytes!("../gradle/gradle-wrapper.jar");
const GRADLE_WRAPPER_PROPERTIES: &[u8] = include_bytes!("../gradle/gradle-wrapper.properties");

/// What a build adds to the facts.
pub struct Settings<'a> {
    pub version_code: u32,
    pub version_name: &'a str,
    /// The NDK cargo-ndk builds with, so Gradle strips the libraries with
    /// the same one.
    pub ndk_version: &'a str,
    pub is_test_ads: bool,
}

/// One file of the project.
#[derive(Debug)]
pub struct File {
    /// The path from the project's folder, with `/`.
    pub path: String,
    pub bytes: Vec<u8>,
    pub is_executable: bool,
}

fn text(path: impl Into<String>, text: String) -> File {
    File { path: path.into(), bytes: text.into_bytes(), is_executable: false }
}

/// The Android libraries of TurboDot the app builds, as Gradle names them,
/// with their folders in the TurboDot crate.
fn libraries(app: &App) -> Vec<(&'static str, &'static str)> {
    let mut libraries: Vec<(&str, &str)> = vec![("turbodot", "android")];
    if app.has_ads {
        libraries.push(("turbodot-ads", "android-ads"));
    }
    if app.has_billing {
        libraries.push(("turbodot-billing", "android-billing"));
    }
    libraries
}

/// Every file of the app's project.
///
/// Returns the files, or a message when an icon's picture cannot be read
/// or drawn.
pub fn files(app: &App, settings: &Settings) -> Result<Vec<File>, String> {
    let mut files: Vec<File> = vec![
        text("settings.gradle", settings_gradle(app)),
        text("build.gradle", root_build_gradle(app)),
        text("gradle.properties", gradle_properties(app)),
        text("app/build.gradle", app_build_gradle(app, settings)),
        text("app/proguard-rules.pro", format!("{}-keep class {} {{ *; }}\n", header("#", app), app.android.activity)),
        text("app/src/main/AndroidManifest.xml", manifest(app)),
        text(format!("app/src/main/java/{}.java", app.android.activity.replace('.', "/")), activity(app)),
        text("app/src/main/res/values/turbodot_theme.xml", theme(app)),
        text("app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml", adaptive_icon(app)),
    ];
    let pictures: Vec<(&str, Vec<u8>)> = match &app.android.icon {
        AndroidIcon::Pictures(icon) => {
            let mut paths: Vec<(&str, &PathBuf)> = vec![("ic_launcher", &icon.legacy), ("ic_launcher_background", &icon.background), ("ic_launcher_foreground", &icon.foreground)];
            if let Some(monochrome) = &icon.monochrome {
                paths.push(("ic_launcher_monochrome", monochrome));
            }
            let mut read: Vec<(&str, Vec<u8>)> = Vec::with_capacity(paths.len());
            for (name, path) in paths {
                read.push((name, fs::read(path).map_err(|e| format!("{}: the icon's picture {}: {e}", app.manifest_path.display(), path.display()))?));
            }
            read
        }
        AndroidIcon::Drawn(icon) => {
            let drawn: AndroidPictures = Icons::read(icon)?.android()?;
            vec![("ic_launcher", drawn.legacy), ("ic_launcher_background", drawn.background), ("ic_launcher_foreground", drawn.foreground), ("ic_launcher_monochrome", drawn.monochrome)]
        }
    };
    for (name, bytes) in pictures {
        files.push(File { path: format!("app/src/main/res/mipmap-xxxhdpi/{name}.png"), bytes, is_executable: false });
    }
    if !app.android.backup_files.is_empty() {
        files.push(text("app/src/main/res/xml/turbodot_backup_rules.xml", backup_rules(app)));
        files.push(text("app/src/main/res/xml/turbodot_data_extraction_rules.xml", data_extraction_rules(app)));
    }
    for variant in &app.android.variants {
        files.push(text(format!("app/src/{}/res/values/turbodot_app_name.xml", variant.name), app_name(app, variant)));
    }
    files.push(File { path: "gradlew".to_string(), bytes: line_ends(GRADLEW, "\n"), is_executable: true });
    // cmd.exe can misread a label in a batch file with LF line ends.
    files.push(File { path: "gradlew.bat".to_string(), bytes: line_ends(GRADLEW_BAT, "\r\n"), is_executable: false });
    files.push(File { path: "gradle/wrapper/gradle-wrapper.jar".to_string(), bytes: GRADLE_WRAPPER_JAR.to_vec(), is_executable: false });
    files.push(File { path: "gradle/wrapper/gradle-wrapper.properties".to_string(), bytes: line_ends(GRADLE_WRAPPER_PROPERTIES, "\n"), is_executable: false });
    Ok(files)
}

/// Writes `files` into `dir`, each only when its bytes changed, and
/// removes what an earlier build wrote under `app/src/` that this one
/// does not.
///
/// Needed because an unchanged file keeps its time, so Gradle skips
/// the work that depends on it; and because a renamed activity's old class
/// would still compile, as would a dropped variant's name.
pub fn write(dir: &Path, files: &[File]) -> io::Result<()> {
    for file in files {
        let path: PathBuf = dir.join(&file.path);
        if fs::read(&path).ok().as_deref() != Some(file.bytes.as_slice()) {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, &file.bytes)?;
        }
        if file.is_executable {
            make_executable(&path)?;
        }
    }
    let kept: HashSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    remove_others(dir, &dir.join("app/src"), &kept)
}

/// Lets a file run as a program (`gradlew`).
///
/// Needed on Linux and macOS, where the tool runs `./gradlew` and a file
/// without the run bit refuses to start. Windows has no run bit.
#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Removes the files under `folder` that are not in `kept`, but for the
/// native libraries cargo-ndk writes.
fn remove_others(dir: &Path, folder: &Path, kept: &HashSet<&str>) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let path: PathBuf = entry?.path();
        let relative: String = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if relative == JNI_LIBS {
            continue;
        }
        if path.is_dir() {
            remove_others(dir, &path, kept)?;
        } else if !kept.contains(relative.as_str()) {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// `bytes` with every line ending made `end`.
fn line_ends(bytes: &[u8], end: &str) -> Vec<u8> {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n").replace('\n', end).into_bytes()
}

/// The first lines of a written file, as comments starting with `mark`.
///
/// Needed so whoever opens the file knows a change belongs in the facts:
/// the next build writes it again.
fn header(mark: &str, app: &App) -> String {
    format!(
        "{mark} Made by cargo-turbodot {} from the facts in\n{mark} {} ([package.metadata.turbodot.android]).\n{mark} Every build writes it again: a change goes in the facts.\n\n",
        env!("CARGO_PKG_VERSION"),
        slashes(&app.manifest_path)
    )
}

fn xml_header(app: &App) -> String {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!--\n{}\n-->\n", header("    ", app).trim_end())
}

/// A path with `/` between its parts, which Gradle reads on every OS.
fn slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// `text` as a Groovy string: in single quotes, so `$` stays as is.
fn groovy(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', "\\n"))
}

/// `text` inside an XML attribute's or element's quotes.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// `text` as an Android string resource's value: Android reads `\`, `'`
/// and `"` as marks, and `@` or `?` first as a reference.
fn android_string(text: &str) -> String {
    let marked: String = text.replace('\\', "\\\\").replace('\'', "\\'").replace('"', "\\\"");
    let marked: String = if marked.starts_with('@') || marked.starts_with('?') { format!("\\{marked}") } else { marked };
    xml(&marked).replace("&apos;", "'").replace("&quot;", "\"")
}

fn settings_gradle(app: &App) -> String {
    let mut s: String = header("//", app);
    s += "pluginManagement {\n    repositories { google(); mavenCentral(); gradlePluginPortal() }\n}\n";
    s += "dependencyResolutionManagement {\n    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)\n    repositories { google(); mavenCentral() }\n}\n";
    s += &format!("rootProject.name = {}\n\n", groovy(&app.package));
    s += "include ':app'\n";
    s += "// TurboDot's libraries come from the TurboDot crate cargo builds, so its\n// Java and its Rust are one commit's.\n";
    for (name, folder) in libraries(app) {
        s += &format!("include ':{name}'\nproject(':{name}').projectDir = new File({})\n", groovy(&slashes(&app.turbodot_dir.join(folder))));
    }
    s
}

fn root_build_gradle(app: &App) -> String {
    let mut s: String = header("//", app);
    s += &format!("plugins {{\n    id 'com.android.application' version '{ANDROID_GRADLE_PLUGIN}' apply false\n    id 'com.android.library' version '{ANDROID_GRADLE_PLUGIN}' apply false\n}}\n\n");
    s += "// TurboDot's libraries build into this project's build/, so a build\n// writes nothing into TurboDot's source (a clone, or cargo's own copy).\n";
    let names: Vec<String> = libraries(app).iter().map(|(name, _)| format!("':{name}'")).collect();
    s += &format!("[{}].each {{ name ->\n    project(name) {{\n        layout.buildDirectory = rootProject.layout.buildDirectory.dir(name.substring(1))\n    }}\n}}\n", names.join(", "));
    s
}

fn gradle_properties(app: &App) -> String {
    let mut s: String = header("#", app);
    s += "android.useAndroidX=true\n";
    s += "org.gradle.jvmargs=-Xmx2048m\n";
    s += "# Builds in a folder whose path the Android Gradle plugin would refuse\n# on Windows (characters outside ASCII).\n";
    s += "android.overridePathCheck=true\n";
    s
}

/// The manifest's placeholders of a variant's ad ids, which the ads
/// library's manifest reads.
fn ad_placeholders(ads: &AdIds, is_test_ads: bool) -> String {
    let (banner, full_screen): (&str, &str) = if is_test_ads { (TEST_BANNER_UNIT, TEST_FULL_SCREEN_UNIT) } else { (&ads.banner, &ads.full_screen) };
    format!(
        "            manifestPlaceholders = [turbodotAdsAppId: {}, turbodotAdsBannerUnit: {}, turbodotAdsFullScreenUnit: {}]\n",
        groovy(&ads.app_id),
        groovy(banner),
        groovy(full_screen)
    )
}

fn app_build_gradle(app: &App, settings: &Settings) -> String {
    let package: &str = app.android.activity.rsplit_once('.').map(|(package, _)| package).unwrap_or(&app.android.activity);
    let mut s: String = header("//", app);
    s += "plugins { id 'com.android.application' }\n\nandroid {\n";
    s += &format!("    namespace {}\n    compileSdk {COMPILE_SDK}\n    ndkVersion {}\n\n", groovy(package), groovy(settings.ndk_version));
    s += &format!("    defaultConfig {{\n        minSdk {MIN_SDK}\n        targetSdk {TARGET_SDK}\n        versionCode {}\n        versionName {}\n    }}\n", settings.version_code, groovy(settings.version_name));
    let keyed: Vec<&Variant> = app.android.variants.iter().filter(|v| matches!(v.signing, Signing::Env { .. })).collect();
    if !keyed.is_empty() {
        s += "    // A keystore named by environment variables: a missing variable\n    // leaves the key out, and Gradle refuses to sign.\n    signingConfigs {\n";
        for variant in keyed {
            let Signing::Env { keystore_env, password_env, alias_env, key_password_env } = &variant.signing else { continue };
            s += &format!(
                "        {} {{\n            def keystore = System.getenv({})\n            storeFile keystore ? file(keystore) : null\n            storePassword System.getenv({})\n            keyAlias System.getenv({})\n            keyPassword System.getenv({})\n        }}\n",
                variant.name,
                groovy(keystore_env),
                groovy(password_env),
                groovy(alias_env),
                groovy(key_password_env)
            );
        }
        s += "    }\n";
    }
    s += "    flavorDimensions = ['variant']\n    productFlavors {\n";
    for variant in &app.android.variants {
        let signing: &str = match variant.signing {
            Signing::Debug => "debug",
            Signing::Env { .. } => &variant.name,
        };
        s += &format!("        {} {{\n            dimension 'variant'\n            applicationId {}\n            signingConfig signingConfigs.{signing}\n", variant.name, groovy(&variant.id));
        if let Some(ads) = &variant.ads {
            s += &ad_placeholders(ads, settings.is_test_ads);
        }
        s += "        }\n";
    }
    s += "    }\n";
    s += "    buildTypes {\n        release {\n";
    s += "            // R8 drops the Java no class reaches: the code of the libraries\n            // shrinks to about a tenth.\n";
    s += "            minifyEnabled true\n            shrinkResources true\n            proguardFiles getDefaultProguardFile('proguard-android-optimize.txt'), 'proguard-rules.pro'\n";
    s += "            // The native libraries' symbols go inside an app bundle, so the\n            // store reads a crash's stack with nothing uploaded beside it.\n            // The phone never downloads them.\n";
    s += "            ndk { debugSymbolLevel 'FULL' }\n        }\n    }\n";
    s += "    compileOptions {\n        sourceCompatibility JavaVersion.VERSION_17\n        targetCompatibility JavaVersion.VERSION_17\n    }\n";
    s += "    // The native libraries stay uncompressed in the APK, and Android\n    // runs them from there with no copy on the phone.\n";
    s += "    packaging { jniLibs { useLegacyPackaging = false } }\n}\n\ndependencies {\n";
    for (name, _) in libraries(app) {
        s += &format!("    implementation project(':{name}')\n");
    }
    s += "}\n";
    s
}

/// Android's `configChanges`: every change the app takes without its
/// activity being made again.
///
/// Needed because Android otherwise ends the activity and makes a new
/// one, which restarts the program: on a fold or unfold, a split-screen
/// resize, a turn, a new font size or language. TurboDot reads the new
/// size and the new density as they come, and an app's fonts and sizes
/// are its own.
const CONFIG_CHANGES: &str = "orientation|screenSize|smallestScreenSize|screenLayout|layoutDirection|locale|keyboard|keyboardHidden|navigation|density|uiMode|fontScale|fontWeightAdjustment|colorMode|touchscreen|mcc|mnc|grammaticalGender";

/// The actions another app can send a file to this one with: share
/// (SEND), open (VIEW) and edit (EDIT).
const SHARE_IN_ACTIONS: &[&str] = &["android.intent.action.SEND", "android.intent.action.VIEW", "android.intent.action.EDIT"];

fn manifest(app: &App) -> String {
    let facts = &app.android;
    let mut s: String = xml_header(app);
    // installLocation auto: Android may put the app on adopted storage.
    s += "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\"\n    android:installLocation=\"auto\">\n\n";
    // A save to the gallery on Android 9 and older needs it (TurboDot's
    // PlatformServices asks for it at the save); Android 10 and later need
    // none.
    //
    // WARNING: It belongs here, never in a TurboDot library's manifest: a
    // library names no target Android, so the manifest merger takes it for
    // a very old app and adds READ_EXTERNAL_STORAGE for EVERY Android.
    s += "    <uses-permission\n        android:name=\"android.permission.WRITE_EXTERNAL_STORAGE\"\n        android:maxSdkVersion=\"28\" />\n";
    for permission in &facts.permissions {
        s += &format!("    <uses-permission android:name=\"{}\" />\n", xml(permission));
    }
    for feature in &facts.optional_features {
        s += &format!("    <uses-feature android:name=\"{}\" android:required=\"false\" />\n", xml(feature));
    }
    s += "\n    <application\n        android:label=\"@string/app_name\"\n        android:icon=\"@mipmap/ic_launcher\"\n";
    if let Some(category) = &facts.category {
        s += &format!("        android:appCategory=\"{}\"\n", xml(category));
    }
    s += &format!("        android:isGame=\"{}\"\n        android:hasCode=\"true\"\n", facts.category.as_deref() == Some("game"));
    if facts.backup_files.is_empty() {
        s += "        android:allowBackup=\"false\"\n";
    } else {
        s += "        android:allowBackup=\"true\"\n        android:fullBackupContent=\"@xml/turbodot_backup_rules\"\n        android:dataExtractionRules=\"@xml/turbodot_data_extraction_rules\"\n";
    }
    // The back key reaches TurboDot as a key, which hands it to the top
    // page: with Android 16's predictive back on, Android takes the key
    // itself and sends the app to the background from every page.
    s += "        android:enableOnBackInvokedCallback=\"false\"\n        android:theme=\"@style/TurboDotTheme\">\n";
    // singleTask: one activity, so one program; adjustResize: the
    // keyboard shrinks the window, and TurboDot moves the page up.
    s += &format!(
        "        <activity\n            android:name=\"{}\"\n            android:exported=\"true\"\n            android:windowSoftInputMode=\"adjustResize\"\n            android:launchMode=\"singleTask\"\n            android:screenOrientation=\"{}\"\n            android:configChanges=\"{CONFIG_CHANGES}\">\n",
        xml(&facts.activity),
        xml(&facts.orientation)
    );
    s += &format!("            <meta-data android:name=\"android.app.lib_name\" android:value=\"{}\" />\n", xml(&app.lib_name));
    s += "            <intent-filter>\n                <action android:name=\"android.intent.action.MAIN\" />\n                <category android:name=\"android.intent.category.LAUNCHER\" />\n            </intent-filter>\n        </activity>\n\n";
    // A release build stays readable by a profiler from the shell
    // (simpleperf, Android Studio) with no debuggable build.
    s += "        <profileable android:enabled=\"true\" android:shell=\"true\" />\n";
    if !facts.share_in.is_empty() {
        // The filters sit on TurboDot's forwarding activity, never on the
        // app's: some apps share with a flag that clears the task, which
        // would end the running program. The forwarder takes that flag in
        // a task of its own and hands the file to the running activity.
        s += "\n        <activity\n            android:name=\"com.nokola.turbodot.ShareForwardActivity\"\n            android:exported=\"true\"\n            android:taskAffinity=\"\"\n            android:excludeFromRecents=\"true\"\n            android:noHistory=\"true\"\n            android:theme=\"@android:style/Theme.Translucent.NoTitleBar\">\n";
        for action in SHARE_IN_ACTIONS {
            s += &format!("            <intent-filter>\n                <action android:name=\"{action}\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n");
            for file_type in &facts.share_in {
                s += &format!("                <data android:mimeType=\"{}\" />\n", xml(file_type));
            }
            s += "            </intent-filter>\n";
        }
        s += "        </activity>\n";
    }
    s += "    </application>\n</manifest>\n";
    s
}

fn activity(app: &App) -> String {
    let (package, class): (&str, &str) = app.android.activity.rsplit_once('.').unwrap_or(("", &app.android.activity));
    format!(
        "{}package {package};\n\nimport com.nokola.turbodot.TurboDotActivity;\n\n/** The app's launcher activity: TurboDot's activity with the app's native\n *  library. */\npublic class {class} extends TurboDotActivity {{\n    static {{\n        System.loadLibrary(\"{}\");\n    }}\n}}\n",
        header("//", app),
        app.lib_name
    )
}

fn theme(app: &App) -> String {
    format!(
        "{}<resources>\n    <!-- The color Android fills the window with before the app draws. -->\n    <color name=\"turbodot_window_background\">{}</color>\n    <style name=\"TurboDotTheme\" parent=\"Theme.AppCompat.NoActionBar\">\n        <item name=\"android:windowBackground\">@color/turbodot_window_background</item>\n        <item name=\"android:windowFullscreen\">true</item>\n    </style>\n</resources>\n",
        xml_header(app),
        xml(&app.android.window_background)
    )
}

fn adaptive_icon(app: &App) -> String {
    let has_monochrome: bool = match &app.android.icon {
        AndroidIcon::Pictures(icon) => icon.monochrome.is_some(),
        AndroidIcon::Drawn(_) => true,
    };
    let monochrome: &str = if has_monochrome { "    <monochrome android:drawable=\"@mipmap/ic_launcher_monochrome\" />\n" } else { "" };
    format!(
        "{}<adaptive-icon xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <background android:drawable=\"@mipmap/ic_launcher_background\" />\n    <foreground android:drawable=\"@mipmap/ic_launcher_foreground\" />\n{monochrome}</adaptive-icon>\n",
        xml_header(app)
    )
}

fn app_name(app: &App, variant: &Variant) -> String {
    format!("{}<resources>\n    <string name=\"app_name\">{}</string>\n</resources>\n", xml_header(app), android_string(&variant.app_name))
}

/// The backup rules' lines: each file in both places TurboDot's device
/// may keep the app's folder.
///
/// Needed because the device takes Android's external files folder, and
/// the internal one only when the OS gives no external one; and because
/// naming files makes a list nothing else passes: a crash file or a cache
/// would push a backup past Android's 25 MB, and Android then drops the
/// whole backup with nothing to say so.
fn backup_lines(app: &App, indent: &str) -> String {
    let mut s = String::new();
    for domain in ["external", "file"] {
        for file in &app.android.backup_files {
            s += &format!("{indent}<include domain=\"{domain}\" path=\"{}\" />\n", xml(file));
        }
    }
    s
}

/// Android 9 to 11's backup rules (`android:fullBackupContent`).
fn backup_rules(app: &App) -> String {
    format!("{}<full-backup-content>\n{}</full-backup-content>\n", xml_header(app), backup_lines(app, "    "))
}

/// Android 12's and later's backup and move-to-a-new-phone rules
/// (`android:dataExtractionRules`).
fn data_extraction_rules(app: &App) -> String {
    let lines: String = backup_lines(app, "        ");
    format!("{}<data-extraction-rules>\n    <cloud-backup>\n{lines}    </cloud-backup>\n    <device-transfer>\n{lines}    </device-transfer>\n</data-extraction-rules>\n", xml_header(app))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::{metadata, notes_facts, read};
    use serde_json::{Value, json};

    const SETTINGS: Settings = Settings { version_code: 10203, version_name: "1.2.3", ndk_version: "30.0.14904198", is_test_ads: false };

    /// The notes app with its icon's pictures in a folder of its own.
    fn app_with(mut facts: Value, features: &[&str], folder: &str) -> App {
        let dir: PathBuf = std::env::temp_dir().join("cargo-turbodot-tests").join(folder);
        fs::create_dir_all(dir.join("icon")).unwrap();
        for name in ["legacy", "back", "front", "mono"] {
            fs::write(dir.join(format!("icon/{name}.png")), name).unwrap();
        }
        let mut meta: Value = metadata(Value::Null);
        meta["packages"][0]["manifest_path"] = json!(dir.join("Cargo.toml").display().to_string());
        meta["target_directory"] = json!(dir.join("target").display().to_string());
        if !features.contains(&"ads") {
            facts.as_object_mut().unwrap().remove("ads");
            facts["variants"]["store"].as_object_mut().unwrap().remove("ads");
        }
        meta["packages"][0]["metadata"]["turbodot"]["android"] = facts;
        read(&meta, None, features).unwrap()
    }

    fn file<'a>(files: &'a [File], path: &str) -> &'a str {
        let file: &File = files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no {path}"));
        std::str::from_utf8(&file.bytes).unwrap()
    }

    #[test]
    fn the_manifest_says_what_the_facts_say() {
        let app: App = app_with(notes_facts(), &["ads"], "manifest");
        let files: Vec<File> = files(&app, &SETTINGS).unwrap();
        let manifest: &str = file(&files, "app/src/main/AndroidManifest.xml");
        assert!(manifest.contains("android:name=\"com.example.notes.MainActivity\""));
        assert!(manifest.contains("android:value=\"notes_app\""), "the native library GameActivity loads");
        assert!(manifest.contains("android:appCategory=\"productivity\"") && manifest.contains("android:isGame=\"false\""));
        assert!(manifest.contains("android:screenOrientation=\"fullUser\""));
        assert!(manifest.contains("android:fullBackupContent=\"@xml/turbodot_backup_rules\""));
        assert_eq!(manifest.matches("<data android:mimeType=\"image/png\" />").count(), 3, "share, open and edit");
        assert!(manifest.contains("android:enableOnBackInvokedCallback=\"false\""));
        assert!(manifest.contains("android:name=\"android.permission.WRITE_EXTERNAL_STORAGE\"\n        android:maxSdkVersion=\"28\""), "the gallery save on Android 9 and older");
        let rules: &str = file(&files, "app/src/main/res/xml/turbodot_backup_rules.xml");
        assert!(rules.contains("domain=\"external\" path=\"settings.json\"") && rules.contains("domain=\"file\" path=\"settings.json\""));
        assert!(file(&files, "app/src/main/java/com/example/notes/MainActivity.java").contains("public class MainActivity extends TurboDotActivity"));
        assert!(file(&files, "app/src/main/java/com/example/notes/MainActivity.java").contains("System.loadLibrary(\"notes_app\")"));
        assert!(!file(&files, "app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml").contains("monochrome"), "no monochrome layer when the facts name none");
    }

    #[test]
    fn an_app_with_a_drawn_icon_gets_its_four_pictures_drawn() {
        let dir: PathBuf = std::env::temp_dir().join("cargo-turbodot-tests").join("drawn_icon");
        fs::create_dir_all(&dir).unwrap();
        let picture: PathBuf = dir.join("notes.svg");
        fs::write(&picture, "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"5\" fill=\"#FFFFFF\"/></svg>").unwrap();
        let mut app: App = app_with(notes_facts(), &["ads"], "drawn_icon_app");
        app.android.icon = AndroidIcon::Drawn(crate::facts::AppIcon { picture, background: [0x1E, 0x2A, 0x44], web: None });
        let files: Vec<File> = files(&app, &SETTINGS).unwrap();
        for name in ["ic_launcher", "ic_launcher_background", "ic_launcher_foreground", "ic_launcher_monochrome"] {
            let file: &File = files.iter().find(|f| f.path == format!("app/src/main/res/mipmap-xxxhdpi/{name}.png")).unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(&file.bytes[1..4], b"PNG", "{name}");
        }
        assert!(file(&files, "app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml").contains("@mipmap/ic_launcher_monochrome"), "a drawn icon has its one-color layer");
    }

    #[test]
    fn an_app_with_no_backup_files_has_no_backup() {
        let mut facts: Value = notes_facts();
        facts.as_object_mut().unwrap().remove("backup_files");
        facts.as_object_mut().unwrap().remove("share_in");
        facts["icon"]["monochrome"] = json!("icon/mono.png");
        let app: App = app_with(facts, &[], "no_backup");
        let files: Vec<File> = files(&app, &SETTINGS).unwrap();
        let manifest: &str = file(&files, "app/src/main/AndroidManifest.xml");
        assert!(manifest.contains("android:allowBackup=\"false\"") && !manifest.contains("turbodot_backup_rules"));
        assert!(!manifest.contains("ShareForwardActivity"), "no share filters, no forwarder");
        assert!(!files.iter().any(|f| f.path.contains("backup_rules")));
        assert!(file(&files, "app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml").contains("@mipmap/ic_launcher_monochrome"));
    }

    #[test]
    fn the_parts_come_with_their_features() {
        let with: App = app_with(notes_facts(), &["ads", "billing"], "parts_on");
        let files_with: Vec<File> = files(&with, &SETTINGS).unwrap();
        let settings: &str = file(&files_with, "settings.gradle");
        assert!(settings.contains("include ':turbodot-ads'") && settings.contains("include ':turbodot-billing'"));
        assert!(settings.contains("/engine/crates/turbodot/android-ads'"), "{settings}");
        let gradle: &str = file(&files_with, "app/build.gradle");
        assert!(gradle.contains("implementation project(':turbodot-ads')"));
        assert!(gradle.contains("turbodotAdsAppId: 'ca-app-pub-1~2', turbodotAdsBannerUnit: 'ca-app-pub-1/3'"), "{gradle}");
        assert!(gradle.contains("turbodotAdsAppId: 'ca-app-pub-9~2'"), "the store variant's own ids");

        let without: App = app_with(notes_facts(), &[], "parts_off");
        let files_without: Vec<File> = files(&without, &SETTINGS).unwrap();
        assert!(!file(&files_without, "settings.gradle").contains("turbodot-ads"));
        assert!(!file(&files_without, "app/build.gradle").contains("turbodotAds"));
    }

    #[test]
    fn test_ads_swap_the_units_and_keep_the_app_id() {
        let app: App = app_with(notes_facts(), &["ads"], "test_ads");
        let files: Vec<File> = files(&app, &Settings { is_test_ads: true, ..SETTINGS }).unwrap();
        let gradle: &str = file(&files, "app/build.gradle");
        assert!(gradle.contains(&format!("turbodotAdsAppId: 'ca-app-pub-1~2', turbodotAdsBannerUnit: '{TEST_BANNER_UNIT}', turbodotAdsFullScreenUnit: '{TEST_FULL_SCREEN_UNIT}'")), "{gradle}");
        assert!(!gradle.contains("ca-app-pub-1/3"));
    }

    #[test]
    fn variants_get_their_ids_names_and_keys() {
        let mut facts: Value = notes_facts();
        facts["variants"]["dev"]["name"] = json!("Notes' \"dev\" & co");
        let app: App = app_with(facts, &["ads"], "variants");
        let files: Vec<File> = files(&app, &SETTINGS).unwrap();
        let gradle: &str = file(&files, "app/build.gradle");
        assert!(gradle.contains("versionCode 10203\n        versionName '1.2.3'"));
        assert!(gradle.contains("ndkVersion '30.0.14904198'"));
        assert!(gradle.contains("applicationId 'com.example.notes.dev'\n            signingConfig signingConfigs.debug"));
        assert!(gradle.contains("applicationId 'com.example.notes'\n            signingConfig signingConfigs.store"));
        assert!(gradle.contains("def keystore = System.getenv('NOTES_KEYSTORE')"));
        assert!(file(&files, "app/src/dev/res/values/turbodot_app_name.xml").contains("    <string name=\"app_name\">Notes\\' \\\"dev\\\" &amp; co</string>\n"));
    }

    #[test]
    fn text_is_quoted_for_each_language() {
        assert_eq!(groovy("C:\\it's $HOME"), "'C:\\\\it\\'s $HOME'");
        assert_eq!(android_string("@home"), "\\@home");
        assert_eq!(android_string("a<b"), "a&lt;b");
        assert_eq!(xml("\"a\" & 'b'"), "&quot;a&quot; &amp; &apos;b&apos;");
    }

    #[test]
    fn a_build_rewrites_only_what_changed_and_removes_what_went() {
        let dir: PathBuf = std::env::temp_dir().join("cargo-turbodot-tests").join("write");
        let _ = fs::remove_dir_all(&dir);
        let first: Vec<File> = vec![text("app/src/main/java/a/Old.java", "old".into()), text("app/src/main/AndroidManifest.xml", "m".into())];
        write(&dir, &first).unwrap();
        fs::create_dir_all(dir.join(JNI_LIBS).join("arm64-v8a")).unwrap();
        fs::write(dir.join(JNI_LIBS).join("arm64-v8a/libnotes.so"), "so").unwrap();
        let manifest_time = fs::metadata(dir.join("app/src/main/AndroidManifest.xml")).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        let second: Vec<File> = vec![text("app/src/main/java/a/New.java", "new".into()), text("app/src/main/AndroidManifest.xml", "m".into())];
        write(&dir, &second).unwrap();
        assert!(!dir.join("app/src/main/java/a/Old.java").exists(), "the old class is gone");
        assert!(dir.join("app/src/main/java/a/New.java").exists());
        assert!(dir.join(JNI_LIBS).join("arm64-v8a/libnotes.so").exists(), "cargo-ndk's libraries stay");
        assert_eq!(fs::metadata(dir.join("app/src/main/AndroidManifest.xml")).unwrap().modified().unwrap(), manifest_time, "an unchanged file is not written");
    }

    #[test]
    fn the_wrapper_scripts_get_their_own_line_ends() {
        let app: App = app_with(notes_facts(), &["ads"], "wrapper");
        let files: Vec<File> = files(&app, &SETTINGS).unwrap();
        let bat: &File = files.iter().find(|f| f.path == "gradlew.bat").unwrap();
        let sh: &File = files.iter().find(|f| f.path == "gradlew").unwrap();
        assert!(bat.bytes.windows(2).any(|w| w == b"\r\n") && !bat.bytes.windows(2).any(|w| w[1] == b'\n' && w[0] != b'\r'));
        assert!(!sh.bytes.contains(&b'\r') && sh.is_executable);
        assert!(file(&files, "gradle/wrapper/gradle-wrapper.properties").contains("distributionUrl"));
    }
}
