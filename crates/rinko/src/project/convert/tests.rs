//! Two versions of a small project, and the source that leads from one to the
//! other. rust-analyzer reads both, with the real `std`.

use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, MutexGuard};

use base_db::{Crate, SourceDatabase};
use hir::{HasSource as _, ModuleDef};
use hir_def::{AdtId, DefWithBodyId, FunctionId, StaticId};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use hir_ty::{InferBodyId, InferenceResult};
use ide_db::ChangeWithProcMacros;
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::IntoKind;

use super::changed::any_in;
use super::*;
use crate::build::{build, show};
use crate::project::crates::Crates;
use crate::project::files::Known;
use crate::project::load::{self, Before, Loaded};
use crate::project::made::kept_type;
use crate::project::metadata::{Metadata, Options};
use crate::project::scripts::Prepared;
use crate::world::{BodyKey, Compiled};

/// A program with a file of its own in a module nobody else sees, a library of
/// the same project, and a crate that holds what the program gives it.
const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", "[package]\nname = \"game\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nwindow = { path = \"window\" }\nrules = { path = \"rules\" }\n\n[workspace]\n"),
    ("src/main.rs", ""),
    ("src/world/mod.rs", ""),
    ("src/world/enemy.rs", ""),
    ("rules/Cargo.toml", "[package]\nname = \"rules\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nwindow = { path = \"../window\" }\n"),
    ("rules/src/lib.rs", ""),
    ("window/Cargo.toml", "[package]\nname = \"window\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.rinko]\nrun = \"run\"\nconvert = \"live::convert\"\n"),
    ("window/src/lib.rs", "pub trait App: 'static {}\npub struct Handle<T>(pub Vec<T>);\npub mod live {\n    pub unsafe fn convert<Old: 'static, New: 'static>(name: &str, convert: fn(Old) -> New) -> bool {\n        todo!()\n    }\n}\npub fn run() {}\n"),
];

struct Project {
    loaded: Loaded,
    folder: PathBuf,
    paths: Paths,
}

/// Loaded once: `std` takes seconds.
static PROJECT: LazyLock<Mutex<Project>> = LazyLock::new(|| {
    let folder: PathBuf = std::env::current_exe().unwrap().with_file_name("rinko-convert-tests");
    for (path, text) in FILES {
        std::fs::create_dir_all(folder.join(path).parent().unwrap()).unwrap();
        std::fs::write(folder.join(path), text).unwrap();
    }
    let options = Options { folder: folder.clone(), ..Options::default() };
    let metadata: Metadata = Metadata::read(&options).unwrap();
    let crates = Crates::ask(&options, &metadata).unwrap();
    let loaded: Loaded = load::load(Before::default(), &crates, &metadata, &Prepared::default(), None, &Known::default()).unwrap();
    let paths = Paths::new(&loaded.live);
    Mutex::new(Project { loaded, folder, paths })
});

struct NoSymbols;

impl Compiled for NoSymbols {
    fn symbol(&self, _: &str) -> Option<&str> {
        None
    }

    fn crate_number(&self, _: &str) -> Option<u64> {
        None
    }
}

/// One version of the project's files, by their paths.
type Version<'a> = &'a [(&'a str, &'a str)];

impl Project {
    fn set(&mut self, version: Version<'_>) {
        let mut change = ChangeWithProcMacros::default();
        for (path, text) in version {
            let file: FileId = self.loaded.files.find(&self.folder.join(path)).unwrap();
            change.change_file(file, Some(text.to_string()));
        }
        self.loaded.db.apply_change(change);
    }

