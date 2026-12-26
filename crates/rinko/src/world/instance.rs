//! Which code a call runs, once the types are known.

use base_db::Crate;
use hir_def::builtin_derive::BuiltinDeriveImplMethod;
use hir_def::expr_store::Body;
use hir_def::signatures::{FnFlags, FunctionSignature};
use hir_def::src::HasSource;
use hir_def::{AdtId, AssocItemId, BuiltinDeriveImplId, CallableDefId, DefWithBodyId, FunctionId, HasModule, ItemContainerId, Lookup, StaticId, TraitId, VariantId};
use hir_ty::InferBodyId;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{GenericArgs, Region, Ty, TyKind};
use either::Either;
use rustc_abi::ExternAbi;
use rustc_ast_ir::Mutability;
use rustc_type_ir::{ClosureKind, TypeVisitableExt as _};
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind, Ty as _};

use super::impls::{FunctionOfImpl, Impls};
use super::{ClosureId, CoroutineId, World};
use crate::refusal::Refusal;
use crate::steps::{ConstBody, NamedConst};

/// A piece of code Rinko makes: a function with its type arguments, or one no
/// source has, such as what drops a `Vec<Star>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Instance<'db> {
    pub what: What<'db>,
    /// The type arguments of what `what` names. Empty where it holds a whole
    /// type.
    pub args: GenericArgs<'db>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What<'db> {
    Function(FunctionId),
    /// A closure's body. Its first parameter is the closure: behind a
    /// reference, or for one that can be called once, itself. The others are
    /// its own, one by one.
    Closure(ClosureId<'db>),
    /// `FnOnce::call_once` of a closure whose body takes it behind a
    /// reference: takes the closure itself, calls the body, drops it.
    ClosureByValue(ClosureId<'db>),
    /// `Future::poll` of an `async` block.
    Poll(CoroutineId<'db>),
    /// `Fn::call`, `FnMut::call_mut` or `FnOnce::call_once` of this function
    /// pointer or function type. The first parameter is it, or a reference to
    /// it.
    CallThroughPointer(Ty<'db>),
    /// A trait's function called on a `dyn` value, as a function of its own:
    /// for a function pointer to `<dyn Shape as Shape>::area`.
    CallThroughTable { id: FunctionId, index: usize },
    /// A `#[track_caller]` function as one that takes no location: for a
    /// function pointer or a table, whose callers do not know that it wants one.
    WithoutLocation(FunctionId),
    /// A trait's function that takes `self` itself, as a table has it: takes
    /// `self`'s address. Needed so that `Box<dyn FnOnce()>` can be called: who
    /// calls it does not know how large the closure is.
    SelfByAddress(FunctionId),
    /// `extern "C" fn() -> i32`: calls a function without parameters, `main` or
    /// a test, and makes an exit code of what it returns.
    Main(FunctionId),
    /// `extern "C" fn()`: calls what a system runs before the `main` of this
    /// program (`World::before_main`).
    BeforeMain(Crate),
    /// `extern "C" fn(*mut &'static dyn GlobalAlloc)`: writes a reference to
    /// this static, the program's `#[global_allocator]`.
    Allocator(StaticId),
    /// `Some` or `Point` as a function.
    Constructor(VariantId),
    /// Drops the value behind a `*mut` to this type. Of an `async` block's
    /// future its source has the steps (`steps::Coroutine::at_drop`).
    Drop(Ty<'db>),
    /// The same without the type's own `Drop`: only what its fields hold.
    DropParts(Ty<'db>),
    /// Moves a value of this type to an address. Gets a `*mut` to both, the
    /// address first (`CleanupWhat::PutInPlace`).
    PutInPlace(Ty<'db>),
    /// `Clone::clone` of a type whose copy the compiler writes: a tuple, an
    /// array, a closure.
    Clone(Ty<'db>),
    /// A function of a `#[derive(…)]` that no source has.
    Derived { id: BuiltinDeriveImplId, method: BuiltinDeriveImplMethod },
    /// Writes a constant's value where its one parameter, a `*mut u8`, points.
    Const(ConstBody<'db>),
    /// The same for a static.
    Static(StaticId),
    /// The same for a borrowed constant expression (`steps::Built::promoted`).
    Promoted { of: BodyKey<'db>, index: u32 },
}

/// The body a promoted constant was written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyKey<'db> {
    Function(FunctionId),
    Closure(ClosureId<'db>),
    Coroutine(CoroutineId<'db>),
    Const(ConstBody<'db>),
    Static(StaticId),
}

/// Where a call goes.
#[derive(Clone, Debug)]
pub enum Resolved<'db> {
    /// To code Rinko makes.
    Made(Instance<'db>),
    /// To a function rustc compiled into the player: its symbol. The
    /// instance has its signature.
    Compiled { symbol: String, instance: Instance<'db> },
    /// To a function of an `extern` block.
    Foreign { name: String, instance: Instance<'db> },
    /// Nowhere: machine code does it on the spot. `fallback`: it has a body in
    /// `core`, for one Rinko has no code of its own for.
    Intrinsic { name: String, instance: Instance<'db>, fallback: bool },
    /// Through the table of its first argument, which is a `dyn` value behind
    /// a pointer: the entry at `index`.
    ThroughTable { index: usize, instance: Instance<'db> },
    /// There is nothing to do: a drop of a type that has none.
    Nothing,
}

#[derive(Clone, Debug)]
pub struct Signature<'db> {
    /// As the function's steps have them. With `Convention::RustCall` the last
    /// one is a tuple whose items are passed one by one.
    pub params: Vec<Ty<'db>>,
    pub returns: Ty<'db>,
    pub convention: Convention,
    /// `#[track_caller]`: one more parameter, a `&'static Location`.
    pub takes_location: bool,
    /// `extern "C" fn(…, ...)`.
    pub is_variadic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Convention {
    Rust,
    /// A function of the `Fn` traits: a tuple's items are passed one by one.
    RustCall,
    C,
    /// The operating system's own, where it differs from `C`.
    System,
}

impl<'db> From<BodyKey<'db>> for What<'db> {
    fn from(of: BodyKey<'db>) -> What<'db> {
        match of {
            BodyKey::Function(id) => What::Function(id),
            BodyKey::Closure(id) => What::Closure(id),
            BodyKey::Coroutine(id) => What::Poll(id),
            BodyKey::Const(body) => What::Const(body),
            BodyKey::Static(id) => What::Static(id),
        }
    }
}

impl<'db> What<'db> {
    /// The body whose steps have this one's. `None`: no source has it.
    pub fn body(self) -> Option<BodyKey<'db>> {
        Some(match self {
            What::Function(id) => BodyKey::Function(id),
            What::Closure(id) => BodyKey::Closure(id),
            What::Poll(id) => BodyKey::Coroutine(id),
            What::Drop(ty) => match ty.kind() {
                TyKind::Coroutine(id, _) => BodyKey::Coroutine(id.0),
                _ => return None,
            },
            What::Const(id) => BodyKey::Const(id),
            What::Static(id) => BodyKey::Static(id),
            What::Promoted { of, .. } => of,
            _ => return None,
        })
    }
}

impl<'db> BodyKey<'db> {
    /// The body that it is, or is written in.
    pub fn owner(self, db: &'db dyn HirDatabase) -> InferBodyId<'db> {
        match self {
            BodyKey::Function(id) => DefWithBodyId::from(id).into(),
            BodyKey::Static(id) => DefWithBodyId::from(id).into(),
            BodyKey::Const(ConstBody::Const(id)) => DefWithBodyId::from(id).into(),
            BodyKey::Const(ConstBody::Anon(id)) => InferBodyId::AnonConstId(id),
            BodyKey::Closure(id) => id.loc(db).owner,
            BodyKey::Coroutine(id) => id.loc(db).owner,
        }
    }
}

impl<'db> Instance<'db> {
    pub fn new(what: What<'db>, args: GenericArgs<'db>) -> Instance<'db> {
        Instance { what, args }
    }

    /// One whose `what` says it all.
    pub fn whole(what: What<'db>) -> Instance<'db> {
        Instance { what, args: GenericArgs::empty() }
    }
}

/// Functions of std that rustc copies into their callers and that are made of
/// `asm!`, with a compiled one that does the same.
const SAME_AS: [(&str, &str); 1] = [("std::sys::pal::windows::abort_internal", "__rustc::__rust_abort")];

/// Functions of `core::mem` that only hand on what the intrinsic of their name
/// says.
///
/// Answered on the spot, so that `if needs_drop::<T>()` has one way to go:
/// the other can use what the compiled crates don't have.
const QUESTIONS: [&str; 3] = ["needs_drop", "size_of", "align_of"];

impl<'db> World<'db> {
    /// Which code a call of `id` runs. `args`: with every type known.
    pub fn resolve(&self, id: FunctionId, args: GenericArgs<'db>) -> Result<Resolved<'db>, Refusal> {
        if let Some(known) = self.resolved.borrow().get(&(id, args)) {
            // The code that asks now depends on the table too.
            if let Resolved::ThroughTable { .. } = known
                && let Some(of) = args.as_slice().first().and_then(|arg| self.principal(arg.ty()?))
            {
                self.note_table(of.def_id.0);
            }
            return Ok(known.clone());
        }
        let found: Resolved<'db> = self.resolve_as(id, args, false)?;
        self.resolved.borrow_mut().insert((id, args), found.clone());
        Ok(found)
    }

    /// As `resolve`, for a function pointer: always something that has an
    /// address, and that is called as its type says.
    pub fn resolve_for_pointer(&self, id: FunctionId, args: GenericArgs<'db>) -> Result<Resolved<'db>, Refusal> {
        let found: Resolved<'db> = self.resolve_as(id, args, true)?;
        // An `extern` block's own function can stand for a live one. Its place
        // is the one that counts.
        if matches!(id.lookup(self.db).container, ItemContainerId::ExternBlockId(_)) && matches!(found, Resolved::Made(_)) && self.is_track_caller(id) {
            return Ok(Resolved::Made(Instance::new(What::WithoutLocation(id), args)));
        }
        Ok(self.without_location(found))
    }

    /// As `resolve`, for an entry of a table. `id`: the trait's function.
    pub fn resolve_for_table(&self, id: FunctionId, args: GenericArgs<'db>) -> Result<Resolved<'db>, Refusal> {
        if self.takes_self_by_value(id) {
            return Ok(Resolved::Made(Instance::new(What::SelfByAddress(id), args)));
        }
        let found: Resolved<'db> = self.resolve_as(id, args, true)?;
        // Who calls through the table goes by the trait's own attribute.
        Ok(if self.is_track_caller(id) { found } else { self.without_location(found) })
    }

    fn without_location(&self, found: Resolved<'db>) -> Resolved<'db> {
        match &found {
            Resolved::Made(Instance { what: What::Function(id), args }) | Resolved::Compiled { instance: Instance { what: What::Function(id), args }, .. } if self.is_track_caller(*id) => {
                Resolved::Made(Instance::new(What::WithoutLocation(*id), *args))
            }
            _ => found,
        }
    }

    fn takes_self_by_value(&self, id: FunctionId) -> bool {
        let declared = self.db.callable_item_signature(CallableDefId::FunctionId(id)).instantiate_identity().skip_norm_wip().skip_binder();
        declared.inputs().first().is_some_and(|first| first.is_param(0))
    }

    fn resolve_as(&self, id: FunctionId, args: GenericArgs<'db>, needs_address: bool) -> Result<Resolved<'db>, Refusal> {
        let ItemContainerId::TraitId(of) = id.lookup(self.db).container else { return Ok(self.resolve_plain(id, args)) };
        let this: Ty<'db> = args.as_slice().first().and_then(|arg| arg.ty()).ok_or_else(|| Refusal::anywhere("a trait's function without its type"))?;
        if matches!(this.kind(), TyKind::Dynamic(..))
            && let Some(index) = self.table_index(this, id, args)?
        {
            return Ok(match needs_address {
                true => Resolved::Made(Instance::new(What::CallThroughTable { id, index }, args)),
                false => Resolved::ThroughTable { index, instance: Instance::new(What::Function(id), args) },
            });
        }
        let (found, found_args) = self.db.lookup_impl_method(self.env, id, args);
        if found != Either::Left(id) {
            self.compare_with_trait(of, (id, args), (found, found_args))?;
            return self.resolve_in_impl(found, found_args);
        }
        if let Some(found) = self.resolve_builtin(of, id, this, args)? {
            return Ok(found);
        }
        match self.impls(of).function(id, args) {
            Some((found, found_args)) => self.resolve_in_impl(found, found_args),
            None if self.has_body(id) => Ok(self.resolve_plain(id, args)),
            None if let Some((found, args)) = self.method_of_only_impl(of, id, args) => Ok(self.resolve_plain(found, args)),
            None => Err(self.lacks_function(of, id, args)),
        }
    }

    fn resolve_in_impl(&self, found: FunctionOfImpl, args: GenericArgs<'db>) -> Result<Resolved<'db>, Refusal> {
        let args: GenericArgs<'db> = self.fill(args, GenericArgs::empty())?;
        Ok(match found {
            Either::Left(id) => self.resolve_plain(id, args),
            Either::Right((id, method)) => Resolved::Made(Instance::new(What::Derived { id, method }, args)),
        })
    }

    fn impls(&self, of: TraitId) -> Impls<'_, 'db> {
        Impls { infcx: self.infcx(), env: self.env.param_env, of }
    }

    /// A function that is not looked up in an `impl` any more.
    fn resolve_plain(&self, id: FunctionId, args: GenericArgs<'db>) -> Resolved<'db> {
        let instance: Instance<'db> = Instance::new(What::Function(id), args);
        let signature: &FunctionSignature = FunctionSignature::of(self.db, id);
        if signature.flags.contains(FnFlags::RUSTC_INTRINSIC) {
            return Resolved::Intrinsic { name: signature.name.as_str().to_string(), instance, fallback: self.has_body(id) };
        }
        if let ItemContainerId::ExternBlockId(_) = id.lookup(self.db).container {
            let source = id.lookup(self.db).source(self.db);
            let name: String = self.link_name(id.krate(self.db), &source.value);
            if self.is_live(id.krate(self.db))
                && let Some(live) = self.exported_function(&name)
            {
                return Resolved::Made(live);
            }
            return Resolved::Foreign { name, instance };
        }
        if QUESTIONS.contains(&signature.name.as_str()) && self.is_in_core_mem(id) {
            return Resolved::Intrinsic { name: signature.name.as_str().to_string(), instance, fallback: true };
        }
        if signature.name.as_str() == "drop_glue"
            && id.krate(self.db).data(self.db).origin.is_lang()
            && let Some(ty) = args.as_slice().first().and_then(|arg| arg.ty())
        {
            return self.drop_of(ty);
        }
        if !self.is_live(id.krate(self.db)) && !has_types_or_consts(args) && !self.returns_future(id, args) {
            let name: &str = self.name(&instance).as_str();
            let compiled: &str = SAME_AS.iter().find(|(inline, _)| *inline == name).map_or(name, |(_, compiled)| compiled);
            if let Some(symbol) = self.compiled.symbol(compiled) {
                return Resolved::Compiled { symbol: symbol.to_string(), instance };
            }
        }
        Resolved::Made(instance)
    }

    fn is_in_core_mem(&self, id: FunctionId) -> bool {
        let ItemContainerId::ModuleId(module) = id.lookup(self.db).container else { return false };
        module.krate(self.db).data(self.db).origin.is_lang() && module.name(self.db).is_some_and(|name| name.as_str() == "mem")
    }

    /// Whether what it returns has the future of an `async` block in it. Those
    /// of rustc keep other locals than Rinko's, so none that a compiled function
    /// makes can be used here.
    fn returns_future(&self, id: FunctionId, args: GenericArgs<'db>) -> bool {
        let declared = self.db.callable_item_signature(CallableDefId::FunctionId(id)).instantiate_identity().skip_norm_wip().skip_binder();
        let returns: Ty<'db> = declared.output();
        returns.has_opaque_types() && self.fill(returns, args).is_ok_and(|returns| returns.has_coroutines())
    }

    /// A trait's function for a type whose `impl` the compiler writes.
    fn resolve_builtin(&self, of: TraitId, id: FunctionId, this: Ty<'db>, args: GenericArgs<'db>) -> Result<Option<Resolved<'db>>, Refusal> {
        let lang = self.lang_items();
        let made = |what: What<'db>| Ok(Some(Resolved::Made(Instance::whole(what))));
        // To call one of these as an async one is the same: it returns a future.
        let kind: Option<ClosureKind> = match Some(of) {
            it if it == lang.FnOnce || it == lang.AsyncFnOnce => Some(ClosureKind::FnOnce),
            it if it == lang.FnMut || it == lang.AsyncFnMut => Some(ClosureKind::FnMut),
            it if it == lang.Fn || it == lang.AsyncFn => Some(ClosureKind::Fn),
            _ => None,
        };
        if let Some(kind) = kind {
            return match this.kind() {
                TyKind::Closure(closure, closure_args) => {
                    let what: What<'db> = match kind == ClosureKind::FnOnce && self.closure_kind(closure_args) != ClosureKind::FnOnce {
                        true => What::ClosureByValue(closure.0),
                        false => What::Closure(closure.0),
                    };
                    Ok(Some(Resolved::Made(Instance::new(what, closure_args))))
                }
                // `&fn(..)` and the pointer itself are told apart by the kind.
                TyKind::FnDef(..) | TyKind::FnPtr(..) => {
                    let by: Ty<'db> = match kind {
                        ClosureKind::FnOnce => this,
                        _ => Ty::new_ref(self.interner(), Region::new_erased(self.interner()), this, Mutability::Not),
                    };
                    made(What::CallThroughPointer(by))
                }
                _ => Ok(None),
            };
        }
        if Some(of) == lang.Clone && Some(id) != self.clone_from() {
            return match this.kind() {
                TyKind::Tuple(..) | TyKind::Array(..) | TyKind::Closure(..) | TyKind::FnDef(..) | TyKind::FnPtr(..) | TyKind::RawPtr(..) | TyKind::Ref(..) | TyKind::Never => made(What::Clone(this)),
                _ if self.is_copy(this) => made(What::Clone(this)),
                _ => Ok(None),
            };
        }
        if Some(of) == lang.Future
            && let TyKind::Coroutine(id, args) = this.kind()
        {
            return Ok(Some(Resolved::Made(Instance::new(What::Poll(id.0), args))));
        }
        if Some(of) == lang.FnPtrTrait {
            return Ok(Some(Resolved::Intrinsic { name: "rinko_fn_ptr_addr".to_string(), instance: Instance::new(What::Function(id), args), fallback: false }));
        }
        Ok(None)
    }

    /// `Clone::clone_from`, which has a body for every type.
    fn clone_from(&self) -> Option<FunctionId> {
        let of: TraitId = self.lang_items().Clone?;
        of.trait_items(self.db).items.iter().find_map(|(name, item)| match item {
            AssocItemId::FunctionId(id) if name.as_str() == "clone_from" => Some(*id),
            _ => None,
        })
    }

    pub fn closure_kind(&self, args: GenericArgs<'db>) -> ClosureKind {
        args.as_closure().kind()
    }

    pub fn has_body(&self, id: FunctionId) -> bool {
        FunctionSignature::of(self.db, id).flags.contains(FnFlags::HAS_BODY)
    }

    /// The `impl`'s constant for a trait's, and any other as it is.
    pub fn resolve_const(&self, value: NamedConst<'db>) -> Result<NamedConst<'db>, Refusal> {
        let ConstBody::Const(id) = value.id else { return Ok(value) };
        let ItemContainerId::TraitId(of) = id.lookup(self.db).container else { return Ok(value) };
        let (mut found, mut args) = hir_ty::method_resolution::lookup_impl_const(self.infcx(), self.env.param_env, id, value.args);
        if found == id && let Some(written) = self.impls(of).constant(id, value.args) {
            (found, args) = written;
        }
        Ok(NamedConst { id: ConstBody::Const(found), args: self.fill(args, GenericArgs::empty())?, ty: value.ty })
    }

    /// What drops the value behind a `*mut` to `ty`.
    pub fn drop_of(&self, ty: Ty<'db>) -> Resolved<'db> {
        match self.needs_drop(ty) {
            true => Resolved::Made(Instance::whole(What::Drop(ty))),
            false => Resolved::Nothing,
        }
    }

    /// The type's own `Drop::drop`, when it has one.
    pub fn drop_impl(&self, ty: Ty<'db>) -> Result<Option<Resolved<'db>>, Refusal> {
        let TyKind::Adt(..) = ty.kind() else { return Ok(None) };
        let lang = self.lang_items();
        let (Some(of), Some(id)) = (lang.Drop, lang.Drop_drop) else { return Ok(None) };
        let args: GenericArgs<'db> = GenericArgs::new_from_slice(&[ty.into()]);
        let (found, found_args) = self.db.lookup_impl_method(self.env, id, args);
        let found = if found == Either::Left(id) { self.impls(of).function(id, args) } else { Some((found, found_args)) };
        found.map(|(found, args)| self.resolve_in_impl(found, args)).transpose()
    }

    pub fn signature(&self, instance: &Instance<'db>) -> Result<Signature<'db>, Refusal> {
        let interner = self.interner();
        let types = &interner.default_types().types;
        let rust = |params: Vec<Ty<'db>>, returns: Ty<'db>| Signature { params, returns, convention: Convention::Rust, takes_location: false, is_variadic: false };
        let reference = |to: Ty<'db>, mutability: Mutability| Ty::new_ref(interner, Region::new_erased(interner), to, mutability);
        Ok(match instance.what {
            What::Function(id) | What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id) => {
                let declared = self.db.callable_item_signature(CallableDefId::FunctionId(id)).instantiate_identity().skip_norm_wip().skip_binder();
                let filled = self.fill(declared.inputs_and_output, instance.args)?;
                let (returns, params) = filled.as_slice().split_last().ok_or_else(|| Refusal::anywhere("a function without a type"))?;
                let mut params: Vec<Ty<'db>> = params.to_vec();
                if let (What::SelfByAddress(_), Some(this)) = (instance.what, params.first_mut()) {
                    *this = Ty::new_ptr(interner, *this, Mutability::Mut);
                }
                let takes_location: bool = self.takes_location(instance);
                Signature { params, returns: *returns, convention: self.convention(declared.abi()), takes_location, is_variadic: declared.c_variadic() }
            }
            What::Closure(_) | What::ClosureByValue(_) => {
                let closure = instance.args.as_closure();
                let this: Ty<'db> = self.closure_type(instance);
                let sig = self.fill(closure.sig().skip_binder().inputs_and_output, instance.args)?;
                let (returns, params) = sig.as_slice().split_last().ok_or_else(|| Refusal::anywhere("a closure without a type"))?;
                let itself: Ty<'db> = match (instance.what, closure.kind()) {
                    (What::ClosureByValue(_), _) | (_, ClosureKind::FnOnce) => this,
                    (_, ClosureKind::FnMut) => reference(this, Mutability::Mut),
                    (_, ClosureKind::Fn) => reference(this, Mutability::Not),
                };
                Signature { params: std::iter::once(itself).chain(params.iter().copied()).collect(), returns: *returns, convention: Convention::RustCall, takes_location: false, is_variadic: false }
            }
            What::Poll(id) => {
                let poll = self.lang_items().FuturePoll.ok_or_else(|| Refusal::anywhere("a future without `core`"))?;
                let ty: Ty<'db> = Ty::new_coroutine(interner, id.into(), instance.args);
                self.signature(&Instance::new(What::Function(poll), GenericArgs::new_from_slice(&[ty.into()])))?
            }
            What::CallThroughPointer(by) => {
                let target: Ty<'db> = by.strip_reference();
                let sig = target.callable_sig(interner).ok_or_else(|| Refusal::anywhere("a call of something that is no function"))?.skip_binder();
                let filled = self.fill(sig.inputs_and_output, instance.args)?;
                let (returns, params) = filled.as_slice().split_last().ok_or_else(|| Refusal::anywhere("a function without a type"))?;
                let tuple: Ty<'db> = Ty::new_tup(interner, params);
                Signature { params: vec![by, tuple], returns: *returns, convention: Convention::RustCall, takes_location: false, is_variadic: false }
            }
            What::Constructor(variant) => {
                let ty: Ty<'db> = self.type_of_variant(variant, instance.args);
                let count: usize = variant.fields(self.db).fields().len();
                let of: Option<hir_def::EnumVariantId> = match variant {
                    VariantId::EnumVariantId(id) => Some(id),
                    _ => None,
                };
                rust((0..count as u32).map(|field| self.field_type(ty, of, field)).collect::<Result<_, _>>()?, ty)
            }
            What::Allocator(_) => Signature { convention: Convention::C, ..rust(vec![Ty::new_ptr(interner, self.allocator_type()?, Mutability::Mut)], types.unit) },
            What::Main(_) => Signature { convention: Convention::C, ..rust(Vec::new(), types.i32) },
            What::BeforeMain(_) => Signature { convention: Convention::C, ..rust(Vec::new(), types.unit) },
            What::Drop(ty) | What::DropParts(ty) => rust(vec![Ty::new_ptr(interner, ty, Mutability::Mut)], types.unit),
            What::PutInPlace(ty) => {
                let both: Ty<'db> = Ty::new_tup(interner, &[Ty::new_ptr(interner, ty, Mutability::Mut), ty]);
                rust(vec![Ty::new_ptr(interner, both, Mutability::Mut)], types.unit)
            }
            What::Clone(ty) => rust(vec![reference(ty, Mutability::Not)], ty),
            What::Derived { id, method } => self.signature_of_derived(id, method, instance.args)?,
            What::Const(_) | What::Static(_) | What::Promoted { .. } => rust(vec![Ty::new_ptr(interner, types.u8, Mutability::Mut)], types.unit),
        })
    }

    /// Whether a call of it says where it is.
    pub fn takes_location(&self, instance: &Instance<'db>) -> bool {
        match instance.what {
            What::Function(id) | What::CallThroughTable { id, .. } | What::SelfByAddress(id) => self.is_track_caller(id),
            _ => false,
        }
    }

    /// The closure's own type.
    pub fn closure_type(&self, instance: &Instance<'db>) -> Ty<'db> {
        match instance.what {
            What::Closure(id) | What::ClosureByValue(id) => Ty::new_closure(self.interner(), id.into(), instance.args),
            _ => self.interner().default_types().types.unit,
        }
    }

    pub fn type_of_variant(&self, variant: VariantId, args: GenericArgs<'db>) -> Ty<'db> {
        let adt: AdtId = match variant {
            VariantId::EnumVariantId(id) => id.lookup(self.db).parent.into(),
            VariantId::StructId(id) => id.into(),
            VariantId::UnionId(id) => id.into(),
        };
        Ty::new_adt(self.interner(), adt, args)
    }

    fn signature_of_derived(&self, id: BuiltinDeriveImplId, method: BuiltinDeriveImplMethod, args: GenericArgs<'db>) -> Result<Signature<'db>, Refusal> {
        let of = id.loc(self.db);
        let trait_id: TraitId = of.trait_.get_id(self.lang_items()).ok_or_else(|| Refusal::anywhere("a derived trait `core` lacks"))?;
        let name: String = format!("{method:?}");
        let function: FunctionId = trait_id
            .trait_items(self.db)
            .items
            .iter()
            .find_map(|(one, item)| match item {
                AssocItemId::FunctionId(id) if one.as_str() == name => Some(*id),
                _ => None,
            })
            .ok_or_else(|| Refusal::anywhere(format!("a derived function `{name}`")))?;
        let this: Ty<'db> = Ty::new_adt(self.interner(), of.adt, GenericArgs::new_from_slice(&args.as_slice()[..args.as_slice().len().min(self.adt_arg_count(of.adt))]));
        // `PartialEq<Rhs = Self>`, and a `Hash::hash<H>` of its own.
        let count: usize = hir_def::hir::generics::GenericParams::of(self.db, trait_id.into()).len();
        let own = args.as_slice().iter().copied().skip(self.adt_arg_count(of.adt));
        let trait_args = std::iter::repeat_n(this.into(), count.max(1)).chain(own);
        self.signature(&Instance::new(What::Function(function), GenericArgs::new_from_iter(trait_args)))
    }

    pub fn adt_arg_count(&self, adt: AdtId) -> usize {
        hir_def::hir::generics::GenericParams::of(self.db, adt.into()).len()
    }

    pub fn convention(&self, abi: ExternAbi) -> Convention {
        match abi {
            ExternAbi::Rust => Convention::Rust,
            ExternAbi::RustCall => Convention::RustCall,
            ExternAbi::System { .. } | ExternAbi::Win64 { .. } => Convention::System,
            _ => Convention::C,
        }
    }

    /// The steps' owner, for its generic parameters and its source.
    pub fn body_id(&self, what: What<'db>) -> Option<InferBodyId<'db>> {
        if let What::ClosureByValue(id) = what {
            return Some(id.loc(self.db).owner);
        }
        Some(what.body()?.owner(self.db))
    }

    /// The function's body, for its source map.
    pub fn body(&self, id: DefWithBodyId) -> &'db Body {
        Body::of(self.db, id)
    }
}

/// Whether a function is made once for each of its uses: it has a type or a
/// constant among its arguments, not lifetimes alone.
fn has_types_or_consts(args: GenericArgs<'_>) -> bool {
    args.as_slice().iter().any(|arg| arg.region().is_none())
}
