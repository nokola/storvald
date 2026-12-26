//! Everything the program is made of: which piece needs which, and what the
//! player has of each.

use std::hash::{Hash, Hasher};
use std::mem;
use std::sync::{Arc, Mutex, OnceLock};

use base_db::Crate;
use hir_def::StaticId;
use hir_expand::ErasedAstId;
use hir_ty::next_solver::Ty;
use ide_db::RootDatabase;
use rinko_player::message::{self, AtPanic, Data, DropAtPanic, Function, Link};
use rinko_player::name::{Name, NameMap, NameSet};
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};

use super::bodies::{BodyNames, SharedBodies, Shorts};
use super::failed::Failed;
use super::libraries::Lack;
use super::redo::{Origin, Redo};
use super::round::Round;
use crate::code::{self, Boxed};
use crate::steps::Gap;
use crate::world::{CrateSet, Home, Instance, LiveType, Read, StartLine, TableShape, What, World};

#[derive(Default)]
pub struct Made {
    pub(super) instances: Mutex<Instances>,
    /// By `PieceId`. `None`: nothing needs it any more, or it could not be
    /// made.
    pieces: Vec<Option<Piece>>,
    /// Every piece of data the player has, by name.
    data: NameMap<KnownData>,
    /// The project's own types as the player's values have them.
    types: Types<'static>,
    /// What decides about the tables of the project's own traits, by the trait's
    /// name.
    tables: FxHashMap<String, TableShape>,
    /// Those the newest source has: the others are gone from it, but the
    /// running program may still have values of them.
    types_in_source: FxHashSet<String>,
    /// The steps of functions in crates that nobody edits: they stay the same
    /// as long as the project is open.
    pub(super) lasting: SharedBodies,
    pub(super) shorts: Shorts,
    /// What `Short::waits` was of functions that have no steps now, or had
    /// others before.
    waited: FxHashMap<KeptInstance, bool>,
    /// The names in each of the project's own bodies.
    names: FxHashMap<Read, BodyNames>,
    /// What the source lacks in those that lack something.
    gaps: FxHashMap<Read, Vec<Gap>>,
    /// Bodies that could not be made. Any edit can fix one, or change what is
    /// made of it.
    pub(super) broken: Vec<Read>,
    /// What `that_name` can be asked for.
    words: Vec<String>,
    /// `Piece::holds` of the versions that are not the newest: a thread can still
    /// be in one.
    older_holds: NameMap<Vec<Ty<'static>>>,
    /// By `PieceId`, the pieces that need it. Empty until somebody asks.
    users: OnceLock<Vec<Vec<PieceId>>>,
}

/// Types of the project, by name.
pub type Types<'db> = FxHashMap<String, LiveType<'db>>;

struct KnownData {
    data: Arc<Data>,
    digest: u64,
    /// Its place among all that was sent: a value comes after those it is
    /// made of.
    order: usize,
    /// Which of `Made::words` are in it.
    words: Box<[usize]>,
}

/// An instance that outlives a round. Rust-analyzer gives each type and each
/// closure one number or address for as long as it runs, so the same instance
/// is the same value in every round.
pub type KeptInstance = Instance<'static>;