    fn in_world<T>(&self, work: impl FnOnce(&World<'_>) -> T) -> T {
        let db = &self.loaded.db;
        hir::attach_db(db, || work(&World::new(db, self.loaded.root, self.loaded.live.iter().copied(), &NoSymbols)))
    }

    /// Every type the project declares, as if the program had values of all.
    fn types(&self) -> Types<'static> {
        self.in_world(|world| {
            let mut waiting: Vec<Ty<'_>> = self.declared(|item| if let ModuleDef::Adt(adt) = item { Some(AdtId::from(adt)) } else { None }).into_iter().filter_map(|id| type_of(world, id)).collect();
            let mut found: Types<'static> = FxHashMap::default();
            while let Some(ty) = waiting.pop() {
                let Some(own) = world.live_type(ty) else { continue };
                if !found.contains_key(&own.name) {
                    for field in own.definition.variants.iter().flat_map(|variant| &variant.fields) {
                        any_in(field.ty, &mut |part| {
                            waiting.extend(world.is_live_adt(part).then_some(part));
                            false
                        });
                    }
                    found.insert(own.name.clone(), kept_type(own));
                }
            }
            found
        })
    }

    fn declared<T>(&self, pick: impl Fn(ModuleDef) -> Option<T>) -> Vec<T> {
        let db = &self.loaded.db;
        self.loaded.live.iter().flat_map(|krate| hir::Crate::from(*krate).modules(db)).flat_map(|module| module.declarations(db)).filter_map(pick).collect()
    }

    fn plan(&mut self, before: Version<'_>, now: Version<'_>) -> Result<Option<Plan>, String> {
        self.set(before);
        let old: Types<'static> = self.types();
        let held_before: FxHashSet<AdtId> = self.in_world(|world| held_by(world, &self.loaded.live, &self.loaded.takers));
        self.set(now);
        let new: Types<'static> = self.types();
        let statics: Vec<StaticId> = self.declared(|item| if let ModuleDef::Static(id) = item { Some(id.into()) } else { None });
        let plan = self.in_world(|world| {
            let edit = Edit { world, before: &old, now: &new, live: &self.loaded.live, takers: &self.loaded.takers, held_before: &held_before, statics: &statics, boxed: &[], paths: &self.paths };
            Plan::make(&edit)
        });
        let plan: Option<Plan> = plan.map_err(|why| why.to_string())?;
        if let Some(plan) = &plan {
            self.check(plan, now);
        }
        Ok(plan)
    }

    /// Whether rust-analyzer finds the added source right, Rinko can make
    /// steps of it, and the copies lie in memory as the old types did.
    fn check(&mut self, plan: &Plan, now: Version<'_>) {
        let mut texts: FxHashMap<FileId, String> = FxHashMap::default();
        for added in &plan.added {
            let text: &mut String = texts.entry(added.file).or_insert_with(|| self.loaded.db.file_text(added.file).text(&self.loaded.db).to_string());
            assert!(added.at as usize == text.len() || text[added.at as usize..].starts_with('}'));
        }
        plan.write_into(&mut texts);
        let mut change = ChangeWithProcMacros::default();
        for (file, text) in &texts {
            change.change_file(*file, Some(text.clone()));
        }
        self.loaded.db.apply_change(change);
        self.in_world(|world| {
            let db = &self.loaded.db;
            let mut count: usize = 0;
            for function in self.declared(|item| if let ModuleDef::Function(function) = item { Some(function) } else { None }) {
                if function.module(db).name(db).is_none_or(|name| name.as_str() != OLD_MODULE) {
                    continue;
                }
                count += 1;
                let id = FunctionId::try_from(function).unwrap();
                let source = || function.source(db).unwrap().value.to_string();
                let infer = InferenceResult::of(db, InferBodyId::from(DefWithBodyId::from(id)));
                let wrong: Vec<String> = infer.diagnostics().iter().map(|one| format!("{one:?}")).filter(|one| !one.contains("private: Some")).collect();
                assert!(wrong.is_empty() && !infer.has_type_mismatches(), "{}\n{}", source(), wrong.join("\n"));
                let built = build(db, BodyKey::Function(id)).unwrap_or_else(|why| panic!("{why}\n{}", source()));
                let wrong = crate::build::check::check(db, DefWithBodyId::from(id).into(), &built, false);
                assert!(wrong.is_empty(), "{}\n{}\n{}", source(), wrong.join("\n"), show(db, &built));
            }
            assert!(count > 0);
            _ = world;
        });
        let types: Types<'static> = self.types();
        plan.check(&types).unwrap();
        let missing: Vec<&str> = plan.copies.iter().map(|copy| copy.name.as_str()).filter(|name| !types.contains_key(*name)).collect();
        assert!(missing.is_empty(), "{missing:?} among {:?}", types.keys());
        self.set(now);
    }
}

