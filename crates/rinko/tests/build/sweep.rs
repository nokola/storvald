//! Builds every body of the crates that a project uses, whether the program reaches
//! it or not, and lists what is refused.
//!
//! Needed for each new version of rust-analyzer or of Rust: rustc has compiled these
//! crates, so what is wrong there is read wrong.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base_db::{CrateOrigin, LangCrateOrigin};
use hir::Crate;
use ide_db::RootDatabase;
use rayon::prelude::*;

use super::source::{Body, bodies, build_all, load};

#[derive(Default)]
struct Count {
    built: usize,
    steps: usize,
    refused: BTreeMap<String, Vec<String>>,
    faults: Vec<String>,
    time: Duration,
    /// Each body with how long rust-analyzer took for its types, and all steps.
    times: Vec<(Duration, Duration, String)>,
}

/// Needs `RINKO_SWEEP`: the project's folder, where its scripts are built, and the
/// crates to look at, with `;` between them. No crate: all that are not the
/// project's own, and `core`, `alloc` and `std`.
///
/// `RINKO_SWEEP_LIST`: a file for all that is wrong.
#[test]
#[ignore = "takes a minute, and a project"]
fn sweep() {
    let asked: String = std::env::var("RINKO_SWEEP").expect("RINKO_SWEEP");
    let mut parts = asked.split(';');
    // As they are named from the repository's folder.
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let (folder, target): (PathBuf, PathBuf) = (root.join(parts.next().unwrap()), root.join(parts.next().unwrap()));
    let names: Vec<&str> = parts.collect();
    let only: Option<String> = std::env::var("RINKO_ONLY").ok();
    let (db, _vfs) = load(&folder, target.to_str(), None);
    let krates: Vec<(String, Crate)> = hir::attach_db(&db, || {
        let named = Crate::all(&db).into_iter().filter_map(|krate| Some((krate.display_name(&db)?.to_string(), krate)));
        named.filter(|(name, krate)| if names.is_empty() { is_library(krate.origin(&db)) } else { names.contains(&name.as_str()) }).collect()
    });
    // Without them rust-analyzer reads on, and would find nothing wrong.
    assert!(krates.iter().any(|(_, krate)| krate.origin(&db).is_lib()) || !names.is_empty(), "`cargo metadata` gives no crates in {}", folder.display());
    if let Some(name) = names.iter().find(|name| krates.iter().all(|(known, _)| known != *name)) {
        panic!("{} uses no crate `{name}`", folder.display());
    }
    let mut all: BTreeMap<String, Count> = BTreeMap::new();
    for (name, krate) in krates {
        let count: usize = hir::attach_db(&db, || bodies(&db, krate).len());
        let started = Instant::now();
        let counts: Vec<Count> = (0..count.div_ceil(64))
            .into_par_iter()
            .map_with(db.clone(), |db, chunk| build_chunk(db, krate, chunk * 64, only.as_deref()))
            .collect();
        println!("{name}: {count} bodies in {:.1?}", started.elapsed());
        let sum: &mut Count = all.entry(name).or_default();
        for count in counts {
            sum.built += count.built;
            sum.steps += count.steps;
            sum.time += count.time;
            sum.faults.extend(count.faults);
            sum.times.extend(count.times);
            for (why, mut who) in count.refused {
                sum.refused.entry(why).or_default().append(&mut who);
            }
        }
    }
    if let Ok(list) = std::env::var("RINKO_SWEEP_LIST") {
        std::fs::write(root.join(list), list_of(&all)).unwrap();
    }
    let mut refused: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, count) in &all {
        let refusals: usize = count.refused.values().map(Vec::len).sum();
        println!(
            "{name}: {} built, {refusals} refused, {} with faults, {} steps, {:.3} ms each",
            count.built,
            count.faults.len(),
            count.steps,
            count.time.as_secs_f64() * 1000.0 / count.built.max(1) as f64
        );
        let mut times: Vec<&(Duration, Duration, String)> = count.times.iter().collect();
        times.sort_by_key(|(types, steps, _)| std::cmp::Reverse(*types + *steps));
        for (types, steps, name) in times.iter().take(5) {
            println!("    {types:.1?} for the types and {steps:.1?} for the steps of {name}");
        }
        for (why, who) in &count.refused {
            refused.entry(why.clone()).or_default().extend(who.iter().map(|who| format!("{name}::{who}")));
        }
    }
    let mut refused: Vec<(String, Vec<String>)> = refused.into_iter().collect();
    refused.sort_by_key(|(_, who)| std::cmp::Reverse(who.len()));
    for (why, who) in &refused {
        println!("{:5} {why}   {}", who.len(), who.iter().take(if why.contains("assembly") { 3 } else { 100 }).cloned().collect::<Vec<_>>().join("  "));
    }
    for (name, count) in &all {
        for fault in count.faults.iter().take(60) {
            println!("FAULT {name}::{fault}");
        }
    }
}

