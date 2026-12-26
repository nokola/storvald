//! Which package uses which, as `cargo metadata` says.

use std::path::{Path, PathBuf};

use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use super::metadata::Purpose;
use crate::player_source;

/// The crate with the program's connection to Rinko. Never live beside the
/// program it is compiled into: live code would find a second one, with no
/// connection.
pub const PLAYER_CRATE: &str = "rinko-player";

/// One package of `cargo metadata`.
pub struct Package<'a> {
    pub value: &'a Value,
    pub folder: PathBuf,
}

pub fn packages_by_id(json: &Value) -> FxHashMap<&str, Package<'_>> {
    let all = json["packages"].as_array().into_iter().flatten();
    all.filter_map(|value| {
        let folder: PathBuf = Path::new(value["manifest_path"].as_str()?).parent()?.to_path_buf();
        Some((value["id"].as_str()?, Package { value, folder }))
    })
    .collect()
}

/// As cargo's settings name a package: `serde_derive@1.0.228`.
pub fn name_and_version(package: &Value) -> String {
    format!("{}@{}", text(&package["name"]), text(&package["version"]))
}

pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// A crate that a package names.
pub struct Dependency<'a> {
    /// The name its code uses.
    pub name: String,
    pub id: &'a str,
    /// Only its tests use it (`[dev-dependencies]`).
    pub is_for_tests: bool,
}

/// Which package uses which.
pub struct Graph<'g, 'a> {
    pub json: &'a Value,
    pub packages: &'g FxHashMap<&'a str, Package<'a>>,
    /// The packages whose programs run.
    pub roots: &'g [&'a str],
    /// `Options::also_live`.
    pub also_live: &'g [String],
    pub purpose: Purpose,
}

