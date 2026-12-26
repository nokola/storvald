//! Code that runs once: `main`, what `main` calls at one place that is in no
//! loop, and so on from there. Whoever changes it sees nothing of that in the
//! program that runs. The same with what a thread starts with, and with what makes
//! the value of a `LazyLock`, of a `OnceLock` or of a `thread_local!`: but for
//! those only the program knows whether they have run.

use hir_def::StaticId;
use hir_expand::ErasedAstId;
use hir_ty::next_solver::GenericArgs;
use ide_db::RootDatabase;
use rinko_player::message::{Function, Target};
use rinko_player::name::Name;
use rustc_hash::FxHashSet;
use syntax::SyntaxNode;
use syntax::ast::{self, AstNode, HasName};

use super::Project;
use super::made::{Made, Piece, PieceId};
use super::redo::Redo;
use super::round::Round;
use crate::refusal::caught;
use crate::world::{Home, Read, Reads, What, World, name_in_source};

/// Whoever asks who calls a function, and who calls that one, goes this far. A
/// circle has no end.
const MAX_CALLS: usize = 32;

/// The function of `std` that calls what a new thread runs.
const STARTS_THREAD: &str = "std::sys::backtrace::__rust_begin_short_backtrace::<";

/// How the type of a static begins that makes its value itself, when it is used
/// for the first time.
const LAZY: &str = "std::sync::lazy_lock::LazyLock<";

/// The same for the types whose functions are given what makes the value:
/// `OnceLock::get_or_init`, and what `thread_local!` writes.
const ONCE_LOCK: &str = "std::sync::once_lock::OnceLock<";
const THREAD_LOCAL: &str = "std::sys::thread_local::native::lazy::Storage<";

/// A piece that does something else with an edit than before.
pub struct Other {
    id: PieceId,
    /// What the player knows the old version by.
    old_name: Name,
    /// What of the edit it is made of, before and now.
    edited: Reads,
    /// Of `What::BeforeMain`: the statics that it calls and did not before, or the
    /// other way round.
    called: Vec<StaticId>,
}

/// Who runs a piece that runs once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Starter {
    Main,
    Thread,
    /// The first use of the static with this name, whose value it makes.
    FirstUse(Name),
}

/// Changed code that may have run already, or still runs. Only the program knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MayBeLate {
    /// See `Change::once`.
    pub code: Target,
    /// What changed, by its names in the source.
    pub names: Vec<String>,
}

/// What an edit changed of code that runs once.
#[derive(Debug, Default)]
pub struct AtStart {
    /// What of it ran at the start. The names in the source: of functions,
    /// constants, statics and types.
    pub names: Vec<String>,
    pub may_be_late: Vec<MayBeLate>,
}

impl Made {
    /// Ask before `keep`.
    pub fn others(&self, round: &Round, redo: &Redo) -> Vec<Other> {
        let has_other_data = |piece: &Piece| piece.data.iter().any(|name| round.digests.contains_key(name));
        let changed = round.pieces.iter().filter(|(id, piece)| self.does_other(*id, piece) || has_other_data(piece));
        let of = |(id, now): &(PieceId, Piece)| {
            let old = self.piece(*id)?;
            let mut edited: Reads = Reads::new();
            old.origin.reads.iter().chain(&now.origin.reads).filter(|read| redo.reads.contains(read)).for_each(|read| read.add_to(&mut edited));
            let of_one_alone = old.needs.iter().chain(&now.needs).filter(|need| !(old.needs.contains(need) && now.needs.contains(need)));
            let called: Vec<StaticId> = if let What::BeforeMain(_) = self.instance(*id).what { self.statics_in(of_one_alone) } else { Vec::new() };
            Some(Other { id: *id, old_name: old.function.name, edited, called })
        };
        changed.filter_map(of).collect()
    }

    /// `None`: it can run again, or nobody knows.
    fn starter_of(&self, world: &World<'_>, id: PieceId, main: PieceId) -> Option<Starter> {
        self.start_of(id, main).or_else(|| self.first_use_of(world, id).map(Starter::FirstUse))
    }

    fn start_of(&self, mut id: PieceId, main: PieceId) -> Option<Starter> {
        for _ in 0..MAX_CALLS {
            if id == main {
                return Some(Starter::Main);
            }
            if self.piece(id).is_some_and(starts_thread) {
                return Some(Starter::Thread);
            }
            let mut users = self.users_of(id);
            let (Some((user, piece)), None) = (users.next(), users.next()) else { return None };
            if !piece.once.contains(&id) {
                return None;
            }
            id = user;
        }
        None
    }

