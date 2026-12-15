//! The app's facts: what `cargo metadata` says about the app's package,
//! its `[package.metadata.turbodot.android]` table and its
//! `[package.metadata.turbodot.icon]` table.
//!
//! ```toml
//! [package.metadata.turbodot.icon]
//! picture = "icon/notes.svg"
//! background = "#1E2A44"
//!
//! [package.metadata.turbodot.android]
//! activity = "com.example.notes.MainActivity"
//! category = "productivity"
//! share_in = ["image/png"]
//! backup_files = ["settings.json"]
//!
//! [package.metadata.turbodot.android.variants.dev]
//! id = "com.example.notes.dev"
//! name = "Notes dev"
//! signing = "debug"
//! ```

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The app's package, as its Android project needs it.
#[derive(Debug)]
pub struct App {
    /// The cargo package's name, e.g. "notes".
    pub package: String,
    /// The package's Cargo.toml: the facts' file paths are read from its
    /// folder.
    pub manifest_path: PathBuf,
    /// The name of the package's native library as `System.loadLibrary`
    /// takes it: "notes" for libnotes.so.
    pub lib_name: String,
    pub version: Version,
    /// Cargo's target folder (`CARGO_TARGET_DIR` when it is set).
    pub target_dir: PathBuf,
    /// The folder of the TurboDot crate the app builds: its Android
    /// libraries are its `android/`, `android-ads/` and `android-billing/`
    /// folders.
    pub turbodot_dir: PathBuf,
    pub turbodot_version: String,
    /// Whether the app builds TurboDot's ads part (its feature `ads`).
    pub has_ads: bool,
    /// Whether the app builds TurboDot's billing part (its feature
    /// `billing`).
    pub has_billing: bool,
    pub android: Android,
}

/// The facts of `[package.metadata.turbodot.android]`.
#[derive(Debug)]
pub struct Android {
    /// The launcher activity's class: the tool writes it, extending
    /// TurboDot's activity.
    ///
    /// Needed because a home-screen icon is tied to that class's name, so
    /// an app keeps its name for life: some launchers drop an icon whose
    /// activity is gone.
    pub activity: String,
    /// Android's app category (`android:appCategory`): "game" also marks
    /// the app a game.
    pub category: Option<String>,
    /// Android's `screenOrientation`, "fullUser" when not given: the app
    /// turns with the phone while the user's auto-rotate is on.
    pub orientation: String,
    /// The color Android fills the window with before the app draws, as
    /// "#RRGGBB" or "#AARRGGBB"; black when not given.
    pub window_background: String,
    /// Hardware the app works without, which the store would otherwise
    /// require (`<uses-feature required="false">`), e.g.
    /// "android.hardware.touchscreen" so a TV gets the app.
    pub optional_features: Vec<String>,
    /// Permissions beyond the ones TurboDot and its parts declare, e.g.
    /// "android.permission.CAMERA".
    pub permissions: Vec<String>,
    /// The file types other apps can share or open into this one
    /// ("image/png"): they reach the app's hook for a shared picture.
    pub share_in: Vec<String>,
    /// The files of the app's own folder that Android backs up and moves
    /// to a new phone; nothing else is. No files: no backup.
    pub backup_files: Vec<String>,
    pub icon: AndroidIcon,
    /// The app's variants, by name: each one is an app of its own on the
    /// phone (its id, its name under the icon, its key).
    pub variants: Vec<Variant>,
}

/// Where the launcher icon's pictures come from.
#[derive(Debug)]
pub enum AndroidIcon {
    /// Android's own pictures, which the app made
    /// (`[package.metadata.turbodot.android.icon]`). They win over a drawn
    /// icon when the app has both.
    Pictures(Icon),
    /// Drawn at every build from the app's icon
    /// (`[package.metadata.turbodot.icon]`, `icons::Icons::android`).
    Drawn(AppIcon),
}

/// The facts of `[package.metadata.turbodot.icon]`: the app's icon as one
/// picture and one color, which every icon is drawn from (`icons`).
///
/// Needed so an app makes its icon once: Android's pictures, the Windows
/// program's `.ico` and a homepage's pictures all come from these.
#[derive(Debug, Clone, PartialEq)]
pub struct AppIcon {
    /// An SVG drawn on nothing, from the package's folder.
    pub picture: PathBuf,
    /// The color behind it, as red, green, blue: the plate of a whole
    /// icon, and Android's back layer.
    pub background: [u8; 3],
    /// The folder `cargo turbodot icons` writes a homepage's pictures to,
    /// from the package's folder; none: no homepage pictures.
    pub web: Option<PathBuf>,
}

/// Android's own pictures of the launcher icon, read from the package's
/// folder.
#[derive(Debug)]
pub struct Icon {
    /// The whole icon, for Android 7 (API 24 and 25).
    pub legacy: PathBuf,
    /// The adaptive icon's back layer (Android 8 and later).
    pub background: PathBuf,
    /// The adaptive icon's front layer.
    pub foreground: PathBuf,
    /// The one-color layer of a themed icon (Android 13 and later).
    pub monochrome: Option<PathBuf>,
}

