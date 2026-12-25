//! Which program of a project can run live (`live_run`), and where Rinko is,
//! the program that runs it and is asked about it (`storvald live`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::ai_files::path_text;
use crate::cannot::cannot;
use crate::claude_code::{ProgramStart, left_out_of, own_variables};
use crate::own_build::{is_storvalds_sources, path_with_rust};
use crate::programs::without_window;

/// The first word of each call of Rinko (`rinko_command`).
///
/// Needed because it may be inside the program that is called, as it is in
/// Storvald: `storvald rinko run`. A `rinko` of its own passes over the word.
pub const RINKO: &str = "rinko";

/// What a Storvald without Rinko says when it is to do `what`.
pub fn no_rinko(what: &str) -> String {
    cannot(what, "This Storvald was built without Rinko. Build it again with `cargo build --release -p storvald`.")
}

/// The environment variable with the file of a `rinko` to use before any
/// other: for a person who works on Rinko.
pub const RINKO_VARIABLE: &str = "STORVALD_RINKO";

/// The environment variable with the file of the Rinko that runs this program
/// live, for one that has none in it (`player::RINKO` of `crates/rinko`).
const RUNS_THIS: &str = "RINKO";

/// A program of a Rust project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveProgram {
    /// The folder of its package.
    pub folder: PathBuf,
    /// What cargo calls it (`--bin`).
    pub name: String,
}

/// The programs of a project, any of which can run live.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LivePrograms {
    pub all: Vec<LiveProgram>,
    /// The one the project itself says is run.
    named: Option<LiveProgram>,
}

impl LivePrograms {
    /// Those of the project in `folder`, with all packages of its workspace. For
    /// a folder with no `Cargo.toml`, those of each project one folder down: the
    /// Rust of an app can lie beside its other parts.
    ///
    /// A project says which is run by its package's `default-run`, or in the
    /// `Cargo.toml` of its workspace:
    ///
    /// ```toml
    /// [workspace.metadata.rinko]
    /// program = "storvald"
    /// ```
    pub fn of(folder: &Path) -> LivePrograms {
        if let Some(manifest) = manifest_in(folder) {
            return LivePrograms::of_project(folder, &manifest);
        }
        let below = projects_below(folder).into_iter().filter_map(|folder| Some(LivePrograms::of_project(&folder, &manifest_in(&folder)?)));
        below.filter(|found| !found.all.is_empty()).reduce(|before, next| LivePrograms { all: [before.all, next.all].concat(), named: None }).unwrap_or_default()
    }

    fn of_project(folder: &Path, manifest: &Table) -> LivePrograms {
        let members = member_folders(folder, manifest).into_iter().filter(|member| member != folder).filter_map(|member| manifest_in(&member).map(|manifest| (member, manifest)));
        let own = std::iter::once((folder.to_path_buf(), manifest.clone()));
        let packages: Vec<(PathBuf, Table, Vec<LiveProgram>)> = own.chain(members).map(|(folder, manifest)| (programs_of(&folder, &manifest), folder, manifest)).map(|(programs, folder, manifest)| (folder, manifest, programs)).filter(|(.., programs)| !programs.is_empty()).collect();
        let mut all = packages.iter().flat_map(|(.., programs)| programs);
        let named: Option<&LiveProgram> = match (program_named_in(manifest), packages.as_slice()) {
            (Some(name), _) => all.find(|program| program.name == name),
            // Of a workspace with a package of its own, that one is run.
            (None, [(first, manifest, programs), others @ ..]) if others.is_empty() || first == folder => the_one_to_run(manifest, programs),
            (None, _) => None,
        };
        LivePrograms { named: named.cloned(), all: packages.iter().flat_map(|(.., programs)| programs.clone()).collect() }
    }

    /// The one to run: the one the person `picked`, else the one the project says,
    /// else the only one. `None`: the person has to pick one, or there is none.
    pub fn to_run<'a>(&'a self, picked: Option<&'a LiveProgram>) -> Option<&'a LiveProgram> {
        let only: Option<&LiveProgram> = if let [only] = self.all.as_slice() { Some(only) } else { None };
        picked.filter(|picked| self.all.contains(picked)).or(self.named.as_ref()).or(only)
    }

