//! What the player's `Cargo.toml` says of the project's packages: a line for
//! each dependency, and where a crate comes from that several of them have.

use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde_json::Value;

use super::graph::text;
use super::metadata::CompiledPackage;
use crate::player_source;

/// Where these packages have the crate `rinko-player` from (`patch_name`).
///
/// `packages`: as cargo described them. One that uses the crate only with a
/// feature that is off counts too.
pub fn player_crate_places<'a>(packages: impl IntoIterator<Item = &'a Value>) -> Vec<String> {
    let mut places: Vec<String> = packages.into_iter().flat_map(player_crates).filter_map(patch_name).collect();
    places.sort();
    places.dedup();
    places
}

/// An error where one of these packages needs a newer `rinko-player` than Rinko
/// brings.
pub fn check_player_crate<'a>(packages: impl IntoIterator<Item = &'a Value>) -> Result<(), String> {
    packages.into_iter().flat_map(player_crates).try_for_each(|one| check_version(&text(&one["req"])))
}

/// The lines for `rinko-player` in a package's `Cargo.toml`.
fn player_crates(package: &Value) -> impl Iterator<Item = &Value> {
    package["dependencies"].as_array().into_iter().flatten().filter(|one| one["name"] == "rinko-player")
}

/// Whether the `rinko-player` that Rinko brings will do where a package wants
/// it like this: `^0.1.0`. Cargo would add a second one where it doesn't.
fn check_version(wanted: &str) -> Result<(), String> {
    let own: &str = player_source::version();
    let will_do: bool = VersionReq::parse(wanted).is_ok_and(|wanted| Version::parse(own).is_ok_and(|own| wanted.matches(&own)));
    match will_do {
        true => Ok(()),
        false => Err(format!("This project needs a newer Rinko: it uses `rinko-player` {}, and this Rinko has {own}. {}", wanted.trim_start_matches(['^', '=']), how_to_update())),
    }
}

/// What the person does about a Rinko that is too old: it may be inside another
/// program, such as Storvald.
fn how_to_update() -> String {
    let program: PathBuf = std::env::current_exe().unwrap_or_default();
    match program.file_stem().unwrap_or_default().to_string_lossy().as_ref() {
        "rinko" => "Run `cargo install rinko`.".to_string(),
        other => format!("Update `{other}`."),
    }
}

/// What `[patch.…]` calls the place a dependency comes from: `crates-io`, or
/// the address of a git repository or a folder. `None`: another registry.
fn patch_name(dependency: &Value) -> Option<String> {
    match (dependency["source"].as_str(), dependency["path"].as_str()) {
        (Some(source), _) => match source.strip_prefix("git+") {
            Some(git) => git.split(['?', '#']).next().map(str::to_string),
            None => source.ends_with("github.com/rust-lang/crates.io-index").then(|| "crates-io".to_string()),
        },
        (None, folder) => folder.map(folder_address),
    }
}

/// `file:///D:/engine/rinko-player` for `D:\engine\rinko-player`, cargo's name
/// for it. Cargo writes a space and the like as an address has them itself.
fn folder_address(folder: &str) -> String {
    let folder: String = folder.replace('%', "%25").replace('#', "%23").replace('?', "%3F");
    let folder: String = if cfg!(windows) { folder.replace('\\', "/") } else { folder };
    // `//server/share` has the server where an address has it.
    let start: &str = match &folder {
        folder if folder.starts_with("//") => "file:",
        folder if folder.starts_with('/') => "file://",
        _ => "file:///",
    };
    format!("{start}{folder}")
}

/// What the package in `folder` wants of each call of cargo: that its default
/// features are off, with this in its `Cargo.toml`.
///
/// ```toml
/// [package.metadata.rinko]
/// default-features = false
/// ```
///
/// For a program that has something in it by default which it does without while
/// it runs live, and which takes long to build.
pub fn cargo_args_of(folder: &Path) -> Vec<String> {
    let words: String = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
    let of_rinko = words.lines().map(str::trim).skip_while(|line| *line != "[package.metadata.rinko]").skip(1).take_while(|line| !line.starts_with('['));
    let is_off: bool = of_rinko.filter_map(|line| line.split_once('=')).any(|(name, value)| name.trim() == "default-features" && value.trim() == "false");
    if is_off { vec!["--no-default-features".to_string()] } else { Vec::new() }
}

/// The `[patch]` tables of the workspace's `Cargo.toml`, with paths that still
/// hold from another folder. Without one for `rinko-player`: the player has
/// its own.
pub fn extra_tables(workspace_root: &Path) -> Result<String, String> {
    let file: PathBuf = workspace_root.join("Cargo.toml");
    let words: String = std::fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    let mut kept: Vec<String> = Vec::new();
    let mut is_kept: bool = false;
    for line in words.lines() {
        if line.starts_with('[') {
            is_kept = line.starts_with("[patch") && !line.contains("rinko-player");
        }
        if is_kept && !line.starts_with("rinko-player") {
            kept.push(with_full_path(line, workspace_root));
        }
    }
    Ok(kept.join("\n"))
}