/// The ad ids of the ads part: the ad service's app id and the ad units.
#[derive(Debug, Clone, PartialEq)]
pub struct AdIds {
    pub app_id: String,
    pub banner: String,
    pub full_screen: String,
}

/// One variant of the app.
#[derive(Debug)]
pub struct Variant {
    /// The variant's name in the facts, e.g. "dev": the tool's
    /// `--variant dev`.
    pub name: String,
    /// The application id, e.g. "com.example.notes.dev".
    pub id: String,
    /// The name under the icon.
    pub app_name: String,
    pub signing: Signing,
    /// The ads part's ids; `None` when the app does not build that part.
    pub ads: Option<AdIds>,
}

/// The key a variant is signed with.
#[derive(Debug, PartialEq)]
pub enum Signing {
    /// The Android SDK's own debug key: a side-loaded build, which `adb
    /// install -r` always takes.
    Debug,
    /// A keystore named by environment variables, so no secret sits in a
    /// file of the app's.
    Env { keystore_env: String, password_env: String, alias_env: String, key_password_env: String },
}

/// The package's version, as the store numbers a build.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// Reads "1.2.3"; a pre-release or build part ("1.2.3-beta.1") is
    /// left out.
    pub fn parse(text: &str) -> Result<Version, String> {
        let core: &str = text.split(['-', '+']).next().unwrap_or("");
        let numbers: Vec<Option<u32>> = core.split('.').map(|part| part.parse::<u32>().ok()).collect();
        match numbers.as_slice() {
            [Some(major), Some(minor), Some(patch)] => Ok(Version { major: *major, minor: *minor, patch: *patch }),
            _ => Err(format!("version `{text}` is not major.minor.patch")),
        }
    }

    /// TurboDot's version code: major*10000 + minor*100 + patch, so 1.2.3
    /// is 10203.
    ///
    /// Needed because the store takes an upload only when its code is
    /// bigger than the last one's, and this one grows with every version
    /// while minor and patch stay under 100.
    ///
    /// Returns the code, or a message when the version has no code this
    /// way: pass `--version-code` then.
    pub fn code(&self) -> Result<u32, String> {
        if self.minor > 99 || self.patch > 99 {
            return Err(format!("version {self}: minor and patch must stay under 100 for a version code; pass `--version-code`"));
        }
        let code: Option<u32> = self.major.checked_mul(10_000).and_then(|major| major.checked_add(self.minor * 100 + self.patch));
        match code {
            Some(code) if (1..=2_100_000_000).contains(&code) => Ok(code),
            _ => Err(format!("version {self} makes no version code between 1 and 2100000000 (the store's range); pass `--version-code`")),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Android's app categories (`android:appCategory`).
const CATEGORIES: &[&str] = &["accessibility", "audio", "game", "image", "maps", "news", "productivity", "social", "video"];

/// Android's screen orientations (`android:screenOrientation`).
const ORIENTATIONS: &[&str] = &[
    "unspecified",
    "behind",
    "landscape",
    "portrait",
    "reverseLandscape",
    "reversePortrait",
    "sensorLandscape",
    "sensorPortrait",
    "userLandscape",
    "userPortrait",
    "sensor",
    "fullSensor",
    "nosensor",
    "user",
    "fullUser",
    "locked",
];

/// Names Gradle keeps for itself, which a variant cannot take.
const RESERVED_VARIANT_NAMES: &[&str] = &["main", "test", "androidTest", "testFixtures", "debug", "release"];

impl App {
    /// Reads the app from what `cargo metadata` printed: `package` when
    /// given, else the one workspace package with
    /// `[package.metadata.turbodot.android]`. `turbodot_features` answers
    /// which of TurboDot's features the app's own build turns on, given the
    /// package's name (`steps::turbodot_features`).
    ///
    /// Needs the app's own features because `cargo metadata` gives each
    /// crate the features of the whole workspace: beside an app that builds
    /// TurboDot's `ads`, an app without it would get the ads library, and
    /// the ads SDK, in its APK.
    ///
    /// Returns the app, or a message naming the missing or wrong fact
    /// and its file.
    pub fn from_metadata(metadata: &Value, package: Option<&str>, turbodot_features: impl FnOnce(&str) -> Result<Vec<String>, String>) -> Result<App, String> {
        let packages: &Vec<Value> = metadata["packages"].as_array().ok_or("cargo metadata printed no packages")?;
        let chosen: &Value = workspace_package(metadata, package, "android")?;
        let name: String = chosen["name"].as_str().unwrap_or_default().to_string();
        let manifest_path = PathBuf::from(chosen["manifest_path"].as_str().ok_or("cargo metadata printed a package with no manifest_path")?);
        let file: String = manifest_path.display().to_string();
        let lib_name: String = chosen["targets"]
            .as_array()
            .and_then(|targets| targets.iter().find(|t| t["crate_types"].as_array().is_some_and(|kinds| kinds.iter().any(|k| k == "cdylib"))))
            .and_then(|target| target["name"].as_str())
            .map(|lib| lib.replace('-', "_"))
            .ok_or_else(|| format!("{file}: `{name}` builds no native library for Android: add `[lib] crate-type = [\"cdylib\"]` (with \"lib\" too when its tests use it)"))?;
        let version: Version = Version::parse(chosen["version"].as_str().unwrap_or_default()).map_err(|e| format!("{file}: {e}"))?;
        let target_dir = PathBuf::from(metadata["target_directory"].as_str().ok_or("cargo metadata printed no target_directory")?);

        let turbodots: Vec<&Value> = packages.iter().filter(|p| p["name"] == "turbodot").collect();
        let turbodot: &Value = match turbodots.as_slice() {
            [one] => one,
            [] => return Err(format!("`{name}` does not build TurboDot (no `turbodot` among its dependencies)")),
            _ => return Err(format!("`{name}` builds two TurboDots; an app builds one")),
        };
        let turbodot_dir: PathBuf = Path::new(turbodot["manifest_path"].as_str().unwrap_or_default()).parent().map(Path::to_path_buf).unwrap_or_default();
        let turbodot_version: String = turbodot["version"].as_str().unwrap_or_default().to_string();
        let features: Vec<String> = turbodot_features(&name)?;
        let has_ads: bool = features.iter().any(|f| f == "ads");
        let has_billing: bool = features.iter().any(|f| f == "billing");

        let turbodot_table = Table::at(&chosen["metadata"]["turbodot"], "[package.metadata.turbodot]", &file)?
            .ok_or_else(|| format!("{file}: `{name}` has no [package.metadata.turbodot.android]"))?;
        turbodot_table.only_keys(&TURBODOT_TABLES)?;
        let android_table: Table = turbodot_table.table("android")?.ok_or_else(|| format!("{file}: `{name}` has no [package.metadata.turbodot.android]"))?;
        let package_dir: &Path = manifest_path.parent().unwrap_or(Path::new("."));
        let app_icon: Option<AppIcon> = turbodot_table.table("icon")?.map(|table| AppIcon::read(&table, package_dir)).transpose()?;
        let android: Android = Android::read(&android_table, package_dir, has_ads, app_icon)?;
        Ok(App { package: name, manifest_path, lib_name, version, target_dir, turbodot_dir, turbodot_version, has_ads, has_billing, android })
    }

    /// The folder the tool writes the app's Android project in:
    /// `<target>/turbodot/<package>/`.
    pub fn project_dir(&self) -> PathBuf {
        self.target_dir.join("turbodot").join(&self.package)
    }
}

/// The tables of `[package.metadata.turbodot]`.
const TURBODOT_TABLES: [&str; 2] = ["android", "icon"];

/// Returns the workspace package `package` when given, else the one with
/// `[package.metadata.turbodot.<table>]`.
///
/// Returns a message when the workspace has no such package, or several
/// with that table and none was named.
fn workspace_package<'a>(metadata: &'a Value, package: Option<&str>, table: &str) -> Result<&'a Value, String> {
    let packages: &Vec<Value> = metadata["packages"].as_array().ok_or("cargo metadata printed no packages")?;
    let members: Vec<&str> = metadata["workspace_members"].as_array().map(|ids| ids.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let in_workspace: Vec<&Value> = packages.iter().filter(|p| p["id"].as_str().is_some_and(|id| members.contains(&id))).collect();
    if let Some(name) = package {
        return in_workspace.into_iter().find(|p| p["name"] == name).ok_or_else(|| format!("the workspace has no package `{name}`"));
    }
    let with_table: Vec<&Value> = in_workspace.into_iter().filter(|p| p["metadata"]["turbodot"][table].is_object()).collect();
    match with_table.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("no package of the workspace has [package.metadata.turbodot.{table}]")),
        many => {
            let names: Vec<&str> = many.iter().filter_map(|p| p["name"].as_str()).collect();
            Err(format!("several packages have [package.metadata.turbodot.{table}] ({}): pick one with `-p`", names.join(", ")))
        }
    }
}