/// A line for each body with something wrong: its name, what became of it and why, as
/// `scripts/known_failures.py` reads it. Of two bodies with one name only one has a line.
fn list_of(all: &BTreeMap<String, Count>) -> String {
    let mut lines: BTreeMap<String, (&str, String)> = BTreeMap::new();
    let mut add = |name: String, kind: &'static str, why: &str| _ = lines.insert(name, (kind, why.split_whitespace().collect::<Vec<&str>>().join(" ")));
    for (name, count) in all {
        for (who, why) in count.faults.iter().filter_map(|fault| fault.split_once(": ")) {
            add(format!("{name}::{who}"), if why.ends_with("a panic leaves it behind") { "left behind" } else { "wrong" }, why);
        }
        for (why, who) in &count.refused {
            who.iter().for_each(|who| add(format!("{name}::{who}"), if why.starts_with("PANIC") { "panicked" } else { "refused" }, why));
        }
    }
    lines.iter().map(|(name, (kind, why))| format!("{name}\t{kind}\t{why}\n")).collect()
}

/// Not a crate that Rust's own library brings: rust-analyzer reads those without
/// the crates that they use.
fn is_library(origin: CrateOrigin) -> bool {
    matches!(origin, CrateOrigin::Library { .. } | CrateOrigin::Lang(LangCrateOrigin::Core | LangCrateOrigin::Alloc | LangCrateOrigin::Std))
}

fn build_chunk(db: &RootDatabase, krate: Crate, from: usize, only: Option<&str>) -> Count {
    let mut count = Count::default();
    hir::attach_db(db, || {
        for body in bodies(db, krate).into_iter().skip(from).take(64) {
            if only.is_some_and(|only| !body.name.contains(only)) {
                continue;
            }
            let name: String = body.name.clone();
            // Types first: they take most of the time.
            let started = Instant::now();
            hir_ty::InferenceResult::of(db, super::source::owner(db, body.key));
            let types: Duration = started.elapsed();
            let done = catch_unwind(AssertUnwindSafe(|| build_body(db, body, only.is_some(), &mut count)));
            count.times.push((types, started.elapsed() - types, name.clone()));
            if let Err(why) = done {
                let why: String = why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|why| why.to_string())).unwrap_or_default();
                count.refused.entry(format!("PANIC {why}")).or_default().push(name);
            }
        }
    });
    count
}

fn build_body<'db>(db: &'db RootDatabase, body: Body<'db>, shows: bool, count: &mut Count) {
    build_all(db, body, &mut |body, built, faults, took| match built {
        Ok(built) => {
            count.built += 1;
            count.time += took;
            count.steps += built.steps.blocks.iter().map(|block| block.steps.len() + 1).sum::<usize>();
            count.faults.extend(faults.iter().map(|fault| format!("{}: {fault}", body.name)));
            if shows {
                println!("=== {}\n{}", body.name, rinko::build::show(db, built));
            }
        }
        Err(refusal) => count.refused.entry(refusal.fault.clone().unwrap_or_else(|| refusal.to_string())).or_default().push(body.name.clone()),
    });
}