/// A number for each instance that was ever needed.
///
/// Needed for speed: a round looks at every piece of the program, and an
/// instance takes ten times as long to look up as a number.
#[derive(Default)]
pub struct Instances {
    ids: FxHashMap<KeptInstance, PieceId>,
    all: Vec<KeptInstance>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PieceId(u32);

pub struct Piece {
    /// What the players run.
    pub function: Arc<Function>,
    /// The same code, with the lines that the source had when it was last made.
    pub newest: Arc<Function>,
    /// By `Within`, where the source of `newest` started then (`Lines::starts`).
    pub starts: Box<[Option<StartLine>]>,
    /// Of `function`, but for its lines.
    pub digest: u64,
    /// The same without its name, and without the lines that its panics name: a
    /// line more above it changes nothing that it does.
    pub meaning: u64,
    pub needs: Box<[PieceId]>,
    /// Those of `needs` that it calls at one place alone, which is in no loop.
    pub once: Box<[PieceId]>,
    pub boxed: Vec<Boxed<'static>>,
    /// See `code::Made`.
    pub holds: Box<[Ty<'static>]>,
    /// The C libraries it calls that the program can't have.
    pub lacks: Box<[Lack]>,
    /// The names of the data it reads.
    pub data: Box<[Name]>,
    pub origin: Origin,
    /// The last version that compiled, where the source has a newer one that
    /// does not.
    pub is_old: bool,
    /// It only says why there is no code: Rinko can't make any.
    pub is_refused: bool,
    /// See `code::Made`: an edit can give the other one code, and does not change
    /// this one.
    pub is_alone: bool,
    /// The source of it does not compile.
    pub has_mistake: bool,
}

/// Which code a player has.
pub struct HeldCode {
    /// Each with its digest.
    pieces: FxHashMap<PieceId, u64>,
    data: NameMap<u64>,
}

impl PieceId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl Instances {
    pub fn id(&mut self, of: KeptInstance) -> PieceId {
        *self.ids.entry(of).or_insert_with(|| {
            self.all.push(of);
            PieceId(self.all.len() as u32 - 1)
        })
    }

    pub fn get(&self, id: PieceId) -> KeptInstance {
        self.all[id.index()]
    }
}

impl Made {
    /// `words`: what `that_name` will be asked for.
    pub fn looking_for(words: Vec<String>) -> Made {
        Made { words, ..Made::default() }
    }

    pub fn piece(&self, id: PieceId) -> Option<&Piece> {
        self.pieces.get(id.index())?.as_ref()
    }

    pub fn has_data(&self, name: Name, digest: u64) -> bool {
        self.data.get(&name).is_some_and(|known| known.digest == digest)
    }

    /// What the source lacks in the bodies that the program is made of, each
    /// with the item it is in.
    pub fn gaps(&self) -> impl Iterator<Item = (ErasedAstId, &Gap)> {
        let is_needed = |read: &Read| self.pieces.iter().flatten().any(|piece| piece.origin.reads.contains(read));
        self.gaps.iter().filter(move |(read, _)| is_needed(read)).flat_map(|(read, gaps)| gaps.iter().map(|gap| (read.place(), gap)))
    }

    /// The C libraries that the program lacks.
    pub fn lacks(&self) -> impl Iterator<Item = &Lack> {
        self.pieces.iter().flatten().flat_map(|piece| &piece.lacks)
    }

    /// The names in each of the project's own bodies.
    pub fn names(&self) -> &FxHashMap<Read, BodyNames> {
        &self.names
    }

    /// The programs that have others to run before `main` than when their code was
    /// made.
    pub fn with_others_before_main(&self, world: &World<'_>) -> Vec<KeptInstance> {
        let is_other = |(program, piece): &(Crate, &Piece)| world.before_main(*program) != self.statics_in(&piece.needs);
        self.before_main().iter().filter(|one| is_other(one)).map(|(program, _)| Instance::whole(What::BeforeMain(*program))).collect()
    }

    /// The programs that there is code of: several with tests.
    pub fn programs(&self) -> Vec<Crate> {
        self.before_main().iter().map(|(program, _)| *program).collect()
    }

