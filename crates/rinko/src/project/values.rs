//! What becomes of the values a running program holds, when an edit changed
//! their types.

use hir_def::FunctionId;
use hir_ty::next_solver::GenericArgs;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use rinko_player::message::{Change, HeldValue};
use rustc_hash::FxHashMap;
use vfs::FileId;

use super::convert::{self, Edit, GiveUp, OLD_MODULE, Plan};
use super::made::PieceId;
use super::redo::Redo;
use super::round::Round;
use super::Project;
use super::sources::db_text;
use crate::refusal::caught;
use crate::world::{Instance, Read, What};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Values {
    /// They look as before.
    #[default]
    Same,
    /// `Update::change` makes new ones of those of these types.
    Converted { changed: Vec<String> },
    /// The program can't go on with them: it has to start again
    /// (`Project::everything`).
    Lost { changed: Vec<String>, why: String },
}

/// What is to be done about them, found out while the old types are still
/// known.
pub struct Planned {
    changed: Vec<String>,
    /// `None`: no value of these types outlives a call of the project's code.
    plan: Result<Option<Plan>, GiveUp>,
    /// Those of functions that may be running now.
    held: Vec<HeldValue>,
}

impl Planned {
    /// Whether the program has values that have to become others, or may have.
    pub fn has_work(&self) -> bool {
        !matches!(self.plan, Ok(None))
    }
}

impl Project {
    /// `None`: no type changed, and no trait's table. `round`: the project's new
    /// code.
    pub(super) fn plan_values(&self, round: &Round) -> Option<Planned> {
        let mut changed: Vec<String> = self.made.reshaped(round);
        let traits: Vec<String> = self.made.reshaped_tables(round);
        if changed.is_empty() && traits.is_empty() {
            return None;
        }
        if self.has_values_before_main(&round.redo) {
            changed.extend(traits);
            return Some(Planned { changed, plan: Err(GiveUp::new("what ran before `main` holds a value that changed")), held: Vec::new() });
        }
        let (plan, held) = self.sources.in_world(|world| {
            let boxed: Vec<_> = self.made.boxed().collect();
            let holds: Vec<_> = self.made.holds().collect();
            let edit = Edit { world, before: self.made.types(), now: round.types(), traits: &traits, live: &self.sources.loaded.live, takers: &self.sources.loaded.takers, held_before: &self.held, statics: &self.made.statics(round), boxed: &boxed, holds: &holds, paths: &self.paths };
            let plan = or_give_up(|| Plan::make(&edit));
            let held = if plan.is_ok() { or_give_up(|| Ok(convert::in_functions(&edit))) } else { Ok(Vec::new()) };
            match held {
                Ok(held) => (plan, held),
                Err(why) => (Err(why), Vec::new()),
            }
        });
        changed.extend(traits);
        Some(Planned { changed, plan, held })
    }

    /// Whether a static or a constant that only code before `main` reads has a type in it
    /// that the edit changed.
    ///
    /// Needed because the program has it in a list by now, often behind a `dyn`, and in
    /// which one nobody knows.
    fn has_values_before_main(&self, redo: &Redo) -> bool {
        let is_value = |id: &PieceId| matches!(self.made.instance(*id).what, What::Static(_) | What::Const(_) | What::Promoted { .. });
        self.made.only_before_main().iter().filter(|id| is_value(id)).filter_map(|id| self.made.piece(*id)).any(|piece| {
            let is_all: bool = redo.all_of.has_one_of(piece.origin.crates);
            piece.origin.reads.iter().any(|read| matches!(read, Read::Type(_)) && (is_all || redo.reads.contains(read)))
        })
    }

    /// Adds to `change`, the project's new code, what converts the values.
    pub(super) fn convert_values(&mut self, planned: Planned, change: &mut Change) -> Values {
        let Planned { changed, plan, held } = planned;
        change.held = held;
        let done: Result<(), GiveUp> = match plan {
            Ok(None) => return Values::Same,
            Ok(Some(plan)) => self.carry_out(&plan, change),
            Err(why) => Err(why),
        };
        match done {
            Ok(()) => Values::Converted { changed },
            Err(why) => Values::Lost { changed, why: why.to_string() },
        }
    }

    /// Makes the code of the added source, and takes the source away again.
    fn carry_out(&mut self, plan: &Plan, change: &mut Change) -> Result<(), GiveUp> {
        let texts: FxHashMap<FileId, String> = plan.added.iter().map(|one| (one.file, db_text(&self.sources.loaded.db, one.file).to_string())).collect();
        let mut with_added: FxHashMap<FileId, String> = texts.clone();
        plan.write_into(&mut with_added);
        set_texts(&mut self.sources.loaded.db, with_added);
        let made = or_give_up(|| self.make_converters(plan));
        set_texts(&mut self.sources.loaded.db, texts);

        let (round, names) = made?;
        // Not kept: no later code has to do with it.
        let (functions, data) = round.into_parts();
        change.functions.extend(functions);
        change.data.extend(data);
        change.convert = names;
        Ok(())
    }

    /// The code of the plan's functions, and the names to call them by.
    fn make_converters(&self, plan: &Plan) -> Result<(Round, Vec<String>), GiveUp> {
        let db = &self.sources.loaded.db;
        let find = |(krate, name): &(base_db::Crate, &str)| {
            let root = hir::Crate::from(*krate).root_module(db);
            let within = root.children(db).find(|module| module.name(db).is_some_and(|name| name.as_str() == OLD_MODULE))?;
            within.declarations(db).into_iter().find_map(|item| match item {
                hir::ModuleDef::Function(function) if function.name(db).as_str() == *name => FunctionId::try_from(function).ok(),
                _ => None,
            })
        };
        let found: Option<Vec<FunctionId>> = plan.calls.iter().map(find).collect();
        let roots: Vec<Instance<'_>> = found.ok_or_else(|| GiveUp::new("the source Rinko added is not there"))?.into_iter().map(|id| Instance { what: What::Main(id), args: GenericArgs::empty() }).collect();
        let round: Round = self.sources.round(&self.made, &roots, &Redo::default(), &FxHashMap::default(), true);
        if let Some(failed) = round.failed.iter().find(|failed| failed.is_live) {
            return Err(GiveUp::new(format!("`{}`: {}", failed.name, failed.why)));
        }
        plan.check(round.types())?;
        let names: Vec<String> = self.sources.in_world(|world| roots.iter().map(|root| world.name(root).to_string()).collect());
        Ok((round, names))
    }

    /// Learns which types the crate that runs the program may hold.
    pub(super) fn note_held(&mut self) {
        self.held = self.sources.in_world(|world| convert::held_by(world, &self.sources.loaded.live, &self.sources.loaded.takers));
    }
}

/// Gives up where `work` panics: the program then starts again.
fn or_give_up<T>(work: impl FnOnce() -> Result<T, GiveUp>) -> Result<T, GiveUp> {
    caught(|| Ok(work())).unwrap_or_else(|why| {
        why.keep_fault();
        Err(GiveUp::new("there is a fault in Rinko"))
    })
}

fn set_texts(db: &mut RootDatabase, texts: FxHashMap<FileId, String>) {
    let mut change = ChangeWithProcMacros::default();
    texts.into_iter().for_each(|(file, text)| change.change_file(file, Some(text)));
    db.apply_change(change);
}