/// The type of a struct without parameters.
fn type_of<'db>(world: &World<'db>, id: AdtId) -> Option<Ty<'db>> {
    let ty: Ty<'db> = world.db.ty(id.into()).instantiate_identity().skip_norm_wip();
    matches!(ty.kind(), TyKind::Adt(_, args) if args == GenericArgs::empty()).then_some(ty)
}

fn project() -> MutexGuard<'static, Project> {
    PROJECT.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// An edit of `src/main.rs` alone. The other files are empty, and each version
/// has a `main`.
fn planned(before: &str, now: &str) -> Result<Option<Plan>, String> {
    let (before, now): (String, String) = (format!("{before}\nfn main() {{}}\n"), format!("{now}\nfn main() {{}}\n"));
    let rest = [("src/world/mod.rs", ""), ("src/world/enemy.rs", ""), ("rules/src/lib.rs", "")];
    let version = |main| -> Vec<(&str, &str)> { rest.into_iter().chain([("src/main.rs", main)]).collect() };
    project().plan(&version(&before), &version(&now))
}

/// The source Rinko adds for the edit.
fn added(before: &str, now: &str) -> String {
    text_of(planned(before, now))
}

fn text_of(plan: Result<Option<Plan>, String>) -> String {
    plan.unwrap().expect("something to convert").added.iter().map(|one| one.text.as_str()).collect()
}

/// The source for a `Game` with a field of this type, where `Enemy` gets a
/// field more.
fn around(ty: &str) -> String {
    around_as(ty, ty)
}

fn around_as(before: &str, now: &str) -> String {
    let uses = "use std::cell::*;\nuse std::collections::*;\nuse std::rc::Rc;\nuse std::sync::*;\n";
    let source = |ty: &str, more: &str| format!("{uses}struct Game {{ held: {ty} }}\nimpl window::App for Game {{}}\n#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]\nstruct Enemy {{ health: i32{more} }}\n");
    added(&source(before, ""), &source(now, ", armor: u8"))
}

fn reason(before: &str, now: &str) -> String {
    planned(before, now).map(|plan| plan.map(|plan| plan.added)).expect_err("a reason")
}

const GAME: &str = "struct Game { score: u32, enemies: Vec<Enemy> }\nimpl window::App for Game {}\nstruct Enemy { name: String, health: i32 }\n";

#[test]
fn a_struct_in_a_list_gets_a_field() {
    assert_eq!(
        added(GAME, &GAME.replace("health: i32", "health: f32, armor: Option<u8>")),
        r#"
#[allow(warnings)]
pub mod rinko_old {
    pub struct Enemy_0 { pub name: ::std::string::String, pub health: i32 }

    pub struct Game_1 { pub score: u32, pub enemies: ::std::vec::Vec<Enemy_0, ::std::alloc::Global> }

    pub fn from_1(old: Enemy_0) -> crate::Enemy {
        crate::Enemy { name: old.name, health: old.health as f32, armor: ::core::default::Default::default(), }
    }

    pub fn from_2(old: ::std::vec::Vec<Enemy_0, ::std::alloc::Global>) -> ::std::vec::Vec<crate::Enemy, ::std::alloc::Global> {
        let mut new = <::std::vec::Vec<crate::Enemy, ::std::alloc::Global>>::with_capacity(old.len());
        for item in old {
            new.push(from_1(item));
        }
        new
    }

    pub fn from_0(old: Game_1) -> crate::Game {
        crate::Game { score: old.score, enemies: from_2(old.enemies), }
    }

    pub fn rinko_convert() {
        if !unsafe { ::window::live::convert::<Game_1, crate::Game>("game::Game", from_0) } {
            panic!("`game::Game` could not be converted");
        }
    }
}
"#
    );
}

