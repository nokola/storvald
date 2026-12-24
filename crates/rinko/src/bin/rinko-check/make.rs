//! Makes everything one program needs.

use std::mem;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base_db::Crate;
use hir_def::FunctionId;
use hir_ty::next_solver::GenericArgs;
use ide_db::RootDatabase;
use rinko::build;
use rinko::code::{self, Bodies, Need, Target};
use rinko::refusal::{Refusal, caught};
use rinko::steps::Built;
use rinko::symbols::Compiled;
use rinko::world::{BodyKey, Instance, What, World};
use rinko_player::message::{Change, Data, Function};
use rustc_hash::{FxHashMap, FxHashSet};

/// What one program is made with.
pub struct Makings<'a> {
    pub db: &'a RootDatabase,
    pub krate: Crate,
    pub compiled: &'a Compiled,
    pub target: &'a Target,
    pub shared: &'a Shared,
    pub is_shown: bool,
}

/// What several programs have in common, by thread-safe tables.
#[derive(Default)]
pub struct Shared {
    bodies: Mutex<FxHashMap<BodyKey<'static>, KnownBody>>,
    pieces: Mutex<FxHashMap<Instance<'static>, Arc<Piece>>>,
    pub made_count: AtomicUsize,
    pub build_nanoseconds: AtomicU64,
    pub code_nanoseconds: AtomicU64,
}

type KnownBody = Result<Arc<Built<'static>>, Refusal>;

pub struct Piece {
    pub function: Function,
    data: Vec<Data>,
    needs: Vec<Instance<'static>>,
    refused: Option<String>,
}

/// A program ready to run.
#[derive(Default)]
pub struct Made {
    pub change: Change,
    /// What to run.
    pub main: String,
    /// Why some of its functions can't run: name, reason.
    pub refused: Vec<(String, String)>,
}

impl Makings<'_> {
    pub fn make(&self) -> Result<Made, String> {
        hir::attach_db(self.db, || {
            let main: FunctionId = self.main().ok_or("it has no `main`")?;
            let world: World<'_> = World::new(self.db, self.krate, [self.krate], self.compiled);
            let main: Instance<'_> = Instance::new(What::Main(main), GenericArgs::empty());
            let mut made = Made { main: world.name(&main), ..Made::default() };
            let mut seen: FxHashSet<Instance<'static>> = FxHashSet::from_iter([kept(main)]);
            let mut data_names: FxHashSet<String> = FxHashSet::default();
            let mut waiting: Vec<Instance<'static>> = vec![kept(main)];
            while let Some(next) = waiting.pop() {
                let Some(piece) = self.piece(&world, next) else {
                    made.refused.push(("something".into(), "no stand-in could be made".into()));
                    continue;
                };
                waiting.extend(piece.needs.iter().copied().filter(|need| seen.insert(*need)));
                made.refused.extend(piece.refused.clone().map(|why| (piece.function.name.clone(), why)));
                made.change.data.extend(piece.data.iter().filter(|data| data_names.insert(data.name.clone())).cloned());
                made.change.functions.push(piece.function.clone());
            }
            made.change.number = 1;
            Ok(made)
        })
    }

    fn main(&self) -> Option<FunctionId> {
        let root = hir::Crate::from(self.krate).root_module(self.db);
        // Also one that a `use` brings in.
        root.scope(self.db, None).into_iter().find_map(|(name, item)| match item {
            hir::ScopeDef::ModuleDef(hir::ModuleDef::Function(function)) if name.as_str() == "main" => FunctionId::try_from(function).ok(),
            _ => None,
        })
    }

    fn piece(&self, world: &World<'_>, instance: Instance<'static>) -> Option<Arc<Piece>> {
        if let Some(known) = self.shared.pieces.lock().unwrap().get(&instance) {
            return Some(known.clone());
        }
        let piece: Arc<Piece> = Arc::new(self.make_piece(world, in_round(instance))?);
        let is_live: bool = world.crate_of(&in_round(instance)).is_some_and(|krate| world.is_live(krate)) || world.mentions(&in_round(instance)).has_live;
        if !is_live {
            self.shared.pieces.lock().unwrap().insert(instance, piece.clone());
        }
        Some(piece)
    }

    fn make_piece<'db>(&self, world: &World<'db>, instance: Instance<'db>) -> Option<Piece> {
        self.shared.made_count.fetch_add(1, Ordering::Relaxed);
        let bodies = SharedBodies { world, shared: self.shared };
        let made = caught(|| {
            let body: Option<Arc<Built<'db>>> = bodies.of(&instance)?;
            if self.is_shown
                && let Some(body) = &body
                && world.crate_of(&instance).is_some_and(|krate| world.is_live(krate))
            {
                eprintln!("{}:\n{}", world.name(&instance), build::show(self.db, body));
            }
            let started: Instant = Instant::now();
            let made = code::make(world, self.target, &bodies, instance, body.as_deref());
            self.shared.code_nanoseconds.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            made
        });
        let (made, refused) = match made {
            Ok(made) => (made, None),
            Err(why) => {
                let made = caught(|| code::make_refused(world, self.target, instance, &why)).ok()?;
                let place: String = world.location(&instance, why.span).map(|at| format!(" at {}:{}", at.line, at.column)).unwrap_or_default();
                (made, Some(format!("{why}{place}")))
            }
        };
        let needs = made.needs.into_iter().map(|Need::Code(need)| kept(need)).collect();
        Some(Piece { function: made.function, data: made.data, needs, refused })
    }
}

