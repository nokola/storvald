//! One round: makes what is new, or what an edit can have changed.
//!
//! It starts at `main` and follows what each piece needs. Following is a look
//! into a table, so a round over thousands of pieces with one to make takes
//! about as long as making that one.

use std::cell::RefCell;
use std::mem;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::Scope;

use hir_def::Lookup;
use hir_expand::ErasedAstId;
use hir_ty::next_solver::StoredTy;
use ide_db::RootDatabase;
use rinko_player::message::{Data, Function};
use rinko_player::name::{Name, NameMap};
use rustc_hash::{FxHashMap, FxHashSet};

use super::bodies::{BodiesOf, BodyNames, RoundShorts, SharedBodies};
use super::callers::Searches;
use super::failed::{self, Failed};
use super::libraries::{Libraries, Needed};
use super::made::{self, KeptInstance, Made, Piece, PieceId, Types, in_round, kept, kept_type};
use super::redo::{Origin, Redo};
use crate::code::{self, Bodies, Foreign, Made as MadeCode, Need, Target};
use crate::refusal::{Refusal, caught};
use crate::steps::Gap;
use crate::world::{Compiled, CrateSet, Home, Instance, LiveType, Read, TableShape, Used, What, World, written_for};

/// The project's source as one round sees it.
pub struct Source<'a> {
    /// The crate everything is seen from.
    pub root: base_db::Crate,
    pub live: &'a [base_db::Crate],
    pub compiled: &'a (dyn Compiled + Sync),
    pub target: &'a Target,
    pub libraries: &'a Libraries,
    /// Functions whose body can't be read as Rust.
    pub broken: FxHashMap<ErasedAstId, Refusal>,
    /// Whether a function goes on with its last version that compiled, where
    /// the newest does not. Else a call of it panics and says why.
    pub keeps_old: bool,
    /// What the code goes by that earlier rounds made. `None`: nobody wants to
    /// know that of this one (`Round::used`).
    pub known_use: Option<&'a Used>,
}

/// What a round found.
#[derive(Default)]
pub struct Round {
    /// What the player does not have yet, or has another version of.
    pub(super) functions: Vec<Arc<Function>>,
    pub(super) data: Vec<Arc<Data>>,
    /// Pieces that could not be made.
    pub failed: Vec<Failed>,
    pub(super) pieces: Vec<(PieceId, Piece)>,
    /// By `PieceId`, whether the program needs it.
    pub(super) needed: Vec<bool>,
    pub(super) digests: NameMap<u64>,
    pub(super) types: Types<'static>,
    pub(super) tables: FxHashMap<String, TableShape>,
    /// `None`: the function has none.
    pub(super) shorts: RoundShorts,
    /// What it made again.
    pub(super) redo: Redo,
    /// The names in the bodies of the project that were made.
    pub(super) names: FxHashMap<Read, BodyNames>,
    /// What the source lacks in those that lack something.
    pub(super) gaps: FxHashMap<Read, Vec<Gap>>,
    /// What the pieces made go by, but for what `Source::known_use` has.
    pub used: Used,
    /// How many pieces were made, for measuring.
    pub made_count: usize,
}

impl Made {
    /// Makes what `roots` need and is not there, or is out of date. The code
    /// so far stays as it is until `keep`. Not all is made when a mistake keeps the
    /// change out.
    pub fn round(&self, db: &RootDatabase, source: &Source<'_>, roots: &[Instance<'_>], redo: &Redo) -> Round {
        let mut redo: Redo = redo.clone();
        let mut done = Searches::default();
        loop {
            let found: Round = self.round_of(db, source, roots, &redo);
            let is_kept_out: bool = source.keeps_old && found.failed.iter().any(|failed| failed.keeps_out(&redo));
            if redo.all_of == CrateSet::ALL || is_kept_out {
                return found;
            }
            let callers: FxHashSet<KeptInstance> = self.callers_after(&found, &mut done);
            if callers.is_subset(&redo.callers) {
                return found;
            }
            // Few edits lead here, and few functions are made for them: so
            // that is done twice.
            redo.callers.extend(callers);
        }
    }

    fn round_of(&self, db: &RootDatabase, source: &Source<'_>, roots: &[Instance<'_>], redo: &Redo) -> Round {
        let round = Making {
            made: self,
            source,
            redo,
            bodies: SharedBodies::default(),
            shorts: Mutex::default(),
            begun: Mutex::default(),
            seen: Mutex::default(),
            work: Mutex::new(Work { waiting: Vec::new(), busy: 0, round: Round { redo: redo.clone(), ..Round::default() } }),
            changed: Condvar::new(),
        };
        let roots: Vec<PieceId> = round.ids(roots.iter().map(|root| kept(*root)));
        round.add(&mut round.work.lock().unwrap(), &roots);
        round.run(db);
        let used: Used = source.known_use.map(|known| round.used(db, known)).unwrap_or_default();
        let mut found: Round = round.work.into_inner().unwrap().round;
        if !found.failed.is_empty() {
            hir::attach_db(db, || {
                let world: World<'_> = World::new(db, source.root, source.live.iter().copied(), source.compiled);
                failed::note_who_needs(&mut found.failed, &world, self, &found.pieces, &roots);
            });
        }
        found.used = used;
        for (read, names, gaps) in round.bodies.names(db, source.live) {
            // A file can be in two crates, with other macros in each.
            let known: &mut BodyNames = found.names.entry(read).or_default();
            known.all.extend(names.all);
            known.in_lengths.extend(names.in_lengths);
            known.functions.extend(names.functions);
            known.types.extend(names.types);
            known.files.extend(names.files);
            known.own = names.own;
            // A closure has the gaps of the function it is in.
            if !gaps.is_empty() {
                found.gaps.entry(read).or_default().extend(gaps);
            }
        }
        found.shorts = round.shorts.into_inner().unwrap();
        // The order in which threads finished says nothing to anyone.
        found.functions.sort_unstable_by_key(|function| function.name);
        found.failed.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        found
    }
}

