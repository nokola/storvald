//! Finds what an `impl` has for a trait where rust-analyzer finds nothing.
//!
//! Needed because it looks into one `impl` alone:
//! - The standard library has several of one trait for the same type, the more
//!   special ones with only what they do in another way (`specialized`).
//! - It counts one that is written in a `const _: () = { … };` twice, and then
//!   takes neither. The `bitflags!` macro writes such.

use either::Either;
use hir_def::builtin_derive::BuiltinDeriveImplMethod;
use hir_def::hir::generics::GenericParams;
use hir_def::signatures::{ConstSignature, FunctionSignature};
use hir_def::{AssocItemId, BuiltinDeriveImplId, ConstId, FunctionId, TraitId};
use hir_expand::name::Name;
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::{AnyImplId, GenericArgs, ParamEnv, TyKind};
use rustc_type_ir::Interner as _;
use rustc_type_ir::inherent::IntoKind;

use super::specialized::find_item;

/// Looks through the `impl`s of the trait `of`.
pub struct Impls<'a, 'db> {
    pub infcx: &'a InferCtxt<'db>,
    pub env: ParamEnv<'db>,
    pub of: TraitId,
}

/// A function of an `impl`, or of a derived one.
pub type FunctionOfImpl = Either<FunctionId, (BuiltinDeriveImplId, BuiltinDeriveImplMethod)>;

impl<'db> Impls<'_, 'db> {
    /// The function that an `impl` has for the trait's `id`, with its type
    /// arguments. `None`: no `impl` has it.
    pub fn function(&self, id: FunctionId, args: GenericArgs<'db>) -> Option<(FunctionOfImpl, GenericArgs<'db>)> {
        let name: &Name = &FunctionSignature::of(self.infcx.interner.db, id).name;
        let is_it = |other: &str, item: AssocItemId| other == name.as_str() && matches!(item, AssocItemId::FunctionId(_));
        match find_item(self.infcx, self.env, self.of, args, is_it) {
            Some((AssocItemId::FunctionId(found), args)) => Some((Either::Left(found), args)),
            _ => self.derived(name, args),
        }
    }

    /// The function of this name of an `impl` that `#[derive(..)]` stands for.
    fn derived(&self, name: &Name, args: GenericArgs<'db>) -> Option<(FunctionOfImpl, GenericArgs<'db>)> {
        let interner = self.infcx.interner;
        let (trait_args, own_args) = args.as_slice().split_at_checked(GenericParams::of(interner.db, self.of.into()).len())?;
        let this = trait_args.first()?.ty()?;
        let TyKind::Adt(_, type_args) = this.kind() else { return None };
        let mut found: Option<FunctionOfImpl> = None;
        interner.for_each_relevant_impl(self.of.into(), this, |id| {
            if let AnyImplId::BuiltinDeriveImplId(id) = id {
                found = found.or_else(|| id.loc(interner.db).trait_.get_method(name.symbol()).map(|method| Either::Right((id, method))));
            }
        });
        found.map(|found| (found, GenericArgs::new_from_iter(type_args.as_slice().iter().chain(own_args).copied())))
    }

    /// As `function`, for a constant.
    pub fn constant(&self, id: ConstId, args: GenericArgs<'db>) -> Option<(ConstId, GenericArgs<'db>)> {
        let name: &Name = ConstSignature::of(self.infcx.interner.db, id).name.as_ref()?;
        let is_it = |other: &str, item: AssocItemId| other == name.as_str() && matches!(item, AssocItemId::ConstId(_));
        match find_item(self.infcx, self.env, self.of, args, is_it)? {
            (AssocItemId::ConstId(found), args) => Some((found, args)),
            _ => None,
        }
    }
}