    /// What has an effect only before `main`: what `What::BeforeMain` calls, with all that
    /// nothing else needs.
    pub fn only_before_main(&self) -> FxHashSet<PieceId> {
        let callers: Vec<PieceId> = self.programs().into_iter().map(|program| self.id(Instance::whole(What::BeforeMain(program)))).collect();
        if callers.iter().filter_map(|id| self.piece(*id)).all(|piece| piece.needs.is_empty()) {
            return FxHashSet::default();
        }
        let mut found: FxHashSet<PieceId> = self.reach(callers.clone());
        let is_shared = |found: &FxHashSet<PieceId>, id: PieceId| !callers.contains(&id) && self.users_of(id).any(|(user, _)| !found.contains(&user));
        let mut shared: Vec<PieceId> = found.iter().copied().filter(|id| is_shared(&found, *id)).collect();
        while let Some(id) = shared.pop() {
            if found.remove(&id) {
                shared.extend(self.piece(id).into_iter().flat_map(|piece| &piece.needs).filter(|need| found.contains(need)));
            }
        }
        found
    }

    /// Statics that only code before `main` reads.
    pub fn statics_before_main(&self) -> Vec<Name> {
        let is_static = |id: &PieceId| matches!(self.instance(*id).what, What::Static(_));
        self.only_before_main().into_iter().filter(is_static).filter_map(|id| Some(self.piece(id)?.function.name)).collect()
    }

    /// The static through which `What::BeforeMain` calls this one of `only_before_main`.
    pub fn before_main_by(&self, id: PieceId) -> Option<StaticId> {
        let mut seen: Vec<PieceId> = vec![id];
        let mut next: usize = 0;
        while let Some(id) = seen.get(next).copied() {
            next += 1;
            for (user, _) in self.users_of(id) {
                match (self.instance(user).what, self.instance(id).what) {
                    (What::BeforeMain(_), What::Static(of)) => return Some(of),
                    _ if seen.contains(&user) => {}
                    _ => seen.push(user),
                }
            }
        }
        None
    }

    fn before_main(&self) -> Vec<(Crate, &Piece)> {
        let instances = self.instances.lock().unwrap();
        let program_of = |id: PieceId| if let What::BeforeMain(program) = instances.get(id).what { Some(program) } else { None };
        self.all().filter_map(|(id, piece)| Some((program_of(id)?, piece))).collect()
    }

    /// The functions of all pieces that `redo` changes, but for those that stay what they
    /// are: `Id::new` in a function that reads another field.
    ///
    /// Not the constants: a piece has the value of each one it uses in it.
    pub fn functions_with(&self, db: &RootDatabase, redo: &Redo) -> FxHashSet<Read> {
        let changed = self.all().filter(|(id, piece)| self.is_changed(*id, piece, redo));
        let mut found: FxHashSet<Read> = changed.flat_map(|(_, piece)| &piece.origin.reads).copied().filter(|read| matches!(read, Read::Body(_))).collect();
        // Whether one of those made of its own source changes. One that is copied into all that
        // call it has short steps alone.
        let mut own: FxHashMap<Read, bool> = FxHashMap::default();
        let mut note = |of: KeptInstance, is_changed: bool| {
            let home: Option<Read> = of.what.body().and_then(|body| Home::of(db, body.owner(db))).map(|home| home.read(db));
            if let Some(read) = home.filter(|read| found.contains(read)) {
                *own.entry(read).or_default() |= is_changed;
            }
        };
        self.all().filter(|(_, piece)| !piece.origin.is_settled()).for_each(|(id, piece)| note(self.instance(id), self.is_changed(id, piece, redo)));
        self.open_shorts().for_each(|(of, short)| note(*of, !short.is_current(of, redo)));
        found.retain(|read| own.get(read).copied().unwrap_or(true));
        found
    }

    /// Whether this one stays as it is.
    pub fn is_current(&self, id: PieceId, redo: &Redo) -> bool {
        self.piece(id).is_some_and(|piece| !self.is_changed(id, piece, redo) && (piece.origin.is_settled() || !(piece.is_old || piece.is_refused || piece.is_alone || !piece.lacks.is_empty())))
    }

    fn is_changed(&self, id: PieceId, piece: &Piece, redo: &Redo) -> bool {
        // Most rounds go through all pieces, and nearly all of those settled.
        !piece.origin.is_settled() && redo.changes(&self.instances.lock().unwrap().get(id), &piece.origin)
    }

