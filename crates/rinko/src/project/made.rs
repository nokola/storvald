//! Everything the program is made of: which piece needs which, and what the
//! player has of each.
//!
//! A round starts at `main`, follows what each piece needs, and makes only
//! what is new or what the edit can have changed. Following is a look into a
//! table, so a round over thousands of pieces with one to make takes about as
//! long as making that one.

use std::hash::{Hash, Hasher};
use std::mem;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::Scope;

use hir_def::{FunctionId, Lookup, StaticId};
use hir_expand::AstId;
use ide_db::RootDatabase;
use rinko_player::message::{self, AtPanic, Data, DropAtPanic, Function, Link};
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use smallvec::SmallVec;
use syntax::ast;

use crate::build;
use crate::code::{self, Bodies, Boxed, Made as MadeCode, Need, Target};
use crate::refusal::{Refusal, caught};
use crate::shorten::Short;
use crate::steps::Built;
use crate::world::{BodyKey, Compiled, Instance, Mentions, OwnType, What, World};

/// Where a function is written. The same for all crates that a file is in: a
/// library, and the program with its tests.
pub type FnPlace = AstId<ast::Fn>;

/// The project's source as one round sees it.
pub struct Source<'a> {
    /// The crate everything is seen from.
    pub root: base_db::Crate,
    pub live: &'a [base_db::Crate],
    pub compiled: &'a (dyn Compiled + Sync),
    pub target: &'a Target,
    /// Functions whose body can't be read as Rust.
    pub broken: FxHashMap<FnPlace, Refusal>,
    /// Whether a function goes on with its last version that compiled, where
    /// the newest does not. Else a call of it panics and says why.
    pub keeps_old: bool,
}

/// Which pieces an edit can have changed.
#[derive(Clone, Default)]
pub enum Redo {
    #[default]
    Nothing,
    /// Those made of these functions' bodies.
    Bodies(FxHashSet<FnPlace>),
    /// All that has to do with live code.
    Live,
}

#[derive(Default)]
pub struct Made {
    pieces: FxHashMap<KeptInstance, Piece>,
    /// The short steps of the functions that others call. They are copied into
    /// each new caller.
    shorts: FxHashMap<KeptInstance, KeptShort>,
    /// Every piece of data the player has, by name.
    data: FxHashMap<String, KnownData>,
    /// The project's own types as the player's values have them.
    types: Types<'static>,
    /// Those the newest source has: the others are gone from it, but the
    /// running program may still have values of them.
    types_in_source: FxHashSet<String>,
}

/// Types of the project, by name.
pub type Types<'db> = FxHashMap<String, OwnType<'db>>;

struct KnownData {
    data: Arc<Data>,
    digest: u64,
    /// Its place among all that was sent: a value comes after those it is
    /// made of.
    order: usize,
}

/// An instance that outlives a round. Rust-analyzer gives each type and each
/// closure one number or address for as long as it runs, so the same instance
/// is the same value in every round.
pub type KeptInstance = Instance<'static>;

struct KeptShort {
    short: Arc<Short<'static>>,
    source: Sources,
}

struct Piece {
    function: Arc<Function>,
    /// Of `function`, but for its lines.
    digest: u64,
    /// The same, without the lines that its panics name: a line more above it
    /// changes nothing that it does.
    meaning: u64,
    needs: Vec<KeptInstance>,
    boxed: Vec<Boxed<'static>>,
    /// The names of the data it reads.
    data: Box<[String]>,
    source: Sources,
    /// The last version that compiled, where the source has a newer one that
    /// does not.
    is_old: bool,
    /// It only says why there is no code: Rinko can't make any.
    is_refused: bool,
    /// The source of it does not compile.
    has_mistake: bool,
}

/// What of the source something is made of.
struct Sources {
    /// The functions: its own, those that were copied into it, and those of
    /// the closures its types name.
    bodies: SmallVec<[FnPlace; 1]>,
    /// Nothing of the project is in it, so no edit changes it.
    is_settled: bool,
}