    /// What the person reads for each of `all`: its name, and where two have the
    /// same, the folder it is in too.
    pub fn labels(&self, project: &Path) -> Vec<String> {
        let label = |program: &LiveProgram| {
            let is_alone: bool = self.all.iter().filter(|other| other.name == program.name).count() == 1;
            let folder: String = path_text(program.folder.strip_prefix(project).unwrap_or(&program.folder));
            if is_alone || folder.is_empty() { program.name.clone() } else { format!("{} ({folder})", program.name) }
        };
        self.all.iter().map(label).collect()
    }
}

/// The folders in `folder` with a `Cargo.toml`, by name.
fn projects_below(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok);
    let is_left_out = |name: &str| name.starts_with('.') || ["target", "node_modules"].contains(&name);
    let mut found: Vec<PathBuf> = entries.filter(|entry| !is_left_out(&entry.file_name().to_string_lossy())).map(|entry| entry.path()).filter(|path| path.join("Cargo.toml").is_file()).collect();
    found.sort();
    found
}

impl LiveProgram {
    /// Whether a change of the file `key`, from the project's folder, may make
    /// other programs of its own (`LivePrograms::of`).
    pub fn is_told_by(key: &str) -> bool {
        key == "Cargo.toml" || key.ends_with("/Cargo.toml") || format!("/{key}").ends_with("/src/main.rs") || format!("/{key}").contains("/src/bin/")
    }

    /// Whether a save of the file `key`, from the project's folder, shows only
    /// after a build: it is source, or lies where source and what it takes in do.
    ///
    /// Needed because a program writes files beside its source too, and a save of
    /// those is none of the person's.
    pub fn is_made_of(&self, key: &str) -> bool {
        let key: String = format!("/{key}");
        if ["/target/", "/tests/", "/examples/", "/benches/", "/."].iter().any(|part| key.contains(part)) {
            return false;
        }
        if key.ends_with(".gogo") {
            return !self.shows_saved_pages();
        }
        key.ends_with(".rs") || key.ends_with("/Cargo.toml") || ["/src/", "/ui/", "/assets/"].iter().any(|part| key.contains(part))
    }

    /// Whether the program follows its pages' files itself, with TurboDot's feature
    /// `hot-reload`.
    fn shows_saved_pages(&self) -> bool {
        let features = manifest_in(&self.folder).and_then(|manifest| manifest.get("dependencies")?.get("turbodot")?.get("features")?.as_array().cloned());
        features.is_some_and(|features| features.iter().any(|feature| feature.as_str() == Some("hot-reload")))
    }
}

/// A program cargo builds from a package, by its name and its first file.
struct Built {
    name: String,
    file: PathBuf,
}

fn manifest_in(folder: &Path) -> Option<Table> {
    std::fs::read_to_string(folder.join("Cargo.toml")).ok()?.parse().ok()
}

/// The programs of the package in `folder`: those its `Cargo.toml` names, and
/// those cargo finds by their places (`src/main.rs`, `src/bin`).
fn programs_of(folder: &Path, manifest: &Table) -> Vec<LiveProgram> {
    built_from(folder, manifest).into_iter().map(|Built { name, .. }| LiveProgram { folder: folder.to_path_buf(), name }).collect()
}

fn built_from(folder: &Path, manifest: &Table) -> Vec<Built> {
    let Some(package) = manifest.get("package").and_then(Value::as_table) else { return Vec::new() };
    let package_name: &str = package.get("name").and_then(Value::as_str).unwrap_or_default();
    let main: PathBuf = folder.join("src").join("main.rs");
    // As cargo finds the file of one that names none.
    let file_of = |name: &str| if name == package_name && main.is_file() { main.clone() } else { folder.join("src").join("bin").join(format!("{name}.rs")) };
    let named = manifest.get("bin").and_then(Value::as_array).into_iter().flatten().map(|program| {
        let name: &str = program.get("name").and_then(Value::as_str).unwrap_or(package_name);
        let file: PathBuf = program.get("path").and_then(Value::as_str).map_or_else(|| file_of(name), |path| folder.join(path));
        Built { name: name.to_string(), file }
    });
    let mut programs: Vec<Built> = named.collect();
    if package.get("autobins").and_then(Value::as_bool) == Some(false) {
        return programs;
    }
    let mut found: Vec<Built> = if main.is_file() { vec![Built { name: package_name.to_string(), file: main }] } else { Vec::new() };
    let in_bin = std::fs::read_dir(folder.join("src").join("bin")).into_iter().flatten().filter_map(Result::ok);
    found.extend(in_bin.filter_map(|entry| {
        let path: PathBuf = entry.path();
        let file: PathBuf = if path.is_dir() { path.join("main.rs") } else { path.clone() };
        let is_program: bool = file.extension().is_some_and(|ending| ending == "rs") && file.is_file();
        is_program.then(|| Built { name: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), file })
    }));
    let is_new = |one: &Built| !programs.iter().any(|named| named.name == one.name || named.file == one.file);
    found.retain(is_new);
    programs.append(&mut found);
    programs
}

