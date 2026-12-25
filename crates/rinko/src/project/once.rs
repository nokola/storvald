//! Code that runs once: `main`, what `main` calls at one place that is in no
//! loop, and so on from there. Whoever changes it sees nothing of that in the
//! program that runs.

use hir_expand::ErasedAstId;
use ide_db::RootDatabase;
use rinko_player::message::HeldValue;
use rinko_player::name::Name;
use rustc_hash::FxHashSet;
use syntax::SyntaxNode;
use syntax::ast::{self, AstNode, HasName};

use super::Project;
use super::made::{Made, Piece, PieceId};
use super::redo::Redo;
use super::round::Round;
use crate::refusal::caught;
use crate::world::{Home, Read, Reads};

/// The function of `std` that calls what a new thread runs.
const STARTS_THREAD: &str = "std::sys::backtrace::__rust_begin_short_backtrace::<";

/// A piece that does something else with an edit than before.
pub struct Other {
    id: PieceId,
    /// What the player knows the old version by.
    old_name: Name,
    /// What of the edit it is made of, before and now.
    edited: Reads,
}

/// Who runs a piece that runs once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Starter {
    Main,
    Thread,
}

/// What an edit changed of code that runs once.
#[derive(Debug, Default)]
pub struct AtStart {
    /// The names in the source: of functions, constants, statics and types.
    pub names: Vec<String>,
    /// The functions that threads start with, each with why it matters.
    pub in_threads: Vec<HeldValue>,
}

impl Made {
    /// Ask before `keep`.
    pub fn others(&self, round: &Round, redo: &Redo) -> Vec<Other> {
        let changed = round.pieces.iter().filter(|(id, piece)| self.does_other(*id, piece));
        let of = |(id, now): &(PieceId, Piece)| {
            let old = self.piece(*id)?;
            let mut edited: Reads = Reads::new();
            old.origin.reads.iter().chain(&now.origin.reads).filter(|read| redo.reads.contains(read)).for_each(|read| read.add_to(&mut edited));
            Some(Other { id: *id, old_name: old.function.name, edited })
        };
        changed.filter_map(of).collect()
    }

    /// `None`: it can run again, or nobody knows.
    fn starter_of(&self, mut id: PieceId, main: PieceId) -> Option<Starter> {
        // A circle has no end.
        const MAX_CALLS: usize = 32;
        for _ in 0..MAX_CALLS {
            if id == main {
                return Some(Starter::Main);
            }
            if self.piece(id).is_some_and(|piece| piece.function.name.starts_with(STARTS_THREAD)) {
                return Some(Starter::Thread);
            }
            let mut users = self.all().filter(|(_, piece)| piece.needs.contains(&id));
            let (Some((user, piece)), None) = (users.next(), users.next()) else { return None };
            if !piece.once.contains(&id) {
                return None;
            }
            id = user;
        }
        None
    }
}

impl Project {
    /// What only the next start shows of an edit. Ask after `keep`.
    ///
    /// Nothing of a change that shows elsewhere too, or that it can't tell of.
    pub(super) fn at_start(&self, others: &[Other]) -> AtStart {
        let mut found = AtStart::default();
        let Some(main) = self.roots().first().map(|main| self.made.id(*main)) else { return found };
        let starters: Vec<(&Other, Option<Starter>)> = others.iter().map(|other| (other, self.made.starter_of(other.id, main))).collect();
        let shows: FxHashSet<Read> = starters.iter().filter(|(_, starter)| starter.is_none()).flat_map(|(other, _)| other.edited.iter().copied()).collect();
        for (other, starter) in starters {
            let Some(starter) = starter else { continue };
            let own: Option<Read> = self.sources.in_world(|world| Home::of(world.db, world.body_id(self.made.instance(other.id).what)?).map(|home| home.read(world.db)));
            let places: Vec<ErasedAstId> = match other.edited.is_empty() {
                true => own.into_iter().map(Read::place).collect(),
                false => other.edited.iter().filter(|read| !shows.contains(read)).map(|read| read.place()).collect(),
            };
            let names: Vec<String> = places.into_iter().filter_map(|place| name_at(&self.sources.loaded.db, place)).collect();
            match starter {
                Starter::Main => found.names.extend(names),
                Starter::Thread if names.is_empty() => {}
                Starter::Thread => {
                    let why: String = format!("a thread went on without your change in {}", listed(&names));
                    found.in_threads.push(HeldValue { function: other.old_name, why: why.into() });
                }
            }
        }
        found.names.sort_unstable();
        found.names.dedup();
        found
    }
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