impl<'a> Graph<'_, 'a> {
    /// What a package's code uses when it runs. With what only its tests use,
    /// where those run.
    pub fn dependencies(&self, id: &str) -> Vec<Dependency<'a>> {
        let has_tests: bool = self.purpose == Purpose::Test && self.roots.contains(&id);
        let mut found: Vec<Dependency<'a>> = Vec::new();
        for one in self.uses(id) {
            let kinds = || kinds_of(one);
            let is_for_tests: bool = !kinds().any(Value::is_null);
            if is_for_tests && !(has_tests && kinds().any(|kind| kind == "dev")) {
                continue;
            }
            found.extend(one["pkg"].as_str().map(|id| Dependency { name: text(&one["name"]), id, is_for_tests }));
        }
        found
    }

    /// What these use and is none of them: each once, whatever they call it.
    pub fn used_by(&self, packages: &[&'a str]) -> Vec<&'a str> {
        let mut found: Vec<&str> = Vec::new();
        for Dependency { id, .. } in packages.iter().flat_map(|id| self.dependencies(id)) {
            if !packages.contains(&id) && !found.contains(&id) {
                found.push(id);
            }
        }
        found
    }

    /// The roots and all they use, wherever it is from.
    pub fn whole_program(&self) -> Vec<&'a str> {
        self.with_all(self.roots.to_vec(), |_| true)
    }

    /// Those of them that are in a folder of this computer.
    pub fn program_here(&self) -> Vec<&'a str> {
        self.with_those_here(self.roots.to_vec())
    }

    /// What its build script uses.
    pub fn build_dependencies(&self, id: &str) -> Vec<&'a str> {
        self.uses(id).filter(|one| kinds_of(one).any(|kind| kind == "build")).filter_map(|one| one["pkg"].as_str()).collect()
    }

    /// The packages of this computer that the build scripts and macros of `packages`
    /// are made with. Not the packages whose they are.
    pub fn builds_with_here(&self, packages: &[&'a str]) -> Vec<&'a str> {
        let is_macro = |id: &str| self.packages[id].value["targets"].as_array().into_iter().flatten().any(|target| target["kind"][0] == "proc-macro");
        let runs_with = |id: &str| self.dependencies(id).into_iter().map(|one| one.id);
        let of_scripts = packages.iter().flat_map(|id| self.build_dependencies(id));
        let mut left: Vec<&str> = packages.iter().filter(|id| is_macro(id)).flat_map(|id| runs_with(id)).chain(of_scripts).collect();
        let mut found: Vec<&str> = Vec::new();
        while let Some(id) = left.pop() {
            if self.is_here(id) && !found.contains(&id) {
                found.push(id);
                left.extend(runs_with(id).chain(self.build_dependencies(id)));
            }
        }
        found
    }

    fn uses(&self, id: &str) -> impl Iterator<Item = &'a Value> {
        let mut nodes = self.json["resolve"]["nodes"].as_array().into_iter().flatten();
        let node: Option<&Value> = nodes.find(|node| node["id"].as_str() == Some(id));
        node.and_then(|node| node["deps"].as_array()).into_iter().flatten()
    }

    /// `from`, and all they use from a folder of this computer.
    fn with_those_here(&self, from: Vec<&'a str>) -> Vec<&'a str> {
        self.with_all(from, |id| self.is_here(id))
    }

    /// Whether the package is in a folder of this computer.
    fn is_here(&self, id: &str) -> bool {
        self.packages.get(id).is_some_and(|package| package.value["source"].is_null())
    }

    /// `from`, and all they use that `counts`.
    fn with_all(&self, from: Vec<&'a str>, counts: impl Fn(&str) -> bool) -> Vec<&'a str> {
        let mut found: Vec<&str> = from;
        let mut next: usize = 0;
        while next < found.len() {
            for Dependency { id, .. } in self.dependencies(found[next]) {
                if counts(id) && !found.contains(&id) {
                    found.push(id);
                }
            }
            next += 1;
        }
        found
    }

    /// The packages Rinko makes everything of: the roots, and what they use
    /// from a folder of this computer. But for what a `Cargo.toml` asks to have
    /// compiled, what itself runs live code, and all that those use: rustc's
    /// code calls rustc's code.
    ///
    /// Whatever that says, a root is live and so is one of `also_live` but for
    /// `PLAYER_CRATE`, with each package that uses one of them: the two have to mean
    /// the same crate.
    pub fn live_packages(&self) -> Vec<&'a str> {
        let rinko = |id: &str| &self.packages[id].value["metadata"]["rinko"];
        let lists = self.roots.iter().map(|root| &rinko(root)["compiled"]).chain([&self.json["metadata"]["rinko"]["compiled"]]);
        let asked: FxHashSet<String> = lists.flat_map(|list| list.as_array().into_iter().flatten()).map(text).collect();
        let name = |id: &str| text(&self.packages[id].value["name"]);
        let uses = |id: &'a str, is_it: &dyn Fn(&'a str) -> bool| self.with_those_here(vec![id]).into_iter().any(is_it);
        let uses_root = |id: &'a str| uses(id, &|one| self.roots.contains(&one));
        let uses_also_live = |id: &'a str| uses(id, &|one| name(one) != PLAYER_CRATE && self.also_live.contains(&name(one)));
        let is_asked = |id: &&'a str| (rinko(id)["run"].is_string() || name(id) == PLAYER_CRATE || asked.contains(&name(id))) && !uses_root(id);

        let all: Vec<&str> = self.program_here();
        let compiled: Vec<&str> = self.with_those_here(all.iter().copied().filter(is_asked).collect());
        all.into_iter().filter(|id| !compiled.contains(id) || uses_also_live(id)).collect()
    }

    /// Whether the package uses a `PLAYER_CRATE` that is not the one Rinko brings.
    ///
    /// Such a package can't be live. Cargo compiles it with Rinko's, which the player
    /// has. Live code is made for the one that it names: it would find none of its
    /// functions in the player, or others than it expects.
    pub fn uses_other_player_crate(&self, id: &str) -> bool {
        let used = self.dependencies(id).into_iter().map(|one| &self.packages[one.id]);
        used.filter(|one| one.value["name"] == PLAYER_CRATE).any(|one| !player_source::is_same(&text(&one.value["version"]), &one.folder))
    }
}