#[test]
fn a_field_that_is_gone_is_dropped_and_its_type_may_be_gone_too() {
    let before = format!("{GAME}enum Mode {{ Calm, Angry(Box<Mode>) }}\n").replace("health: i32", "health: i32, mode: Mode");
    let text = added(&before, GAME);
    assert!(text.contains("pub mode: Mode_"), "{text}");
    assert!(text.contains("crate::Enemy { name: old.name, health: old.health, }"), "{text}");
}

#[test]
fn an_enum_goes_by_the_names_of_its_variants() {
    let before = "struct Game { mode: Mode }\nimpl window::App for Game {}\n#[derive(Default)]\nenum Mode { #[default] Calm, Fight { with: u8, since: u32 }, Fled(i16), Lost }\n";
    let text = added(before, &before.replace("since: u32 }, Fled(i16), Lost", "until: f32 }, Won, Fled(i32, bool)"));
    for arm in [
        "Mode_0::Calm { .. } => crate::Mode::Calm { },",
        "Mode_0::Fight { with: a0, .. } => crate::Mode::Fight { with: a0, until: ::core::default::Default::default(), },",
        "Mode_0::Fled { 0: a0, .. } => crate::Mode::Fled { 0: a0 as i32, 1: ::core::default::Default::default(), },",
        "Mode_0::Lost { .. } => ::core::default::Default::default(),",
    ] {
        assert!(text.contains(arm), "{arm}\n{text}");
    }
    let text = added(&before.replace("#[derive(Default)]\n", "").replace("#[default] ", ""), &before.replace("#[derive(Default)]\n", "").replace("#[default] ", "").replace(", Lost", ""));
    assert!(text.contains("Mode_0::Lost { .. } => panic!(\"a value is `game::Mode::Lost`, which is gone\"),"), "{text}");
}

/// Two variants change places: same size, same names, other bytes.
#[test]
fn an_enum_keeps_the_numbers_it_had() {
    let before = "struct Game { mode: Mode }\nimpl window::App for Game {}\n#[repr(u8)]\nenum Mode { Calm = 1, Angry = 7 }\n";
    let text = added(before, &before.replace("Calm = 1, Angry = 7", "Calm = 7, Angry = 1"));
    assert!(text.contains("#[repr(u8)]\n    pub enum Mode_0 {\n        Calm = 1,\n        Angry = 7,\n    }"), "{text}");
}

#[test]
fn every_container_of_std() {
    for (ty, says) in [
        ("Option<Enemy>", "Some(item) => Some(from_1(item)),"),
        ("Result<u8, Enemy>", "Err(error) => Err(from_1(error)),"),
        ("Box<Enemy>", "::new(from_1(*old))"),
        ("Box<[Enemy]>", "new.into_boxed_slice()"),
        ("VecDeque<Enemy>", "new.push_back(from_1(item));"),
        ("LinkedList<Enemy>", "new.push_back(from_1(item));"),
        ("BinaryHeap<Enemy>", "new.push(from_1(item));"),
        ("BTreeSet<Enemy>", "new.insert(from_1(item));"),
        ("HashSet<Enemy>", "::with_capacity_and_hasher(old.len(), ::core::default::Default::default());"),
        ("HashMap<u32, Enemy>", "new.insert(key, from_1(value));"),
        ("BTreeMap<Enemy, String>", "new.insert(from_1(key), value);"),
        ("Cell<Option<Enemy>>", "::new(from_2(old.into_inner()))"),
        ("RefCell<Enemy>", "::new(from_1(old.into_inner()))"),
        ("Mutex<Enemy>", "Err(broken) => broken.into_inner() }"),
        ("RwLock<Vec<Enemy>>", "Err(broken) => broken.into_inner() }"),
        ("OnceCell<Enemy>", "::from(from_1(item))"),
        ("OnceLock<Enemy>", "::from(from_1(item))"),
        ("(u8, Enemy)", "(old.0, from_1(old.1), )"),
        ("(Enemy,)", "(from_1(old.0), )"),
        ("[Enemy; 3]", "old.map(|item| from_1(item))"),
        ("std::marker::PhantomData<Enemy>", "::core::marker::PhantomData"),
        ("Vec<HashMap<String, Vec<Option<Enemy>>>>", "new.insert(key, "),
    ] {
        let text = around(ty);
        assert!(text.contains(says), "{ty}\n{text}");
    }
}

