//! A crate of one file that each test writes anew, read by rust-analyzer with
//! the real `core`, `alloc` and `std`.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base_db::{SourceDatabase as _, SourceRoot, SourceRootId};
use hir::Crate;
use hir::db::{read_included_files, set_recursion_limit_of_crates};
use hir_def::nameres::{DefMap, crate_def_map};
use hir_def::signatures::{ConstSignature, FunctionSignature, StaticSignature, TraitSignature};
use hir_def::src::HasSource;
use hir_def::{AssocItemId, DefWithBodyId, Lookup, ModuleDefId};
use hir_ty::InferBodyId;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use load_cargo::{LoadCargoConfig, ProcMacroServerChoice};
use project_model::{CargoConfig, RustLibSource, TargetDirectoryConfig};
use rinko::build::check::check;
use rinko::build::library::readable;
use rinko::build::{build_with, show};
use rinko::refusal::Refusal;
use rinko::steps::{Built, ConstBody};
use rinko::world::BodyKey;
use vfs::file_set::FileSet;

use crate::project::{folder_of, manifest, write_all};

struct Source {
    db: RootDatabase,
    file: vfs::FileId,
}

/// Loaded once: `std` takes seconds.
static SOURCE: LazyLock<Mutex<Source>> = LazyLock::new(|| {
    let folder: PathBuf = folder_of("one-file");
    let edition: String = std::env::var("RINKO_EDITION").unwrap_or("2024".into());
    write_all(&folder, &[("Cargo.toml", &manifest("one-file", "").replace("2024", &edition)), ("src/lib.rs", "")]);
    std::fs::write(folder.join("src/three.bin"), [1, 2, 3]).unwrap();
    let (db, vfs) = load(&folder, None, None);
    let (file, _) = vfs.iter().find(|(_, path)| path.to_string().replace('\\', "/").ends_with("one-file/src/lib.rs")).unwrap();
    Mutex::new(Source { db, file })
});

/// `target`: where the project's build scripts and macros are built, and then its tests
/// are read too. `None`: it has none. `computer`: the one it is for, and `None` for this one.
pub fn load(folder: &Path, target: Option<&str>, computer: Option<&str>) -> (RootDatabase, vfs::Vfs) {
    let cargo = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        target: computer.map(str::to_string),
        target_dir_config: target.map_or(TargetDirectoryConfig::None, |target| TargetDirectoryConfig::Directory(target.into())),
        set_test: target.is_some(),
        ..CargoConfig::default()
    };
    let config = LoadCargoConfig {
        load_out_dirs_from_check: target.is_some(),
        with_proc_macro_server: if target.is_some() { ProcMacroServerChoice::Sysroot } else { ProcMacroServerChoice::None },
        prefill_caches: false,
        num_worker_threads: 8,
        proc_macro_processes: 1,
    };
    let (mut db, mut vfs, macros) = load_cargo::load_workspace_at(folder, &cargo, &config, &|_| {}).unwrap();
    // The macros' server has to live as long as the database asks it.
    std::mem::forget(macros);
    set_recursion_limit_of_crates(&mut db, true);
    read_included_files(&mut db);
    let change: ChangeWithProcMacros = fixed_library(&db, &vfs);
    db.apply_change(change);
    let change: ChangeWithProcMacros = with_included(&db, &mut vfs);
    db.apply_change(change);
    (db, vfs)
}

fn fixed_library(db: &RootDatabase, vfs: &vfs::Vfs) -> ChangeWithProcMacros {
    let mut change = ChangeWithProcMacros::default();
    for (id, path) in vfs.iter() {
        if path.to_string().replace('\\', "/").contains("/library/")
            && let Some(fixed) = readable(db.file_text(id).text(db))
        {
            change.change_file(id, Some(fixed));
        }
    }
    change
}