impl AppIcon {
    /// Reads the app's icon from what `cargo metadata --no-deps` printed:
    /// of `package` when given, else of the one workspace package with
    /// `[package.metadata.turbodot.icon]`. Needs nothing else of the app:
    /// a program for Windows alone has no Android facts.
    ///
    /// Returns the package's name and its icon, or a message naming the
    /// missing or wrong fact and its file.
    pub fn from_metadata(metadata: &Value, package: Option<&str>) -> Result<(String, AppIcon), String> {
        let chosen: &Value = workspace_package(metadata, package, "icon")?;
        let name: String = chosen["name"].as_str().unwrap_or_default().to_string();
        let manifest_path = PathBuf::from(chosen["manifest_path"].as_str().ok_or("cargo metadata printed a package with no manifest_path")?);
        let file: String = manifest_path.display().to_string();
        let missing = || format!("{file}: `{name}` has no [package.metadata.turbodot.icon]");
        let turbodot_table: Table = Table::at(&chosen["metadata"]["turbodot"], "[package.metadata.turbodot]", &file)?.ok_or_else(missing)?;
        turbodot_table.only_keys(&TURBODOT_TABLES)?;
        let icon_table: Table = turbodot_table.table("icon")?.ok_or_else(missing)?;
        let icon: AppIcon = AppIcon::read(&icon_table, manifest_path.parent().unwrap_or(Path::new(".")))?;
        Ok((name, icon))
    }