    /// Whether a call of this function might take long when those that call it
    /// were made. `None`: none was.
    pub fn waited(&self, of: &KeptInstance) -> Option<bool> {
        self.shorts.get(of).map(|kept| kept.short.waits).or_else(|| self.waited.get(of).copied())
    }

    /// What the round made is what there is: the next one starts from here.
    pub fn keep(&mut self, round: Round) -> Vec<Failed> {
        self.users.take();
        for failed in &round.failed {
            if let Some(Some(old)) = self.pieces.get_mut(failed.id.index()) {
                (old.is_old, old.has_mistake) = (!old.is_refused, failed.why.is_mistake);
            }
        }
        self.pieces.resize_with(self.instances.get_mut().unwrap().all.len(), || None);
        let mut older: Vec<Piece> = round.pieces.into_iter().filter_map(|(id, piece)| self.pieces[id.index()].replace(piece)).collect();
        // What nothing needs any more is made anew when something does again:
        // rounds in between do not look whether an edit changed it.
        let unneeded = self.pieces.iter_mut().enumerate().filter(|(at, _)| !round.needed.get(*at).is_some_and(|is_needed| *is_needed));
        older.extend(unneeded.filter_map(|(_, piece)| piece.take()));
        for Piece { function, holds, .. } in older.into_iter().filter(|piece| !piece.holds.is_empty()) {
            let known: &mut Vec<Ty<'static>> = self.older_holds.entry(function.name).or_default();
            holds.into_iter().for_each(|ty| if !known.contains(&ty) { known.push(ty) });
        }
        self.broken = round.failed.iter().filter_map(|failed| failed.read).collect();
        self.gaps.retain(|read, _| !round.names.contains_key(read));
        self.gaps.extend(round.gaps);
        self.names.extend(round.names);
        self.shorts.retain(|of, kept| {
            let stays: bool = kept.is_current(of, &round.redo);
            if !stays {
                self.waited.insert(*of, kept.short.waits);
            }
            stays
        });
        for (of, kept) in round.shorts {
            match kept {
                Some(kept) => _ = self.shorts.insert(of, kept),
                // `shorten` takes it for one that may take long.
                None => _ = self.waited.insert(of, true),
            }
        }
        // Nobody may copy from these any more once they can be made, and no name in
        // the source says when that is: `Kind` can be compared again when the type
        // of its field can.
        for failed in &round.failed {
            let of: KeptInstance = self.instances.get_mut().unwrap().get(failed.id);
            if self.shorts.get(&of).is_some_and(|kept| !kept.origin.is_settled()) && let Some(kept) = self.shorts.remove(&of) {
                self.waited.insert(of, kept.short.waits);
            }
        }
        for one in round.data {
            let digest: u64 = round.digests[&one.name];
            let order: usize = self.data.get(&one.name).map_or(self.data.len(), |old| old.order);
            self.data.insert(one.name, KnownData { words: words_in(&one, &self.words), data: one, digest, order });
        }
        if round.redo.all_of == CrateSet::ALL {
            self.types_in_source.clear();
        }
        self.types_in_source.extend(round.types.keys().cloned());
        self.types.extend(round.types);
        self.tables.extend(round.tables);
        round.failed
    }

    /// The project's types as the player's values have them.
    pub fn types<'db>(&self) -> &Types<'db> {
        // SAFETY: as `in_round`.
        unsafe { mem::transmute::<&Types<'static>, &Types<'db>>(&self.types) }
    }

    /// Statics of the project that the player has, and the round's code uses.
    pub fn statics(&self, round: &Round) -> Vec<StaticId> {
        self.statics_in(round.pieces.iter().map(|(id, _)| id).filter(|id| self.piece(**id).is_some()))
    }

