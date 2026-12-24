//! The steps of functions, each made once for all the pieces that need it: a
//! `Vec<T>::push` for each `T` is made of the same ones.

use std::cell::RefCell;
use std::mem;
use std::sync::{Arc, Mutex};

use hir_def::hir::type_ref::TypeRef;
use hir_def::signatures::{ConstSignature, FunctionSignature};
use hir_def::{ConstId, DefWithBodyId, FunctionId};
use hir_expand::ErasedAstId;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::TyKind;
use ide_db::RootDatabase;
use intern::Symbol;
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::IntoKind;

use super::made::{KeptInstance, Made, kept};
use super::redo::{Origin, Redo};
use crate::at_work::AtWork;
use crate::build;
use crate::code::Bodies;
use crate::refusal::{Refusal, caught};
use crate::shorten::Short;
use crate::steps::Built;
use crate::world::{BodyKey, Home, Instance, Read, Reads, What, World};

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
}

/// Which names lead from a body to others that depend on it.
#[derive(Default)]
pub struct Names {
    /// Those in the body.
    pub used: Vec<Symbol>,
    /// Its own, if the type of something else can depend on what it does.
    pub in_types: Option<Symbol>,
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

    pub fn names(self, db: &RootDatabase) -> impl Iterator<Item = (Read, Names)> {
        let known = self.known.into_inner().unwrap().into_iter();
        known.filter_map(|(key, built)| {
            let home: Home = Home::of(db, key.owner(db))?;
            let used = built.map(|built| built.names.to_vec()).unwrap_or_default();
            // An old piece can ask for a function that no source has any more:
            // rust-analyzer panics about that.
            let in_types: Option<Symbol> = caught(|| Ok(name_in_types(db, home))).ok().flatten();
            Some((home.read(db), Names { used, in_types }))
        })
    }
}

fn name_in_types(db: &RootDatabase, of: Home) -> Option<Symbol> {
    match of {
        Home::Body(DefWithBodyId::FunctionId(id)) if is_seen_through(db, id) => Some(FunctionSignature::of(db, id).name.symbol().clone()),
        Home::Body(DefWithBodyId::ConstId(id)) if can_be_in_type(db, id) => Some(ConstSignature::of(db, id).name.as_ref()?.symbol().clone()),
        _ => None,
    }
}

/// As `change::is_seen_through`, for a function that a macro wrote too.
fn is_seen_through(db: &RootDatabase, id: FunctionId) -> bool {
    let signature = FunctionSignature::of(db, id);
    signature.is_const() || signature.is_async() || signature.store.types.iter().any(|(_, ty)| matches!(ty, TypeRef::ImplTrait(_)))
}

/// Whether a type can have the constant's value in it, as `[u8; COUNT]`.
fn can_be_in_type(db: &RootDatabase, id: ConstId) -> bool {
    let ty = db.value_ty(id.into()).map(|ty| ty.instantiate_identity().skip_norm_wip());
    ty.is_none_or(|ty| matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_) | TyKind::Bool | TyKind::Char | TyKind::Error(_)))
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
    /// `None`: no source has this one.
    pub fn of(&self, instance: &Instance<'db>) -> Result<Option<Arc<Built<'db>>>, Refusal> {
        instance.what.body().map(|key| self.find(key)).transpose()
    }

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

    /// Runs `ask` with the short steps of a function, from before or from this
    /// round. `None`: nobody made them yet.
    fn with_short<T>(&self, of: &Instance<'db>, ask: impl FnOnce(Option<&KeptShort>) -> T) -> Option<T> {
        // Its code is made of all of them.
        let has_enough = |short: &Short<'_>| short.is_whole || *of != self.instance;
        let of: KeptInstance = kept(*of);
        match self.made.shorts.get(&of).filter(|kept| has_enough(&kept.short) && !self.redo.changes(&of, &kept.origin)) {
            Some(kept) => Some(ask(Some(kept))),
            None => self.shorts.lock().unwrap().get(&of).map(|kept| ask(kept.as_ref())),
        }
    }

    /// What a function is made of whose steps these were copied into.
    ///
    /// `copied`: the functions they are of. `about`: what is known of the
    /// function by itself.
    pub fn origin_with(&self, about: Origin, copied: &[Instance<'db>]) -> Origin {
        let mut origin: Origin = about;
        for one in copied {
            self.with_short(one, |short| short.into_iter().for_each(|short| origin.add(&short.origin)));
        }
        origin
    }
}

/// Whether a function can use what it finds in there and never say that it
/// copied it: a constant's value, or that a drop does nothing.
fn is_looked_into(what: What<'_>) -> bool {
    matches!(what, What::Const(_) | What::Drop(_))
}

impl<'db> Bodies<'db> for BodiesOf<'_, 'db> {
    fn built(&self, of: BodyKey<'db>) -> Option<Arc<Built<'db>>> {
        self.find(of).ok()
    }

    fn short(&self, of: &Instance<'db>) -> Option<Option<Arc<Short<'db>>>> {
        let found: Option<Arc<Short<'static>>> = self.with_short(of, |kept| {
            let kept: &KeptShort = kept?;
            if is_looked_into(of.what) || *of == self.instance {
                kept.origin.reads.iter().for_each(|read| read.add_to(&mut self.reads.borrow_mut()));
            }
            Some(kept.short.clone())
        })?;
        // SAFETY: as `made::in_round`.
        Some(found.map(|short| unsafe { mem::transmute::<Arc<Short<'static>>, Arc<Short<'db>>>(short) }))
    }

    fn make_short(&self, of: Instance<'db>, make: &mut dyn FnMut() -> Option<Short<'db>>) -> Option<Arc<Short<'db>>> {
        // What this one is made of is no part of the one that calls it, unless
        // it is copied.
        let of_caller: Reads = self.reads.take();
        let (short, types) = self.world.noting(make);
        let own: Reads = self.reads.replace(of_caller);
        let kept_one: Option<KeptShort> = short.map(|short| {
            let mut about: Origin = Origin::of(self.world, &of);
            own.into_iter().chain(types.into_iter().map(Read::Type)).for_each(|read| read.add_to(&mut about.reads));
            let origin: Origin = self.origin_with(about, &short.copied);
            // SAFETY: as `made::kept`.
            KeptShort { origin, short: Arc::new(unsafe { mem::transmute::<Short<'db>, Short<'static>>(short) }) }
        });
        self.shorts.lock().unwrap().insert(kept(of), kept_one);
        self.short(&of).flatten()
    }

    fn forget_steps(&self, of: &Instance<'db>) {
        let mut shorts = self.shorts.lock().unwrap();
        let Some(Some(kept)) = shorts.get_mut(&kept(*of)) else { return };
        // SAFETY: as `made::in_round`, and as `made::kept` for the way back.
        let whole: &Short<'db> = unsafe { mem::transmute::<&Short<'static>, &Short<'db>>(&kept.short) };
        if let Some(short) = whole.only_calls(self.world, of) {
            let short: Short<'static> = unsafe { mem::transmute::<Short<'db>, Short<'static>>(short) };
            let whole: Arc<Short<'static>> = mem::replace(&mut kept.short, Arc::new(short));
            drop(shorts);
            // Takes a while, and the other threads need `shorts`.
            drop(whole);
        }
    }

    fn is_first_at_short(&self, of: &Instance<'db>) -> bool {
        self.begun.lock().unwrap().insert(kept(*of))
    }
}