/// Which of the `programs` of a package `cargo run` runs: its `default-run`, or
/// the only one.
fn the_one_to_run<'a>(manifest: &Table, programs: &'a [LiveProgram]) -> Option<&'a LiveProgram> {
    let default: Option<&str> = manifest.get("package").and_then(|package| package.get("default-run")).and_then(Value::as_str);
    match (default, programs) {
        (Some(name), _) => programs.iter().find(|program| program.name == name),
        (None, [only]) => Some(only),
        (None, _) => None,
    }
}

/// The program that the `Cargo.toml` of a workspace says is run live.
fn program_named_in(manifest: &Table) -> Option<&str> {
    manifest.get("workspace")?.get("metadata")?.get("rinko")?.get("program")?.as_str()
}

/// The folders of the workspace's packages: `crates/game`, and for `crates/*`
/// each folder in `crates`.
///
/// Gotcha: a `*` anywhere else in a path finds nothing.
fn member_folders(folder: &Path, manifest: &Table) -> Vec<PathBuf> {
    let Some(workspace) = manifest.get("workspace") else { return Vec::new() };
    let paths = |key: &str| -> Vec<&str> { workspace.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect() };
    let mut members: Vec<PathBuf> = Vec::new();
    for path in paths("members") {
        match path.strip_suffix("/*") {
            Some(over) => members.extend(std::fs::read_dir(folder.join(over)).into_iter().flatten().filter_map(Result::ok).map(|entry| entry.path())),
            None => members.push(folder.join(path)),
        }
    }
    let left_out: Vec<PathBuf> = paths("exclude").into_iter().map(|path| folder.join(path)).collect();
    members.retain(|member| !left_out.contains(member));
    members
}

/// The command that asks the program that runs live in the folder it is called
/// in, or runs that project's tests.
pub const LIVE: &str = "live";

/// How `live` is written, for a call that is not.
pub const LIVE_USAGE: &str = "storvald live \"<words>\", such as \"status\", \"press save, wait 0.5, page\" or \"test\"";

/// What Rinko answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub said: String,
    /// Why nothing was asked: no program runs live there.
    pub trouble: String,
    /// What was asked for is done.
    pub is_done: bool,
}

/// Hands `words` to `rinko ask`, in the folder this command works in, or runs
/// the tests there: `test`, or `test <part of a name>`. `own_rinko`: this
/// program, when it has Rinko in it.
///
/// Returns why Rinko could not be asked.
pub fn ask_live(words: &[String], own_rinko: Option<&Path>) -> Result<Answered, String> {
    let rinko: PathBuf = find_rinko(RinkoPlaces { this_program: own_rinko, own_sources: None }).ok_or_else(|| no_rinko("ask your app"))?;
    let words: Vec<String> = words_for_rinko(words);
    let here: PathBuf = folder_to_ask(Path::new("."));
    let folder: PathBuf = if words[0] == "test" { folder_to_test(here) } else { here };
    let mut command: Command = rinko_command(&rinko, &words.iter().map(String::as_str).collect::<Vec<&str>>(), folder);
    command.stdin(Stdio::null());
    without_window(&mut command);
    let output = command.output().map_err(|why| format!("{}: {why}", rinko.display()))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok(Answered { said: text(&output.stdout), trouble: text(&output.stderr), is_done: output.status.success() })
}

/// Where Rinko is asked from `here`: the only project one folder down, where
/// `here` is in none.
fn folder_to_ask(here: &Path) -> PathBuf {
    let is_in_project: bool = std::path::absolute(here).is_ok_and(|here| here.ancestors().any(|above| above.join("Cargo.toml").is_file()));
    match projects_below(here).as_slice() {
        [only] if !is_in_project => only.clone(),
        _ => here.to_path_buf(),
    }
}

