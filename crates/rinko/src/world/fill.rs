//! Puts real types in for parameters, associated types and `impl Trait`.

use std::cell::RefCell;

use either::Either;
use hir_def::signatures::{FunctionSignature, TypeAliasSignature};
use hir_def::{CallableDefId, FunctionId, ItemContainerId, Lookup};
use hir_ty::ImplTraitId;
use hir_ty::ParamEnvAndCrate;
use hir_ty::db::InternedOpaqueTyId;
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::obligation_ctxt::ObligationCtxt;
use hir_ty::next_solver::{Binder, ClauseKind, Const, ConstKind, DbInterner, GenericArgs, Region, RegionKind, Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::{IntoKind, Term as _};
use rustc_type_ir::{AliasTyKind, BoundVarIndexKind, DebruijnIndex, FallibleTypeFolder, TypeFoldable, TypeFolder, TypeFlags, TypeSuperFoldable, TypeVisitableExt as _};

use super::specialized::assoc_type;
use crate::refusal::Refusal;
use crate::steps::Span;

/// A type without any of these stays as it is. Most do: nearly all that a
/// function names is filled already.
const TO_FILL: TypeFlags = TypeFlags::HAS_PARAM.union(TypeFlags::HAS_ALIAS).union(TypeFlags::HAS_ERROR).union(TypeFlags::HAS_FREE_REGIONS).union(TypeFlags::HAS_RE_BOUND);

/// What associated types and `impl Trait`s are, without parameters or lifetimes
/// in them.
///
/// Needed because rust-analyzer works each out anew, and `<Range<usize> as
/// Iterator>::Item` comes up in hundreds of functions.
pub type Aliases<'db> = RefCell<FxHashMap<Ty<'db>, Ty<'db>>>;

/// `value` with `args` for the type parameters it names, as `World::fill`.
/// `aliases`: those of the same `env`.
pub fn fill<'db, T: TypeFoldable<DbInterner<'db>>>(infcx: &InferCtxt<'db>, env: ParamEnvAndCrate<'db>, aliases: &Aliases<'db>, value: T, args: GenericArgs<'db>) -> Result<T, Refusal> {
    if !value.has_type_flags(TO_FILL) {
        return Ok(value);
    }
    value.try_fold_with(&mut TypeFiller { infcx, env, aliases, args, depth: DebruijnIndex::ZERO })
}

struct TypeFiller<'a, 'db> {
    infcx: &'a InferCtxt<'db>,
    env: ParamEnvAndCrate<'db>,
    aliases: &'a Aliases<'db>,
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

impl<'db> TypeFiller<'_, 'db> {
    /// `ty`: an associated type or an `impl Trait`, with real types in it.
    fn of_alias(&mut self, ty: Ty<'db>) -> Result<Ty<'db>, Refusal> {
        if let Some(found) = self.of_impl(ty)? {
            return self.try_fold_ty(found);
        }
        let mut ocx = ObligationCtxt::new(self.infcx);
        let found: Ty<'db> = ocx
            .structurally_normalize_ty(&ObligationCause::dummy(), self.env.param_env, ty)
            .map_err(|_| self.unknown(ty))?
            .replace_infer_with_error(self.cx());
        if found == ty
            && let TyKind::Alias(alias) = ty.kind()
            && let Some(found) = assoc_type(self.infcx, self.env.param_env, alias)
        {
            return self.try_fold_ty(found);
        }
        if found == ty || found.references_non_lt_error() {
            return Err(self.unknown(ty));
        }
        self.try_fold_ty(found)
    }

    fn missing(&self, what: impl std::fmt::Debug) -> Refusal {
        Refusal::anywhere(format!("a type parameter nothing gives: {what:?}"))
    }

    fn unknown(&self, ty: Ty<'db>) -> Refusal {
        let of: Option<Ty<'db>> = if let TyKind::Alias(alias) = ty.kind() { alias.args.types().next() } else { None };
        if let Some(TyKind::FnDef(id, _)) = of.map(|of| of.kind())
            && let CallableDefId::FunctionId(id) = id.0
        {
            // rust-analyzer does not say it of `Box::new(double)` where a
            // `Box<dyn Fn(u32)>` is wanted, and `double` takes two numbers.
            let signature = FunctionSignature::of(self.infcx.interner.db, id);
            return Refusal::mistake(format!("`{}` is used as a function with other parameters than it has", signature.name.symbol()), Span::default());
        }
        // By name: `{ty:?}` has numbers in it that are others at each start, and
        // the function that says why it can't run would be another one too.
        let db = self.infcx.interner.db;
        let what: String = match ty.kind() {
            TyKind::Alias(alias) => match alias.kind {
                AliasTyKind::Projection { def_id } => format!(": `{}`", TypeAliasSignature::of(db, def_id.0).name.symbol()),
                AliasTyKind::Opaque { def_id } if let ImplTraitId::ReturnTypeImplTrait(id, _) = def_id.0.loc(db) => format!(": what `{}` returns", FunctionSignature::of(db, id).name.symbol()),
                _ => String::new(),
            },
            _ => String::new(),
        };
        Refusal::anywhere(format!("a type it can't work out{what}"))
    }
}

/// An `impl Trait` that a trait's function returns, or an `async` one's future.
/// It is another type in each `impl`.
///
/// Needed because rust-analyzer gives the one of the trait's own body for all
/// of them.
impl<'db> TypeFiller<'_, 'db> {
    /// The `impl`'s type for it. `None`: `ty` is something else, or the `impl`
    /// leaves the trait's own body as it is.
    fn of_impl(&self, ty: Ty<'db>) -> Result<Option<Ty<'db>>, Refusal> {
        let db = self.infcx.interner.db;
        let Some((id, args)) = opaque(ty) else { return Ok(None) };
        let ImplTraitId::ReturnTypeImplTrait(function, _) = id.loc(db) else { return Ok(None) };
        let ItemContainerId::TraitId(_) = function.lookup(db).container else { return Ok(None) };
        let (Either::Left(found), found_args) = db.lookup_impl_method(self.env, function, args) else { return Ok(None) };
        if found == function {
            return Ok(None);
        }
        let (declared, written) = (self.output(function, args), self.output(found, found_args));
        let found: Option<Ty<'db>> = self.find_opposite(id, declared, written)?;
        found.map(Some).ok_or_else(|| self.unknown(ty))
    }

    fn output(&self, id: FunctionId, args: GenericArgs<'db>) -> Ty<'db> {
        let signature = self.infcx.interner.db.callable_item_signature(id.into());
        signature.instantiate(self.infcx.interner, args).skip_norm_wip().skip_binder().output()
    }

    /// Goes through both types side by side, and gives the part of `written`
    /// that is where `declared` has `wanted`.
    fn find_opposite(&self, wanted: InternedOpaqueTyId<'db>, declared: Ty<'db>, written: Ty<'db>) -> Result<Option<Ty<'db>>, Refusal> {
        if !declared.has_opaque_types() {
            return Ok(None);
        }
        let Some((id, args)) = opaque(declared) else {
            for (declared, written) in types_in(declared).into_iter().zip(types_in(written)) {
                if let Some(found) = self.find_opposite(wanted, declared, written)? {
                    return Ok(Some(found));
                }
            }
            return Ok(None);
        };
        if id == wanted {
            return Ok(Some(written));
        }
        // `impl Iterator<Item = impl Display>`: the second one is what the
        // first one's `Item` is.
        for clause in id.predicates(self.infcx.interner.db).iter_instantiated_copied(self.infcx.interner, args.as_slice()) {
            let ClauseKind::Projection(item) = clause.skip_norm_wip().kind().skip_binder() else { continue };
            let Some(declared) = item.term.as_type().filter(|ty| ty.has_opaque_types()) else { continue };
            let written: Ty<'db> = item.projection_term.with_replaced_self_ty(self.infcx.interner, written).expect_ty().to_ty(self.infcx.interner);
            let written: Ty<'db> = fill(self.infcx, self.env, self.aliases, written, GenericArgs::empty())?;
            if let Some(found) = self.find_opposite(wanted, declared, written)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}

fn opaque<'db>(ty: Ty<'db>) -> Option<(InternedOpaqueTyId<'db>, GenericArgs<'db>)> {
    match ty.kind() {
        TyKind::Alias(alias) => match alias.kind {
            AliasTyKind::Opaque { def_id } => Some((def_id.0, alias.args)),
            _ => None,
        },
        _ => None,
    }
}

/// The types that a type is made of.
fn types_in<'db>(ty: Ty<'db>) -> Vec<Ty<'db>> {
    match ty.kind() {
        TyKind::Adt(_, args) => args.types().collect(),
        TyKind::Tuple(items) => items.iter().collect(),
        TyKind::Ref(_, to, _) | TyKind::RawPtr(to, _) => vec![to],
        TyKind::Array(item, _) | TyKind::Slice(item) => vec![item],
        TyKind::FnPtr(types, _) => types.skip_binder().inputs_and_output.iter().collect(),
        _ => Vec::new(),
    }
}

impl<'db> FallibleTypeFolder<DbInterner<'db>> for TypeFiller<'_, 'db> {
    type Error = Refusal;

    fn cx(&self) -> DbInterner<'db> {
        self.infcx.interner
    }

    fn try_fold_binder<T: TypeFoldable<DbInterner<'db>>>(&mut self, bound: Binder<'db, T>) -> Result<Binder<'db, T>, Refusal> {
        self.depth.shift_in(1);
        let bound = bound.try_super_fold_with(self);
        self.depth.shift_out(1);
        bound
    }

    fn try_fold_ty(&mut self, ty: Ty<'db>) -> Result<Ty<'db>, Refusal> {
        if !ty.has_type_flags(TO_FILL) {
            return Ok(ty);
        }
        match ty.kind() {
            TyKind::Param(param) => self.args.as_slice().get(param.index as usize).and_then(|arg| arg.ty()).ok_or_else(|| self.missing(param)),
            TyKind::Alias(..) => {
                let ty: Ty<'db> = ty.try_super_fold_with(self)?.fold_with(&mut BoundEraser { interner: self.cx(), depth: DebruijnIndex::ZERO });
                if let Some(known) = self.aliases.borrow().get(&ty) {
                    return Ok(*known);
                }
                let found: Ty<'db> = self.of_alias(ty)?;
                self.aliases.borrow_mut().insert(ty, found);
                Ok(found)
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
                let mut ocx = ObligationCtxt::new(self.infcx);
                let found: Const<'db> = ocx
                    .structurally_normalize_const(&ObligationCause::dummy(), self.env.param_env, value)
                    .map_err(|_| Refusal::anywhere("a constant in a type it can't work out"))?;
                match found.is_error() || found.is_ct_infer() {
                    true => Err(Refusal::anywhere("a constant in a type it can't work out")),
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
