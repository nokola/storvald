//! The steps of functions, each made once for all the pieces that need it: a
//! `Vec<T>::push` for each `T` is made of the same ones.

use std::cell::RefCell;
use std::mem;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base_db::Crate;
use hir_def::hir::type_ref::TypeRef;
use hir_def::signatures::{ConstSignature, FunctionSignature};
use hir_def::{DefWithBodyId, FunctionId, HasModule, ItemContainerId, Lookup};
use hir_expand::ErasedAstId;
use hir_ty::db::HirDatabase;
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::{FxHashMap, FxHashSet};

use super::made::{KeptInstance, Made, kept};
use super::redo::{Origin, Redo};
use crate::at_work::AtWork;
use crate::build;
use crate::code::Bodies;
use crate::refusal::{Refusal, caught};
use crate::shorten::{MadeShort, Short};
use crate::steps::{Built, Gap, Names};
use crate::world::{BodyKey, Home, Instance, Read, Reads, What, World, source_of};

/// As `build` makes them.
#[derive(Default)]
pub struct SharedBodies {
    known: Mutex<FxHashMap<BodyKey<'static>, KnownBody>>,
    building: AtWork<BodyKey<'static>>,
}

type KnownBody = Result<Arc<Built<'static>>, Refusal>;

/// As `shorten` makes them. They are copied into each new caller.
pub type Shorts = FxHashMap<KeptInstance, KeptShort>;

/// Those of one round. `None`: the function has none.
pub type RoundShorts = FxHashMap<KeptInstance, Option<KeptShort>>;

pub struct KeptShort {
    pub short: Arc<Short<'static>>,
    pub origin: Origin,
    /// Those it was made together with: they call each other in a circle.
    pub circle: Arc<[KeptInstance]>,
    pub links: Links,
}

/// Lists of `Short`, without those that no edit can reach: nearly all are in
/// `std`.
pub struct Links {
    pub copied: Box<[KeptInstance]>,
    pub uses: Box<[KeptInstance]>,
    pub passed_over: Box<[KeptInstance]>,
}

impl KeptShort {
    pub fn is_current(&self, of: &KeptInstance, redo: &Redo) -> bool {
        !redo.changes(of, &self.origin)
    }
}

/// Which names lead from a body to others that depend on it.
#[derive(Default)]
pub struct BodyNames {
    /// See `steps::Names`.
    pub all: Vec<Symbol>,
    pub in_lengths: Vec<Symbol>,
    /// Where the functions are that it calls.
    pub functions: Vec<ErasedAstId>,
    /// Where the types are written that it has to do with.
    pub types: Vec<ErasedAstId>,
    /// See `steps::Names`.
    pub files: Vec<PathBuf>,
    /// What changes with it, if others can depend on what it does.
    pub own: Option<Cause>,
}

/// Something that is no longer what it was, and makes other code out of date.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
    /// Code that has the name in it can become other code.
    Meaning(Symbol),
    /// The same for the name of a function that is not `const`: only bodies
    /// have to do with that.
    Function(Symbol),
    /// What calls this function, and none of another one with its name.
    Called(ErasedAstId),
    /// Only the value of a constant, or of what a `const fn` returns. Code that
    /// uses it says so (`Read::Value`, `Read::Body`), but for the length of an
    /// array.
    Value(Symbol),
    /// The same for this `const fn`, and none of another one with its name. No
    /// trait has it.
    Returned(Symbol, ErasedAstId),
}

impl Cause {
    /// The same under another name: `use sizes::narrow as wide;`.
    pub fn with_name(&self, name: Symbol) -> Cause {
        match self {
            Cause::Meaning(_) => Cause::Meaning(name),
            Cause::Function(_) => Cause::Function(name),
            Cause::Called(function) => Cause::Called(*function),
            Cause::Value(_) => Cause::Value(name),
            Cause::Returned(_, function) => Cause::Returned(name, *function),
        }
    }
}