/// Where the tests run for a call in `here`: in the package of the program that
/// is run live, where `here` is in a workspace and in none of its packages.
///
/// Needed because Rinko tests all of a workspace there, as cargo does.
fn folder_to_test(here: PathBuf) -> PathBuf {
    let project: Option<PathBuf> = std::path::absolute(&here).ok().and_then(|here| here.ancestors().find(|above| above.join("Cargo.toml").is_file()).map(Path::to_path_buf));
    let workspace: Option<PathBuf> = project.filter(|folder| manifest_in(folder).is_some_and(|manifest| !manifest.contains_key("package")));
    workspace.and_then(|folder| LivePrograms::of(&folder).to_run(None).map(|program| program.folder.clone())).unwrap_or(here)
}

fn words_for_rinko(words: &[String]) -> Vec<String> {
    let each_word: Vec<&str> = words.iter().flat_map(|part| part.split_whitespace()).collect();
    match each_word.split_first() {
        Some((&"test", part_of_name)) => ["test", "--once", "--all-live"].iter().chain(part_of_name).map(ToString::to_string).collect(),
        _ => std::iter::once("ask".to_string()).chain(words.iter().cloned()).collect(),
    }
}

/// The command that has Rinko do what `words` say (`["test", "--talk", …]`) in
/// `folder`, with its input and what it says in this program's hands. The one
/// place that starts Rinko.
///
/// `rinko`: the program it is in (`find_rinko`).
pub fn rinko_command(rinko: &Path, words: &[&str], folder: PathBuf) -> Command {
    let args: Vec<String> = [RINKO].iter().chain(words).map(ToString::to_string).collect();
    let mut command: Command = ProgramStart { program: rinko.to_path_buf(), args, folder, left_out: left_out_of(own_variables()) }.command();
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(path) = path_with_rust() {
        command.env("PATH", path);
    }
    command
}

/// Where a Rinko may be, beside the places that every Storvald knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct RinkoPlaces<'a> {
    /// This program, when it has Rinko in it.
    pub this_program: Option<&'a Path>,
    /// The folder of Storvald's own sources, while they are open as a project.
    pub own_sources: Option<&'a Path>,
}

/// The program that Rinko is in, by its file (`rinko_command`).
///
/// The first there is: the one `RINKO_VARIABLE` names, this program, the one that
/// runs this program live, a `rinko` built in Storvald's own sources (those that
/// are open, or those this program was built in), one beside this program.
pub fn find_rinko(places: RinkoPlaces<'_>) -> Option<PathBuf> {
    const PROGRAM: &str = if cfg!(windows) { "rinko.exe" } else { "rinko" };
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let this: PathBuf = std::env::current_exe().unwrap_or_default();
    let sources: Option<&Path> = places.own_sources.or_else(|| this.ancestors().find(|folder| is_storvalds_sources(folder)));
    let built: Option<PathBuf> = sources.map(|sources| sources.join("target").join("release").join(PROGRAM));
    let all: [Option<PathBuf>; 5] = [variable(RINKO_VARIABLE), places.this_program.map(Path::to_path_buf), variable(RUNS_THIS), built, Some(this.with_file_name(PROGRAM))];
    all.into_iter().flatten().find(|file| file.is_file())
}

