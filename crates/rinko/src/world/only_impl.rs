//! A trait's function for a type, found by the first line of the `impl`s
//! alone, or why there is none.
//!
//! Needed where rust-analyzer finds none, because it can't tell that what an
//! `impl` asks for holds: `T: Thin` in `impl<T: Thin> Default for *const T`.
//! The program compiles with rustc, so it does hold; and where one `impl` fits
//! and no other, it is the right one.

use base_db::Crate;
use hir_def::signatures::FunctionSignature;
use hir_def::{AssocItemId, FunctionId, HasModule, ImplId, TraitId};
use hir_ide::display::{DisplayTarget, HirDisplay};
use hir_ty::method_resolution::TraitImpls;
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::{GenericArgs, TraitPredicate, TraitRef, Ty, TyKind};
use rustc_type_ir::inherent::{IntoKind, Ty as _};
use rustc_type_ir::{PredicatePolarity, TypeVisitableExt as _};

use super::{Instance, What, World};
use crate::refusal::{Refusal, lacks_trait};
use crate::steps::Span;

impl<'db> World<'db> {
    /// `id`: the trait's function. `args`: `Self`, the trait's arguments and
    /// the function's own.
    pub(super) fn method_of_only_impl(&self, of: TraitId, id: FunctionId, args: GenericArgs<'db>) -> Option<(FunctionId, GenericArgs<'db>)> {
        let (found, impl_args) = self.only_impl(self.wanted_trait(of, args)?)?;
        let name = &FunctionSignature::of(self.db, id).name;
        let function: FunctionId = found.impl_items(self.db).items.iter().find_map(|(one, item)| match item {
            AssocItemId::FunctionId(id) if one == name => Some(*id),
            _ => None,
        })?;
        let all: Vec<_> = impl_args.as_slice().iter().chain(&args.as_slice()[self.arg_count(of.into())..]).copied().collect();
        Some((function, self.fill(GenericArgs::new_from_slice(&all), GenericArgs::empty()).ok()?))
    }

    /// Why a trait's function was not found. With a type or a trait of the project
    /// in it the source does not compile.
    pub(super) fn lacks_function(&self, of: TraitId, id: FunctionId, args: GenericArgs<'db>) -> Refusal {
        let instance: Instance<'db> = Instance::new(What::Function(id), args);
        let is_of_project: bool = self.is_live(of.krate(self.db)) || !self.mentions(&instance).crates.is_empty();
        let Some(wanted) = self.wanted_trait(of, args).filter(|_| is_of_project) else {
            return Refusal::anywhere(format!("`{}`: no code for it was found", self.shown_name(&instance)));
        };
        let target = DisplayTarget::from_crate(self.db, self.krate);
        let wanted_text: String = TraitPredicate { trait_ref: wanted, polarity: PredicatePolarity::Positive }.display(self.db, target).to_string();
        let what: String = match (self.only_impl(wanted), wanted_text.split_once(": ")) {
            (Some(_), Some((ty, of))) => format!("`{}` is missing in the `impl` of `{of}` for `{ty}`", FunctionSignature::of(self.db, id).name.as_str()),
            _ => lacks_trait(&wanted_text),
        };
        Refusal::mistake(what, Span::default())
    }

    /// `args`: of a function of the trait.
    fn wanted_trait(&self, of: TraitId, args: GenericArgs<'db>) -> Option<TraitRef<'db>> {
        let own: &[_] = args.as_slice().get(..self.arg_count(of.into()))?;
        Some(TraitRef::new_from_args(self.interner(), of.into(), GenericArgs::new_from_slice(own)))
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
            let args: GenericArgs<'db> = self.infcx.fresh_args_for_item(hir_ty::Span::Dummy, id.into());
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