    /// The statics among these.
    pub fn statics_in<'a>(&self, ids: impl IntoIterator<Item = &'a PieceId>) -> Vec<StaticId> {
        let instances = self.instances.lock().unwrap();
        let static_of = |id: &PieceId| if let What::Static(of) = instances.get(*id).what { Some(of) } else { None };
        ids.into_iter().filter_map(static_of).collect()
    }

    /// The values the player's code puts behind a `dyn`.
    pub fn boxed<'a, 'db: 'a>(&'a self) -> impl Iterator<Item = &'a Boxed<'db>> {
        // SAFETY: as `in_round`.
        self.pieces.iter().flatten().flat_map(|piece| &piece.boxed).map(|one| unsafe { mem::transmute::<&Boxed<'static>, &Boxed<'db>>(one) })
    }

    /// The types of the values that each function has, in any version that may
    /// still run. A function can come twice.
    pub fn holds<'a, 'db: 'a>(&'a self) -> impl Iterator<Item = (Name, &'a [Ty<'db>])> {
        let newest = self.pieces.iter().flatten().map(|piece| (piece.function.name, &*piece.holds));
        let all = newest.chain(self.older_holds.iter().map(|(name, holds)| (*name, holds.as_slice())));
        // SAFETY: as `in_round`.
        all.map(|(name, holds)| (name, unsafe { mem::transmute::<&[Ty<'static>], &[Ty<'db>]>(holds) }))
    }

    /// Forgets what only an older source had: for a program that starts anew,
    /// from `roots`.
    pub fn forget_old(&mut self, roots: &[Instance<'_>]) {
        self.users.take();
        self.older_holds.clear();
        let used: FxHashSet<PieceId> = self.reach(self.ids(roots.iter().map(|root| kept(*root))));
        self.pieces.iter_mut().enumerate().filter(|(at, _)| !used.contains(&PieceId(*at as u32))).for_each(|(_, piece)| *piece = None);
        // What older versions of the source read. It can name functions that
        // are gone.
        self.forget_unread_data();
        self.types.retain(|name, _| self.types_in_source.contains(name));
    }

    fn ids(&self, of: impl IntoIterator<Item = KeptInstance>) -> Vec<PieceId> {
        let mut instances = self.instances.lock().unwrap();
        of.into_iter().map(|instance| instances.id(instance)).collect()
    }

    pub fn id(&self, of: Instance<'_>) -> PieceId {
        self.instances.lock().unwrap().id(kept(of))
    }

    pub fn instance<'db>(&self, id: PieceId) -> Instance<'db> {
        in_round(self.instances.lock().unwrap().get(id))
    }

    fn instances_of(&self, ids: impl IntoIterator<Item = PieceId>) -> FxHashSet<KeptInstance> {
        let instances = self.instances.lock().unwrap();
        ids.into_iter().map(|id| instances.get(id)).collect()
    }

    /// The pieces there are.
    pub(super) fn all(&self) -> impl Iterator<Item = (PieceId, &Piece)> {
        self.pieces.iter().enumerate().filter_map(|(at, piece)| Some((PieceId(at as u32), piece.as_ref()?)))
    }

    /// Everything these need, and they themselves.
    fn reach(&self, from: Vec<PieceId>) -> FxHashSet<PieceId> {
        let mut found: FxHashSet<PieceId> = from.iter().copied().collect();
        let mut waiting: Vec<PieceId> = from;
        while let Some(next) = waiting.pop() {
            let needs = self.piece(next).into_iter().flat_map(|piece| &piece.needs);
            waiting.extend(needs.copied().filter(|need| found.insert(*need)));
        }
        found
    }

    /// Everything that needs one of these, however far away, and they
    /// themselves.
    pub fn users(&self, of: FxHashSet<KeptInstance>) -> FxHashSet<KeptInstance> {
        if of.is_empty() {
            return of;
        }
        let mut waiting: Vec<PieceId> = self.ids(of);
        let mut found: FxHashSet<PieceId> = waiting.iter().copied().collect();
        while let Some(next) = waiting.pop() {
            waiting.extend(self.users_of(next).map(|(user, _)| user).filter(|user| found.insert(*user)));
        }
        self.instances_of(found)
    }

    /// The pieces that need this one.
    pub(super) fn users_of(&self, id: PieceId) -> impl Iterator<Item = (PieceId, &Piece)> {
        let users: &Vec<Vec<PieceId>> = self.users.get_or_init(|| {
            let mut users: Vec<Vec<PieceId>> = vec![Vec::new(); self.pieces.len()];
            for (user, piece) in self.all() {
                // One that was not made has no place.
                piece.needs.iter().for_each(|need| _ = users.get_mut(need.index()).map(|of| of.push(user)));
            }
            users
        });
        users.get(id.index()).into_iter().flatten().filter_map(|user| Some((*user, self.piece(*user)?)))
    }

    /// The pieces that do something else with this round's code than before.
    /// Ask before `keep`.
    pub fn changed(&self, round: &Round) -> FxHashSet<KeptInstance> {
        let new = || round.pieces.iter().map(|(id, piece)| (*id, piece));
        let mut found: FxHashSet<PieceId> = new().filter(|(id, piece)| self.does_other(*id, piece)).map(|(id, _)| id).collect();
        let data: NameSet = round.data.iter().map(|data| data.name).filter(|name| self.data.contains_key(name)).collect();
        if !data.is_empty() {
            let reads = self.all().chain(new()).filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name)));
            found.extend(reads.map(|(id, _)| id));
        }
        self.instances_of(found)
    }

    /// Whether the program does something else with this round's code than before.
    /// Ask before `keep`.
    pub fn is_changed_by(&self, round: &Round) -> bool {
        round.pieces.iter().any(|(id, piece)| self.does_other(*id, piece)) || round.data.iter().any(|data| self.data.contains_key(&data.name))
    }

    pub(super) fn does_other(&self, id: PieceId, now: &Piece) -> bool {
        self.piece(id).is_none_or(|old| (old.meaning, old.is_refused) != (now.meaning, now.is_refused))
    }

    /// The pieces that read a text with one of these words in it, which are
    /// among those of `looking_for`.
    pub fn that_name(&self, words: &[&str]) -> FxHashSet<KeptInstance> {
        let has_one = |known: &KnownData| known.words.iter().any(|at| words.contains(&self.words[*at].as_str()));
        let data: NameSet = self.data.iter().filter(|(_, known)| has_one(known)).map(|(name, _)| *name).collect();
        if data.is_empty() {
            return FxHashSet::default();
        }
        self.instances_of(self.all().filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name))).map(|(id, _)| id))
    }

    /// The pieces that call this function of a compiled crate, or are it.
    pub fn that_call(&self, name: &str, symbol: Option<&str>) -> FxHashSet<KeptInstance> {
        let is_it = |link: &Link| matches!(&link.to, message::Target::Compiled(to) if Some(to.as_str()) == symbol);
        self.instances_of(self.all().filter(|(_, piece)| piece.function.name == name || piece.function.links.iter().any(is_it)).map(|(id, _)| id))
    }

    /// The pieces that call C libraries which the program has to load.
    pub fn that_load(&self) -> FxHashSet<KeptInstance> {
        self.instances_of(self.all().filter(|(_, piece)| !piece.function.libraries.is_empty()).map(|(id, _)| id))
    }

    /// The functions that only say why their source does not compile.
    pub fn broken_functions(&self) -> NameSet {
        self.pieces.iter().flatten().filter(|piece| piece.is_refused && piece.has_mistake).map(|piece| piece.function.name).collect()
    }

    /// The pieces whose source does not compile.
    pub fn with_mistakes(&self) -> FxHashSet<KeptInstance> {
        self.instances_of(self.all().filter(|(_, piece)| piece.has_mistake).map(|(id, _)| id))
    }

    /// All that `roots` need, for a new player that runs only those.
    pub fn code_of(&self, roots: impl Iterator<Item = KeptInstance>) -> (Vec<Function>, Vec<Data>) {
        let needed: FxHashSet<PieceId> = self.reach(self.ids(roots));
        self.code(&needed.iter().filter_map(|id| self.piece(*id)).collect::<Vec<_>>())
    }

    /// Notes what `code_of` gives, for `code_since`.
    pub fn held(&self, roots: impl Iterator<Item = KeptInstance>) -> HeldCode {
        let pieces: FxHashMap<PieceId, u64> = self.reach(self.ids(roots)).into_iter().filter_map(|id| Some((id, self.piece(id)?.digest))).collect();
        let names = pieces.keys().filter_map(|id| self.piece(*id)).flat_map(|piece| &piece.data);
        let data = names.filter_map(|name| Some((*name, self.data.get(name)?.digest))).collect();
        HeldCode { pieces, data }
    }

    /// Whether a player has the newest version of all that `roots` need.
    pub fn is_held(&self, held: &HeldCode, roots: impl Iterator<Item = KeptInstance>) -> bool {
        self.reach(self.ids(roots)).iter().filter_map(|id| Some((id, self.piece(*id)?))).all(|(id, piece)| {
            let is_same = |name: &Name| self.data.get(name).is_none_or(|known| held.data.get(name) == Some(&known.digest));
            held.pieces.get(id) == Some(&piece.digest) && piece.data.iter().all(is_same)
        })
    }

    /// What a player with `held` lacks of all that `roots` need.
    ///
    /// Also the new versions of what they don't need: the player works a
    /// constant out again with every new function, and all of them have to fit
    /// together.
    pub fn code_since(&self, held: &HeldCode, roots: impl Iterator<Item = KeptInstance>) -> (Vec<Function>, Vec<Data>) {
        let mut wanted: FxHashSet<PieceId> = self.reach(self.ids(roots));
        wanted.extend(held.pieces.keys());
        let is_new = |id: &PieceId| self.piece(*id).filter(|piece| held.pieces.get(id) != Some(&piece.digest));
        let pieces: Vec<&Piece> = wanted.iter().filter_map(is_new).collect();
        let functions: Vec<Function> = pieces.iter().map(|piece| Function::clone(&piece.function)).collect();
        let of_held = self.data.values().filter(|one| held.data.contains_key(&one.data.name));
        let mut data: Vec<&KnownData> = of_held.chain(self.data_of(&pieces)).filter(|one| held.data.get(&one.data.name) != Some(&one.digest)).collect();
        data.sort_unstable_by_key(|one| one.order);
        data.dedup_by_key(|one| one.order);
        (functions, data.into_iter().map(|one| Data::clone(&one.data)).collect())
    }

    /// Everything the program needs, for a new player.
    pub fn everything(&self) -> (Vec<Function>, Vec<Data>) {
        self.code(&self.all().map(|(_, piece)| piece).collect::<Vec<_>>())
    }

    fn code(&self, pieces: &[&Piece]) -> (Vec<Function>, Vec<Data>) {
        (pieces.iter().map(|piece| Function::clone(&piece.function)).collect(), self.data_of(pieces).into_iter().map(|one| Data::clone(&one.data)).collect())
    }

    /// What they read: each after those it is made of.
    fn data_of(&self, pieces: &[&Piece]) -> Vec<&KnownData> {
        let read: NameSet = pieces.iter().flat_map(|piece| &piece.data).copied().collect();
        let mut data: Vec<&KnownData> = read.iter().filter_map(|name| self.data.get(name)).collect();
        data.sort_unstable_by_key(|one| one.order);
        data
    }

    /// Drops the data that no piece reads any more.
    pub fn forget_unread_data(&mut self) {
        let read: NameSet = self.pieces.iter().flatten().flat_map(|piece| &piece.data).copied().collect();
        self.data.retain(|name, _| read.contains(name));
    }

    /// Whether the player runs something that the source has a newer version
    /// of.
    pub fn has_old(&self) -> bool {
        self.pieces.iter().flatten().any(|piece| piece.is_old)
    }

    /// The types whose values in the player look different from what the
    /// round's code expects.
    pub fn reshaped(&self, round: &Round) -> Vec<String> {
        let mut found: Vec<String> = round.types.iter().filter(|(name, new)| self.types.get(*name).is_some_and(|old| old.shape != new.shape)).map(|(name, _)| name.clone()).collect();
        found.sort_unstable();
        found
    }

    /// The traits whose functions are at other places now in the table of a `dyn`
    /// value, or take or return something else. The player writes the new table
    /// over the old one.
    pub fn reshaped_tables(&self, round: &Round) -> Vec<String> {
        let mut found: Vec<String> = round.tables.iter().filter(|(name, new)| self.tables.get(*name).is_some_and(|old| old != *new)).map(|(name, _)| name.clone()).collect();
        found.sort_unstable();
        found
    }
}

