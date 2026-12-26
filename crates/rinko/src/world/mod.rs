//! The project's types once all of them are known: what a `T` is in one use
//! of a generic function, which `impl` a trait's function comes from, how a
//! type lies in memory, what a function is called.
//!
//! `build` works with a function as it is written. Everything here is about a
//! function as it runs: an `Instance`.

mod allocator;
mod compiled_statics;
mod definition;
mod effects;
mod endless;
mod exported;
mod fill;
mod futures;
mod impls;
mod inside;
mod instance;
mod known;
mod layout;
mod layout_plain;
mod layout_query;
mod linked;
mod live_crates;
mod locations;
mod marks;
mod mentions;
mod names;
mod only_impl;
mod other_signature;
mod places;
mod sections;
mod shapes;
mod source;
mod specialized;
mod spell;
mod spell_items;
mod tables;
mod type_id;
mod used;

use std::cell::{OnceCell, RefCell};

use base_db::Crate;
use hir_def::{EnumVariantId, FunctionId, ImplId};
use hir_def::lang_item::LangItems;
use hir_ty::db::{DropGlue, HirDatabase, InternedClosureId};
use hir_ty::next_solver::infer::{DbInternerInferExt, InferCtxt};
use hir_ty::next_solver::{Const, DbInterner, EarlyBinder, GenericArgs, ParamEnv, Ty, TypingEnv, TypingMode};
use hir_ty::ParamEnvAndCrate;
use rustc_layout::TargetDataLayout;
use rustc_hash::FxHashMap;
use rustc_type_ir::{TypeFoldable, TypeVisitableExt as _};

use crate::refusal::Refusal;

pub use allocator::allocator_in;
pub use compiled_statics::numbered;
pub use definition::{Definition, DefinitionKind, Field, Variant};
pub use effects::has_effect_when_dropped;
pub use futures::{CoroutineId, holds_future, kept_of};
use inside::Inside;
pub use inside::{source_of, written_for};
pub use instance::{BodyKey, Convention, Instance, Resolved, Signature, What};
pub use known::ResolvedStatic;
pub use layout::TypeLayout;
pub use layout_query::{FieldIndex, Layout, VariantIndex};
pub use linked::{Linked, LinkedAt, LinkedKind, linked_by, linked_in};
pub use live_crates::{CrateSet, is_tested};
pub use mentions::{Home, Mentions, Read, Reads, any_in};
pub use sections::{InSection, name_in_source};
pub use shapes::{FieldShape, LiveType, Shape, VariantShape};
pub use locations::{LineTable, Location, StartLine, call_written_at, location_in, start_of, start_of_item, start_of_macro, written_at};
pub use source::Inlining;
pub use tables::{TableEntry, TableShape};
pub use used::{Used, UseOf, UsedItem};

pub type ClosureId<'db> = InternedClosureId<'db>;

/// By type, variant and field.
type FieldTypes<'db> = FxHashMap<(Ty<'db>, Option<EnumVariantId>, u32), Ty<'db>>;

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
    live: FxHashMap<Crate, CrateSet>,
    layouts: RefCell<FxHashMap<Ty<'db>, Result<TypeLayout<'db>, Refusal>>>,
    effects: RefCell<FxHashMap<Ty<'db>, (bool, Inside)>>,
    /// Of structs, enums and unions.
    field_types: RefCell<FieldTypes<'db>>,
    copies: RefCell<FxHashMap<Ty<'db>, bool>>,
    aliases: fill::Aliases<'db>,
    resolved: RefCell<FxHashMap<(FunctionId, GenericArgs<'db>), Resolved<'db>>>,
    dropped: RefCell<FxHashMap<Ty<'db>, bool>>,
    names: names::Names<'db>,
    marks: marks::Marks<'db>,
    track_caller: RefCell<FxHashMap<FunctionId, bool>>,
    inlining: RefCell<FxHashMap<FunctionId, Inlining>>,
    overflow: RefCell<FxHashMap<Instance<'db>, bool>>,
    files: locations::Files,
    known: known::Known,
    noted: inside::Noted,
    exported: OnceCell<exported::Exported>,
    /// What the live crates are called.
    live_names: FxHashMap<Crate, String>,
}

/// What rustc compiled into the player (`symbols`).
pub trait Compiled {
    /// The symbol of the function or static with this name, such as
    /// `core::panicking::panic_fmt` or `log@0.4.29::set_logger`. `None`: the player has none, or two.
    fn symbol(&self, name: &str) -> Option<&str>;

    /// What tells the crate from others of its name, in the symbols of its
    /// functions.
    fn crate_number(&self, name: &str) -> Option<u64>;
}