/// What a round found.
#[derive(Default)]
pub struct Round {
    /// What the player does not have yet, or has another version of.
    functions: Vec<Arc<Function>>,
    data: Vec<Arc<Data>>,
    /// Pieces that could not be made.
    pub failed: Vec<Failed>,
    pieces: FxHashMap<KeptInstance, Piece>,
    shorts: FxHashMap<KeptInstance, KeptShort>,
    redo: Redo,
    /// Everything the program needs, made in this round or before.
    needed: FxHashSet<KeptInstance>,
    digests: FxHashMap<String, u64>,
    types: Types<'static>,
    /// How many pieces were made, for measuring.
    pub made_count: usize,
}

pub struct Failed {
    pub name: String,
    pub why: Refusal,
    /// The function in the source, where there is one.
    pub function: Option<FunctionId>,
    pub is_live: bool,
    /// Whether the player goes on with an older version.
    pub has_old: bool,
    instance: KeptInstance,
}

impl Made {
    /// Makes what `roots` need and the edit can have changed. Changes nothing
    /// in `self`: `keep` does.
    pub fn round(&self, db: &RootDatabase, source: &Source<'_>, roots: &[Instance<'_>], redo: &Redo) -> Round {
        let making = Making {
            made: self,
            source,
            redo,
            bodies: SharedBodies::default(),
            work: Mutex::new(Work { waiting: Vec::new(), seen: FxHashSet::default(), busy: 0, round: Round { redo: redo.clone(), ..Round::default() } }),
            changed: Condvar::new(),
        };
        making.work.lock().unwrap().add(roots.iter().map(|root| kept(*root)));
        making.run(db);
        let Work { round: mut found, seen, .. } = making.work.into_inner().unwrap();
        found.needed = seen;
        found.shorts = making.bodies.shorts.into_inner().unwrap().into_iter().filter_map(|(instance, short)| Some((instance, short?))).collect();
        // The order in which threads finished says nothing to anyone.
        found.functions.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        found.failed.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        found
    }

    /// What the round made is what there is: the next one starts from here.
    pub fn keep(&mut self, round: Round) -> Vec<Failed> {
        for failed in &round.failed {
            if let Some(old) = self.pieces.get_mut(&failed.instance) {
                (old.is_old, old.has_mistake) = (!old.is_refused, failed.why.is_mistake);
            }
        }
        self.pieces.extend(round.pieces);
        // What nothing needs any more is made anew when something does again:
        // rounds in between do not look whether an edit changed it.
        self.pieces.retain(|instance, _| round.needed.contains(instance));
        self.shorts.retain(|_, short| !round.redo.changes(&short.source));
        self.shorts.extend(round.shorts);
        for one in round.data {
            let digest: u64 = round.digests[&one.name];
            let order: usize = self.data.get(&one.name).map_or(self.data.len(), |old| old.order);
            self.data.insert(one.name.clone(), KnownData { data: one, digest, order });
        }
        if round.redo.is_live() {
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
        let is_static = |instance: &KeptInstance| match instance.what {
            What::Static(id) if self.pieces.contains_key(instance) => Some(id),
            _ => None,
        };
        round.pieces.keys().filter_map(is_static).collect()
    }

    /// The values the player's code puts behind a `dyn`.
    pub fn boxed<'a, 'db: 'a>(&'a self) -> impl Iterator<Item = &'a Boxed<'db>> {
        // SAFETY: as `in_round`.
        self.pieces.values().flat_map(|piece| &piece.boxed).map(|one| unsafe { mem::transmute::<&Boxed<'static>, &Boxed<'db>>(one) })
    }

    /// Forgets what only an older source had: for a program that starts anew,
    /// from `roots`.
    pub fn forget_old(&mut self, roots: &[Instance<'_>]) {
        let used: FxHashSet<KeptInstance> = self.reach(roots.iter().map(|root| kept(*root)));
        self.pieces.retain(|instance, _| used.contains(instance));
        // What older versions of the source read. It can name functions that
        // are gone.
        self.forget_unread_data();
        self.types.retain(|name, _| self.types_in_source.contains(name));
    }

    /// Everything these need, and they themselves.
    fn reach(&self, from: impl Iterator<Item = KeptInstance>) -> FxHashSet<KeptInstance> {
        let mut waiting: Vec<KeptInstance> = from.collect();
        let mut found: FxHashSet<KeptInstance> = waiting.iter().copied().collect();
        while let Some(next) = waiting.pop() {
            let needs = self.pieces.get(&next).into_iter().flat_map(|piece| &piece.needs);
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
        let mut users: FxHashMap<KeptInstance, Vec<KeptInstance>> = FxHashMap::default();
        for (user, piece) in &self.pieces {
            piece.needs.iter().for_each(|need| users.entry(*need).or_default().push(*user));
        }
        let mut waiting: Vec<KeptInstance> = of.iter().copied().collect();
        let mut found: FxHashSet<KeptInstance> = of;
        while let Some(next) = waiting.pop() {
            waiting.extend(users.get(&next).into_iter().flatten().copied().filter(|user| found.insert(*user)));
        }
        found
    }

    /// The pieces that do something else with this round's code than before.
    /// Ask before `keep`.
    pub fn changed(&self, round: &Round) -> FxHashSet<KeptInstance> {
        let is_other = |(instance, piece): &(&KeptInstance, &Piece)| self.pieces.get(*instance).is_none_or(|old| (old.meaning, old.is_refused) != (piece.meaning, piece.is_refused));
        let mut found: FxHashSet<KeptInstance> = round.pieces.iter().filter(is_other).map(|(instance, _)| *instance).collect();
        let data: FxHashSet<&str> = round.data.iter().map(|data| data.name.as_str()).filter(|name| self.data.contains_key(*name)).collect();
        if !data.is_empty() {
            let reads = self.pieces.iter().chain(&round.pieces).filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name.as_str())));
            found.extend(reads.map(|(instance, _)| *instance));
        }
        found
    }

    /// The pieces that read a text with one of these words in it. A text of
    /// more than 4 KB is taken for something else.
    pub fn that_name(&self, words: &[&str]) -> FxHashSet<KeptInstance> {
        let has = |data: &Data, word: &str| data.bytes.windows(word.len()).any(|part| part == word.as_bytes());
        let has_them = |data: &Data| data.bytes.len() <= 4096 && words.iter().any(|word| has(data, word));
        let data: FxHashSet<&str> = self.data.iter().filter(|(_, known)| has_them(&known.data)).map(|(name, _)| name.as_str()).collect();
        let reads = self.pieces.iter().filter(|(_, piece)| piece.data.iter().any(|name| data.contains(name.as_str())));
        reads.map(|(instance, _)| *instance).collect()
    }

    /// The pieces that call this function of a compiled crate, or are it.
    pub fn that_call(&self, name: &str, symbol: Option<&str>) -> FxHashSet<KeptInstance> {
        let is_it = |link: &Link| matches!(&link.to, message::Target::Compiled(to) if Some(to.as_str()) == symbol);
        self.pieces.iter().filter(|(_, piece)| piece.function.name == name || piece.function.links.iter().any(is_it)).map(|(instance, _)| *instance).collect()
    }

    /// The pieces whose source does not compile.
    pub fn with_mistakes(&self) -> FxHashSet<KeptInstance> {
        self.pieces.iter().filter(|(_, piece)| piece.has_mistake).map(|(instance, _)| *instance).collect()
    }

    /// All that `roots` need, for a new player that runs only those.
    pub fn code_of(&self, roots: impl Iterator<Item = KeptInstance>) -> (Vec<Function>, Vec<Data>) {
        let needed: FxHashSet<KeptInstance> = self.reach(roots);
        let pieces: Vec<&Piece> = needed.iter().filter_map(|one| self.pieces.get(one)).collect();
        let read: FxHashSet<&str> = pieces.iter().flat_map(|piece| piece.data.iter().map(String::as_str)).collect();
        let mut data: Vec<&KnownData> = read.iter().filter_map(|name| self.data.get(*name)).collect();
        data.sort_unstable_by_key(|one| one.order);
        (pieces.into_iter().map(|piece| Function::clone(&piece.function)).collect(), data.into_iter().map(|one| Data::clone(&one.data)).collect())
    }

    /// Drops the data that no piece reads any more.
    pub fn forget_unread_data(&mut self) {
        let read: FxHashSet<String> = self.read_data().into_iter().map(str::to_string).collect();
        self.data.retain(|name, _| read.contains(name));
    }

    /// The names of the data that some piece reads.
    fn read_data(&self) -> FxHashSet<&str> {
        self.pieces.values().flat_map(|piece| piece.data.iter().map(String::as_str)).collect()
    }

    /// Whether the player runs something that the source has a newer version
    /// of.
    pub fn has_old(&self) -> bool {
        self.pieces.values().any(|piece| piece.is_old)
    }

    /// Everything the program needs, for a new player.
    pub fn everything(&self) -> (Vec<Function>, Vec<Data>) {
        let read: FxHashSet<&str> = self.read_data();
        let mut data: Vec<&KnownData> = self.data.values().filter(|one| read.contains(one.data.name.as_str())).collect();
        data.sort_unstable_by_key(|one| one.order);
        (self.pieces.values().map(|piece| Function::clone(&piece.function)).collect(), data.into_iter().map(|one| Data::clone(&one.data)).collect())
    }

    /// The types whose values in the player look different from what the
    /// round's code expects.
    pub fn reshaped(&self, round: &Round) -> Vec<String> {
        let mut found: Vec<String> = round.types.iter().filter(|(name, new)| self.types.get(*name).is_some_and(|old| old.shape != new.shape)).map(|(name, _)| name.clone()).collect();
        found.sort_unstable();
        found
    }
}