/// The files that code takes in and that don't end with `.rs`: `include!("names.rs.data")`.
/// And those of modules outside of the package: `#[path = "../../docs/tour.rs"]`.
///
/// Needed because rust-analyzer reads only the others, and takes these for empty. Rinko
/// itself reads each file that code names.
fn with_included(db: &RootDatabase, vfs: &mut vfs::Vfs) -> ChangeWithProcMacros {
    let named = |(id, path): (vfs::FileId, &vfs::VfsPath)| -> Vec<(SourceRootId, vfs::VfsPath)> {
        let text: &str = db.file_text(id).text(db);
        let after = |before: &'static str| text.split(before).skip(1).filter_map(|rest| rest.split_once('"')).map(|(name, _)| name);
        // Windows takes the `a:` of `a::b` for a drive.
        let names = after("include!(\"").chain(after("#[path = \"")).filter(|name| !name.contains(':'));
        let paths = names.filter_map(|name| path.parent()?.join(name)).filter(|path| vfs.file_id(path).is_none());
        paths.map(|path| (db.file_source_root(id).source_root_id(db), path)).collect()
    };
    let included: Vec<(SourceRootId, vfs::VfsPath)> = vfs.iter().flat_map(named).collect();
    let count: u32 = vfs.iter().map(|(id, _)| db.file_source_root(id).source_root_id(db).0 + 1).max().unwrap_or(0);
    let mut change = ChangeWithProcMacros::default();
    let mut sets: Vec<(bool, FileSet)> = Vec::new();
    for root in (0..count).map(|root| db.source_root(SourceRootId(root)).source_root(db)) {
        let mut set = FileSet::default();
        root.iter().for_each(|id| set.insert(id, root.path_for_file(&id).unwrap().clone()));
        sets.push((root.is_library, set));
    }
    for (root, path) in included {
        let Some(text) = path.as_path().and_then(|path| std::fs::read_to_string(path).ok()) else { continue };
        vfs.set_file_contents(path.clone(), Some(text.clone().into_bytes()));
        let (id, _) = vfs.file_id(&path).unwrap();
        sets[root.0 as usize].1.insert(id, path);
        change.change_file(id, Some(text));
    }
    change.set_roots(sets.into_iter().map(|(is_library, set)| if is_library { SourceRoot::new_library(set) } else { SourceRoot::new_local(set) }).collect());
    change
}

/// A body with its name in the source, such as `Point::new` or
/// `run{closure}`.
pub struct Body<'db> {
    pub name: String,
    pub key: BodyKey<'db>,
}

/// Every function, constant and static of a crate that has a body, those
/// inside of functions too. Closures are found in the steps of these.
pub fn bodies<'db>(db: &'db RootDatabase, krate: Crate) -> Vec<Body<'db>> {
    let mut found: Vec<Body<'db>> = Vec::new();
    add_scopes(db, crate_def_map(db, krate.into()), "", &mut found);
    let mut next: usize = 0;
    while let Some(body) = found.get(next) {
        let (id, name): (DefWithBodyId, String) = (body_id(body.key), format!("{}::", body.name));
        for (_, block) in hir_def::expr_store::Body::of(db, id).blocks(db) {
            add_scopes(db, block, &name, &mut found);
        }
        next += 1;
    }
    found
}

fn add_scopes<'db>(db: &'db RootDatabase, map: &DefMap, before: &str, found: &mut Vec<Body<'db>>) {
    for (_, module) in map.modules() {
        for item in module.scope.declarations() {
            match item {
                ModuleDefId::FunctionId(id) => add(db, AssocItemId::from(id), before, found),
                ModuleDefId::ConstId(id) => add(db, AssocItemId::from(id), before, found),
                ModuleDefId::StaticId(id) => {
                    let name: String = format!("{before}{}", StaticSignature::of(db, id).name.as_str());
                    // One of an `extern` block has no value here.
                    found.extend(Some(Body { name, key: BodyKey::Static(id) }).filter(|body| has_body(db, body_id(body.key))));
                }
                ModuleDefId::TraitId(id) => {
                    let name: String = format!("{before}{}::", TraitSignature::of(db, id).name.as_str());
                    id.trait_items(db).items.iter().for_each(|&(_, item)| add(db, item, &name, found));
                }
                _ => {}
            }
        }
        for id in module.scope.unnamed_consts() {
            add(db, AssocItemId::from(id), before, found);
        }
        for id in module.scope.impls() {
            let ty = hir::Impl::from(id).self_ty(db);
            let of: String = ty.as_adt().map_or_else(|| "_".to_owned(), |adt| adt.name(db).as_str().to_owned());
            id.impl_items(db).items.iter().for_each(|&(_, item)| add(db, item, &format!("{before}{of}::"), found));
        }
    }
}

fn add<'db>(db: &'db RootDatabase, item: AssocItemId, before: &str, found: &mut Vec<Body<'db>>) {
    let (name, key): (String, BodyKey<'db>) = match item {
        AssocItemId::FunctionId(id) => (FunctionSignature::of(db, id).name.as_str().to_owned(), BodyKey::Function(id)),
        AssocItemId::ConstId(id) => {
            let name = ConstSignature::of(db, id).name.as_ref().map_or("_", |name| name.as_str());
            (name.to_owned(), BodyKey::Const(ConstBody::Const(id)))
        }
        AssocItemId::TypeAliasId(_) => return,
    };
    if has_body(db, body_id(key)) {
        found.push(Body { name: format!("{before}{name}"), key });
    }
}

fn body_id(key: BodyKey<'_>) -> DefWithBodyId {
    match key {
        BodyKey::Function(id) => id.into(),
        BodyKey::Static(id) => id.into(),
        BodyKey::Const(ConstBody::Const(id)) => id.into(),
        BodyKey::Const(ConstBody::Anon(_)) | BodyKey::Closure(_) | BodyKey::Coroutine(_) => unreachable!("only items are listed"),
    }
}