impl SharedBodies {
    pub fn count(&self) -> usize {
        self.known.lock().unwrap().len()
    }

    pub fn retain(&self, stays: impl Fn(&BodyKey<'static>) -> bool) {
        self.known.lock().unwrap().retain(|key, _| stays(key));
    }

    /// Calls `on_body` for each that it has.
    pub fn each<'db>(&self, mut on_body: impl FnMut(BodyKey<'db>, &Built<'db>)) {
        let known = self.known.lock().unwrap();
        for (key, built) in known.iter().filter_map(|(key, built)| Some((*key, &**built.as_ref().ok()?))) {
            // SAFETY: as `made::in_round`.
            let (key, built) = unsafe { (mem::transmute::<BodyKey<'static>, BodyKey<'db>>(key), mem::transmute::<&Built<'static>, &Built<'db>>(built)) };
            on_body(key, built);
        }
    }

    /// `live`: the project's crates.
    pub fn names(self, db: &RootDatabase, live: &[Crate]) -> impl Iterator<Item = (Read, BodyNames, Vec<Gap>)> {
        let known = self.known.into_inner().unwrap().into_iter();
        known.filter_map(|(key, built)| {
            let home: Home = Home::of(db, key.owner(db))?;
            let Names { all, in_lengths, functions, types, files } = built.as_ref().map(|built| built.names.clone()).unwrap_or_default();
            let gaps: Vec<Gap> = built.map(|built| built.gaps.to_vec()).unwrap_or_default();
            let functions = functions.into_iter().filter(|id| live.contains(&id.krate(db))).map(|id| place_of(db, id));
            let types = types.into_iter().filter(|id| live.contains(&id.krate(db))).map(|id| source_of(db, id));
            // An old piece can ask for a function that no source has any more:
            // rust-analyzer panics about that.
            let own: Option<Cause> = caught(|| Ok(cause_of(db, home))).ok().flatten();
            Some((home.read(db), BodyNames { all: all.into_vec(), in_lengths: in_lengths.into_vec(), functions: functions.collect(), types: types.collect(), files: files.into_vec(), own }, gaps))
        })
    }
}

pub fn place_of(db: &RootDatabase, id: FunctionId) -> ErasedAstId {
    id.lookup(db).id.map(|id| id.erase())
}

fn cause_of(db: &RootDatabase, of: Home) -> Option<Cause> {
    match of {
        Home::Body(DefWithBodyId::FunctionId(id)) => {
            let signature = FunctionSignature::of(db, id);
            let name: Symbol = signature.name.symbol().clone();
            // As `change::seen_of`, for a function that a macro wrote too.
            let has_hidden_type: bool = signature.is_async() || signature.store.types.iter().any(|(_, ty)| matches!(ty, TypeRef::ImplTrait(_)));
            // Whoever calls a trait's function gets that of a type, and names
            // neither.
            let is_of_trait = || match id.lookup(db).container {
                ItemContainerId::TraitId(_) => true,
                ItemContainerId::ImplId(within) => db.impl_trait(within).is_some(),
                _ => false,
            };
            match has_hidden_type {
                true if is_of_trait() => Some(Cause::Meaning(name)),
                true => Some(Cause::Called(place_of(db, id))),
                false if !signature.is_const() => None,
                false if is_of_trait() => Some(Cause::Value(name)),
                false => Some(Cause::Returned(name, place_of(db, id))),
            }
        }
        Home::Body(DefWithBodyId::ConstId(id)) => Some(Cause::Value(ConstSignature::of(db, id).name.as_ref()?.symbol().clone())),
        _ => None,
    }
}

