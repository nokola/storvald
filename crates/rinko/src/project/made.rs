//! Everything the program is made of: which piece needs which, and what the
//! player has of each.

use std::hash::{Hash, Hasher};
use std::mem;
use std::sync::{Arc, Mutex, OnceLock};

use hir_def::StaticId;
use intern::Symbol;
use rinko_player::message::{self, AtPanic, Data, DropAtPanic, Function, Link};
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};

use super::bodies::{Names, SharedBodies, Shorts};
use super::redo::{Origin, Redo};
use super::round::{Failed, Round};
use crate::code::{self, Boxed};
use crate::world::{Instance, LiveType, Read, What};

#[derive(Default)]
pub struct Made {
    pub(super) instances: Mutex<Instances>,
    /// By `PieceId`. `None`: nothing needs it any more, or it could not be
    /// made.
    pieces: Vec<Option<Piece>>,
    /// Every piece of data the player has, by name.
    data: FxHashMap<String, KnownData>,
    /// The project's own types as the player's values have them.
    types: Types<'static>,
    /// Those the newest source has: the others are gone from it, but the
    /// running program may still have values of them.
    types_in_source: FxHashSet<String>,
    /// The steps of functions in crates that nobody edits: they stay the same
    /// as long as the project is open.
    pub(super) lasting: SharedBodies,
    pub(super) shorts: Shorts,
    /// What `Short::waited` was of functions that have no steps now, or had
    /// others before.
    waited: FxHashMap<KeptInstance, bool>,
    /// The names in each of the project's own bodies.
    names: FxHashMap<Read, Names>,
    /// Bodies that could not be made. Any edit can mend one, or change what is
    /// made of it.
    pub(super) broken: Vec<Read>,
    /// How many rounds are in it.
    rounds: u64,
    /// What `that_name` can be asked for.
    words: Vec<String>,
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
    /// In which round it was made.
    round: u64,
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
    pub function: Arc<Function>,
    /// Of `function`, but for its lines.
    pub digest: u64,
    /// The same without its name, and without the lines that its panics name: a
    /// line more above it changes nothing that it does.
    pub meaning: u64,
    pub needs: Box<[PieceId]>,
    pub boxed: Vec<Boxed<'static>>,
    /// The names of the data it reads.
    pub data: Box<[String]>,
    pub origin: Origin,
    /// The last version that compiled, where the source has a newer one that
    /// does not.
    pub is_old: bool,
    /// It only says why there is no code: Rinko can't make any.
    pub is_refused: bool,
    /// The source of it does not compile.
    pub has_mistake: bool,
}

/// Which code a player has.
pub struct HeldCode {
    /// How many rounds there were.
    round: u64,
    /// Each with its digest.
    pieces: FxHashMap<PieceId, u64>,
    /// By `hash_of` the name, each with its digest.
    data: FxHashMap<u64, u64>,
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

    pub fn has_data(&self, name: &str, digest: u64) -> bool {
        self.data.get(name).is_some_and(|known| known.digest == digest)
    }

    /// The project's own bodies that have one of these names in them.
    pub fn users_of(&self, names: &FxHashSet<Symbol>) -> impl Iterator<Item = Read> {
        self.names.iter().filter(|(_, of)| of.used.iter().any(|name| names.contains(name))).map(|(read, _)| *read)
    }

    /// The body's name, if the type of something else can depend on it.
    pub fn name_in_types(&self, body: Read) -> Option<Symbol> {
        self.names.get(&body)?.in_types.clone()
    }

    /// The functions of all pieces that are made of one of these.
    ///
    /// Not the constants: a piece has the value of each one it uses in it.
    pub fn functions_with(&self, redo: &Redo) -> impl Iterator<Item = Read> {
        let pieces = self.all().filter(|(id, piece)| self.is_changed(*id, piece, redo));
        pieces.flat_map(|(_, piece)| &piece.origin.reads).copied().filter(|read| matches!(read, Read::Body(_)))
    }

    /// Whether this one stays as it is.
    pub fn is_current(&self, id: PieceId, redo: &Redo) -> bool {
        self.piece(id).is_some_and(|piece| !self.is_changed(id, piece, redo) && (piece.origin.is_settled || !(piece.is_old || piece.is_refused)))
    }

    fn is_changed(&self, id: PieceId, piece: &Piece, redo: &Redo) -> bool {
        // Most rounds go through all pieces, and nearly all of those settled.
        !piece.origin.is_settled && redo.changes(&self.instances.lock().unwrap().get(id), &piece.origin)
    }

    /// Whether a call of this function might take long when others were made
    /// that depend on it. `None`: none does.
    pub fn waited(&self, of: &KeptInstance) -> Option<bool> {
        self.shorts.get(of).and_then(|kept| kept.short.waited()).or_else(|| self.waited.get(of).copied())
    }