#[test]
fn a_value_that_moved_into_something_else_is_kept() {
    for (before, now, says) in [
        ("Enemy", "Option<Enemy>", "::Some(from_1(old.held))"),
        ("Enemy", "Rc<RefCell<Enemy>>", ">>::new(<"),
        ("Vec<Enemy>", "VecDeque<Enemy>", "new.push_back(from_1(item));"),
        ("HashMap<u8, Enemy>", "BTreeMap<u32, Enemy>", "new.insert(key as u32, from_1(value));"),
        ("[Enemy; 3]", "Vec<Enemy>", "new.push(from_1(item));"),
        ("[u8; 3]", "[u16; 5]", "None => ::core::default::Default::default(),"),
        ("[u8; 5]", "[u8; 3]", "None => ::core::panic!(),"),
        ("&'static str", "String", "held: ::std::string::String::from(old.held)"),
        ("char", "u32", "held: old.held as u32"),
        ("Vec<u8>", "String", "held: ::core::default::Default::default()"),
        ("(u8, u8)", "(u8, String)", "held: ::core::default::Default::default()"),
    ] {
        let text = around_as(before, now);
        assert!(text.contains(says), "{before} to {now}\n{text}");
    }
}

#[test]
fn a_value_others_share_becomes_one_new_value() {
    let before = "use std::cell::RefCell;\nuse std::rc::{Rc, Weak};\nuse std::sync::Arc;\nstruct Game { all: Vec<Rc<RefCell<Node>>>, first: Weak<RefCell<Node>>, name: Arc<Node> }\nimpl window::App for Game {}\nstruct Node { parent: Option<Weak<RefCell<Node>>>, next: Option<Rc<RefCell<Node>>>, at: u32 }\n";
    let text = added(before, &before.replace("at: u32", "at: u32, seen: bool"));
    assert_eq!(text.matches("use ::std::rc::Rc as Kind;").count(), 2, "{text}");
    assert_eq!(text.matches("use ::std::sync::Arc as Kind;").count(), 1, "{text}");
    assert_eq!(text.matches("pub fn rinko_finish()").count(), 1, "{text}");
}

#[test]
fn a_struct_with_type_parameters_is_copied_for_each_type_it_is_used_with() {
    let before = "struct Game { map: Grid<Tile>, light: Grid<u8> }\nimpl window::App for Game {}\nstruct Grid<T> { cells: Vec<T>, width: usize }\n#[derive(Clone, Copy)]\nstruct Tile { kind: u8 }\n";
    let text = added(before, &before.replace("kind: u8", "kind: u8, height: i16"));
    assert!(text.contains("pub light: crate::Grid<u8>"), "{text}");
    assert!(text.contains("-> crate::Grid<crate::Tile> {"), "{text}");
}

#[test]
fn a_struct_with_a_new_name_keeps_its_values() {
    let text = added(GAME, &GAME.replace("Enemy", "Foe"));
    assert!(text.contains("crate::Foe { name: old.name, health: old.health, }"), "{text}");
    // Another type in its place is no new name.
    let before = "struct Game { mode: Mode }\nimpl window::App for Game {}\nenum Mode { Calm, Angry }\n";
    let text = added(before, "struct Game { mode: Place }\nimpl window::App for Game {}\n#[derive(Default)]\nstruct Place { x: u8 }\n");
    assert!(text.contains("mode: ::core::default::Default::default()"), "{text}");
}

/// To rust-analyzer, what is in another file is another type.
#[test]
fn types_in_a_file_with_a_new_name_keep_their_values() {
    let main = |file: &str| format!("#[path = \"world/{file}.rs\"]\nmod world;\nstruct Game {{ world: world::World }}\nimpl window::App for Game {{}}\nfn main() {{}}\n");
    let world = "pub struct World { enemies: Vec<Enemy>, mood: Mood, seed: u32 }\npub struct Enemy { health: i32 }\npub enum Mood { Calm, Angry }\n";
    let more: String = world.replace("seed: u32", "seed: u32, day: u32");
    let text = text_of(project().plan(&[("src/main.rs", &main("mod")), ("src/world/mod.rs", world), ("src/world/enemy.rs", "")], &[("src/main.rs", &main("enemy")), ("src/world/mod.rs", ""), ("src/world/enemy.rs", &more)]));
    assert!(text.contains("day: ::core::default::Default::default()") && text.contains("seed: old.seed"), "{text}");
}