impl Round {
    pub fn types<'db>(&self) -> &Types<'db> {
        // SAFETY: as `in_round`.
        unsafe { mem::transmute::<&Types<'static>, &Types<'db>>(&self.types) }
    }

    /// What it made that is new for a player with all that was before.
    pub fn news(&self) -> (Vec<Function>, Vec<Data>) {
        (self.functions.iter().map(|one| Function::clone(one)).collect(), self.data.iter().map(|one| Data::clone(one)).collect())
    }

    /// The code it made, of a round that nobody keeps.
    pub fn into_parts(self) -> (Vec<Function>, Vec<Data>) {
        (self.functions.into_iter().map(Arc::unwrap_or_clone).collect(), self.data.into_iter().map(Arc::unwrap_or_clone).collect())
    }
}

impl Redo {
    pub fn is_live(&self) -> bool {
        matches!(self, Redo::Live)
    }

    /// Both.
    pub fn add(&mut self, other: Redo) {
        *self = match (mem::replace(self, Redo::Nothing), other) {
            (Redo::Live, _) | (_, Redo::Live) => Redo::Live,
            (Redo::Bodies(mut some), Redo::Bodies(more)) => {
                some.extend(more);
                Redo::Bodies(some)
            }
            (Redo::Nothing, one) | (one, Redo::Nothing) => one,
        };
    }