/// Where one piece gets steps from.
pub struct BodiesOf<'a, 'db> {
    pub world: &'a World<'db>,
    pub made: &'a Made,
    pub redo: &'a Redo,
    /// Functions whose body can't be read as Rust.
    pub broken: &'a FxHashMap<ErasedAstId, Refusal>,
    /// Of the project's own crates, made in this round.
    pub live: &'a SharedBodies,
    /// Those that this round made.
    pub shorts: &'a Mutex<RoundShorts>,
    /// Those that some thread has begun with.
    pub begun: &'a Mutex<FxHashSet<KeptInstance>>,
    pub instance: Instance<'db>,
    /// What of the project's source it is made of, as far as that is known.
    pub reads: RefCell<Reads>,
}

impl<'db> BodiesOf<'_, 'db> {
    fn find(&self, key: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal> {
        let db = self.world.db;
        let owner = key.owner(db);
        let is_live: bool = self.world.is_live(self.world.crate_of_body(owner));
        if is_live && let Some(home) = Home::of(db, owner) {
            home.add_to(db, &mut self.reads.borrow_mut());
            if let Some(why) = self.broken.get(&home.read(db).place()) {
                return Err(why.clone());
            }
        }
        // SAFETY: as `made::kept`.
        let kept_key: BodyKey<'static> = unsafe { mem::transmute::<BodyKey<'db>, BodyKey<'static>>(key) };
        let shared: &SharedBodies = if is_live { self.live } else { &self.made.lasting };
        let known = || shared.known.lock().unwrap().get(&kept_key).cloned();
        let found: KnownBody = loop {
            if let Some(known) = known() {
                break known;
            }
            if shared.building.begin(&kept_key) {
                // SAFETY: as `made::kept`.
                let build = || caught(|| build::build(db, key)).map(|built| Arc::new(unsafe { mem::transmute::<Built<'db>, Built<'static>>(built) }));
                // It may have been done in between.
                let built: KnownBody = known().unwrap_or_else(build);
                // A panic of rust-analyzer's need not come again.
                if is_live || built.is_ok() {
                    shared.known.lock().unwrap().insert(kept_key, built.clone());
                }
                shared.building.end(&kept_key);
                break built;
            }
        };
        // SAFETY: as `made::in_round`.
        found.map(|built| unsafe { mem::transmute::<Arc<Built<'static>>, Arc<Built<'db>>>(built) })
    }

    /// Whether the short steps from before will do. This piece's own code is made
    /// of all of its steps. Where they are forgotten, its whole circle is made
    /// again: so the steps are those of the first time.
    fn has_enough(&self, of: &KeptInstance, short: &KeptShort) -> bool {
        let mine: KeptInstance = kept(self.instance);
        let is_in_circle: bool = *of == mine || short.circle.contains(&mine);
        !is_in_circle || self.made.shorts.get(&mine).is_none_or(|mine| mine.short.is_whole)
    }

    /// Runs `ask` with the short steps of a function, from before or from this
    /// round. `None`: nobody made them yet.
    fn with_short<T>(&self, of: &Instance<'db>, ask: impl FnOnce(Option<&KeptShort>) -> T) -> Option<T> {
        let of: KeptInstance = kept(*of);
        match self.made.shorts.get(&of).filter(|kept| self.has_enough(&of, kept) && kept.is_current(&of, self.redo)) {
            Some(kept) => Some(ask(Some(kept))),
            None => self.shorts.lock().unwrap().get(&of).map(|kept| ask(kept.as_ref())),
        }
    }

    /// What short steps are made of. `reads`: what was looked at for them.
    /// `together`: those of its circle that were made before.
    fn origin_of(&self, of: &Instance<'db>, reads: Reads, short: &Short<'db>, together: &RoundShorts) -> Origin {
        let mut origin: Origin = Origin::of(self.world, of);
        reads.into_iter().for_each(|read| read.add_to(&mut origin.reads));
        short.callees().chain(short.copied.iter().copied()).for_each(|one| origin.add_call(self.world, &one));
        for one in &short.copied {
            match together.get(&kept(*one)) {
                Some(short) => short.iter().for_each(|short| origin.add(&short.origin)),
                None => self.add_origin(&mut origin, one),
            }
        }
        origin
    }

    fn links_of(&self, short: &Short<'db>, origin: &Origin) -> Links {
        let is_settled = |one: &Instance<'db>| origin.is_settled() || self.with_short(one, |short| short.is_some_and(|short| short.origin.is_settled())) == Some(true);
        let open = |all: &[Instance<'db>]| all.iter().filter(|one| !is_settled(one)).map(|one| kept(*one)).collect();
        Links { copied: open(&short.copied), uses: open(&short.uses), passed_over: open(&short.passed_over) }
    }

    /// Adds what a function that was copied is made of.
    pub fn add_origin(&self, to: &mut Origin, copied: &Instance<'db>) {
        self.with_short(copied, |short| short.into_iter().for_each(|short| to.add(&short.origin)));
    }
}

/// Whether a function can use what it finds in there and never say that it
/// copied it: a constant's value, or that a drop does nothing.
fn is_looked_into(what: What<'_>) -> bool {
    matches!(what, What::Const(_) | What::Drop(_))
}

impl<'db> Bodies<'db> for BodiesOf<'_, 'db> {
    fn built(&self, of: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal> {
        self.find(of)
    }

    fn short(&self, of: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>> {
        let found: Option<Arc<Short<'static>>> = self.with_short(of, |kept| {
            let kept: &KeptShort = kept?;
            if is_looked_into(of.what) {
                kept.origin.reads.iter().for_each(|read| read.add_to(&mut self.reads.borrow_mut()));
            }
            Some(kept.short.clone())
        })?;
        // SAFETY: as `made::in_round`.
        Some(found.map(|short| unsafe { mem::transmute::<Arc<Short<'static>>, Arc<Short<'db>>>(short) }))
    }

    fn has_short(&self, of: &Instance<'db>) -> bool {
        self.with_short(of, |_| ()).is_some()
    }

    fn keep_shorts(&self, made: Vec<MadeShort<'db>>) {
        let circle: Arc<[KeptInstance]> = if made.len() > 1 { made.iter().map(|one| kept(one.of)).collect() } else { Arc::default() };
        let mut all: RoundShorts = RoundShorts::default();
        for MadeShort { of, short, reads } in made {
            let one: Option<KeptShort> = short.map(|short| {
                let origin: Origin = self.origin_of(&of, reads, &short, &all);
                let links: Links = self.links_of(&short, &origin);
                // SAFETY: as `made::kept`.
                KeptShort { origin, links, circle: circle.clone(), short: unsafe { mem::transmute::<Arc<Short<'db>>, Arc<Short<'static>>>(short) } }
            });
            all.insert(kept(of), one);
        }
        if !circle.is_empty() {
            // An edit of one can change what is copied into any other.
            let mut origin = Origin::default();
            all.values().flatten().for_each(|one| origin.add(&one.origin));
            all.values_mut().flatten().for_each(|one| one.origin = origin.clone());
        }
        self.shorts.lock().unwrap().extend(all);
    }

    fn forget_steps(&self, of: &Instance<'db>) {
        let mut shorts = self.shorts.lock().unwrap();
        let Some(Some(kept)) = shorts.get_mut(&kept(*of)) else { return };
        if let Some(short) = kept.short.without_steps() {
            let whole: Arc<Short<'static>> = mem::replace(&mut kept.short, Arc::new(short));
            drop(shorts);
            // Takes a while, and the other threads need `shorts`.
            drop(whole);
        }
    }

    fn is_first_at_short(&self, of: &Instance<'db>) -> bool {
        self.begun.lock().unwrap().insert(kept(*of))
    }

    fn noting(&self, reads: &mut Reads, work: &mut dyn FnMut()) {
        let of_others: Reads = self.reads.take();
        let ((), types) = self.world.noting(work);
        let own: Reads = self.reads.replace(of_others);
        own.into_iter().chain(types.into_iter().map(Read::Type)).for_each(|read| read.add_to(reads));
    }
}