/// Which words are in a text. One of more than 4 KB is taken for something else.
fn words_in(data: &Data, words: &[String]) -> Box<[usize]> {
    let has = |word: &String| data.bytes.len() <= 4096 && data.bytes.windows(word.len()).any(|part| part == word.as_bytes());
    (0..words.len()).filter(|at| has(&words[*at])).collect()
}

pub type HashTarget = dyn Fn(&message::Target, &mut FxHasher);

/// Of the place in the source that a panic names, only the file.
pub fn hash_without_line(target: &message::Target, to: &mut FxHasher) {
    match target {
        message::Target::Data(name) if code::is_location(name) => name.rsplitn(3, ':').last().hash(to),
        other => other.hash(to),
    }
}

fn digest_of_links(links: &[Link], hash_target: &HashTarget, to: &mut FxHasher) {
    for link in links {
        (link.at, link.kind as u8, link.add).hash(to);
        hash_target(&link.to, to);
    }
}

/// Another number for each function, and for each version of it.
pub fn digest_of_named(function: &Function) -> u64 {
    let mut digest = FxHasher::default();
    (&function.name, digest_of_function(function, &message::Target::hash)).hash(&mut digest);
    digest.finish()
}

pub fn digest_of_function(function: &Function, hash_target: &HashTarget) -> u64 {
    let mut digest = FxHasher::default();
    function.code.hash(&mut digest);
    digest_of_links(&function.links, hash_target, &mut digest);
    function.libraries.hash(&mut digest);
    let AtPanic { calls, drops } = &function.at_panic;
    calls.hash(&mut digest);
    for DropAtPanic { at, behind, extra_at, flag_at, function, then } in drops {
        (at, behind, extra_at, flag_at, function, then).hash(&mut digest);
    }
    digest.finish()
}

pub fn digest_of_data(data: &Data) -> u64 {
    let mut digest = FxHasher::default();
    (data.kind as u8, data.align, &*data.bytes, &data.init).hash(&mut digest);
    digest_of_links(&data.links, &message::Target::hash, &mut digest);
    digest.finish()
}

pub fn kept(instance: Instance<'_>) -> KeptInstance {
    // SAFETY: the types in it are pointers to values rust-analyzer frees only
    // in `collect_ty_garbage`, which Rinko never calls, and numbers it never
    // gives to another item (`revisions = usize::MAX`).
    unsafe { mem::transmute(instance) }
}

pub fn kept_type(of: LiveType<'_>) -> LiveType<'static> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(of) }
}

pub fn kept_boxed(of: Boxed<'_>) -> Boxed<'static> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(of) }
}

pub fn kept_types(of: Vec<Ty<'_>>) -> Box<[Ty<'static>]> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(of.into_boxed_slice()) }
}

pub fn in_round<'db>(instance: KeptInstance) -> Instance<'db> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(instance) }
}