impl Round {
    pub fn types<'db>(&self) -> &Types<'db> {
        // SAFETY: as `made::in_round`.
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

    /// Returns whether it is the first to need this one.
    fn need(&mut self, id: PieceId) -> bool {
        if self.needed.len() <= id.index() {
            self.needed.resize(id.index() + 1, false);
        }
        !mem::replace(&mut self.needed[id.index()], true)
    }
}

/// A round while it runs, seen by all its threads.
struct Making<'a> {
    made: &'a Made,
    source: &'a Source<'a>,
    redo: &'a Redo,
    /// The steps of the project's own functions.
    bodies: SharedBodies,
    shorts: Mutex<RoundShorts>,
    begun: Mutex<FxHashSet<KeptInstance>>,
    /// Only for `Round::used`.
    seen: Mutex<Seen>,
    work: Mutex<Work>,
    /// Something is waiting again, or everything is done.
    changed: Condvar,
}

/// What the threads of a round met.
#[derive(Default)]
struct Seen {
    types: FxHashSet<StoredTy>,
    named: FxHashSet<KeptInstance>,
}

struct Work {
    /// Those to make.
    waiting: Vec<PieceId>,
    /// How many threads make a piece now: it can need more.
    busy: usize,
    round: Round,
}

/// `shorten` looks into the functions that a function calls, and into those
/// that they call.
const STACK_BYTES: usize = 64 << 20;

fn start<'scope>(scope: &'scope Scope<'scope, '_>, work: impl FnOnce() + Send + 'scope) {
    std::thread::Builder::new().stack_size(STACK_BYTES).spawn_scoped(scope, work).expect("the system has room for a thread");
}