/// Deletes the Rinkos that a Storvald before this one downloaded into its data
/// folder `data`: `rinko/12/rinko.exe`.
pub fn delete_downloaded(data: &Path) {
    // An error: there are none, or an older Storvald runs one. The next start
    // tries again.
    let _ = std::fs::remove_dir_all(data.join("rinko"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when the pane asks for a press after a save that changes nothing in the
    /// program, or after one of a build's own.
    #[test]
    fn a_program_is_made_of_its_source_and_what_lies_there() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_made_of_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = LiveProgram { folder: folder.clone(), name: "moon".to_string() };
        let made_of = |keys: &[&str]| keys.iter().map(|key| program.is_made_of(key)).collect::<Vec<bool>>();
        assert_eq!(made_of(&["src/main.rs", "crates/sky/src/lib.rs", "Cargo.toml", "assets/moon.png", "build.rs", "ui/menu.gogo"]), [true; 6]);
        assert_eq!(made_of(&["README.md", "score.txt", "target/debug/build/moon/out/pages.rs", "tests/all.rs", ".storvald/run.txt", "Cargo.lock"]), [false; 6]);
        std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"moon\"\n[dependencies]\nturbodot = { version = \"0.7\", features = [\"hot-reload\"] }\n").unwrap();
        assert_eq!(made_of(&["ui/menu.gogo", "src/main.rs"]), [false, true], "it shows a saved page itself");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A folder of its own for the test `name`, with `files`: a path and a text
    /// each.
    fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_live_program_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for (path, text) in files {
            let file: PathBuf = folder.join(path);
            std::fs::create_dir_all(file.parent().expect("a file is in a folder")).expect("the folder can be made");
            std::fs::write(file, text).expect("the file can be written");
        }
        folder
    }

    /// Which program runs when the person has picked none: its package's folder in
    /// the project, and its name.
    fn program_in(name: &str, files: &[(&str, &str)]) -> Option<(String, String)> {
        let folder: PathBuf = project(name, files);
        let programs: LivePrograms = LivePrograms::of(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        programs.to_run(None).map(|program| (path_text(program.folder.strip_prefix(&folder).expect("in the project")), program.name.clone()))
    }

    /// What the person picks one of.
    fn labels_in(name: &str, files: &[(&str, &str)]) -> Vec<String> {
        let folder: PathBuf = project(name, files);
        let labels: Vec<String> = LivePrograms::of(&folder).labels(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        labels
    }

    fn found(folder: &str, name: &str) -> Option<(String, String)> {
        Some((folder.to_string(), name.to_string()))
    }

    const GAME: (&str, &str) = ("Cargo.toml", "[package]\nname = \"game\"\n");

    #[test]
    fn a_package_has_the_program_cargo_runs() {
        assert_eq!(program_in("main", &[GAME, ("src/main.rs", "")]), found("", "game"));
        assert_eq!(program_in("library", &[GAME, ("src/lib.rs", "")]), None);
        assert_eq!(program_in("no_rust", &[("index.html", "")]), None);
        assert_eq!(program_in("two", &[GAME, ("src/main.rs", ""), ("src/bin/editor/main.rs", "")]), None);
        assert_eq!(program_in("default", &[("Cargo.toml", "[package]\nname = \"game\"\ndefault-run = \"editor\"\n"), ("src/main.rs", ""), ("src/bin/editor.rs", "")]), found("", "editor"));
        assert_eq!(program_in("named", &[("Cargo.toml", "[package]\nname = \"game\"\n[[bin]]\nname = \"moon\"\npath = \"src/main.rs\"\n"), ("src/main.rs", "")]), found("", "moon"));
    }

    #[test]
    fn a_workspace_has_the_program_of_its_only_package_with_one() {
        const WORKSPACE: (&str, &str) = ("Cargo.toml", "[workspace]\nmembers = [\n    \"app\", # the game\n    \"crates/*\",\n]\nexclude = [\"crates/old\"]\n");
        let app = [WORKSPACE, ("app/Cargo.toml", GAME.1), ("app/src/main.rs", ""), ("crates/rules/Cargo.toml", "[package]\nname = \"rules\"\n"), ("crates/rules/src/lib.rs", ""), ("crates/old/Cargo.toml", GAME.1), ("crates/old/src/main.rs", "")];
        assert_eq!(program_in("workspace", &app), found("app", "game"));
        let two: Vec<(&str, &str)> = app.into_iter().chain([("crates/tool/Cargo.toml", "[package]\nname = \"tool\"\n"), ("crates/tool/src/main.rs", "")]).collect();
        assert_eq!(program_in("two_members", &two), None);
        let named = |program: &str| {
            let workspace: String = format!("{}\n[workspace.metadata.rinko]\nprogram = \"{program}\"\n", WORKSPACE.1);
            let files: Vec<(&str, &str)> = [(WORKSPACE.0, workspace.as_str())].into_iter().chain(two[1..].iter().copied()).collect();
            program_in(&format!("named_{program}"), &files)
        };
        assert_eq!((named("tool"), named("gone")), (found("crates/tool", "tool"), None));
        assert_eq!(labels_in("two_labels", &two), ["game", "tool"]);
        // A package of the workspace's own is the one that is run.
        let with_own: Vec<(&str, &str)> = [("Cargo.toml", "[package]\nname = \"moon\"\n[workspace]\nmembers = [\"tool\"]\n"), ("src/main.rs", ""), ("tool/Cargo.toml", "[package]\nname = \"tool\"\n"), ("tool/src/main.rs", "")].into();
        assert_eq!((program_in("own_first", &with_own), labels_in("own_labels", &with_own)), (found("", "moon"), vec!["moon".to_string(), "tool".to_string()]));
    }

    /// Red when the folder over a Rust project shows nothing to run, or what cargo
    /// built is taken for a project.
    #[test]
    fn a_project_one_folder_down_has_the_programs() {
        let game = [("web/index.html", ""), ("rust/Cargo.toml", GAME.1), ("rust/src/main.rs", ""), ("target/Cargo.toml", GAME.1), ("target/src/main.rs", ""), (".git/Cargo.toml", GAME.1), (".git/src/main.rs", "")];
        assert_eq!(program_in("below", &game), found("rust", "game"));
        let two: Vec<(&str, &str)> = game.into_iter().chain([("server/Cargo.toml", GAME.1), ("server/src/main.rs", ""), ("rules/Cargo.toml", "[package]\nname = \"rules\"\n"), ("rules/src/lib.rs", "")]).collect();
        assert_eq!((program_in("two_below", &two), labels_in("two_below_labels", &two)), (None, vec!["game (rust)".to_string(), "game (server)".to_string()]));
        let deeper = [("apps/moon/Cargo.toml", GAME.1), ("apps/moon/src/main.rs", "")];
        assert_eq!(program_in("deeper", &deeper), None);

        let folder: PathBuf = project("asked", &two[..3]);
        assert_eq!([&folder, &folder.join("rust"), &folder.join("rust/src")].map(|here| folder_to_ask(here)), [folder.join("rust"), folder.join("rust"), folder.join("rust/src")]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Red when a pick is forgotten, or one that is gone since is run.
    #[test]
    fn the_persons_pick_comes_first() {
        let program = |name: &str| LiveProgram { folder: PathBuf::from("app"), name: name.to_string() };
        let programs = LivePrograms { all: vec![program("game"), program("editor")], named: Some(program("game")) };
        assert_eq!([None, Some(&program("editor")), Some(&program("gone"))].map(|picked| programs.to_run(picked).cloned()), [Some(program("game")), Some(program("editor")), Some(program("game"))]);
        assert_eq!(LivePrograms { named: None, ..programs }.to_run(None), None);
    }

    #[test]
    fn tests_run_without_a_program_to_ask() {
        let arguments = |words: &[&str]| words_for_rinko(&words.iter().map(|word| word.to_string()).collect::<Vec<String>>());
        assert_eq!(arguments(&["test"]), ["test", "--once", "--all-live"]);
        assert_eq!(arguments(&["test save"]), ["test", "--once", "--all-live", "save"]);
        assert_eq!(arguments(&["test", "save"]), ["test", "--once", "--all-live", "save"]);
        assert_eq!(arguments(&["press test, page"]), ["ask", "press test, page"]);
    }

    /// Red when a call in the folder of a workspace runs the tests of all that is
    /// in there.
    #[test]
    fn the_program_that_runs_live_is_tested() {
        let folder: PathBuf = project("tested", &[("Cargo.toml", "[workspace]\nmembers = [\"app\", \"rules\"]\n"), ("app/Cargo.toml", GAME.1), ("app/src/main.rs", ""), ("rules/Cargo.toml", "[package]\nname = \"rules\"\n"), ("rules/src/lib.rs", ""), ("docs/a.md", "")]);
        let tested = |here: &str| folder_to_test(folder.join(here));
        assert_eq!(["", "docs", "app", "rules", "rules/src"].map(tested), ["app", "app", "app", "rules", "rules/src"].map(|of| folder.join(of)));
        let _ = std::fs::remove_dir_all(&folder);
        let library: PathBuf = project("tested_library", &[("Cargo.toml", "[workspace]\nmembers = [\"rules\"]\n"), ("rules/Cargo.toml", "[package]\nname = \"rules\"\n"), ("rules/src/lib.rs", "")]);
        assert_eq!(folder_to_test(library.clone()), library, "no program runs live there");
        let _ = std::fs::remove_dir_all(&library);
    }

    #[test]
    fn a_manifest_and_a_main_tell_of_the_program() {
        assert!(["Cargo.toml", "app/Cargo.toml", "src/main.rs", "app/src/main.rs", "src/bin/a.rs"].into_iter().all(LiveProgram::is_told_by));
        assert!(!["src/lib.rs", "src/domain.rs", "Cargo.lock", "assets/bin/a.rs"].into_iter().any(LiveProgram::is_told_by));
    }
}