impl<'db> World<'db> {
    pub fn new(db: &'db dyn HirDatabase, krate: Crate, live: impl IntoIterator<Item = Crate>, compiled: &'db dyn Compiled) -> World<'db> {
        let interner: DbInterner<'db> = DbInterner::new_with(db, krate);
        let live: FxHashMap<Crate, CrateSet> = live.into_iter().enumerate().map(|(place, krate)| (krate, CrateSet::of(place))).collect();
        World {
            db,
            krate,
            env: ParamEnvAndCrate { param_env: ParamEnv::empty(), krate },
            infcx: interner.infer_ctxt().build(TypingMode::PostAnalysis),
            data_layout: layout_query::data_layout_of(db, krate),
            compiled,
            live_names: live_crates::names_of(db, live.keys().copied()),
            live,
            layouts: RefCell::default(),
            effects: RefCell::default(),
            field_types: RefCell::default(),
            copies: RefCell::default(),
            aliases: RefCell::default(),
            resolved: RefCell::default(),
            dropped: RefCell::default(),
            names: names::Names::default(),
            marks: marks::Marks::default(),
            track_caller: RefCell::default(),
            inlining: RefCell::default(),
            overflow: RefCell::default(),
            files: locations::Files::default(),
            known: known::Known::default(),
            noted: inside::Noted::default(),
            exported: OnceCell::new(),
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
        self.live.contains_key(&krate)
    }

    /// The crate alone. None where it is not the project's.
    pub fn set_of(&self, krate: Crate) -> CrateSet {
        self.live.get(&krate).copied().unwrap_or_default()
    }

    /// `value` with `args` for the type parameters it names, associated types
    /// and `impl Trait` worked out, and every lifetime erased: two uses that
    /// differ in lifetimes alone are one function.
    pub fn fill<T: TypeFoldable<DbInterner<'db>>>(&self, value: T, args: GenericArgs<'db>) -> Result<T, Refusal> {
        fill::fill(&self.infcx, self.env, &self.aliases, value, args)
    }

    /// The type or the trait of an `impl`, as `fill`. Where `args` are its own
    /// parameters, `T::Key` in it is what the `impl` says of `T`, or stays.
    ///
    /// Needed for the names of items in its functions: they are the same for every `T`.
    fn fill_in_impl<T: TypeFoldable<DbInterner<'db>>>(&self, of: ImplId, header: EarlyBinder<'db, T>, args: GenericArgs<'db>) -> T {
        let bare: T = header.clone().skip_binder();
        let filled = if args.has_param() {
            let own_env = ParamEnvAndCrate { param_env: self.db.trait_environment(of.into()), krate: self.krate };
            fill::fill(&self.infcx, own_env, &fill::Aliases::default(), bare, args)
        } else {
            self.fill(bare, args)
        };
        filled.unwrap_or_else(|_| header.instantiate(self.interner(), args).skip_norm_wip())
    }

    pub fn is_copy(&self, ty: Ty<'db>) -> bool {
        kept_answer(&self.copies, ty, || self.infcx.type_is_copy_modulo_regions(self.env.param_env, ty))
    }

    pub fn is_sized(&self, ty: Ty<'db>) -> bool {
        self.infcx.type_is_sized_modulo_regions(self.env.param_env, ty)
    }

    /// Whether anything has to happen when a value of this type goes away.
    pub fn needs_drop(&self, ty: Ty<'db>) -> bool {
        // For what it notes: the same types decide.
        _ = self.layout(ty);
        kept_answer(&self.dropped, ty, || {
            let env: TypingEnv<'db> = TypingEnv { typing_mode: TypingMode::PostAnalysis, krate: self.krate, param_env: self.env.param_env };
            self.db.has_drop_glue(ty, env) != DropGlue::None || holds_future(&self.infcx, self.env.param_env, ty)
        })
    }

    /// An array's length, or any other `usize` constant the type system knows.
    pub fn usize_of(&self, value: Const<'db>) -> Result<u64, Refusal> {
        value
            .try_to_target_usize(self.db.target_data_layout_or_default(self.krate))
            .ok_or_else(|| Refusal::anywhere("a constant it can't work out"))
    }
}

/// Whether the project's Rust is older than 1.`minor`. No, where it is not
/// known. `krate`: any of the project.
pub fn is_rust_before(db: &dyn HirDatabase, krate: Crate, minor: u64) -> bool {
    krate.workspace_data(db).toolchain.as_ref().is_some_and(|rust| (rust.major, rust.minor) < (1, minor))
}

/// Asks only once for each type.
fn kept_answer<'db>(known: &RefCell<FxHashMap<Ty<'db>, bool>>, ty: Ty<'db>, answer: impl FnOnce() -> bool) -> bool {
    if let Some(known) = known.borrow().get(&ty) {
        return *known;
    }
    let answer: bool = answer();
    known.borrow_mut().insert(ty, answer);
    answer
}
