//! The project's types once all of them are known: what a `T` is in one use
//! of a generic function, which `impl` a trait's function comes from, how a
//! type lies in memory, what a function is called.
//!
//! `build` works with a function as it is written. Everything here is about a
//! function as it runs: an `Instance`.

mod instance;
mod known;
mod layout;
mod layout_plain;
mod layout_query;
mod mentions;
mod names;
mod places;
mod shapes;
mod source;
mod tables;

use std::cell::RefCell;

use base_db::Crate;
use hir_def::FunctionId;
use hir_def::lang_item::LangItems;
use hir_ty::db::{DropGlue, HirDatabase, InternedClosureId};
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::infer::{DbInternerInferExt, InferCtxt};
use hir_ty::next_solver::obligation_ctxt::ObligationCtxt;
use hir_ty::next_solver::{Binder, Const, ConstKind, DbInterner, GenericArgs, ParamEnv, Region, RegionKind, Ty, TyKind, TypingEnv, TypingMode};
use hir_ty::ParamEnvAndCrate;
use rustc_layout::TargetDataLayout;
use rustc_hash::{FxHashMap, FxHashSet};
use rustc_type_ir::inherent::IntoKind;
use rustc_type_ir::{BoundVarIndexKind, DebruijnIndex, FallibleTypeFolder, TypeFoldable, TypeFolder, TypeSuperFoldable};

use crate::refusal::Refusal;

pub use instance::{BodyKey, Convention, Instance, Resolved, Signature, What};
pub use known::ResolvedStatic;
pub use layout::TypeLayout;
pub use layout_query::{FieldIndex, Layout, VariantIndex};
pub use mentions::Mentions;
pub use shapes::{FieldShape, Shape, VariantShape};
pub use source::{LineTable, Location, location_in};
pub use tables::TableEntry;

pub type ClosureId<'db> = InternedClosureId<'db>;

/// Answers questions about types, for one state of the project's text.
///
/// Cheap to make, one for each thread: the answers themselves are kept by
/// rust-analyzer's database.
pub struct World<'db> {
    pub db: &'db dyn HirDatabase,
    /// The crate whose program runs. Traits are looked up as seen from it.
    pub krate: Crate,
    pub env: ParamEnvAndCrate<'db>,
    infcx: InferCtxt<'db>,
    data_layout: &'db TargetDataLayout,
    /// Functions and statics rustc compiled into the player, by name.
    compiled: &'db dyn Compiled,
    /// Crates Rinko makes everything of: the project's own.
    live: FxHashSet<Crate>,
    layouts: RefCell<FxHashMap<Ty<'db>, Result<TypeLayout<'db>, Refusal>>>,
    names: names::Names<'db>,
    track_caller: RefCell<FxHashMap<FunctionId, bool>>,
    files: source::Files,
    known: known::Known,
    /// Names that two crates of the program have, in two versions.
    twice_named: FxHashSet<String>,
}

/// What rustc compiled into the player (`symbols`).
pub trait Compiled {
    /// The symbol of the function or static with this name, such as
    /// `core::panicking::panic_fmt`. `None`: the player has none, or two.
    fn symbol(&self, name: &str) -> Option<&str>;
}

impl<'db> World<'db> {
    pub fn new(db: &'db dyn HirDatabase, krate: Crate, live: impl IntoIterator<Item = Crate>, compiled: &'db dyn Compiled) -> World<'db> {
        let interner: DbInterner<'db> = DbInterner::new_with(db, krate);
        World {
            db,
            krate,
            env: ParamEnvAndCrate { param_env: ParamEnv::empty(), krate },
            infcx: interner.infer_ctxt().build(TypingMode::PostAnalysis),
            data_layout: layout_query::data_layout_of(db, krate),
            compiled,
            live: live.into_iter().collect(),
            layouts: RefCell::default(),
            names: names::Names::default(),
            track_caller: RefCell::default(),
            files: source::Files::default(),
            known: known::Known::default(),
            twice_named: twice_named(db),
        }
    }

    pub fn interner(&self) -> DbInterner<'db> {
        self.infcx.interner
    }

    pub fn infcx(&self) -> &InferCtxt<'db> {
        &self.infcx
    }

    pub fn lang_items(&self) -> &'db LangItems {
        self.interner().lang_items()
    }

    pub fn data_layout(&self) -> &'db TargetDataLayout {
        self.data_layout
    }

    pub fn is_live(&self, krate: Crate) -> bool {
        self.live.contains(&krate)
    }

    /// `value` with `args` for the type parameters it names, associated types
    /// and `impl Trait` worked out, and every lifetime erased: two uses that
    /// differ in lifetimes alone are one function.
    pub fn fill<T: TypeFoldable<DbInterner<'db>>>(&self, value: T, args: GenericArgs<'db>) -> Result<T, Refusal> {
        value.try_fold_with(&mut Filler { world: self, args, depth: DebruijnIndex::ZERO })
    }

    pub fn is_copy(&self, ty: Ty<'db>) -> bool {
        self.infcx.type_is_copy_modulo_regions(self.env.param_env, ty)
    }

    pub fn is_sized(&self, ty: Ty<'db>) -> bool {
        self.infcx.type_is_sized_modulo_regions(self.env.param_env, ty)
    }

    /// Whether anything has to happen when a value of this type goes away.
    pub fn needs_drop(&self, ty: Ty<'db>) -> bool {
        let env: TypingEnv<'db> = TypingEnv { typing_mode: TypingMode::PostAnalysis, krate: self.krate, param_env: self.env.param_env };
        self.db.has_drop_glue(ty, env) != DropGlue::None
    }

    /// An array's length, or any other `usize` constant the type system knows.
    pub fn usize_of(&self, value: Const<'db>) -> Result<u64, Refusal> {
        value
            .try_to_target_usize(self.db.target_data_layout_or_default(self.krate))
            .ok_or_else(|| Refusal::anywhere(format!("a constant it can't work out: {value:?}")))
    }
}