/// `null` for a dependency of the package's own code, `dev` or `build`.
fn kinds_of(dependency: &Value) -> impl Iterator<Item = &Value> {
    dependency["dep_kinds"].as_array().into_iter().flatten().map(|kind| &kind["kind"])
}

#[cfg(test)]
pub mod tests {
    use serde_json::json;

    use super::*;

    /// A package of cargo's answer, in the folder of its name.
    pub fn package(name: &str, kinds: &[&str]) -> Value {
        json!({ "id": name, "name": name, "version": "1.0.0", "source": null, "manifest_path": format!("/{name}/Cargo.toml"), "targets": kinds.iter().map(|kind| json!({ "kind": [kind] })).collect::<Vec<_>>() })
    }

    /// What it uses, by kind: `null`, `dev` or `build`.
    pub fn uses(id: &str, all: &[(&str, &[&str])]) -> Value {
        let kind = |kind: &str| if kind == "null" { Value::Null } else { json!(kind) };
        let named = all.iter().flat_map(|(of, names)| names.iter().map(|name| json!({ "name": name, "pkg": name, "dep_kinds": [{ "kind": kind(of) }] })));
        json!({ "id": id, "deps": named.collect::<Vec<_>>() })
    }

    /// `app` uses `parts`, and its tests `bench`, which uses `app` and `tool`.
    /// `parts` uses `tool` and `far`, which is from elsewhere.
    fn answer(app: Value) -> Value {
        let far: Value = json!({ "id": "far", "name": "far", "version": "1.0.0", "source": "registry", "manifest_path": "/far/Cargo.toml" });
        json!({
            "packages": [app, package("parts", &["lib"]), package("bench", &["lib"]), package("tool", &["lib"]), far],
            "resolve": { "nodes": [uses("app", &[("null", &["parts"]), ("dev", &["bench"])]), uses("parts", &[("null", &["tool", "far"])]), uses("bench", &[("null", &["app", "tool"])]), uses("tool", &[]), uses("far", &[])] },
        })
    }

    fn live(answer: &Value, purpose: Purpose) -> Vec<&str> {
        live_with(&[], answer, purpose)
    }