    fn read(table: &Table, package_dir: &Path) -> Result<AppIcon, String> {
        table.only_keys(&["picture", "background", "web"])?;
        let picture: String = table.required_str("picture", "an SVG path from the package's folder, e.g. \"icon/app.svg\"")?;
        if !picture.to_ascii_lowercase().ends_with(".svg") {
            return Err(table.error("picture", &format!("`{picture}` must be an SVG, e.g. \"icon/app.svg\"")));
        }
        let color: String = table.required_str("background", "the color behind the picture, \"#RRGGBB\"")?;
        let hex: &str = color.strip_prefix('#').unwrap_or("");
        let channel = |at: usize| hex.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok());
        let background: [u8; 3] = match (hex.len(), channel(0), channel(2), channel(4)) {
            (6, Some(r), Some(g), Some(b)) => [r, g, b],
            _ => return Err(table.error("background", &format!("`{color}` must be \"#RRGGBB\""))),
        };
        let web: Option<PathBuf> = table.str("web")?.map(|folder| in_package(package_dir, &folder));
        Ok(AppIcon { picture: in_package(package_dir, &picture), background, web })
    }
}

/// Returns `path` from the package's folder, each `..` taking the folder
/// before it away and every separator the system's own.
///
/// Needed so a path the tool prints reads plainly: `website/icon.svg`,
/// not `crates/app\../../website\icon.svg`.
fn in_package(package_dir: &Path, path: &str) -> PathBuf {
    let mut out: PathBuf = PathBuf::new();
    for part in package_dir.join(path).components() {
        match part {
            std::path::Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

impl Icon {
    fn read(table: &Table, package_dir: &Path) -> Result<Icon, String> {
        table.only_keys(&["legacy", "background", "foreground", "monochrome"])?;
        let picture = |key: &str| -> Result<Option<PathBuf>, String> { Ok(table.str(key)?.map(|path| package_dir.join(path))) };
        let needed = |key: &str| -> Result<PathBuf, String> { picture(key)?.ok_or_else(|| table.error(key, "is missing: a PNG path from the package's folder")) };
        Ok(Icon { legacy: needed("legacy")?, background: needed("background")?, foreground: needed("foreground")?, monochrome: picture("monochrome")? })
    }
}

impl Android {
    /// Reads `[package.metadata.turbodot.android]`; `app_icon` is the
    /// app's drawn icon, which Android draws its pictures from when the
    /// table names none of its own.
    fn read(table: &Table, package_dir: &Path, has_ads: bool, app_icon: Option<AppIcon>) -> Result<Android, String> {
        table.only_keys(&["activity", "category", "orientation", "window_background", "optional_features", "permissions", "share_in", "backup_files", "icon", "ads", "variants"])?;
        let activity: String = table.required_str("activity", "the launcher activity's class, e.g. \"com.example.notes.MainActivity\"")?;
        if !is_java_name(&activity) || !activity.contains('.') {
            return Err(table.error("activity", "must be a class with its package, e.g. \"com.example.notes.MainActivity\""));
        }
        let category: Option<String> = table.str("category")?;
        if let Some(category) = &category
            && !CATEGORIES.contains(&category.as_str())
        {
            return Err(table.error("category", &format!("`{category}` is not one of Android's: {}", CATEGORIES.join(", "))));
        }
        let orientation: String = table.str("orientation")?.unwrap_or_else(|| "fullUser".to_string());
        if !ORIENTATIONS.contains(&orientation.as_str()) {
            return Err(table.error("orientation", &format!("`{orientation}` is not one of Android's: {}", ORIENTATIONS.join(", "))));
        }
        let window_background: String = table.str("window_background")?.unwrap_or_else(|| "#FF000000".to_string());
        let hex: &str = window_background.strip_prefix('#').unwrap_or("");
        if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(table.error("window_background", "must be \"#RRGGBB\" or \"#AARRGGBB\""));
        }
        let optional_features: Vec<String> = table.str_list("optional_features")?;
        let permissions: Vec<String> = table.str_list("permissions")?;
        for (key, names) in [("optional_features", &optional_features), ("permissions", &permissions)] {
            if let Some(bad) = names.iter().find(|n| !is_java_name(n) || !n.contains('.')) {
                return Err(table.error(key, &format!("`{bad}` is not a full Android name, e.g. \"android.permission.CAMERA\"")));
            }
        }
        let share_in: Vec<String> = table.str_list("share_in")?;
        if let Some(bad) = share_in.iter().find(|t| t.split('/').count() != 2 || t.contains(char::is_whitespace)) {
            return Err(table.error("share_in", &format!("`{bad}` is not a file type, e.g. \"image/png\"")));
        }
        let backup_files: Vec<String> = table.str_list("backup_files")?;
        if let Some(bad) = backup_files.iter().find(|f| f.is_empty() || f.starts_with('/') || f.contains('\\') || f.split('/').any(|part| part == "..")) {
            return Err(table.error("backup_files", &format!("`{bad}` is not a path inside the app's folder, e.g. \"settings.json\"")));
        }
        let icon: AndroidIcon = match (table.table("icon")?, app_icon) {
            (Some(icon_table), _) => AndroidIcon::Pictures(Icon::read(&icon_table, package_dir)?),
            (None, Some(drawn)) => AndroidIcon::Drawn(drawn),
            (None, None) => {
                return Err(table.error(
                    "icon",
                    "is missing: the app's icon as a picture and a color ([package.metadata.turbodot.icon]: picture, background), or as Android's own pictures ([package.metadata.turbodot.android.icon]: legacy, background, foreground)",
                ));
            }
        };

        let app_ads: Option<AdIds> = table.table("ads")?.map(|ads| AdIds::read(&ads)).transpose()?;
        let variants_table: Table = table.table("variants")?.ok_or_else(|| table.error("variants", "is missing: at least one, e.g. [package.metadata.turbodot.android.variants.dev]"))?;
        let mut variants: Vec<Variant> = Vec::new();
        for name in variants_table.keys() {
            let variant_table: Table = variants_table.table(name)?.ok_or_else(|| variants_table.error(name, "must be a table"))?;
            variants.push(Variant::read(name, &variant_table, app_ads.as_ref())?);
        }
        if variants.is_empty() {
            return Err(table.error("variants", "has none: at least one, e.g. [package.metadata.turbodot.android.variants.dev]"));
        }
        for variant in &variants {
            match (has_ads, &variant.ads) {
                (true, None) => {
                    return Err(table.error("ads", &format!("is missing for variant `{}`, and the app builds TurboDot's ads part: app_id, banner, full_screen", variant.name)));
                }
                (false, Some(_)) => {
                    return Err(table.error("ads", "names ad ids, and the app does not build TurboDot's ads part (its feature `ads`): drop them, or turn `ads` on"));
                }
                _ => {}
            }
        }
        Ok(Android { activity, category, orientation, window_background, optional_features, permissions, share_in, backup_files, icon, variants })
    }
}

impl AdIds {
    fn read(table: &Table) -> Result<AdIds, String> {
        table.only_keys(&["app_id", "banner", "full_screen"])?;
        Ok(AdIds {
            app_id: table.required_str("app_id", "the ad service's app id")?,
            banner: table.required_str("banner", "the banner's ad unit")?,
            full_screen: table.required_str("full_screen", "the full-screen ad's unit")?,
        })
    }
}

impl Variant {
    fn read(name: &str, table: &Table, app_ads: Option<&AdIds>) -> Result<Variant, String> {
        let is_gradle_name: bool = name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_alphanumeric());
        if !is_gradle_name || RESERVED_VARIANT_NAMES.contains(&name) {
            return Err(format!("{}: variant `{name}`: a name is lowercase first, then letters and digits, and not one of Gradle's ({})", table.file, RESERVED_VARIANT_NAMES.join(", ")));
        }
        table.only_keys(&["id", "name", "signing", "ads"])?;
        let id: String = table.required_str("id", "the application id, e.g. \"com.example.notes\"")?;
        let is_app_id: bool = id.split('.').count() >= 2 && id.split('.').all(|part| part.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        if !is_app_id {
            return Err(table.error("id", &format!("`{id}` is not an application id: two or more parts, each a letter first, e.g. \"com.example.notes\"")));
        }
        let app_name: String = table.required_str("name", "the name under the icon")?;
        let signing: Signing = match table.value("signing") {
            Some(Value::String(word)) if word == "debug" => Signing::Debug,
            Some(Value::Object(_)) => {
                let keys: Table = table.table("signing")?.ok_or_else(|| table.error("signing", "must be a table"))?;
                keys.only_keys(&["keystore_env", "password_env", "alias_env", "key_password_env"])?;
                let password_env: String = keys.required_str("password_env", "the environment variable holding the keystore's password")?;
                Signing::Env {
                    keystore_env: keys.required_str("keystore_env", "the environment variable holding the keystore's path")?,
                    alias_env: keys.required_str("alias_env", "the environment variable holding the key's alias")?,
                    key_password_env: keys.str("key_password_env")?.unwrap_or_else(|| password_env.clone()),
                    password_env,
                }
            }
            Some(_) => return Err(table.error("signing", "must be \"debug\" or a table naming the keystore's environment variables (keystore_env, password_env, alias_env)")),
            None => return Err(table.error("signing", "is missing: \"debug\", or a table naming the keystore's environment variables (keystore_env, password_env, alias_env)")),
        };
        let ads: Option<AdIds> = match table.table("ads")? {
            Some(own) => Some(AdIds::read(&own)?),
            None => app_ads.cloned(),
        };
        Ok(Variant { name: name.to_string(), id, app_name, signing, ads })
    }
}

/// Whether `name` is dotted Java names: "com.example.MainActivity".
fn is_java_name(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(|part| part.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// One table of the facts, read key by key.
///
/// Needed so every message names the file and the table of a wrong fact:
/// "Cargo.toml: [package.metadata.turbodot.android] `activity`: ...".
struct Table<'a> {
    map: &'a Map<String, Value>,
    path: String,
    file: &'a str,
}

impl<'a> Table<'a> {
    /// The table at `value`: `None` when it is absent, a message when it
    /// is not a table.
    fn at(value: &'a Value, path: &str, file: &'a str) -> Result<Option<Table<'a>>, String> {
        match value {
            Value::Null => Ok(None),
            Value::Object(map) => Ok(Some(Table { map, path: path.to_string(), file })),
            _ => Err(format!("{file}: {path} must be a table")),
        }
    }

    fn error(&self, key: &str, what: &str) -> String {
        format!("{}: {} `{key}` {what}", self.file, self.path)
    }

    fn keys(&self) -> impl Iterator<Item = &'a String> {
        self.map.keys()
    }

    fn value(&self, key: &str) -> Option<&'a Value> {
        self.map.get(key)
    }

    /// Refuses a key the tool does not know.
    ///
    /// Needed because a misspelled fact would otherwise be left out with
    /// nothing to say so: a `backup_file` list would back up nothing.
    fn only_keys(&self, known: &[&str]) -> Result<(), String> {
        match self.map.keys().find(|key| !known.contains(&key.as_str())) {
            Some(key) => Err(format!("{}: {} has no fact `{key}`; its facts are: {}", self.file, self.path, known.join(", "))),
            None => Ok(()),
        }
    }

    fn str(&self, key: &str) -> Result<Option<String>, String> {
        match self.map.get(key) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(self.error(key, "must be text")),
        }
    }

    fn required_str(&self, key: &str, what: &str) -> Result<String, String> {
        self.str(key)?.ok_or_else(|| self.error(key, &format!("is missing: {what}")))
    }

    fn str_list(&self, key: &str) -> Result<Vec<String>, String> {
        match self.map.get(key) {
            None => Ok(Vec::new()),
            Some(Value::Array(items)) => items.iter().map(|item| item.as_str().map(str::to_string).ok_or_else(|| self.error(key, "must be a list of text"))).collect(),
            Some(_) => Err(self.error(key, "must be a list of text")),
        }
    }

    /// The table under `key`, its path "[a.b]" grown to "[a.b.key]".
    fn table(&self, key: &str) -> Result<Option<Table<'a>>, String> {
        let path: String = format!("{}.{key}]", self.path.trim_end_matches(']'));
        match self.map.get(key) {
            None => Ok(None),
            Some(value) => Table::at(value, &path, self.file),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// What `cargo metadata` prints for an app `notes` with `facts`, in a
    /// workspace whose crates turn on TurboDot's `ads` between them.
    pub(crate) fn metadata(facts: Value) -> Value {
        json!({
            "packages": [
                {
                    "name": "notes",
                    "id": "path+file:///work/notes#0.5.0",
                    "version": "1.2.3",
                    "manifest_path": "/work/notes/Cargo.toml",
                    "targets": [{ "name": "notes-app", "crate_types": ["lib", "cdylib"] }],
                    "metadata": { "turbodot": { "android": facts } }
                },
                {
                    "name": "turbodot",
                    "id": "path+file:///engine/crates/turbodot#0.5.0",
                    "version": "0.5.0",
                    "manifest_path": "/engine/crates/turbodot/Cargo.toml",
                    "targets": [],
                    "metadata": null
                }
            ],
            "workspace_members": ["path+file:///work/notes#0.5.0"],
            "target_directory": "/work/target",
            "resolve": { "nodes": [ { "id": "path+file:///engine/crates/turbodot#0.5.0", "features": ["ads", "default", "window"] } ] }
        })
    }

    /// The app `meta` describes, `package` or the one with facts, whose
    /// own build turns on TurboDot's `features`.
    pub(crate) fn read(meta: &Value, package: Option<&str>, features: &[&str]) -> Result<App, String> {
        App::from_metadata(meta, package, |_| Ok(features.iter().map(|f| f.to_string()).collect()))
    }

    pub(crate) fn notes_facts() -> Value {
        json!({
            "activity": "com.example.notes.MainActivity",
            "category": "productivity",
            "share_in": ["image/jpeg", "image/png"],
            "backup_files": ["settings.json"],
            "icon": { "legacy": "icon/legacy.png", "background": "icon/back.png", "foreground": "icon/front.png" },
            "ads": { "app_id": "ca-app-pub-1~2", "banner": "ca-app-pub-1/3", "full_screen": "ca-app-pub-1/4" },
            "variants": {
                "dev": { "id": "com.example.notes.dev", "name": "Notes dev", "signing": "debug" },
                "store": {
                    "id": "com.example.notes",
                    "name": "Notes",
                    "signing": { "keystore_env": "NOTES_KEYSTORE", "password_env": "NOTES_PASSWORD", "alias_env": "NOTES_ALIAS" },
                    "ads": { "app_id": "ca-app-pub-9~2", "banner": "ca-app-pub-9/3", "full_screen": "ca-app-pub-9/4" }
                }
            }
        })
    }

    fn error_of(facts: Value, features: &[&str]) -> String {
        read(&metadata(facts), None, features).unwrap_err()
    }

    #[test]
    fn an_app_reads_from_its_facts_and_from_cargo() {
        let app: App = read(&metadata(notes_facts()), None, &["ads", "window"]).unwrap();
        assert_eq!(app.package, "notes");
        assert_eq!(app.lib_name, "notes_app", "the library's file name has no dash");
        assert_eq!(app.version, Version { major: 1, minor: 2, patch: 3 });
        assert_eq!(app.turbodot_dir, PathBuf::from("/engine/crates/turbodot"));
        assert!(app.has_ads && !app.has_billing);
        assert_eq!(app.project_dir(), PathBuf::from("/work/target/turbodot/notes"));
        let android: &Android = &app.android;
        assert_eq!(android.orientation, "fullUser", "turns with the phone when not given");
        assert_eq!(android.window_background, "#FF000000");
        let AndroidIcon::Pictures(icon) = &android.icon else { panic!("the app's own pictures: {:?}", android.icon) };
        assert_eq!(icon.legacy, PathBuf::from("/work/notes/icon/legacy.png"));
        assert_eq!(icon.monochrome, None);
        let names: Vec<&str> = android.variants.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["dev", "store"]);
        assert_eq!(android.variants[0].ads.as_ref().unwrap().app_id, "ca-app-pub-1~2", "the app's ids when a variant has none");
        assert_eq!(android.variants[1].ads.as_ref().unwrap().app_id, "ca-app-pub-9~2", "a variant's own ids");
        assert_eq!(
            android.variants[1].signing,
            Signing::Env { keystore_env: "NOTES_KEYSTORE".into(), password_env: "NOTES_PASSWORD".into(), alias_env: "NOTES_ALIAS".into(), key_password_env: "NOTES_PASSWORD".into() },
            "the key's password is the keystore's when not named"
        );
    }

    #[test]
    fn a_misspelled_fact_is_refused_with_its_place() {
        let mut facts: Value = notes_facts();
        facts["backup_file"] = json!(["settings.json"]);
        let error: String = error_of(facts, &["ads"]);
        assert!(error.contains("/work/notes/Cargo.toml") && error.contains("[package.metadata.turbodot.android]") && error.contains("`backup_file`"), "{error}");

        let mut facts: Value = notes_facts();
        facts["variants"]["dev"]["signin"] = json!("debug");
        let error: String = error_of(facts, &["ads"]);
        assert!(error.contains("[package.metadata.turbodot.android.variants.dev]") && error.contains("`signin`"), "{error}");
    }

    #[test]
    fn a_missing_or_wrong_fact_says_what_it_should_be() {
        let mut facts: Value = notes_facts();
        facts.as_object_mut().unwrap().remove("activity");
        assert!(error_of(facts, &["ads"]).contains("`activity` is missing"));

        let mut facts: Value = notes_facts();
        facts["activity"] = json!("MainActivity");
        assert!(error_of(facts, &["ads"]).contains("with its package"));

        let mut facts: Value = notes_facts();
        facts["orientation"] = json!("sideways");
        assert!(error_of(facts, &["ads"]).contains("`sideways`"));

        let mut facts: Value = notes_facts();
        facts["backup_files"] = json!(["../secrets"]);
        assert!(error_of(facts, &["ads"]).contains("`../secrets`"));

        let mut facts: Value = notes_facts();
        facts["variants"]["release"] = json!({ "id": "com.example.r", "name": "R", "signing": "debug" });
        assert!(error_of(facts, &["ads"]).contains("variant `release`"));

        let mut facts: Value = notes_facts();
        facts["variants"]["dev"].as_object_mut().unwrap().remove("signing");
        assert!(error_of(facts, &["ads"]).contains("`signing` is missing"));
    }

    #[test]
    fn ad_ids_go_with_the_ads_part_and_only_with_it() {
        let error: String = error_of(notes_facts(), &[]);
        assert!(error.contains("does not build TurboDot's ads part"), "{error}");

        let mut facts: Value = notes_facts();
        facts.as_object_mut().unwrap().remove("ads");
        let error: String = error_of(facts, &["ads"]);
        assert!(error.contains("variant `dev`"), "the store variant has its own ids, the dev one none: {error}");
    }

    #[test]
    fn an_app_is_one_package_of_the_workspace() {
        let mut meta: Value = metadata(notes_facts());
        meta["packages"][0]["metadata"] = Value::Null;
        assert!(read(&meta, None, &["ads"]).unwrap_err().contains("no package of the workspace"));
        assert!(read(&metadata(notes_facts()), Some("other"), &["ads"]).unwrap_err().contains("no package `other`"));

        let mut meta: Value = metadata(notes_facts());
        meta["packages"][0]["targets"] = json!([{ "name": "notes", "crate_types": ["bin"] }]);
        assert!(read(&meta, None, &["ads"]).unwrap_err().contains("cdylib"));
    }

    /// An app without ads, in a workspace where another crate turns on
    /// TurboDot's `ads`, builds no ads part and needs no ad ids.
    #[test]
    fn the_parts_are_the_app_s_own_build_s_not_the_workspace_s() {
        let mut facts: Value = notes_facts();
        facts.as_object_mut().unwrap().remove("ads");
        facts["variants"]["store"].as_object_mut().unwrap().remove("ads");
        let mut asked: Vec<String> = Vec::new();
        let app: App = App::from_metadata(&metadata(facts), None, |package| {
            asked.push(package.to_string());
            Ok(vec!["default".to_string(), "window".to_string()])
        })
        .unwrap();
        assert!(!app.has_ads && !app.has_billing, "the workspace's `ads` is not the app's");
        assert_eq!(asked, ["notes"], "asked once, for the app's package");
    }

    /// What `cargo metadata` prints for the notes app with `icon` as its
    /// `[package.metadata.turbodot.icon]`, and its Android facts without
    /// their own icon pictures.
    fn metadata_with_icon(icon: Value) -> Value {
        let mut facts: Value = notes_facts();
        facts.as_object_mut().unwrap().remove("icon");
        let mut meta: Value = metadata(facts);
        meta["packages"][0]["metadata"]["turbodot"]["icon"] = icon;
        meta
    }

    #[test]
    fn android_draws_the_app_s_icon_unless_it_has_its_own_pictures() {
        let icon: Value = json!({ "picture": "icon/notes.svg", "background": "#1E2A44", "web": "../site" });
        let app: App = read(&metadata_with_icon(icon.clone()), None, &["ads"]).unwrap();
        let drawn = AppIcon { picture: PathBuf::from("/work/notes/icon/notes.svg"), background: [0x1E, 0x2A, 0x44], web: Some(PathBuf::from("/work/site")) };
        let AndroidIcon::Drawn(read_icon) = &app.android.icon else { panic!("drawn: {:?}", app.android.icon) };
        assert_eq!(read_icon, &drawn);

        let mut both: Value = metadata(notes_facts());
        both["packages"][0]["metadata"]["turbodot"]["icon"] = icon;
        let app: App = read(&both, None, &["ads"]).unwrap();
        assert!(matches!(app.android.icon, AndroidIcon::Pictures(_)), "Android's own pictures win");

        let mut neither: Value = notes_facts();
        neither.as_object_mut().unwrap().remove("icon");
        let error: String = error_of(neither, &["ads"]);
        assert!(error.contains("[package.metadata.turbodot.icon]") && error.contains("[package.metadata.turbodot.android.icon]"), "both ways are named: {error}");
    }

    #[test]
    fn the_icon_reads_alone_for_a_program_with_no_android_facts() {
        let mut meta: Value = metadata(Value::Null);
        meta["packages"][0]["metadata"]["turbodot"] = json!({ "icon": { "picture": "icon/notes.svg", "background": "#0a0d18" } });
        let (name, icon) = AppIcon::from_metadata(&meta, None).unwrap();
        assert_eq!(name, "notes");
        assert_eq!(icon, AppIcon { picture: PathBuf::from("/work/notes/icon/notes.svg"), background: [0x0A, 0x0D, 0x18], web: None });
        assert!(AppIcon::from_metadata(&metadata(notes_facts()), None).unwrap_err().contains("no package of the workspace has [package.metadata.turbodot.icon]"));
    }

    #[test]
    fn a_wrong_icon_fact_says_what_it_should_be() {
        let error = |icon: Value| AppIcon::from_metadata(&metadata_with_icon(icon), None).unwrap_err();
        assert!(error(json!({ "picture": "icon/notes.png", "background": "#1E2A44" })).contains("must be an SVG"));
        assert!(error(json!({ "picture": "icon/notes.svg", "background": "#1E2A4" })).contains("must be \"#RRGGBB\""));
        assert!(error(json!({ "picture": "icon/notes.svg", "background": "#1E2A4G" })).contains("must be \"#RRGGBB\""));
        assert!(error(json!({ "picture": "icon/notes.svg" })).contains("`background` is missing"));
        let misspelled: String = error(json!({ "picture": "icon/notes.svg", "background": "#1E2A44", "bgcolor": "#000000" }));
        assert!(misspelled.contains("[package.metadata.turbodot.icon]") && misspelled.contains("`bgcolor`"), "{misspelled}");
        let mut meta: Value = metadata_with_icon(json!({ "picture": "icon/notes.svg", "background": "#1E2A44" }));
        meta["packages"][0]["metadata"]["turbodot"]["windows"] = json!({});
        assert!(AppIcon::from_metadata(&meta, None).unwrap_err().contains("no fact `windows`"));
    }

    #[test]
    fn a_version_code_grows_with_every_version() {
        let code = |text: &str| Version::parse(text).unwrap().code();
        assert_eq!(code("1.2.3"), Ok(10203));
        assert_eq!(code("60.0.0"), Ok(600000));
        assert_eq!(code("0.5.0-beta.1"), Ok(500), "a pre-release part is left out");
        assert!(code("1.100.0").unwrap_err().contains("--version-code"));
        assert!(code("0.0.0").unwrap_err().contains("--version-code"), "the store takes no code 0");
        assert!(Version::parse("1.2").is_err());
    }
}