fn has_body(db: &RootDatabase, id: DefWithBodyId) -> bool {
    match id {
        DefWithBodyId::FunctionId(id) => id.lookup(db).source(db).value.body().is_some(),
        DefWithBodyId::ConstId(id) => id.lookup(db).source(db).value.body().is_some(),
        DefWithBodyId::StaticId(id) => id.lookup(db).source(db).value.body().is_some(),
        DefWithBodyId::VariantId(_) => unreachable!("only items are listed"),
    }
}

pub fn owner<'db>(db: &'db RootDatabase, key: BodyKey<'db>) -> InferBodyId<'db> {
    match key {
        BodyKey::Function(id) => DefWithBodyId::from(id).into(),
        BodyKey::Static(id) => DefWithBodyId::from(id).into(),
        BodyKey::Const(ConstBody::Const(id)) => DefWithBodyId::from(id).into(),
        BodyKey::Const(ConstBody::Anon(id)) => InferBodyId::AnonConstId(id),
        BodyKey::Closure(id) => id.loc(db).owner,
        BodyKey::Coroutine(id) => id.loc(db).owner,
    }
}

/// Gets a body, its steps, what is wrong with them, and how long they took.
type OnBuilt<'a, 'db> = &'a mut dyn FnMut(&Body<'db>, &Result<Built<'db>, Refusal>, &[String], Duration);

/// The steps of a body and of the closures in it, each with what `check` says.
pub fn build_all<'db>(db: &'db RootDatabase, body: Body<'db>, each: OnBuilt<'_, 'db>) {
    let mut waiting: Vec<Body<'db>> = vec![body];
    while let Some(body) = waiting.pop() {
        let started = Instant::now();
        // As if all of it were the project's own source.
        let built: Result<Built<'db>, Refusal> = build_with(db, body.key, true);
        let took: Duration = started.elapsed();
        let mut faults: Vec<String> = Vec::new();
        if let Ok(built) = &built {
            let is_constant: bool = matches!(body.key, BodyKey::Const(_) | BodyKey::Static(_));
            faults = check(db, owner(db, body.key), built, is_constant);
            for &key in &built.steps.closures {
                waiting.push(Body { name: format!("{}{{closure}}", body.name), key });
            }
        }
        each(&body, &built, &faults, took);
    }
}

/// The steps of `name` in this source, as text. All that is in the source has
/// to build and to pass `check`.
pub fn steps_of(text: &str, name: &str) -> String {
    let all: Vec<(String, String)> = steps_of_all(text);
    let found = all.iter().filter(|(found, _)| found == name).map(|(_, steps)| steps.as_str()).collect::<Vec<&str>>();
    assert!(!found.is_empty(), "no `{name}` among {:?}", all.iter().map(|(name, _)| name).collect::<Vec<_>>());
    found.join("\n")
}

pub fn steps_of_all(text: &str) -> Vec<(String, String)> {
    in_source(text, |db, krate| {
        let mut all: Vec<(String, String)> = Vec::new();
        for body in bodies(db, krate) {
            build_all(db, body, &mut |body, built, faults, _| match built {
                Ok(built) => {
                    let steps: String = show(db, built);
                    assert!(faults.is_empty(), "{}: {}\n{steps}", body.name, faults.join("\n"));
                    all.push((body.name.clone(), steps));
                }
                Err(refusal) => panic!("{}: {refusal}", body.name),
            });
        }
        all
    })
}

/// Why `name` in this source has no steps.
pub fn refusal_of(text: &str, name: &str) -> Refusal {
    in_source(text, |db, krate| {
        let body = bodies(db, krate).into_iter().find(|body| body.name.rsplit("::").next() == Some(name)).expect("the body");
        let mut found: Option<Refusal> = None;
        build_all(db, body, &mut |_, built, _, _| found = found.take().or_else(|| built.as_ref().err().cloned()));
        found.expect("a refusal")
    })
}

pub fn in_source<T>(text: &str, run: impl FnOnce(&RootDatabase, Crate) -> T) -> T {
    let mut source: MutexGuard<'_, Source> = SOURCE.lock().unwrap_or_else(|broken| broken.into_inner());
    let file: vfs::FileId = source.file;
    let mut change = ChangeWithProcMacros::default();
    change.change_file(file, Some(text.to_owned()));
    source.db.apply_change(change);
    let db: &RootDatabase = &source.db;
    hir::attach_db(db, || {
        let krate: Crate = Crate::all(db).into_iter().find(|krate| krate.root_file(db) == file).expect("the crate");
        run(db, krate)
    })
}