/// `World::fill`'s walk through a type.
struct Filler<'a, 'db> {
    world: &'a World<'db>,
    args: GenericArgs<'db>,
    /// How many `for<'a>` the walk is inside of.
    depth: DebruijnIndex,
}

/// Erases the lifetimes of every `for<'a>` around the type.
///
/// Needed to work out an associated type or an `impl Trait` that names one:
/// rust-analyzer takes only whole types there.
struct BoundEraser<'db> {
    interner: DbInterner<'db>,
    depth: DebruijnIndex,
}

impl<'db> TypeFolder<DbInterner<'db>> for BoundEraser<'db> {
    fn cx(&self) -> DbInterner<'db> {
        self.interner
    }

    fn fold_binder<T: TypeFoldable<DbInterner<'db>>>(&mut self, bound: Binder<'db, T>) -> Binder<'db, T> {
        self.depth.shift_in(1);
        let bound = bound.super_fold_with(self);
        self.depth.shift_out(1);
        bound
    }

    fn fold_region(&mut self, region: Region<'db>) -> Region<'db> {
        match region.kind() {
            RegionKind::ReBound(BoundVarIndexKind::Bound(of), _) if of >= self.depth => Region::new_erased(self.interner),
            _ => region,
        }
    }
}

impl<'db> Filler<'_, 'db> {
    fn missing(&self, what: impl std::fmt::Debug) -> Refusal {
        Refusal::anywhere(format!("a type parameter nothing gives: {what:?} of {:?}", self.args))
    }
}

impl<'db> FallibleTypeFolder<DbInterner<'db>> for Filler<'_, 'db> {
    type Error = Refusal;

    fn cx(&self) -> DbInterner<'db> {
        self.world.interner()
    }

    fn try_fold_binder<T: TypeFoldable<DbInterner<'db>>>(&mut self, bound: Binder<'db, T>) -> Result<Binder<'db, T>, Refusal> {
        self.depth.shift_in(1);
        let bound = bound.try_super_fold_with(self);
        self.depth.shift_out(1);
        bound
    }

    fn try_fold_ty(&mut self, ty: Ty<'db>) -> Result<Ty<'db>, Refusal> {
        match ty.kind() {
            TyKind::Param(param) => self.args.as_slice().get(param.index as usize).and_then(|arg| arg.ty()).ok_or_else(|| self.missing(param)),
            TyKind::Alias(..) => {
                let ty: Ty<'db> = ty.try_super_fold_with(self)?.fold_with(&mut BoundEraser { interner: self.cx(), depth: DebruijnIndex::ZERO });
                let mut ocx = ObligationCtxt::new(&self.world.infcx);
                let found: Ty<'db> = ocx
                    .structurally_normalize_ty(&ObligationCause::dummy(), self.world.env.param_env, ty)
                    .map_err(|_| Refusal::anywhere(format!("a type it can't work out: {ty:?}")))?
                    .replace_infer_with_error(self.cx());
                if found == ty || found.references_non_lt_error() {
                    return Err(Refusal::anywhere(format!("a type it can't work out: {ty:?}")));
                }
                self.try_fold_ty(found)
            }
            TyKind::Error(_) => Err(Refusal::anywhere("a type that does not compile")),
            _ => ty.try_super_fold_with(self),
        }
    }

    fn try_fold_const(&mut self, value: Const<'db>) -> Result<Const<'db>, Refusal> {
        match value.kind() {
            ConstKind::Param(param) => self.args.as_slice().get(param.index as usize).and_then(|arg| arg.konst()).ok_or_else(|| self.missing(param)),
            ConstKind::Unevaluated(_) => {
                let value: Const<'db> = value.try_super_fold_with(self)?.fold_with(&mut BoundEraser { interner: self.cx(), depth: DebruijnIndex::ZERO });
                let mut ocx = ObligationCtxt::new(&self.world.infcx);
                let found: Const<'db> = ocx
                    .structurally_normalize_const(&ObligationCause::dummy(), self.world.env.param_env, value)
                    .map_err(|_| Refusal::anywhere(format!("a constant in a type it can't work out: {value:?}")))?;
                match found.is_error() || found.is_ct_infer() {
                    true => Err(Refusal::anywhere(format!("a constant in a type it can't work out: {value:?}"))),
                    false => Ok(found),
                }
            }
            _ => value.try_super_fold_with(self),
        }
    }

    fn try_fold_region(&mut self, region: Region<'db>) -> Result<Region<'db>, Refusal> {
        Ok(match region.kind() {
            // The callers of `fill` take a function's type out of its own `for`.
            RegionKind::ReBound(BoundVarIndexKind::Bound(of), _) if of < self.depth => region,
            _ => Region::new_erased(self.cx()),
        })
    }
}

fn twice_named(db: &dyn HirDatabase) -> FxHashSet<String> {
    let mut seen: FxHashSet<String> = FxHashSet::default();
    let mut twice: FxHashSet<String> = FxHashSet::default();
    for krate in base_db::all_crates(db).iter() {
        // A build script's crates are built for another program.
        if let Some(name) = &krate.extra_data(db).display_name {
            let name: String = name.crate_name().to_string().replace('-', "_");
            if !seen.insert(name.clone()) {
                twice.insert(name);
            }
        }
    }
    twice
}