struct SharedBodies<'a, 'db> {
    world: &'a World<'db>,
    shared: &'a Shared,
}

impl<'db> SharedBodies<'_, 'db> {
    fn of(&self, instance: &Instance<'db>) -> Result<Option<Arc<Built<'db>>>, Refusal> {
        let key: BodyKey<'db> = match instance.what {
            What::Function(id) => BodyKey::Function(id),
            What::Closure(id) => BodyKey::Closure(id),
            What::Const(id) => BodyKey::Const(id),
            What::Static(id) => BodyKey::Static(id),
            What::Promoted { of, .. } => of,
            _ => return Ok(None),
        };
        self.find(key).map(Some)
    }

    fn find(&self, key: BodyKey<'db>) -> Result<Arc<Built<'db>>, Refusal> {
        // SAFETY: as `kept`.
        let kept_key: BodyKey<'static> = unsafe { mem::transmute::<BodyKey<'db>, BodyKey<'static>>(key) };
        let known: Option<KnownBody> = self.shared.bodies.lock().unwrap().get(&kept_key).cloned();
        let found: KnownBody = known.unwrap_or_else(|| {
            let started: Instant = Instant::now();
            // SAFETY: as `kept`.
            let built: KnownBody = caught(|| build::build(self.world.db, key)).map(|built| Arc::new(unsafe { mem::transmute::<Built<'db>, Built<'static>>(built) }));
            self.shared.build_nanoseconds.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            self.shared.bodies.lock().unwrap().insert(kept_key, built.clone());
            built
        });
        // SAFETY: as `in_round`.
        found.map(|built| unsafe { mem::transmute::<Arc<Built<'static>>, Arc<Built<'db>>>(built) })
    }
}

impl<'db> Bodies<'db> for SharedBodies<'_, 'db> {
    fn built(&self, of: BodyKey<'db>) -> Option<Arc<Built<'db>>> {
        self.find(of).ok()
    }
}

fn kept(instance: Instance<'_>) -> Instance<'static> {
    // SAFETY: rust-analyzer frees the types in it only in `collect_ty_garbage`,
    // which nothing here calls, and all threads share one database.
    unsafe { mem::transmute(instance) }
}

fn in_round<'db>(instance: Instance<'static>) -> Instance<'db> {
    // SAFETY: as `kept`.
    unsafe { mem::transmute(instance) }
}