    /// All functions that have to be made again because of these, each with
    /// whether it may take long now.
    pub fn callers_of(&self, others: &[(KeptInstance, bool)]) -> FxHashSet<KeptInstance> {
        let mut callers: FxHashSet<KeptInstance> = FxHashSet::default();
        let mut found: FxHashSet<(KeptInstance, bool)> = others.iter().copied().collect();
        let mut open: Vec<(KeptInstance, bool)> = others.to_vec();
        while let Some((of, waits)) = open.pop() {
            for (caller, kept) in self.shorts.iter().filter(|(_, kept)| !kept.origin.is_settled && kept.short.calls(&of)) {
                callers.insert(*caller);
                // It may take long because of another call too. Then its callers
                // are made again for nothing.
                if kept.short.waited() == Some(!waits) && found.insert((*caller, waits)) {
                    open.push((*caller, waits));
                }
            }
        }
        callers
    }

    /// What the round made is what there is: the next one starts from here.
    pub fn keep(&mut self, round: Round) -> Vec<Failed> {
        self.users.take();
        self.rounds += 1;
        for failed in &round.failed {
            if let Some(Some(old)) = self.pieces.get_mut(failed.id.index()) {
                (old.is_old, old.has_mistake) = (!old.is_refused, failed.why.is_mistake);
            }
        }
        self.pieces.resize_with(self.instances.get_mut().unwrap().all.len(), || None);
        for (id, piece) in round.pieces {
            self.pieces[id.index()] = Some(piece);
        }
        // What nothing needs any more is made anew when something does again:
        // rounds in between do not look whether an edit changed it.
        let unneeded = self.pieces.iter_mut().enumerate().filter(|(at, _)| !round.needed.get(*at).is_some_and(|is_needed| *is_needed));
        unneeded.for_each(|(_, piece)| *piece = None);
        self.broken = round.failed.iter().filter_map(|failed| failed.read).collect();
        self.names.extend(round.names);
        self.shorts.retain(|of, kept| {
            let stays: bool = !round.redo.changes(of, &kept.origin);
            if !stays && let Some(waited) = kept.short.waited() {
                self.waited.insert(*of, waited);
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
        for one in round.data {
            let digest: u64 = round.digests[&one.name];
            let order: usize = self.data.get(&one.name).map_or(self.data.len(), |old| old.order);
            self.data.insert(one.name.clone(), KnownData { words: words_in(&one, &self.words), data: one, digest, order, round: self.rounds });
        }
        if round.redo.is_everything {
            self.types_in_source.clear();
        }
        self.types_in_source.extend(round.types.keys().cloned());
        self.types.extend(round.types);
        round.failed
    }

    /// The project's types as the player's values have them.
    pub fn types<'db>(&self) -> &Types<'db> {
        // SAFETY: as `in_round`.
        unsafe { mem::transmute::<&Types<'static>, &Types<'db>>(&self.types) }
    }

    /// Statics of the project that the player has, and the round's code uses.
    pub fn statics(&self, round: &Round) -> Vec<StaticId> {
        let instances = self.instances.lock().unwrap();
        let is_static = |(id, _): &(PieceId, Piece)| match instances.get(*id).what {
            What::Static(of) if self.piece(*id).is_some() => Some(of),
            _ => None,
        };
        round.pieces.iter().filter_map(is_static).collect()
    }

    /// The values the player's code puts behind a `dyn`.
    pub fn boxed<'a, 'db: 'a>(&'a self) -> impl Iterator<Item = &'a Boxed<'db>> {
        // SAFETY: as `in_round`.
        self.pieces.iter().flatten().flat_map(|piece| &piece.boxed).map(|one| unsafe { mem::transmute::<&Boxed<'static>, &Boxed<'db>>(one) })
    }

    /// Forgets what only an older source had: for a program that starts anew,
    /// from `roots`.
    pub fn forget_old(&mut self, roots: &[Instance<'_>]) {
        self.users.take();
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

    fn instances_of(&self, ids: impl IntoIterator<Item = PieceId>) -> FxHashSet<KeptInstance> {
        let instances = self.instances.lock().unwrap();
        ids.into_iter().map(|id| instances.get(id)).collect()
    }

    /// The pieces there are.
    fn all(&self) -> impl Iterator<Item = (PieceId, &Piece)> {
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
        let users: &Vec<Vec<PieceId>> = self.users.get_or_init(|| {
            let mut users: Vec<Vec<PieceId>> = vec![Vec::new(); self.pieces.len()];
            for (user, piece) in self.all() {
                // One that was not made has no place.
                piece.needs.iter().for_each(|need| _ = users.get_mut(need.index()).map(|of| of.push(user)));
            }
            users
        });
        while let Some(next) = waiting.pop() {
            waiting.extend(users.get(next.index()).into_iter().flatten().copied().filter(|user| found.insert(*user)));
        }
        self.instances_of(found)
    }

    /// The pieces that do something else with this round's code than before.
    /// Ask before `keep`.
    pub fn changed(&self, round: &Round) -> FxHashSet<KeptInstance> {
        let new = || round.pieces.iter().map(|(id, piece)| (*id, piece));
        let is_other = |(id, piece): &(PieceId, &Piece)| self.piece(*id).is_none_or(|old| (old.meaning, old.is_refused) != (piece.meaning, piece.is_refused));
        let mut found: FxHashSet<PieceId> = new().filter(is_other).map(|(id, _)| id).collect();
        let data: FxHashSet<&str> = round.data.iter().map(|data| data.name.as_str()).filter(|name| self.data.contains_key(*name)).collect();
        if !data.is_empty() {
            let reads = self.all().chain(new()).filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name.as_str())));
            found.extend(reads.map(|(id, _)| id));
        }
        self.instances_of(found)
    }

    /// The pieces that read a text with one of these words in it, which are
    /// among those of `looking_for`.
    pub fn that_name(&self, words: &[&str]) -> FxHashSet<KeptInstance> {
        let has_one = |known: &KnownData| known.words.iter().any(|at| words.contains(&self.words[*at].as_str()));
        let data: FxHashSet<&str> = self.data.iter().filter(|(_, known)| has_one(known)).map(|(name, _)| name.as_str()).collect();
        if data.is_empty() {
            return FxHashSet::default();
        }
        self.instances_of(self.all().filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name.as_str()))).map(|(id, _)| id))
    }

    /// The pieces that call this function of a compiled crate, or are it.
    pub fn that_call(&self, name: &str, symbol: Option<&str>) -> FxHashSet<KeptInstance> {
        let is_it = |link: &Link| matches!(&link.to, message::Target::Compiled(to) if Some(to.as_str()) == symbol);
        self.instances_of(self.all().filter(|(_, piece)| piece.function.name == name || piece.function.links.iter().any(is_it)).map(|(id, _)| id))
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
        let data = names.filter_map(|name| Some((hash_of(name), self.data.get(name)?.digest))).collect();
        HeldCode { round: self.rounds, pieces, data }
    }

    /// Whether a player has the newest version of all that `roots` need.
    pub fn is_held(&self, held: &HeldCode, roots: impl Iterator<Item = KeptInstance>) -> bool {
        self.reach(self.ids(roots)).iter().filter_map(|id| Some((id, self.piece(*id)?))).all(|(id, piece)| {
            let is_same = |name: &String| self.data.get(name).is_none_or(|known| held.data.get(&hash_of(name)) == Some(&known.digest));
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
        // Most of the rest is as old as `held`: no need to look at the names.
        let changed = self.data.iter().filter(|(name, known)| known.round > held.round && held.data.contains_key(&hash_of(name))).map(|(_, known)| known);
        let mut data: Vec<&KnownData> = changed.chain(self.data_of(&pieces)).filter(|one| held.data.get(&hash_of(&one.data.name)) != Some(&one.digest)).collect();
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
        let read: FxHashSet<&str> = pieces.iter().flat_map(|piece| piece.data.iter().map(String::as_str)).collect();
        let mut data: Vec<&KnownData> = read.iter().filter_map(|name| self.data.get(*name)).collect();
        data.sort_unstable_by_key(|one| one.order);
        data
    }

    /// Drops the data that no piece reads any more.
    pub fn forget_unread_data(&mut self) {
        let read: FxHashSet<&str> = self.pieces.iter().flatten().flat_map(|piece| piece.data.iter().map(String::as_str)).collect();
        self.data.retain(|name, _| read.contains(name.as_str()));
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
}

fn hash_of(name: &str) -> u64 {
    let mut hash = FxHasher::default();
    name.hash(&mut hash);
    hash.finish()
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
    let AtPanic { calls, drops } = &function.at_panic;
    calls.hash(&mut digest);
    for DropAtPanic { at, behind, extra_at, flag_at, function, then } in drops {
        (at, behind, extra_at, flag_at, function, then).hash(&mut digest);
    }
    digest.finish()
}

pub fn digest_of_data(data: &Data) -> u64 {
    let mut digest = FxHasher::default();
    (data.kind as u8, data.align, &data.bytes, &data.init).hash(&mut digest);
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

pub fn in_round<'db>(instance: KeptInstance) -> Instance<'db> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(instance) }
}