#[test]
fn types_with_many_words_are_named_right() {
    let ty = "Option<Box<dyn Fn(&str, &mut Vec<u8>) -> Option<std::time::Duration> + Send>>, more: &'static [u8], call: unsafe extern \"C\" fn(*const u8, usize) -> bool, any: Vec<Box<dyn std::any::Any>>, items: Option<Box<dyn Iterator<Item = u8>>>, text: std::borrow::Cow<'static, str>, r#in: std::time::Instant, own: Box<dyn Own<u8>>";
    let before = format!("trait Own<T> {{}}\nstruct Game {{ enemy: Enemy, held: {ty} }}\nimpl window::App for Game {{}}\nstruct Enemy(u8, ());\nstruct Unit;\n");
    let text = added(&before, &before.replace("(u8, ())", "(u8, Unit, u8)").replace("struct Unit;", "#[derive(Default)]\nstruct Unit;"));
    assert!(text.contains("crate::Enemy { 0: old.0, 1: ::core::default::Default::default(), 2: ::core::default::Default::default(), }"), "{text}");
    assert!(text.contains("r#in: old.r#in"), "{text}");
}

/// `world::enemy` is seen by `world` alone, and `rules` is another crate.
#[test]
fn types_in_private_modules_and_other_crates_are_found() {
    let main = "mod world;\nstruct Game { world: world::World, turns: Vec<rules::Turn> }\nimpl window::App for Game {}\nfn main() {}\n";
    let world = "mod enemy;\n#[derive(Default)]\nstruct Weather { rain: f32 }\nstruct Grid<T, const N: usize> { rows: [T; N] }\npub struct World { enemies: Vec<enemy::Enemy>, weather: Weather, light: Grid<u8, 4>, map: Grid<enemy::Enemy, 3> }\n";
    let enemy = "pub struct Enemy { health: i32, kind: Kind, turn: rules::Turn }\nenum Kind { Bat, Rat }\n";
    let rules = "mod inner { pub struct Side(pub bool); }\npub struct Turn { number: u32, side: inner::Side }\npub struct Table { turn: Turn }\nimpl window::App for Table {}\n";
    let version = |enemy, rules| [("src/main.rs", main), ("src/world/mod.rs", world), ("src/world/enemy.rs", enemy), ("rules/src/lib.rs", rules)];

    let now_enemy: String = enemy.replace("health: i32", "health: i32, armor: i32");
    let text = text_of(project().plan(&version(enemy, rules), &version(&now_enemy, rules)));
    assert!(text.contains("pub use super::enemy::rinko_names as enemy;") && text.contains("pub type Grid<A0, const A1: usize> = super::Grid<A0, A1>;"), "{text}");
    assert!(text.contains("crate::rinko_names::world::enemy::Enemy { health: old.health, armor: ::core::default::Default::default(), kind: old.kind, turn: old.turn, }"), "{text}");

    let now_rules: String = rules.replace("number: u32", "number: u64, by: String");
    let plan = project().plan(&version(enemy, rules), &version(&now_enemy, &now_rules));
    let calls: Vec<&str> = plan.as_ref().unwrap().as_ref().unwrap().calls.iter().map(|(_, name)| *name).collect();
    let text = text_of(plan);
    assert_eq!(calls, ["rinko_convert", "rinko_convert"]);
    assert!(text.contains("turn: ::rules::rinko_old::from_"), "{text}");
    assert_eq!(text.matches("-> crate::Turn {").count(), 1, "{text}");
}

