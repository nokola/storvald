//! The program's own `#[global_allocator]`.

use base_db::Crate;
use hir_def::nameres::DefMap;
use hir_def::{Lookup, ModuleDefId, ModuleId, StaticId, TraitId};
use hir_expand::builtin::BuiltinAttrExpander;
use hir_expand::{MacroCallKind, MacroDefKind};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{BoundExistentialPredicates, GenericArgs, Region, Ty};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::Ty as _;
use rustc_type_ir::{Binder, ExistentialPredicate, ExistentialTraitRef};

use super::World;
use crate::refusal::Refusal;

/// The static in this crate that `#[global_allocator]` is written on.
pub fn allocator_in(db: &dyn HirDatabase, krate: Crate) -> Option<StaticId> {
    let map: &DefMap = hir_def::nameres::crate_def_map(db, krate);
    map.modules().flat_map(|(_, module)| module.scope.declarations()).find_map(|item| match item {
        ModuleDefId::StaticId(id) if is_allocator(db, id) => Some(id),
        _ => None,
    })
}

/// To rust-analyzer the attribute is a macro that gives the item back without
/// it.
fn is_allocator(db: &dyn HirDatabase, id: StaticId) -> bool {
    let Some(call) = id.lookup(db).id.file_id.macro_file() else { return false };
    let call = call.loc(db);
    matches!(call.kind, MacroCallKind::Attr { .. }) && matches!(call.def.kind, MacroDefKind::BuiltInAttr(_, BuiltinAttrExpander::GlobalAllocator))
}

impl<'db> World<'db> {
    /// `&'static dyn GlobalAlloc`.
    pub fn allocator_type(&self) -> Result<Ty<'db>, Refusal> {
        let of: TraitId = self.global_alloc().ok_or_else(|| Refusal::anywhere("a `#[global_allocator]` without `core`"))?;
        let interner = self.interner();
        let bound = ExistentialPredicate::Trait(ExistentialTraitRef::new_from_args(interner, of.into(), GenericArgs::empty()));
        let value: Ty<'db> = Ty::new_dynamic(interner, BoundExistentialPredicates::new_from_iter([Binder::dummy(bound)]), Region::new_erased(interner));
        Ok(Ty::new_ref(interner, Region::new_erased(interner), value, Mutability::Not))
    }

    /// `core::alloc::GlobalAlloc`.
    fn global_alloc(&self) -> Option<TraitId> {
        let map: &DefMap = hir_def::nameres::crate_def_map(self.db, self.lang_items().Sized?.lookup(self.db).container.krate(self.db));
        let alloc: ModuleId = map[map.root_module_id()].children.iter().find_map(|(name, id)| (name.as_str() == "alloc").then_some(*id))?;
        map[alloc].scope.types().find_map(|(name, item)| match item.def {
            ModuleDefId::TraitId(id) if name.as_str() == "GlobalAlloc" => Some(id),
            _ => None,
        })
    }
}
