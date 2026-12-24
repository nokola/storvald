//! What of the project a piece of code has to do with: which of its functions,
//! and whether any at all.
//!
//! Needed to tell what an edit can have changed.

use std::ops::ControlFlow;

use base_db::Crate;
use hir_def::{AdtId, CallableDefId, DefWithBodyId, FunctionId, GenericDefId, HasModule, Lookup, TraitId};
use hir_ty::InferBodyId;
use hir_ty::next_solver::{DbInterner, Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;
use rustc_type_ir::{TypeSuperVisitable, TypeVisitable, TypeVisitor};
use smallvec::SmallVec;

use super::{Instance, What, World};

/// What the types of a piece name.
#[derive(Clone, Debug, Default)]
pub struct Mentions {
    /// The functions whose closures they name: an edit of such a function can
    /// change what the closure holds.
    pub closures_of: SmallVec<[FunctionId; 1]>,
    /// Whether they name anything of the project's own crates.
    pub has_live: bool,
}

impl<'db> World<'db> {
    pub fn mentions(&self, instance: &Instance<'db>) -> Mentions {
        let mut walk = Walk { world: self, found: Mentions::default() };
        let _ = instance.args.visit_with(&mut walk);
        match instance.what {
            What::CallThroughPointer(ty) | What::Drop(ty) | What::Clone(ty) => _ = walk.visit_ty(ty),
            What::Closure(id) | What::ClosureByValue(id) => walk.closure(id.loc(self.db).owner),
            What::Constructor(id) => walk.of_crate(id.module(self.db).krate(self.db)),
            What::Derived { id, .. } => walk.of_crate(id.loc(self.db).adt.module(self.db).krate(self.db)),
            What::Main(id) | What::CallThroughTable { id, .. } | What::WithoutLocation(id) | What::SelfByAddress(id) => walk.of_crate(id.krate(self.db)),
            _ => {}
        }
        walk.found
    }

    /// The function a body is, or is a part of.
    pub fn function_of(&self, body: InferBodyId<'db>) -> Option<FunctionId> {
        match body {
            InferBodyId::DefWithBodyId(DefWithBodyId::FunctionId(id)) => Some(id),
            InferBodyId::DefWithBodyId(_) => None,
            InferBodyId::AnonConstId(id) => match id.loc(self.db).owner {
                hir_def::ExpressionStoreOwnerId::Body(DefWithBodyId::FunctionId(id)) => Some(id),
                hir_def::ExpressionStoreOwnerId::Signature(GenericDefId::FunctionId(id)) => Some(id),
                _ => None,
            },
        }
    }

    /// The crate the piece's source is in. `None`: no source has it.
    pub fn crate_of(&self, instance: &Instance<'db>) -> Option<Crate> {
        Some(match self.body_id(instance.what)? {
            InferBodyId::DefWithBodyId(id) => id.krate(self.db),
            InferBodyId::AnonConstId(id) => match id.loc(self.db).owner {
                hir_def::ExpressionStoreOwnerId::Body(id) => id.krate(self.db),
                hir_def::ExpressionStoreOwnerId::Signature(id) => id.krate(self.db),
                hir_def::ExpressionStoreOwnerId::VariantFields(id) => id.module(self.db).krate(self.db),
            },
        })
    }
}

struct Walk<'a, 'db> {
    world: &'a World<'db>,
    found: Mentions,
}

impl<'db> Walk<'_, 'db> {
    fn of_crate(&mut self, krate: Crate) {
        self.found.has_live |= self.world.is_live(krate);
    }

    fn closure(&mut self, owner: InferBodyId<'db>) {
        if let Some(id) = self.world.function_of(owner) {
            self.of_crate(id.krate(self.world.db));
            if !self.found.closures_of.contains(&id) {
                self.found.closures_of.push(id);
            }
        } else if let InferBodyId::DefWithBodyId(id) = owner {
            self.of_crate(id.krate(self.world.db));
        } else {
            self.found.has_live = true;
        }
    }

    fn of_trait(&mut self, id: TraitId) {
        self.of_crate(id.krate(self.world.db));
    }
}

impl<'db> TypeVisitor<DbInterner<'db>> for Walk<'_, 'db> {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'db>) -> ControlFlow<()> {
        let db = self.world.db;
        match ty.kind() {
            TyKind::Adt(adt, _) => self.of_crate(AdtId::from(adt.def_id()).krate(db)),
            TyKind::FnDef(id, _) => self.of_crate(match id.0 {
                CallableDefId::FunctionId(id) => id.krate(db),
                CallableDefId::StructId(id) => id.krate(db),
                CallableDefId::EnumVariantId(id) => id.lookup(db).parent.krate(db),
            }),
            TyKind::Closure(id, _) => self.closure(id.0.loc(db).owner),
            TyKind::Dynamic(traits, _) => traits.iter().for_each(|one| match one.skip_binder() {
                rustc_type_ir::ExistentialPredicate::Trait(one) => self.of_trait(one.def_id.0),
                rustc_type_ir::ExistentialPredicate::AutoTrait(id) => self.of_trait(id.0),
                rustc_type_ir::ExistentialPredicate::Projection(_) => {}
            }),
            _ => {}
        }
        ty.super_visit_with(self)
    }
}