#[test]
fn what_only_borrows_or_nobody_holds_is_left_alone() {
    let before = format!("{GAME}struct Report<'a>(&'a Game, *const Enemy);\nstruct Loose {{ enemy: *const Enemy }}\n");
    let now = before.replace("health: i32", "health: i64");
    assert!(!added(&before, &now).contains("Report"));
    let nobody = "struct Loose { size: u32 }\n";
    assert_eq!(planned(nobody, &nobody.replace("u32", "u64")), Ok(None));
}

#[test]
fn a_reason_names_the_field_and_its_type() {
    let with = |field: &str, more: &str| format!("struct Game {{ enemy: Enemy{field} }}\nimpl window::App for Game {{}}\nstruct Enemy {{ health: i32 }}\ntrait Shape<T> {{}}\n{more}");
    let armed = |text: &str| text.replace("health: i32", "health: i32, armor: i32");
    for (field, says) in [
        (", at: *mut Enemy", "`at` of `game::Game`: Rinko can't make a new `*mut game::Enemy` of an old one"),
        (", at: &'static Enemy", "`at` of `game::Game`: Rinko can't make a new `&game::Enemy` of an old one"),
        (", at: Vec<Box<dyn Shape<Enemy>>>", "`at` of `game::Game`: Rinko can't make a new `alloc::boxed::Box<dyn game::Shape<game::Enemy>>` of an old one"),
        (", at: window::Handle<Enemy>", "`at` of `game::Game`: Rinko can't make a new `window@0.1.0::Handle<game::Enemy>` of an old one"),
        (", at: fn(&mut Enemy)", "`at` of `game::Game`: Rinko can't make a new `fn(&mut game::Enemy)` of an old one"),
    ] {
        let before: String = with(field, "");
        assert_eq!(reason(&before, &armed(&before)), says);
    }
    let before: String = with("", "");
    assert_eq!(reason(&before, &before.replace("health: i32", "health: i32, since: std::time::Instant")), "`since` of `game::Enemy`, which the program holds in `game::Game`: `std::time::Instant` has no `Default`");
    let before: String = with("", "static ALL: std::sync::Mutex<Vec<Enemy>> = std::sync::Mutex::new(Vec::new());\n");
    assert_eq!(reason(&before, &armed(&before)), "the static `game::ALL` holds a value that changed");
    let before: String = with("", "static ALL: &[Enemy] = &[];\n");
    assert!(planned(&before, &armed(&before)).is_ok());
    let before: String = with(", both: Both", "union Both { a: u8, b: i8 }\n");
    assert_eq!(reason(&before, &before.replace("b: i8", "b: i16")), "`both` of `game::Game`: `game::Both` is a union");
    let before: String = with("", "");
    assert_eq!(reason(&before, &armed(&before).replace("Game", "Play")), "`game::Game` is gone");
}

#[test]
fn a_value_behind_a_dyn_is_a_reason_but_for_what_the_taker_holds() {
    let before = format!("trait Shape {{}}\n{GAME}fn main() {{}}\n");
    let mut project = project();
    project.set(&[("src/main.rs", &before)]);
    let old: Types<'static> = project.types();
    let now: String = before.replace("health: i32", "health: i64");
    project.set(&[("src/main.rs", &now)]);
    let new: Types<'static> = project.types();
    let window: Crate = project.loaded.takers[0].krate;
    let says = |of: Option<(Crate, String)>, by: Crate, name: &str| {
        project.in_world(|world| {
            let boxed = Boxed { ty: old[name].definition.ty, of, by: Some(by) };
            let edit = Edit { world, before: &old, now: &new, live: &project.loaded.live, takers: &project.loaded.takers, held_before: &FxHashSet::default(), statics: &[], boxed: &[&boxed], paths: &project.paths };
            Plan::make(&edit).err().map(|why| why.to_string())
        })
    };
    let game: Crate = project.loaded.root;
    assert_eq!(says(Some((game, "game::Shape".into())), game, "game::Enemy").as_deref(), Some("a `game::Enemy` behind a `dyn game::Shape` holds a value that changed"));
    assert_eq!(says(Some((window, "window::App".into())), game, "game::Game"), None);
    assert_eq!(says(Some((game, "core::any::Any".into())), window, "game::Game"), None);
}