    fn live_with<'a>(also_live: &[&str], answer: &'a Value, purpose: Purpose) -> Vec<&'a str> {
        let also_live: Vec<String> = also_live.iter().map(ToString::to_string).collect();
        let mut found: Vec<&str> = Graph { json: answer, packages: &packages_by_id(answer), roots: &["app"], also_live: &also_live, purpose }.live_packages();
        found.sort_unstable();
        found
    }

    #[test]
    fn packages_from_here_are_live_and_tests_have_more() {
        let answer: Value = answer(package("app", &["lib"]));
        assert_eq!(live(&answer, Purpose::Run), ["app", "parts", "tool"]);
        assert_eq!(live(&answer, Purpose::Test), ["app", "bench", "parts", "tool"]);
    }

    /// Compiled code can't call live code.
    /// Red when it is there twice: cargo builds no player then.
    #[test]
    fn a_package_with_two_names_is_used_once() {
        let used = |name: &str| json!({ "name": name, "pkg": "far", "dep_kinds": [{ "kind": null }] });
        let mut answer: Value = answer(package("app", &["lib"]));
        let nodes = answer["resolve"]["nodes"].as_array_mut().unwrap();
        nodes.iter_mut().filter(|node| node["id"] == "app").for_each(|node| node["deps"].as_array_mut().unwrap().push(used("far_by_another_name")));
        let graph = Graph { json: &answer, packages: &packages_by_id(&answer), roots: &["app"], also_live: &[], purpose: Purpose::Run };
        assert_eq!(graph.used_by(&graph.live_packages()), ["far"]);
    }

    #[test]
    fn what_a_compiled_package_uses_is_compiled_but_never_the_program() {
        let mut app: Value = package("app", &["lib"]);
        app["metadata"] = json!({ "rinko": { "compiled": ["parts", "bench"] } });
        let answer: Value = answer(app);
        assert_eq!(live(&answer, Purpose::Run), ["app"]);
        assert_eq!(live(&answer, Purpose::Test), ["app", "bench"]);
    }

    /// `app` has a build script, made with `words`, and uses `names`, a macro made
    /// with `tool`. `words` has a build script of its own, made with `tool` too.
    #[test]
    fn what_scripts_and_macros_are_made_with_is_found() {
        let answer: Value = json!({
            "packages": [package("app", &["bin", "custom-build"]), package("names", &["proc-macro"]), package("words", &["lib", "custom-build"]), package("tool", &["lib"]), package("parts", &["lib"])],
            "resolve": { "nodes": [uses("app", &[("null", &["names", "parts"]), ("build", &["words"])]), uses("names", &[("null", &["tool"])]), uses("words", &[("build", &["tool"])])] },
        });
        let builds_with = |packages: &[&'static str]| {
            let mut found: Vec<&str> = Graph { json: &answer, packages: &packages_by_id(&answer), roots: &["app"], also_live: &[], purpose: Purpose::Run }.builds_with_here(packages);
            found.sort_unstable();
            found.join(" ")
        };
        assert_eq!([builds_with(&["app"]), builds_with(&["names"]), builds_with(&["parts"])], ["tool words", "tool", ""]);
    }

    /// `parts` runs live code, and uses `tool` and `rinko-player`.
    #[test]
    fn a_package_that_went_live_has_those_live_that_use_it_and_no_others() {
        let mut parts: Value = package("parts", &["lib"]);
        parts["metadata"] = json!({ "rinko": { "run": "run" } });
        let answer: Value = json!({
            "packages": [package("app", &["bin"]), parts, package("tool", &["lib"]), package(PLAYER_CRATE, &["lib"])],
            "resolve": { "nodes": [uses("app", &[("null", &["parts", "tool"])]), uses("parts", &[("null", &["tool", PLAYER_CRATE])])] },
        });
        assert_eq!(live(&answer, Purpose::Run), ["app"]);
        assert_eq!(live_with(&["parts"], &answer, Purpose::Run), ["app", "parts"]);
        assert_eq!(live_with(&["tool"], &answer, Purpose::Run), ["app", "parts", "tool"]);
        assert_eq!(live_with(&[PLAYER_CRATE], &answer, Purpose::Run), ["app"]);
    }

    /// Red when `parts` goes live with a `rinko-player` that the player does not have:
    /// the program ends at its start.
    #[test]
    fn a_package_with_another_player_crate_is_known() {
        let own: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name(PLAYER_CRATE);
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-other-player-{}", std::process::id()));
        player_source::write(&folder).unwrap();
        let has_other = |version: &str, folder: &Path| {
            let mut player: Value = package(PLAYER_CRATE, &["lib"]);
            (player["version"], player["manifest_path"]) = (json!(version), json!(folder.join("Cargo.toml")));
            let answer: Value = json!({ "packages": [package("parts", &["lib"]), package("tool", &["lib"]), player], "resolve": { "nodes": [uses("parts", &[("null", &["tool", PLAYER_CRATE])])] } });
            let packages = packages_by_id(&answer);
            let graph = Graph { json: &answer, packages: &packages, roots: &["parts"], also_live: &[], purpose: Purpose::Run };
            ["parts", "tool"].map(|id| graph.uses_other_player_crate(id))
        };
        let version: &str = player_source::version();
        assert_eq!([has_other(version, &own), has_other(version, &folder), has_other("0.1.1", &own)], [[false, false], [false, false], [true, false]]);
        std::fs::write(folder.join("src/connection.rs"), "").unwrap();
        assert_eq!(has_other(version, &folder), [true, false]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