    /// The static whose first use runs this piece, where nothing else does.
    fn first_use_of(&self, world: &World<'_>, id: PieceId) -> Option<Name> {
        let mut found: Option<Name> = None;
        let mut all: Vec<PieceId> = vec![id];
        let mut next: usize = 0;
        while let Some(id) = all.get(next).copied() {
            next += 1;
            if let Some(of) = self.static_made_by(world, id) {
                if found.replace(of).is_some_and(|other| other != of) {
                    return None;
                }
                continue;
            }
            let mut is_used: bool = false;
            for (user, piece) in self.users_of(id) {
                is_used = true;
                // Neither calls it: a static has its address, and `OnceLock` puts
                // it behind a `dyn`.
                let is_handed_on: bool = matches!(self.instance(user).what, What::Static(_)) || self.is_method_of(user, ONCE_LOCK);
                if !is_handed_on && !piece.once.contains(&id) {
                    return None;
                }
                if !all.contains(&user) {
                    all.push(user);
                }
            }
            // It is `main`.
            if !is_used {
                return None;
            }
        }
        found
    }

    /// The static whose value the piece makes when the static is used for the first
    /// time. `None`: none, or one of several.
    fn static_made_by(&self, world: &World<'_>, id: PieceId) -> Option<Name> {
        if let What::Static(of) = self.instance(id).what {
            let is_lazy: bool = type_of(world, of).is_some_and(|ty| ty.starts_with(LAZY));
            return self.piece(id).filter(|_| is_lazy).map(|piece| piece.function.name);
        }
        let of: &str = [ONCE_LOCK, THREAD_LOCAL].into_iter().find(|of| self.is_method_of(id, of))?;
        let mut found: Option<Name> = None;
        let mut waiting: Vec<PieceId> = vec![id];
        while let Some(method) = waiting.pop() {
            let method_name: Name = self.piece(method)?.function.name;
            for (user, piece) in self.users_of(method) {
                if self.is_method_of(user, of) {
                    waiting.push(user);
                    continue;
                }
                let is_its = |need: &PieceId| match self.instance(*need).what {
                    What::Static(one) => type_of(world, one).is_some_and(|ty| method_name.starts_with(&format!("<{ty}>::"))),
                    _ => false,
                };
                let mut statics = piece.needs.iter().filter(|need| is_its(need));
                let (Some(one), None) = (statics.next(), statics.next()) else { return None };
                let name: Name = self.piece(*one)?.function.name;
                if found.replace(name).is_some_and(|other| other != name) {
                    return None;
                }
            }
        }
        found
    }

    /// Whether it is a function of such a type, and no closure in one. `of`: how the
    /// name of the type begins.
    fn is_method_of(&self, id: PieceId, of: &str) -> bool {
        matches!(self.instance(id).what, What::Function(_)) && self.piece(id).and_then(|piece| piece.function.name.strip_prefix('<')).is_some_and(|name| name.starts_with(of))
    }

    /// Where the project's source has it, or who uses it if another crate does.
    fn home_of(&self, world: &World<'_>, mut id: PieceId) -> Option<Read> {
        for _ in 0..MAX_CALLS {
            if let Some(body) = world.body_id(self.instance(id).what).filter(|body| world.is_live(world.crate_of_body(*body))) {
                return Home::of(world.db, body).map(|home| home.read(world.db));
            }
            id = self.users_of(id).next()?.0;
        }
        None
    }
}

/// Whether it is the function that `STARTS_THREAD` names, or has a copy of it.
fn starts_thread(piece: &Piece) -> bool {
    let function: &Function = &piece.function;
    std::iter::once(&function.name).chain(function.copied.iter().map(|copied| &copied.name)).any(|name| name.starts_with(STARTS_THREAD))
}

/// `std::sync::once_lock::OnceLock<u32>`. `None`: Rinko knows no such type.
fn type_of(world: &World<'_>, id: StaticId) -> Option<String> {
    let ty = world.db.type_for_static(id).instantiate_identity().skip_norm_wip();
    Some(world.type_name(world.fill(ty, GenericArgs::empty()).ok()?))
}