    fn has(&self, piece: &Piece) -> bool {
        self.changes(&piece.source) || ((piece.is_old || piece.is_refused) && !self.is_live())
    }

    fn changes(&self, source: &Sources) -> bool {
        match self {
            Redo::Nothing => false,
            Redo::Bodies(changed) => source.bodies.iter().any(|id| changed.contains(id)),
            Redo::Live => !source.is_settled,
        }
    }
}

/// One round while it runs, seen by all its threads.
struct Making<'a> {
    made: &'a Made,
    source: &'a Source<'a>,
    redo: &'a Redo,
    bodies: SharedBodies,
    work: Mutex<Work>,
    /// Something is waiting again, or everything is done.
    changed: Condvar,
}

struct Work {
    waiting: Vec<KeptInstance>,
    seen: FxHashSet<KeptInstance>,
    /// How many threads make a piece now: it can need more.
    busy: usize,
    round: Round,
}

impl Work {
    fn add(&mut self, needs: impl IntoIterator<Item = KeptInstance>) {
        for need in needs {
            if self.seen.insert(need) {
                self.waiting.push(need);
            }
        }
    }
}

/// A round with fewer pieces than this is over before a second thread has
/// started.
const PIECES_FOR_THREADS: usize = 6;

/// `shorten` looks into the functions that a function calls, and into those
/// that they call.
const STACK_BYTES: usize = 64 << 20;

fn start<'scope>(scope: &'scope Scope<'scope, '_>, work: impl FnOnce() + Send + 'scope) {
    std::thread::Builder::new().stack_size(STACK_BYTES).spawn_scoped(scope, work).expect("the system has room for a thread");
}

