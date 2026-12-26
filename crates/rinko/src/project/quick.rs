//! Which packages cargo builds without optimizing them.

use rustc_hash::FxHashSet;

use super::graph::{Graph, name_and_version};
use super::own_tables::OwnTables;

/// Packages whose build needs no `opt-level`, as `serde_derive@1.0.228`: they
/// are done sooner without, and are not in the program.
///
/// cargo builds a package's crate and its build script with one level, and
/// tells the script which. So what both builds have must have the same level
/// in both, or cargo builds it, or runs the script, again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quick {
    /// In the player's build.
    pub for_player: Vec<String>,
    /// In the build of the project's own scripts and macros.
    pub for_scripts: Vec<String>,
    /// Those that this second build does optimize, a little: a script works
    /// with them again at each save of a file it reads. They ask for it with
    /// `optimize_in_build_scripts = true` in `[package.metadata.rinko]`.
    pub for_saves: Vec<String>,
}

impl Quick {
    /// Not those that a person has a table for: there they say how.
    pub fn of(graph: &Graph<'_, '_>, live: &[&str], own: &OwnTables) -> Quick {
        let packages = graph.packages;
        let has = |id: &str, kind: &str| packages.get(id).is_some_and(|package| package.value["targets"].as_array().into_iter().flatten().any(|target| target["kind"][0] == kind));
        // All that `from` uses, with itself.
        let closure = |from: Vec<String>, uses: &dyn Fn(&str) -> Vec<String>| {
            let mut seen: FxHashSet<String> = from.iter().cloned().collect();
            let mut left: Vec<String> = from;
            while let Some(id) = left.pop() {
                left.extend(uses(&id).into_iter().filter(|id| seen.insert(id.clone())));
            }
            seen
        };
        let runs_with = |id: &str| graph.dependencies(id).into_iter().map(|one| one.id.to_string()).collect::<Vec<_>>();
        let is_built_with = |id: &str| graph.build_dependencies(id).into_iter().map(str::to_string).collect::<Vec<_>>();
        let live: Vec<String> = live.iter().map(|id| id.to_string()).collect();
        // What macros are made of runs in rustc.
        let program: FxHashSet<String> = closure(live.clone(), &|id| runs_with(id).into_iter().filter(|id| !has(id, "proc-macro")).collect());
        let players: Vec<String> = program.iter().filter(|id| !live.contains(id)).cloned().collect();
        let builds_player: FxHashSet<String> = closure(
            players.iter().flat_map(|id| is_built_with(id).into_iter().chain(runs_with(id).into_iter().filter(|id| has(id, "proc-macro")))).collect(),
            &|id| [runs_with(id), is_built_with(id)].concat(),
        );
        let named = |is_quick: &dyn Fn(&str) -> bool| {
            let mut names: Vec<String> = packages.iter().filter(|(id, _)| is_quick(id)).map(|(_, package)| name_and_version(package.value)).filter(|name| own.name_of(name).is_none()).collect();
            names.sort();
            names
        };
        let is_shared = |id: &str| builds_player.contains(id) || has(id, "custom-build");
        let is_for_saves = |id: &str| packages[id].value["metadata"]["rinko"]["optimize_in_build_scripts"] == true && !is_shared(id);
        Quick {
            for_player: named(&|id| builds_player.contains(id) && !program.contains(id)),
            for_scripts: named(&|id| !is_for_saves(id) && (!program.contains(id) || !is_shared(id))),
            for_saves: named(&is_for_saves),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::project::graph::packages_by_id;
    use crate::project::graph::tests::{package, uses};
    use crate::project::metadata::Purpose;

    /// The program is `app` and `engine`. `engine` has a build script, made
    /// with `cc`, and a derive, made with `syn`. `bits` is in the program and
    /// in `cc`; `plain` is in the program and in the script of `app`, which
    /// uses `painter` too, and that asks to be optimized there.
    #[test]
    fn what_is_not_in_the_program_is_built_quickly_in_both_builds() {
        let uses = |id: &str, runs_with: &[&str], is_built_with: &[&str]| uses(id, &[("null", runs_with), ("build", is_built_with)]);
        let mut json: Value = json!({
            "packages": [package("app", &["bin", "custom-build"]), package("engine", &["lib", "custom-build"]), package("derive", &["proc-macro"]), package("syn", &["lib"]), package("cc", &["lib"]), package("bits", &["lib"]), package("plain", &["lib"]), package("painter", &["lib"])],
            "resolve": { "nodes": [uses("app", &["engine", "plain"], &["plain", "painter"]), uses("engine", &["bits", "derive"], &["cc"]), uses("derive", &["syn"], &[]), uses("cc", &["bits"], &[])] },
        });
        let painter = json["packages"].as_array_mut().unwrap().last_mut().unwrap();
        painter["metadata"] = json!({ "rinko": { "optimize_in_build_scripts": true } });
        let versions = |names: &[&str]| names.iter().map(|name| format!("{name}@1.0.0")).collect::<Vec<_>>();
        let quick: Quick = Quick::of(&Graph { json: &json, packages: &packages_by_id(&json), roots: &["app"], also_live: &[], purpose: Purpose::Run }, &["app"], &OwnTables::default());
        assert_eq!(quick.for_player, versions(&["cc", "derive", "syn"]));
        assert_eq!(quick.for_scripts, versions(&["cc", "derive", "plain", "syn"]));
        assert_eq!(quick.for_saves, versions(&["painter"]));
    }
}
