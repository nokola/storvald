//! An `impl`'s function that takes or returns something else than its trait says.
//!
//! Needed because rust-analyzer does not compare the two, and a call goes by the
//! trait: the program would read a number where the function put a text.

use either::Either;
use hir_def::signatures::{FunctionSignature, TraitSignature};
use hir_def::{FunctionId, HasModule, TraitId};
use hir_ty::next_solver::{GenericArgs, Ty};

use super::impls::FunctionOfImpl;
use super::{Instance, Signature, What, World};
use crate::refusal::Refusal;
use crate::steps::Span;

impl<'db> World<'db> {
    /// `declared`: the trait's function. `found`: the one for it in an `impl`. Only
    /// one of the project can be wrong: rustc has compiled the others.
    pub(super) fn compare_with_trait(&self, of: TraitId, declared: (FunctionId, GenericArgs<'db>), found: (FunctionOfImpl, GenericArgs<'db>)) -> Result<(), Refusal> {
        let (Either::Left(id), args) = found else { return Ok(()) };
        if !self.is_live(id.krate(self.db)) {
            return Ok(());
        }
        let wanted: Signature<'db> = self.signature(&Instance::new(What::Function(declared.0), declared.1))?;
        let own: Signature<'db> = self.signature(&Instance::new(What::Function(id), args))?;
        if wanted.params == own.params && wanted.returns == own.returns {
            return Ok(());
        }
        let (name, of) = (FunctionSignature::of(self.db, id).name.as_str(), TraitSignature::of(self.db, of).name.as_str());
        let what: String = format!("`{name}` has an incompatible type for trait `{of}`: expected `{}`, found `{}`", self.shown_signature(&wanted), self.shown_signature(&own));
        Err(Refusal::mistake(what, Span::default()))
    }

    fn shown_signature(&self, of: &Signature<'db>) -> String {
        let shown = |ty: Ty<'db>| self.short_name(ty);
        let params: Vec<String> = of.params.iter().map(|ty| shown(*ty)).collect();
        let returns: String = if of.returns.is_unit() { String::new() } else { format!(" -> {}", shown(of.returns)) };
        format!("fn({}){returns}", params.join(", "))
    }
}