impl Making<'_> {
    fn run(&self, db: &RootDatabase) {
        // A database of its own for each thread: they share all that is known
        // already.
        let (first, others): (RootDatabase, RootDatabase) = (db.clone(), db.clone());
        std::thread::scope(|scope| {
            start(scope, move || {
                let mut is_alone: bool = true;
                self.work_until_done(first, |waiting| {
                    if is_alone && waiting > PIECES_FOR_THREADS {
                        is_alone = false;
                        let count: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(2);
                        for _ in 1..count {
                            let db: RootDatabase = others.clone();
                            start(scope, move || self.work_until_done(db, |_| {}));
                        }
                    }
                });
            });
        });
    }

    /// Makes one piece after the other. `on_more`: how many wait.
    fn work_until_done(&self, db: RootDatabase, mut on_more: impl FnMut(usize)) {
        hir::attach_db(&db, || {
            let world: World<'_> = World::new(&db, self.source.root, self.source.live.iter().copied(), self.source.compiled);
            while let Some(instance) = self.next() {
                // A panic past here would leave the other threads waiting for
                // this piece.
                let made: Outcome = caught(|| Ok(self.make(&world, in_round(instance)))).unwrap_or_else(|why| self.kept_old(instance, why));
                on_more(self.finish(instance, made));
            }
            let types: Vec<OwnType<'_>> = world.own_types();
            self.work.lock().unwrap().round.types.extend(types.into_iter().map(|one| (one.name.clone(), kept_type(one))));
        });
    }

    /// The next piece to make. On the way there, follows the pieces that stay
    /// as they are.
    fn next(&self) -> Option<KeptInstance> {
        let mut work = self.work.lock().unwrap();
        loop {
            while let Some(instance) = work.waiting.pop() {
                match self.made.pieces.get(&instance).filter(|piece| !self.redo.has(piece)) {
                    Some(piece) => work.add(piece.needs.iter().copied()),
                    None => {
                        work.busy += 1;
                        return Some(instance);
                    }
                }
            }
            if work.busy == 0 {
                self.changed.notify_all();
                return None;
            }
            work = self.changed.wait(work).unwrap();
        }
    }

    /// What becomes of a piece that rust-analyzer panics about. It does when
    /// the source has the function or a type of it no more: then only old code
    /// calls it, and it stays as it is.
    fn kept_old(&self, instance: KeptInstance, why: Refusal) -> Outcome {
        match self.made.pieces.get(&instance).filter(|_| self.source.keeps_old) {
            Some(old) => Outcome { piece: None, failed: None, old_needs: old.needs.clone() },
            None => Outcome { piece: None, failed: Some(Failed { name: "a function".to_string(), why, function: None, is_live: true, has_old: false, instance }), old_needs: Vec::new() },
        }
    }

    fn make<'db>(&self, world: &World<'db>, instance: Instance<'db>) -> Outcome {
        let about = About::of(world, &instance);
        let old: Option<&Piece> = self.made.pieces.get(&kept(instance));
        let goes_on: Option<&Piece> = old.filter(|_| self.source.keeps_old);
        let bodies = RoundBodies { world, making: self };
        let broken: Option<Refusal> = about.own.and_then(|own| self.source.broken.get(&own.lookup(world.db).id).cloned());
        let made = broken.map_or(Ok(()), Err).and_then(|()| bodies.of(&instance)).and_then(|body| caught(|| code::make(world, self.source.target, &bodies, instance, body.as_deref())));
        let (made, failed) = match made {
            Ok(made) => match goes_on.and_then(|old| bodies.lost_copy(old, &made, &about)) {
                Some((name, function, why)) => (Err(()), Some(Failed { name, why, function: Some(function), is_live: true, has_old: true, instance: kept(instance) })),
                None => (Ok(made), None),
            },
            Err(why) => {
                let failed = Failed { name: world.name(&instance), why, function: about.own, is_live: about.is_live, has_old: goes_on.is_some(), instance: kept(instance) };
                let stand_in = match goes_on {
                    Some(_) => Err(()),
                    None => caught(|| code::make_refused(world, self.source.target, instance, &failed.why)).map_err(|_| ()),
                };
                (stand_in, Some(failed))
            }
        };
        let piece = made.ok().map(|made| {
            let needs: Vec<KeptInstance> = made.needs.iter().map(|Need::Code(instance)| kept(*instance)).collect();
            let boxed: Vec<Boxed<'static>> = made.boxed.into_iter().map(kept_boxed).collect();
            let piece = Piece {
                digest: digest_of_function(&made.function, &message::Target::hash),
                meaning: digest_of_function(&made.function, &hash_without_line),
                function: Arc::new(made.function),
                needs,
                boxed,
                data: made.data.iter().map(|data| data.name.clone()).collect(),
                source: about.source.with_copied(world, &made.copied),
                is_old: false,
                is_refused: failed.is_some(),
                has_mistake: failed.as_ref().is_some_and(|failed| failed.why.is_mistake),
            };
            let is_new: bool = old.is_none_or(|old| old.digest != piece.digest || old.function.name != piece.function.name);
            let data: Vec<(Data, u64)> = made.data.into_iter().map(|data| (digest_of_data(&data), data)).map(|(digest, data)| (data, digest)).filter(|(data, digest)| self.made.data.get(&data.name).is_none_or(|old| old.digest != *digest)).collect();
            MadePiece { piece, is_new, data }
        });
        Outcome { piece, failed, old_needs: goes_on.map(|old| old.needs.clone()).unwrap_or_default() }
    }

    /// Returns how many pieces wait now.
    fn finish(&self, instance: KeptInstance, outcome: Outcome) -> usize {
        let mut work = self.work.lock().unwrap();
        work.busy -= 1;
        work.round.made_count += 1;
        work.round.failed.extend(outcome.failed);
        match outcome.piece {
            Some(MadePiece { piece, is_new, data }) => {
                work.add(piece.needs.iter().copied());
                if is_new {
                    work.round.functions.push(piece.function.clone());
                }
                work.round.pieces.insert(instance, piece);
                for (data, digest) in data {
                    if work.round.digests.insert(data.name.clone(), digest).is_none() {
                        work.round.data.push(Arc::new(data));
                    }
                }
            }
            // The old version runs on, with all it needs.
            None => work.add(outcome.old_needs),
        }
        self.changed.notify_all();
        work.waiting.len()
    }
}

