//! The programs of a package: what cargo calls its targets.

use std::path::PathBuf;

use serde_json::Value;

use super::metadata::Options;

/// A crate that is a program: nothing else uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootCrate {
    /// As cargo calls it: `my-app`.
    pub name: String,
    pub kind: Kind,
    /// Where its source starts.
    pub source: PathBuf,
    pub package: String,
    /// The package's.
    pub folder: PathBuf,
    /// Whether it is built for its tests, with `cfg(test)`. One that is not
    /// has a `main` that runs.
    pub is_test: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Library,
    Program,
    Example,
    /// A file in `tests/`.
    Test,
}

impl RootCrate {
    /// `None`: a build script, a benchmark, or a crate with macros, whose code
    /// runs in the compiler.
    fn of(package: &Value, target: &Value, is_test: bool) -> Option<RootCrate> {
        let mut kinds = target["kind"].as_array()?.iter().filter_map(Value::as_str);
        let kind: Kind = kinds.find_map(|kind| match kind {
            "bin" => Some(Kind::Program),
            "example" => Some(Kind::Example),
            "test" => Some(Kind::Test),
            "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" => Some(Kind::Library),
            _ => None,
        })?;
        let text = |value: &Value| value.as_str().map(str::to_string);
        let folder: PathBuf = PathBuf::from(package["manifest_path"].as_str()?).parent()?.to_path_buf();
        Some(RootCrate { name: text(&target["name"])?, kind, source: target["src_path"].as_str()?.into(), package: text(&package["name"])?, folder, is_test })
    }

    /// As source names it: `my_app`.
    pub fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }
}

/// `features`: those cargo turned on. It leaves out a target that needs
/// others (`required-features`).
fn targets_of<'a>(package: &'a Value, features: &'a [String]) -> impl Iterator<Item = &'a Value> {
    let has = |feature: &Value| features.iter().any(|one| feature == one);
    package["targets"].as_array().into_iter().flatten().filter(move |target| target["required-features"].as_array().is_none_or(|needed| needed.iter().all(has)))
}

/// The program `options` names, or the package's only one.
pub fn program_to_run(package: &Value, features: &[String], options: &Options) -> Result<RootCrate, String> {
    let programs: Vec<RootCrate> = targets_of(package, features).filter_map(|target| RootCrate::of(package, target, false)).filter(|one| matches!(one.kind, Kind::Program | Kind::Example)).collect();
    let own: Vec<RootCrate> = programs.iter().filter(|one| one.kind == Kind::Program).cloned().collect();
    let wanted: Option<&str> = options.program.as_deref().or(package["default_run"].as_str());
    // As `cargo run`: an example runs only when it is asked for.
    match (wanted, if own.is_empty() { &programs } else { &own }.as_slice()) {
        (Some(name), _) => programs.iter().find(|one| one.name == name).cloned().ok_or_else(|| format!("no program is called `{name}`")),
        (None, [one]) => Ok(one.clone()),
        (None, []) => Err(format!("`{}` is a library, so there is no app to run.", package["name"].as_str().unwrap_or_default())),
        (None, all) => Err(format!("which program? {}", all.iter().map(|one| format!("`{}`", one.name)).collect::<Vec<_>>().join(", "))),
    }
}

/// What `cargo test` builds of a package, in its order, and the programs that
/// its files in `tests/` can start (`env!("CARGO_BIN_EXE_…")`).
///
/// One whose `Cargo.toml` says `test = false` has no tests.
pub fn programs_with_tests(package: &Value, features: &[String]) -> Vec<RootCrate> {
    let tested = targets_of(package, features).filter(|target| target["test"] == true).filter_map(|target| RootCrate::of(package, target, true));
    let mut all: Vec<RootCrate> = tested.collect();
    all.sort_by(|a, b| (a.kind as u8, &a.name).cmp(&(b.kind as u8, &b.name)));
    if all.iter().any(|one| one.kind == Kind::Test) {
        all.extend(targets_of(package, features).filter_map(|target| RootCrate::of(package, target, false)).filter(|one| one.kind == Kind::Program));
    }
    all
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn package() -> Value {
        let target = |name: &str, kind: &str, is_tested: bool| json!({ "name": name, "kind": [kind], "src_path": format!("/app/{name}.rs"), "test": is_tested });
        let targets = [target("zoo", "test", true), target("my-app", "bin", true), target("my_app", "lib", true), target("tool", "bin", false), target("ants", "test", true), target("build-script-build", "custom-build", false), target("show", "example", false)];
        json!({ "name": "my-app", "manifest_path": "/app/Cargo.toml", "targets": targets })
    }

    fn names_of(programs: Vec<RootCrate>) -> Vec<String> {
        programs.into_iter().map(|one| one.name).collect()
    }

    #[test]
    fn the_programs_with_tests_are_those_of_cargo() {
        let found: Vec<(String, Kind, bool)> = programs_with_tests(&package(), &[]).into_iter().map(|one| (one.name, one.kind, one.is_test)).collect();
        let tested = [("my_app", Kind::Library), ("my-app", Kind::Program), ("ants", Kind::Test), ("zoo", Kind::Test)].map(|(name, kind)| (name.to_string(), kind, true));
        let started = [("my-app", Kind::Program), ("tool", Kind::Program)].map(|(name, kind)| (name.to_string(), kind, false));
        assert_eq!(found, [&tested[..], &started[..]].concat());
    }

    #[test]
    fn a_target_waits_for_the_features_it_needs() {
        let mut package: Value = package();
        package["targets"][0]["required-features"] = json!(["animals"]);
        assert_eq!(names_of(programs_with_tests(&package, &[])), ["my_app", "my-app", "ants", "my-app", "tool"]);
        assert_eq!(names_of(programs_with_tests(&package, &["animals".to_string()])), ["my_app", "my-app", "ants", "zoo", "my-app", "tool"]);
    }

    #[test]
    fn a_program_is_chosen_by_name() {
        let named = |name: &str| program_to_run(&package(), &[], &Options { program: Some(name.to_string()), ..Options::default() });
        assert_eq!(named("show").unwrap().kind, Kind::Example);
        assert_eq!(named("ants").unwrap_err(), "no program is called `ants`");
        assert_eq!(program_to_run(&package(), &[], &Options::default()).unwrap_err(), "which program? `my-app`, `tool`");
    }
}
