//! Programs that are one crate each of the same database, made as a whole.
//!
//! Needed by `rinko-check`: it reads the standard library once for thousands of
//! small programs. What it finds is true for a project too, as both are made by
//! the same rounds.

use base_db::Crate;
use hir_def::FunctionId;
use hir_ty::next_solver::GenericArgs;
use ide_db::RootDatabase;
use rinko_player::message::Change;
use rinko_player::name::Name;
use rustc_hash::FxHashMap;

use super::failed::Failed;
use super::libraries::Libraries;
use super::made::{KeptInstance, Made, in_round, kept};
use super::redo::Redo;
use super::round::{Round, Source};
use crate::build;
use crate::code::Target;
use crate::refusal::caught;
use crate::world::{Compiled, Instance, What, World};

pub struct ProgramSource<'a> {
    pub db: &'a RootDatabase,
    pub krate: Crate,
    pub compiled: &'a (dyn Compiled + Sync),
    pub target: &'a Target,
}

/// A program ready to run.
pub struct WholeProgram {
    /// The name to run (`ToPlayer::Run`).
    pub main: String,
    pub code: Change,
    /// Why some of its functions can't run.
    pub refused: Vec<String>,
}

/// Makes one program after the other. The steps of functions that are of none
/// of them, such as `Vec::push`, it makes once.
///
/// All have to be with debug assertions, or all without: `core`'s checks for
/// `+` go by that.
#[derive(Default)]
pub struct ProgramMaker {
    made: Made,
    libraries: Libraries,
}

impl ProgramMaker {
    /// `on_steps`: gets the steps of each of the program's own functions, as
    /// they are read and as they are shortened.
    pub fn make(&mut self, program: &ProgramSource<'_>, on_steps: Option<&dyn Fn(String)>) -> Result<WholeProgram, String> {
        let &ProgramSource { db, krate, compiled, target } = program;
        let main: Instance<'_> = main_of(db, krate).ok_or("it has no `main`")?;
        let source = Source { root: krate, live: &[krate], compiled, target, libraries: &self.libraries, broken: FxHashMap::default(), keeps_old: false, known_use: None };
        let round: Round = self.made.round(db, &source, &[main], &Redo::everything());
        hir::attach_db(db, || {
            let world: World<'_> = World::new(db, krate, [krate], compiled);
            if let Some(on_steps) = on_steps {
                show_steps(&world, &self.made, &round, on_steps);
            }
            let failed: Vec<Failed> = self.made.keep(round);
            let refused: Vec<String> = failed.iter().map(|failed| why_with_place(&world, &self.made, failed)).collect();
            self.made.forget_unread_data();
            let (functions, data) = self.made.everything();
            Ok(WholeProgram { main: world.name(&main).to_string(), code: Change { number: 1, functions, data, ..Change::default() }, refused })
        })
    }
}

/// What a program starts with.
pub fn main_of(db: &RootDatabase, program: Crate) -> Option<Instance<'_>> {
    let root = hir::Crate::from(program).root_module(db);
    // Also one that a `use` brings in.
    let main: FunctionId = root.scope(db, None).into_iter().find_map(|(name, item)| match item {
        hir::ScopeDef::ModuleDef(hir::ModuleDef::Function(function)) if name.as_str() == "main" => FunctionId::try_from(function).ok(),
        _ => None,
    })?;
    Some(Instance::new(What::Main(main), GenericArgs::empty()))
}

fn why_with_place(world: &World<'_>, made: &Made, failed: &Failed) -> String {
    let instance: Instance<'_> = in_round(made.instances.lock().unwrap().get(failed.id));
    let place = caught(|| Ok(world.location(&instance, failed.why.span))).ok().flatten();
    let place: String = place.map(|at| format!(" at {}:{}", at.line, at.column)).unwrap_or_default();
    format!("{}{place}", failed.why)
}

fn show_steps(world: &World<'_>, made: &Made, round: &Round, on_steps: &dyn Fn(String)) {
    let instances: Vec<KeptInstance> = {
        let instances = made.instances.lock().unwrap();
        round.pieces.iter().map(|(id, _)| instances.get(*id)).collect()
    };
    for instance in instances.into_iter().map(in_round) {
        let is_live: bool = matches!(instance.what, What::Main(_)) || world.crate_of(&instance).is_some_and(|krate| world.is_live(krate));
        if !is_live {
            continue;
        }
        let name: Name = world.name(&instance);
        if let Some(built) = instance.what.body().and_then(|key| caught(|| build::build(world.db, key)).ok()) {
            on_steps(format!("{name}:\n{}", build::show(world.db, &built)));
        }
        if let Some(Some(kept)) = round.shorts.get(&kept(instance)) {
            on_steps(format!("{name} shortened:\n{}", build::show_steps(world.db, &kept.short.steps)));
        }
    }
}