struct MadePiece {
    piece: Piece,
    /// Whether the player has other code for it, or none.
    is_new: bool,
    /// What the player does not have yet, each with its number.
    data: Vec<(Data, u64)>,
}

struct Outcome {
    /// `None`: the player keeps what it has.
    piece: Option<MadePiece>,
    failed: Option<Failed>,
    old_needs: Vec<KeptInstance>,
}

/// What a piece has to do with the project.
struct About {
    own: Option<FunctionId>,
    is_live: bool,
    source: Sources,
}

impl About {
    fn of<'db>(world: &World<'db>, instance: &Instance<'db>) -> About {
        let own: Option<FunctionId> = world.body_id(instance.what).and_then(|body| world.function_of(body));
        let is_live: bool = world.crate_of(instance).is_some_and(|krate| world.is_live(krate));
        let mentions: Mentions = world.mentions(instance);
        let mut bodies: SmallVec<[FunctionId; 1]> = mentions.closures_of;
        bodies.extend(own.filter(|own| !bodies.contains(own)));
        let bodies = bodies.iter().map(|body| body.lookup(world.db).id).collect();
        About { own, is_live, source: Sources { bodies, is_settled: !is_live && !mentions.has_live } }
    }
}

impl Sources {
    /// `copied`: the functions whose steps are in it too.
    fn with_copied<'db>(mut self, world: &World<'db>, copied: &[Instance<'db>]) -> Sources {
        for one in copied {
            let Sources { bodies, is_settled } = About::of(world, one).source;
            self.is_settled &= is_settled;
            // No edit changes the others.
            if !is_settled {
                self.bodies.extend(bodies.into_iter().filter(|id| !self.bodies.contains(id)).collect::<Vec<_>>());
            }
        }
        self
    }
}

/// The steps of this round's functions. Many pieces are made of the same ones:
/// a `Vec<T>::push` for each `T`.
#[derive(Default)]
struct SharedBodies {
    known: Mutex<FxHashMap<BodyKey<'static>, KnownBody>>,
    /// Those that this round made. `None`: the function has none.
    shorts: Mutex<FxHashMap<KeptInstance, Option<KeptShort>>>,
}

type KnownBody = Result<Arc<Built<'static>>, Refusal>;

