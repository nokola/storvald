//! What a specialized `impl` leaves to a more general one: `core` has three
//! for `Zip`, and only the most general one says what `Item` is.
//!
//! Needed because rust-analyzer looks for a function or a type only in the
//! `impl` that fits best.
//!
//! Follows `specialization_graph.rs` of rustc_middle, and `specialize/mod.rs`
//! of rustc_trait_selection (MIT or Apache-2.0).

use hir_def::{AssocItemId, ImplId, Lookup, TraitId, TypeAliasId};
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::obligation_ctxt::ObligationCtxt;
use hir_ty::next_solver::util::clauses_as_obligations;
use hir_ty::next_solver::{AliasTy, AnyImplId, GenericArgs, ParamEnv, TraitRef, Ty, TyKind, Unnormalized};
use hir_ty::{GenericPredicates, Span};
use rustc_type_ir::inherent::IntoKind as _;
use rustc_type_ir::{AliasTyKind, Interner as _, TypeVisitableExt as _};

/// The item of an `impl` of `of` that `is_it` says yes to: the one of the most
/// special `impl` that has one. With the arguments of the `impl` and the
/// item's own. `args`: those of the trait, and then the item's own.
pub fn find_item<'db>(
    infcx: &InferCtxt<'db>,
    env: ParamEnv<'db>,
    of: TraitId,
    args: GenericArgs<'db>,
    is_it: impl Fn(&str, AssocItemId) -> bool,
) -> Option<(AssocItemId, GenericArgs<'db>)> {
    let db = infcx.interner.db;
    let count: usize = hir_def::hir::generics::GenericParams::of(db, of.into()).len();
    let (trait_args, own_args) = args.as_slice().split_at_checked(count)?;
    let trait_ref = TraitRef::new_from_args(infcx.interner, of.into(), GenericArgs::new_from_slice(trait_args));
    // No `impl` is known of `T`, and rust-analyzer panics when asked for one.
    if let TyKind::Param(_) = trait_ref.self_ty().kind() {
        return None;
    }
    let mut best: Option<(ImplId, AssocItemId, GenericArgs<'db>)> = None;
    infcx.interner.for_each_relevant_impl(of.into(), trait_ref.self_ty(), |id| {
        let AnyImplId::ImplId(id) = id else { return };
        let items = &id.impl_items(db).items;
        let Some(&(_, item)) = items.iter().find(|(name, item)| is_it(name.as_str(), *item)) else { return };
        if best.is_none_or(|(other, ..)| db.specializes(id, other))
            && let Some(args) = args_for(infcx, env, id, trait_ref)
        {
            best = Some((id, item, args));
        }
    });
    let (_, item, impl_args) = best?;
    Some((item, GenericArgs::new_from_iter(impl_args.iter().chain(own_args.iter().copied()))))
}

/// The arguments that make this `impl` one of `trait_ref`. `None`: it is not.
fn args_for<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, id: ImplId, trait_ref: TraitRef<'db>) -> Option<GenericArgs<'db>> {
    let (db, interner, cause) = (infcx.interner.db, infcx.interner, ObligationCause::dummy());
    let args: GenericArgs<'db> = infcx.fresh_args_for_item(Span::Dummy, id.into());
    let mut ocx = ObligationCtxt::new(infcx);
    ocx.eq(&cause, env, trait_ref, db.impl_trait(id)?.instantiate(interner, args).skip_norm_wip()).ok()?;
    let bounds = GenericPredicates::query_all(db, id.into()).iter_instantiated(interner, args.as_slice());
    ocx.register_obligations(clauses_as_obligations(bounds.map(Unnormalized::skip_norm_wip), cause, env));
    if !ocx.evaluate_obligations_error_on_ambiguity().is_empty() {
        return None;
    }
    let args: GenericArgs<'db> = infcx.resolve_vars_if_possible(args);
    (!args.has_non_region_infer()).then_some(args)
}

/// What an associated type stands for, by the `impl`s that specialize each
/// other.
pub fn assoc_type<'db>(infcx: &InferCtxt<'db>, env: ParamEnv<'db>, alias: AliasTy<'db>) -> Option<Ty<'db>> {
    let AliasTyKind::Projection { def_id } = alias.kind else { return None };
    let id: TypeAliasId = def_id.0;
    let hir_def::ItemContainerId::TraitId(of) = id.lookup(infcx.interner.db).container else { return None };
    let name = &hir_def::signatures::TypeAliasSignature::of(infcx.interner.db, id).name;
    let is_it = |other: &str, item: AssocItemId| other == name.as_str() && matches!(item, AssocItemId::TypeAliasId(_));
    let (item, args) = find_item(infcx, env, of, alias.args, is_it)?;
    let AssocItemId::TypeAliasId(found) = item else { return None };
    Some(infcx.interner.type_of(found.into()).instantiate(infcx.interner, args).skip_norm_wip())
}
