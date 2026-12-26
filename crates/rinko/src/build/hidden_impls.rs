//! An `impl` in a function that rust-analyzer does not find.

use std::iter::successors;

use hir_def::src::HasSource;
use hir_def::{BlockIdLt, DefWithBodyId, ExpressionStoreOwnerId, HasModule, ImplId, ItemContainerId, Lookup, ModuleIdLt};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::ExistentialPredicate;
use rustc_type_ir::inherent::{AdtDef as _, GenericArgs as _, IntoKind};
use syntax::ast::{self, AstNode};

use super::{Builder, Done};
use crate::refusal::Refusal;
use crate::steps::Span;

impl<'db> Builder<'db> {
    /// Refuses a function with such an `impl` in it.
    ///
    /// rust-analyzer looks for an `impl` in the modules, and in the blocks that its
    /// type and its trait are in. Needed because `impl From<Local> for String` is in
    /// neither: the function would have a mistake though it compiles, or call
    /// something else.
    pub(super) fn refuse_hidden_impls(&self) -> Done<()> {
        // Those in `const _: () = { … };` count as the module's.
        if let ExpressionStoreOwnerId::Body(DefWithBodyId::ConstId(id)) = self.store_owner
            && let ItemContainerId::ModuleId(module) = id.lookup(self.db).container
            && module.def_map(self.db)[module].scope.consts_with_impls().any(|one| one == id)
        {
            return Ok(());
        }
        for (block, map) in self.store.blocks(self.db) {
            let hidden: Option<ImplId> = map.modules().flat_map(|(_, module)| module.scope.impls()).find(|id| !self.finds(*id, block));
            if let Some(id) = hidden {
                return Err(self.hidden(id));
            }
        }
        Ok(())
    }

    fn hidden(&self, id: ImplId) -> Refusal {
        let source = id.lookup(self.db).source(self.db);
        let text = |ty: Option<ast::Type>| ty.map(|ty| ty.syntax().text().to_string()).unwrap_or_default();
        let of: String = source.value.trait_().map(|of| format!("{} for ", text(Some(of)))).unwrap_or_default();
        let at: Span = if source.file_id.is_macro() { Span::default() } else { self.spans.at(source.value.syntax().text_range().start()) };
        Refusal::new(format!("`impl {of}{}` inside of a function", text(source.value.self_ty())), at)
    }

    /// Whether rust-analyzer finds an `impl` in this block.
    fn finds(&self, id: ImplId, block: BlockIdLt<'db>) -> bool {
        let db = self.db;
        let of_type = module_of_type(db, db.impl_self_ty(id).instantiate_identity().skip_norm_wip());
        let of_trait = db.impl_trait(id).map(|of| of.skip_binder().def_id.0.module(db));
        [of_type, of_trait].into_iter().flatten().any(|module| successors(module.block(db), |block| block.module(db).block(db)).any(|one| one == block))
    }
}

/// Of `&mut Local` and of `Box<Local>`: the module of `Local`.
fn module_of_type<'db>(db: &'db dyn HirDatabase, ty: Ty<'db>) -> Option<ModuleIdLt<'db>> {
    match ty.kind() {
        TyKind::Ref(_, to, _) => module_of_type(db, to),
        TyKind::Adt(adt, args) if adt.is_fundamental() && !args.is_empty() => module_of_type(db, args.type_at(0)),
        TyKind::Adt(adt, _) => Some(adt.def_id().module(db)),
        TyKind::Foreign(id) => Some(id.0.module(db)),
        TyKind::Dynamic(bounds, _) => bounds.as_slice().iter().find_map(|bound| match bound.skip_binder() {
            ExistentialPredicate::Trait(of) => Some(of.def_id.0.module(db)),
            _ => None,
        }),
        _ => None,
    }
}