struct RoundBodies<'a, 'db> {
    world: &'a World<'db>,
    making: &'a Making<'a>,
}

impl<'db> RoundBodies<'_, 'db> {
    /// `None`: no source has this one.
    fn of(&self, instance: &Instance<'db>) -> Result<Option<Arc<Built<'db>>>, Refusal> {
        instance.what.body().map(|key| self.find(key)).transpose()
    }

    /// A function that the old version has a copy of, and that does not
    /// compile now: its name and why.
    ///
    /// Needed because the new version would call it, and there is no older
    /// version of its own to call. The old version still has it as it was.
    fn lost_copy(&self, old: &Piece, made: &MadeCode<'db>, about: &About) -> Option<(String, FunctionId, Refusal)> {
        made.needs.iter().find_map(|Need::Code(need)| {
            let own: FunctionId = About::of(self.world, need).own.filter(|own| Some(*own) != about.own && old.source.bodies.contains(&own.lookup(self.world.db).id))?;
            let why: Refusal = self.of(need).err()?;
            Some((self.world.name(need), own, why))
        })
    }

    fn find(&self, key: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal> {
        let own: Option<FunctionId> = self.world.body_id(key.into()).and_then(|body| self.world.function_of(body));
        if let Some(why) = own.and_then(|own| self.making.source.broken.get(&own.lookup(self.world.db).id)) {
            return Err(why.clone());
        }
        // SAFETY: as `kept`.
        let kept_key: BodyKey<'static> = unsafe { mem::transmute::<BodyKey<'db>, BodyKey<'static>>(key) };
        let known: Option<KnownBody> = self.making.bodies.known.lock().unwrap().get(&kept_key).cloned();
        // Two threads may both build it: that costs less than one waiting for
        // the other.
        let found: KnownBody = known.unwrap_or_else(|| {
            // SAFETY: as `kept`.
            let built: KnownBody = caught(|| build::build(self.world.db, key)).map(|built| Arc::new(unsafe { mem::transmute::<Built<'db>, Built<'static>>(built) }));
            self.making.bodies.known.lock().unwrap().insert(kept_key, built.clone());
            built
        });
        // SAFETY: as `in_round`.
        found.map(|built| unsafe { mem::transmute::<Arc<Built<'static>>, Arc<Built<'db>>>(built) })
    }
}

impl<'db> Bodies<'db> for RoundBodies<'_, 'db> {
    fn built(&self, of: BodyKey<'db>) -> Option<Arc<Built<'db>>> {
        self.find(of).ok()
    }

    fn short(&self, of: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>> {
        let of: KeptInstance = kept(*of);
        let kept_one: Option<Arc<Short<'static>>> = match self.making.made.shorts.get(&of).filter(|kept| !self.making.redo.changes(&kept.source)) {
            Some(kept) => Some(kept.short.clone()),
            None => self.making.bodies.shorts.lock().unwrap().get(&of)?.as_ref().map(|kept| kept.short.clone()),
        };
        // SAFETY: as `in_round`.
        Some(kept_one.map(|short| unsafe { mem::transmute::<Arc<Short<'static>>, Arc<Short<'db>>>(short) }))
    }

    fn keep_short(&self, of: Instance<'db>, short: &Option<Arc<Short<'db>>>) {
        let new: Option<KeptShort> = short.clone().map(|short| KeptShort {
            source: About::of(self.world, &of).source.with_copied(self.world, &short.copied),
            // SAFETY: as `kept`.
            short: unsafe { mem::transmute::<Arc<Short<'db>>, Arc<Short<'static>>>(short) },
        });
        self.making.bodies.shorts.lock().unwrap().insert(kept(of), new);
    }
}

type HashTarget = dyn Fn(&message::Target, &mut FxHasher);

/// Of the place in the source that a panic names, only the file.
fn hash_without_line(target: &message::Target, to: &mut FxHasher) {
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

fn digest_of_function(function: &Function, hash_target: &HashTarget) -> u64 {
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

fn digest_of_data(data: &Data) -> u64 {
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

pub fn kept_type(of: OwnType<'_>) -> OwnType<'static> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(of) }
}

fn kept_boxed(of: Boxed<'_>) -> Boxed<'static> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(of) }
}

pub fn in_round<'db>(instance: KeptInstance) -> Instance<'db> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(instance) }
}
