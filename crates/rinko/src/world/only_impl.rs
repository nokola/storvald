//! A trait's function for a type, found by the first line of the `impl`s
//! alone.
//!
//! Needed where rust-analyzer finds none, because it can't tell that what an
//! `impl` asks for holds: `T: Thin` in `impl<T: Thin> Default for *const T`.
//! The program compiles with rustc, so it does hold; and where one `impl` fits
//! and no other, it is the right one.

use base_db::Crate;
use hir_def::{AssocItemId, FunctionId, HasModule, ImplId, TraitId};
use hir_ty::method_resolution::TraitImpls;
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::{GenericArgs, TraitRef, Ty, TyKind};
use hir_ty::Span;
use rustc_type_ir::TypeVisitableExt as _;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::World;

impl<'db> World<'db> {
    /// `id`: the trait's function. `args`: `Self`, the trait's arguments and
    /// the function's own.
    pub(super) fn method_of_only_impl(&self, of: TraitId, id: FunctionId, args: GenericArgs<'db>) -> Option<(FunctionId, GenericArgs<'db>)> {
        let trait_count: usize = self.arg_count(of.into());
        let wanted: TraitRef<'db> = TraitRef::new_from_args(self.interner(), of.into(), GenericArgs::new_from_slice(args.as_slice().get(..trait_count)?));
        let (found, impl_args) = self.only_impl(wanted)?;
        let name = &hir_def::signatures::FunctionSignature::of(self.db, id).name;
        let function: FunctionId = found.impl_items(self.db).items.iter().find_map(|(one, item)| match item {
            AssocItemId::FunctionId(id) if one == name => Some(*id),
            _ => None,
        })?;
        let all: Vec<_> = impl_args.as_slice().iter().chain(&args.as_slice()[trait_count..]).copied().collect();
        Some((function, self.fill(GenericArgs::new_from_slice(&all), GenericArgs::empty()).ok()?))
    }

    fn only_impl(&self, wanted: TraitRef<'db>) -> Option<(ImplId, GenericArgs<'db>)> {
        let crates: Vec<Crate> = std::iter::once(self.krate).chain(self.krate.transitive_deps(self.db)).collect();
        let mut fits: Vec<(ImplId, GenericArgs<'db>)> = Vec::new();
        for krate in crates {
            TraitImpls::for_crate(self.db, krate).for_trait(wanted.def_id.0, |impls| {
                for id in impls.left().into_iter().flatten() {
                    if fits.iter().all(|(known, _)| known != id) {
                        fits.extend(self.args_that_fit(*id, wanted).map(|args| (*id, args)));
                    }
                }
            });
        }
        match fits.as_slice() {
            [(id, args)] if !args.has_non_region_infer() => Some((*id, *args)),
            _ => None,
        }
    }

    fn is_type_of_project(&self, ty: Ty<'db>) -> bool {
        matches!(ty.kind(), TyKind::Adt(of, _) if self.is_live(of.def_id().krate(self.db)))
    }

    /// What the `impl`'s parameters are when its trait and type are `wanted`.
    fn args_that_fit(&self, id: ImplId, wanted: TraitRef<'db>) -> Option<GenericArgs<'db>> {
        self.infcx.probe(|_| {
            let args: GenericArgs<'db> = self.infcx.fresh_args_for_item(Span::Dummy, id.into());
            let header: TraitRef<'db> = self.db.impl_trait(id)?.instantiate(self.interner(), args).skip_norm_wip();
            // `impl<F: FnPtr> Debug for F` would fit each type that a person has
            // given no `Debug` yet.
            if header.self_ty().is_ty_var() && self.is_type_of_project(wanted.self_ty()) {
                return None;
            }
            // What it asks for besides is not looked at.
            let _ = self.infcx.at(&ObligationCause::dummy(), self.env.param_env).eq(wanted, header).ok()?;
            Some(self.infcx.resolve_vars_if_possible(args))
        })
    }
}