/// `x = { path = "../x" }` with the folder written out.
fn with_full_path(line: &str, folder: &Path) -> String {
    let Some(at) = line.find("path") else { return line.to_string() };
    let Some(open) = line[at..].find('"').map(|it| at + it + 1) else { return line.to_string() };
    let Some(close) = line[open..].find('"').map(|it| open + it) else { return line.to_string() };
    let full: String = folder.join(&line[open..close]).display().to_string().replace('\\', "/");
    format!("{}{full}{}", &line[..open], &line[close..])
}

/// `git = "https://…", rev = "5b4d556"` for `git+https://…?rev=5b4d556#5b4d556…`,
/// cargo's name for a place in a git repository.
pub fn git_words(source: &str) -> Option<String> {
    let place: &str = source.strip_prefix("git+")?.split('#').next()?;
    Some(match place.split_once('?') {
        None => format!("git = {place:?}"),
        Some((address, which)) => {
            let (kind, name) = which.split_once('=')?;
            format!("git = {address:?}, {kind} = {:?}", name.replace("%2F", "/"))
        }
    })
}

impl CompiledPackage {
    /// The line for the player's `[dependencies]`. `key`: the name the
    /// player's own code uses.
    pub fn manifest_line(&self, key: &str) -> String {
        let place: String = match (&self.path, &self.git) {
            (Some(path), _) => format!("path = {:?}", path.display().to_string().replace('\\', "/")),
            (None, Some(git)) => git.clone(),
            (None, None) => format!("version = \"={}\"", self.version),
        };
        let features: String = self.features.iter().filter(|one| *one != "default").map(|one| format!("{one:?}")).collect::<Vec<_>>().join(", ");
        let has_default: bool = self.features.iter().any(|one| one == "default");
        format!("{key} = {{ package = {:?}, {place}, default-features = {has_default}, features = [{features}] }}", self.package)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
    const GIT: &str = "git+https://example.com/engine?rev=5b4d556";

    /// Packages that name `rinko-player` like this.
    fn packages(dependencies: &[Value]) -> Vec<Value> {
        dependencies.iter().map(|one| json!({ "name": "engine", "dependencies": [one] })).collect()
    }

    fn named(source: &str, wanted: &str) -> Value {
        json!({ "name": "rinko-player", "source": source, "req": wanted, "optional": true })
    }

    #[test]
    fn a_program_can_do_without_its_default_features() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let args_with = |text: &str| {
            std::fs::write(folder.join("Cargo.toml"), text).unwrap();
            cargo_args_of(&folder)
        };
        assert_eq!(args_with("[package]\nname = \"app\"\n[package.metadata.rinko]\ncompiled = []\ndefault-features = false\n"), ["--no-default-features"]);
        assert!(args_with("[package.metadata.rinko]\ncompiled = []\n[lib]\ndefault-features = false\n").is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(cargo_args_of(&folder).is_empty());
    }

    #[test]
    fn there_is_one_rinko_player_wherever_packages_have_it_from() {
        assert!(player_crate_places(&packages(&[json!({ "name": "log", "source": CRATES_IO, "req": "^0.4" })])).is_empty());

        let folder: Value = json!({ "name": "rinko-player", "source": null, "path": "/engine/rinko-player", "req": "*" });
        let everywhere = [named(CRATES_IO, "^0.1.0"), named(GIT, "*"), named(CRATES_IO, "^0.1.0"), folder];
        assert_eq!(player_crate_places(&packages(&everywhere)), ["crates-io", "file:///engine/rinko-player", "https://example.com/engine"]);
        assert_eq!(check_player_crate(&packages(&everywhere)), Ok(()));

        let why: String = check_player_crate(&packages(&[named(CRATES_IO, "=99.1.0")])).unwrap_err();
        assert!(why.starts_with("This project needs a newer Rinko: it uses `rinko-player` 99.1.0, and this Rinko has "), "{why}");
    }

    #[test]
    fn a_folder_has_the_address_cargo_gives_it() {
        assert_eq!(folder_address("/home/me/100% #1"), "file:///home/me/100%25 %231");
        if cfg!(windows) {
            assert_eq!(folder_address(r"D:\my code\engine"), "file:///D:/my code/engine");
            assert_eq!(folder_address(r"\\server\code\engine"), "file://server/code/engine");
        }
    }

    #[test]
    fn a_package_from_git_stays_from_git() {
        assert_eq!(git_words("git+https://example.com/engine?rev=5b4d556#5b4d5561c9").unwrap(), "git = \"https://example.com/engine\", rev = \"5b4d556\"");
        assert_eq!(git_words("git+https://example.com/engine?branch=next%2Fone#5b4d").unwrap(), "git = \"https://example.com/engine\", branch = \"next/one\"");
        assert_eq!(git_words("git+https://example.com/engine#5b4d").unwrap(), "git = \"https://example.com/engine\"");
        assert_eq!(git_words(CRATES_IO), None);
    }
}