impl Project {
    /// What of an edit the program that runs can't show, or may not show. Ask after
    /// `keep`.
    ///
    /// Nothing of a change that shows elsewhere too, or that it can't tell of.
    pub(super) fn at_start(&self, others: &[Other]) -> AtStart {
        let mut found = AtStart::default();
        let Some(main) = self.roots().first().map(|main| self.made.id(*main)) else { return found };
        let before_main: FxHashSet<PieceId> = self.made.only_before_main();
        let starter_of = |world: &World<'_>, id: PieceId| if before_main.contains(&id) { Some(Starter::Main) } else { self.made.starter_of(world, id, main) };
        let starters: Vec<(&Other, Option<Starter>)> = self.sources.in_world(|world| others.iter().map(|other| (other, starter_of(world, other.id))).collect());
        let shows: FxHashSet<Read> = starters.iter().filter(|(_, starter)| starter.is_none()).flat_map(|(other, _)| other.edited.iter().copied()).collect();
        let db: &RootDatabase = &self.sources.loaded.db;
        // One that is gone from the source has no name.
        let name_of = |id: StaticId| caught(|| Ok(name_in_source(db, id))).unwrap_or_else(|_| "main".to_string());
        found.names.extend(others.iter().flat_map(|other| &other.called).map(|id| name_of(*id)));
        for (other, starter) in starters {
            let Some(starter) = starter else { continue };
            let places: Vec<ErasedAstId> = match other.edited.is_empty() {
                true => self.sources.in_world(|world| self.made.home_of(world, other.id)).into_iter().map(Read::place).collect(),
                false => other.edited.iter().filter(|read| !shows.contains(read)).map(|read| read.place()).collect(),
            };
            let names: Vec<String> = places.iter().filter_map(|place| name_at(db, *place)).collect();
            match starter {
                // A macro wrote it, as most of what runs before `main`.
                Starter::Main if names.is_empty() => found.names.extend(self.made.before_main_by(other.id).map(name_of)),
                Starter::Main => found.names.extend(names),
                Starter::Thread if names.is_empty() => {}
                Starter::Thread => found.may_be_late.push(MayBeLate { code: Target::Function(other.old_name), names }),
                Starter::FirstUse(_) if places.is_empty() && !other.edited.is_empty() => {}
                Starter::FirstUse(of) => {
                    let names: Vec<String> = if names.is_empty() { vec![short_name(&of).to_string()] } else { names };
                    found.may_be_late.push(MayBeLate { code: Target::Data(of), names });
                }
            }
        }
        found.names.sort_unstable();
        found.names.dedup();
        found
    }
}

/// `DRAWN` for `game::DRAWN::{K#0}::{closure#0}::__RUST_STD_INTERNAL_VAL`, the name
/// of what `thread_local!` writes for it.
fn short_name(of_static: &str) -> &str {
    let named: &str = of_static.split("::{").next().unwrap_or(of_static);
    named.rsplit("::").next().unwrap_or(named)
}

/// `App::run`: what the source calls it. `None`: a macro wrote it.
fn name_at(db: &RootDatabase, place: ErasedAstId) -> Option<String> {
    place.file_id.file_id()?;
    // rust-analyzer panics about a place that no source has any more.
    let node: SyntaxNode = caught(|| Ok(place.to_ptr(db).to_node(&place.file_id.parse_or_expand(db)))).ok()?;
    let name: String = ast::AnyHasName::cast(node.clone())?.name()?.text().to_string();
    let of = node.ancestors().find_map(ast::Impl::cast).and_then(|of| of.self_ty());
    match of {
        Some(ast::Type::PathType(of)) => Some(format!("{}::{name}", of.path()?.segment()?.name_ref()?.text())),
        _ => Some(name),
    }
}

/// Why a program without a window starts again when only its start can show what
/// changed. `names`: `Update::shows_at_next_start`.
pub fn why_again(names: &[String]) -> String {
    match names.iter().any(|name| name == "main") {
        true => "`main` changed while it ran".to_string(),
        false => format!("your change in {} shows only at a start", listed(names)),
    }
}

/// "`a`, `b` and `c`".
pub fn listed(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match names.split_last() {
        None => String::new(),
        Some((only, [])) => only.clone(),
        Some((last, others)) => format!("{} and {last}", others.join(", ")),
    }
}