impl Making<'_> {
    fn run(&self, db: &RootDatabase) {
        let most: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(2).max(1);
        let waiting: usize = self.work.lock().unwrap().waiting.len();
        if waiting == 0 {
            return;
        }
        // A database of its own for each thread: they share all that is known
        // already.
        let (first, others): (RootDatabase, RootDatabase) = (db.clone(), db.clone());
        std::thread::scope(|scope| {
            start(scope, move || {
                let mut count: usize = 1;
                // One for each piece that waits: starting it takes less time
                // than most pieces do.
                let mut start_more = |waiting: usize| {
                    while count < most.min(waiting + 1) {
                        count += 1;
                        let db: RootDatabase = others.clone();
                        start(scope, move || self.work_until_done(db, |_| {}));
                    }
                };
                start_more(waiting - 1);
                self.work_until_done(first, start_more);
            });
        });
    }

    /// Makes one piece after the other. `on_more`: how many wait.
    fn work_until_done(&self, db: RootDatabase, mut on_more: impl FnMut(usize)) {
        hir::attach_db(&db, || {
            let world: World<'_> = World::new(&db, self.source.root, self.source.live.iter().copied(), self.source.compiled);
            while let Some((id, instance)) = self.next() {
                // A panic past here would leave the other threads waiting for
                // this piece.
                let made: Outcome = caught(|| Ok(self.make(&world, id, in_round(instance)))).unwrap_or_else(|why| self.kept_old(id, why));
                on_more(self.finish(id, made));
            }
            let types: Vec<LiveType<'_>> = world.live_types();
            let tables: Vec<(String, TableShape)> = world.live_tables();
            let mut work = self.work.lock().unwrap();
            work.round.types.extend(types.into_iter().map(|one| (one.name.clone(), kept_type(one))));
            work.round.tables.extend(tables);
            if self.source.known_use.is_some() {
                let mut seen = self.seen.lock().unwrap();
                seen.types.extend(world.laid_out());
                seen.named.extend(world.named().into_iter().map(kept));
            }
        });
    }

    fn used(&self, db: &RootDatabase, known: &Used) -> Used {
        hir::attach_db(db, || {
            let world: World<'_> = World::new(db, self.source.root, self.source.live.iter().copied(), self.source.compiled);
            let Seen { types, named } = mem::take(&mut *self.seen.lock().unwrap());
            let mut use_of = world.use_of(known);
            types.iter().for_each(|ty| use_of.value(ty.as_ref()));
            named.into_iter().for_each(|instance| use_of.instance(&in_round(instance)));
            self.bodies.each(|of, built| use_of.body(of, built));
            // Nearly every edit is one where there is nothing new.
            if self.made.lasting.count() != known.body_count() {
                self.made.lasting.each(|of, built| use_of.lasting_body(of, built));
            }
            use_of.found()
        })
    }

    fn ids(&self, of: impl Iterator<Item = KeptInstance>) -> Vec<PieceId> {
        let mut instances = self.made.instances.lock().unwrap();
        of.map(|instance| instances.id(instance)).collect()
    }

    /// Has these pieces made, and what those need that stay as they are.
    fn add(&self, work: &mut Work, needs: &[PieceId]) {
        let mut open: Vec<PieceId> = needs.to_vec();
        while let Some(next) = open.pop() {
            if !work.round.need(next) {
                continue;
            }
            match self.made.piece(next).filter(|_| self.made.is_current(next, self.redo)) {
                Some(piece) => open.extend(&piece.needs),
                None => work.waiting.push(next),
            }
        }
    }

    /// The next piece to make.
    fn next(&self) -> Option<(PieceId, KeptInstance)> {
        let mut work = self.work.lock().unwrap();
        loop {
            if let Some(id) = work.waiting.pop() {
                work.busy += 1;
                return Some((id, self.made.instances.lock().unwrap().get(id)));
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
    fn kept_old(&self, id: PieceId, why: Refusal) -> Outcome {
        match self.made.piece(id).filter(|_| self.source.keeps_old) {
            Some(old) => Outcome { piece: None, failed: None, old_needs: old.needs.to_vec() },
            None => Outcome { piece: None, failed: Some(Failed { name: "a function".to_string(), why, place: None, is_live: true, has_old: false, is_needed: false, id, read: None }), old_needs: Vec::new() },
        }
    }

    fn make<'db>(&self, world: &World<'db>, id: PieceId, instance: Instance<'db>) -> Outcome {
        // What the player can go on with when there is nothing new.
        let old: Option<&Piece> = self.made.piece(id).filter(|_| self.source.keeps_old);
        let failed = |of: &Instance<'db>, why: Refusal| {
            let body = world.body_id(of.what);
            // What comes with a `#[derive]` has no body.
            let is_live: bool = body.map_or_else(|| !world.mentions(of).crates.is_empty(), |body| world.is_live(world.crate_of_body(body)));
            let read: Option<Read> = body.filter(|_| is_live).and_then(|body| Some(Home::of(world.db, body)?.read(world.db)));
            Failed { name: world.shown_name(of), why, place: failed::live_place(world, of), is_live, has_old: old.is_some() || (self.source.keeps_old && self.made.is_copied(&kept(*of))), is_needed: false, id, read }
        };
        let bodies = BodiesOf { world, made: self.made, redo: self.redo, broken: &self.source.broken, live: &self.bodies, shorts: &self.shorts, begun: &self.begun, instance, reads: RefCell::default() };
        let (made, types) = world.noting(|| caught(|| code::make(world, self.source.target, &bodies, instance)));
        types.into_iter().for_each(|ty| Read::Type(ty).add_to(&mut bodies.reads.borrow_mut()));
        let (made, failed): (Option<MadeCode<'db>>, Option<Failed>) = match made {
            Ok(made) => match old.and_then(|old| lost_copy(&bodies, old, &made)) {
                Some((of, why)) => (None, Some(failed(&of, why))),
                None => (Some(made), None),
            },
            Err(why) => {
                let stand_in = || caught(|| code::make_refused(world, self.source.target, instance, &why)).ok();
                (if old.is_none() { stand_in() } else { None }, Some(failed(&instance, why)))
            }
        };
        let piece: Option<MadePiece> = made.map(|made| self.piece_of(id, &bodies, made, failed.as_ref()));
        bodies.forget_steps(&instance);
        Outcome { piece, failed, old_needs: old.map(|old| old.needs.to_vec()).unwrap_or_default() }
    }

    /// `failed`: why this code only says that there is none.
    fn piece_of<'db>(&self, id: PieceId, bodies: &BodiesOf<'_, 'db>, mut made: MadeCode<'db>, failed: Option<&Failed>) -> MadePiece {
        let data: Box<[Name]> = made.data.iter().map(|data| data.name).collect();
        let origin: Origin = origin_of(bodies, &made);
        let is_outside = |foreign: &&Foreign| self.source.compiled.symbol(&foreign.name).is_none();
        let Needed { files, lacks } = self.source.libraries.needed_for(bodies.world, made.foreign.iter().filter(is_outside));
        made.function.libraries = files;
        let function: Arc<Function> = Arc::new(made.function);
        let mut piece = Piece {
            digest: made::digest_of_named(&function),
            meaning: made::digest_of_function(&function, &made::hash_without_line),
            origin,
            needs: self.ids(made.needs.iter().map(|Need::Code(instance)| kept(*instance))).into_boxed_slice(),
            once: self.ids(made.once.into_iter().map(kept)).into_boxed_slice(),
            newest: function.clone(),
            function,
            starts: made.starts.into_boxed_slice(),
            boxed: made.boxed.into_iter().map(made::kept_boxed).collect(),
            holds: made::kept_types(made.holds),
            lacks: lacks.into(),
            data,
            is_old: false,
            is_refused: failed.is_some(),
            is_alone: made.is_alone,
            has_mistake: failed.is_some_and(|failed| failed.why.is_mistake),
        };
        let same: Option<&Piece> = self.made.piece(id).filter(|old| old.digest == piece.digest);
        if let Some(old) = same {
            // The player keeps what it has, with the lines from then.
            piece.function = old.function.clone();
        }
        let is_new: bool = same.is_none();
        let data = made.data.into_iter().map(|data| (made::digest_of_data(&data), data)).filter(|(digest, data)| !self.made.has_data(data.name, *digest));
        MadePiece { piece, is_new, data: data.map(|(digest, data)| (data, digest)).collect() }
    }

    /// Returns how many pieces wait now.
    fn finish(&self, id: PieceId, outcome: Outcome) -> usize {
        let mut work = self.work.lock().unwrap();
        work.busy -= 1;
        work.round.made_count += 1;
        work.round.failed.extend(outcome.failed);
        match outcome.piece {
            Some(MadePiece { piece, is_new, data }) => {
                self.add(&mut work, &piece.needs);
                if is_new {
                    work.round.functions.push(piece.function.clone());
                }
                work.round.pieces.push((id, piece));
                for (data, digest) in data {
                    if work.round.digests.insert(data.name, digest).is_none() {
                        work.round.data.push(Arc::new(data));
                    }
                }
            }
            // The old version runs on, with all it needs.
            None => self.add(&mut work, &outcome.old_needs),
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
    old_needs: Vec<PieceId>,
}

/// What of the project's source a piece is made of. `bodies` noted some of it
/// while the code was made.
fn origin_of<'db>(bodies: &BodiesOf<'_, 'db>, made: &MadeCode<'db>) -> Origin {
    let world: &World<'db> = bodies.world;
    let mut origin: Origin = Origin::of(world, &bodies.instance);
    // With all that is copied into it.
    bodies.add_origin(&mut origin, &bodies.instance);
    bodies.reads.take().into_iter().for_each(|read| read.add_to(&mut origin.reads));
    made.copied.iter().for_each(|one| origin.add_call(world, one));
    for Need::Code(called) in &made.needs {
        origin.add_call(world, called);
        // One that a `#[derive]` made can be called in another way after an
        // edit of the type.
        if let What::Function(id) = called.what {
            written_for(world.db, id.lookup(world.db).id.file_id).for_each(|ty| Read::Type(ty).add_to(&mut origin.reads));
        }
    }
    origin
}

/// A function that the old version has a copy of, and that does not compile
/// now: which one, and why.
///
/// Needed because the new version would call it, and there is no older version
/// of its own to call. The old version still has it as it was.
fn lost_copy<'db>(bodies: &BodiesOf<'_, 'db>, old: &Piece, made: &MadeCode<'db>) -> Option<(Instance<'db>, Refusal)> {
    let db = bodies.world.db;
    let own = |of: &Instance<'db>| Some(Home::of(db, bodies.world.body_id(of.what)?)?.read(db));
    let is_copied = |of: &&Instance<'db>| own(of).is_some_and(|read| Some(read) != own(&bodies.instance) && old.origin.reads.contains(&read));
    made.needs.iter().map(|Need::Code(need)| need).filter(is_copied).find_map(|need| Some((*need, bodies.built(need.what.body()?).err()?)))
}
