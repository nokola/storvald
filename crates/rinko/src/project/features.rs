//! Which packages and features cargo builds for some packages of a workspace.
//!
//! Needed because `cargo metadata` always speaks of the whole workspace, and of
//! every platform: a feature that one package asks for, or a crate that only a
//! phone uses, is on for all of them there, and in `cargo test --package` it is
//! not.

use std::collections::BTreeSet;
use std::process::Command;

use rustc_hash::FxHashMap;
use serde_json::{Value, json};

use super::metadata::{Options, Purpose, cargo, output_of};

/// The features of each package that is built, by its name and version. Sorted:
/// where cargo names them first can change with any new package, and the same
/// features have to make the same player.
type Built = FxHashMap<(String, String), BTreeSet<String>>;

/// Takes out of cargo's answer what it does not build for the packages with
/// these ids. `features`: more that are asked for.
pub fn narrow(json: &mut Value, ids: &[String], options: &Options, features: &[String]) -> Result<(), String> {
    let names: FxHashMap<String, (String, String)> = json["packages"].as_array().into_iter().flatten().filter_map(name_of).collect();
    let mut command: Command = cargo("tree", options);
    command.args(["--prefix", "none", "--format", "{p}|{f}", "--edges", if options.purpose == Purpose::Test { "normal,build,dev" } else { "normal,build" }]);
    for (name, version) in ids.iter().filter_map(|id| names.get(id)) {
        command.args(["--package", &format!("{name}@{version}")]);
    }
    for feature in features {
        command.args(["--features", feature]);
    }
    let built: Built = built_in(&String::from_utf8_lossy(&output_of(&mut command)?));
    keep(json, &names, &built);
    Ok(())
}

fn name_of(package: &Value) -> Option<(String, (String, String))> {
    let text = |key: &str| package[key].as_str().map(str::to_string);
    Some((text("id")?, (text("name")?, text("version")?)))
}

/// `serde v1.0.228|default,std` and `app v0.1.0 (/app)|`, with ` (*)` behind
/// a package that is in the list twice. One that a build script uses too can
/// have other features there: all of them count.
fn built_in(tree: &str) -> Built {
    let mut built: Built = Built::default();
    for line in tree.lines() {
        let Some((package, features)) = line.rsplit_once('|') else { continue };
        let mut words = package.split(' ');
        let (Some(name), Some(version)) = (words.next(), words.next().and_then(|word| word.strip_prefix('v'))) else { continue };
        let features = features.trim_end_matches(" (*)").split(',').filter(|feature| !feature.is_empty());
        built.entry((name.to_string(), version.to_string())).or_default().extend(features.map(str::to_string));
    }
    built
}

fn keep(json: &mut Value, names: &FxHashMap<String, (String, String)>, built: &Built) {
    let of = |id: &Value| id.as_str().and_then(|id| names.get(id)).and_then(|name| built.get(name));
    for node in json["resolve"]["nodes"].as_array_mut().into_iter().flatten() {
        let Some(features) = of(&node["id"]) else { continue };
        node["features"] = json!(features);
        if let Some(uses) = node["deps"].as_array_mut() {
            uses.retain(|one| of(&one["pkg"]).is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_built_stays() {
        let package = |name: &str| json!({ "id": format!("id of {name}"), "name": name, "version": "1.0.0" });
        let node = |name: &str, uses: &[&str]| json!({ "id": format!("id of {name}"), "features": ["std", "slow"], "deps": uses.iter().map(|one| json!({ "pkg": format!("id of {one}") })).collect::<Vec<Value>>() });
        let mut json: Value = json!({ "packages": [package("app"), package("log"), package("tool"), package("rare")], "resolve": { "nodes": [node("app", &["log", "rare"]), node("tool", &["rare"])] } });
        let names = json["packages"].as_array().unwrap().iter().filter_map(name_of).collect();
        keep(&mut json, &names, &built_in("app v1.0.0 (/my app)|\nlog v1.0.0|std,kv\nlog v1.0.0|std (*)\n"));
        let nodes: &Value = &json["resolve"]["nodes"];
        assert_eq!(nodes[0], json!({ "id": "id of app", "features": [], "deps": [{ "pkg": "id of log" }] }));
        assert_eq!(nodes[1], node("tool", &["rare"]));
        assert!(built_in("log v1.0.0|std\nlog v1.0.0|kv,std (*)")[&("log".to_string(), "1.0.0".to_string())].iter().eq(["kv", "std"]));
    }
}
