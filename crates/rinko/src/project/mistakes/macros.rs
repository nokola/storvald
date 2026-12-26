//! Mistakes of the macros outside of functions: `compile_error!`, and one without a
//! rule for what it is given.

use base_db::Crate;
use hir_def::ModuleDefId;
use hir_def::nameres::crate_def_map;
use hir_expand::{MacroCallId, MacroDefKind};
use hir_ty::db::HirDatabase;

use crate::build::wrong_in_macro;

/// The macros among items that write nothing, and why.
///
/// A query: most saves change nothing of what it looks at.
#[salsa::tracked(returns(ref))]
pub fn wrong_macros(db: &dyn HirDatabase, krate: Crate) -> Vec<(MacroCallId, String)> {
    let map = crate_def_map(db, krate);
    let mut calls: Vec<MacroCallId> = Vec::new();
    for (_, module) in map.modules() {
        calls.extend(module.scope.all_macro_calls());
        calls.extend(module.scope.impls().flat_map(|id| id.impl_items(db).macro_calls()).map(|(_, call)| call));
        for item in module.scope.declarations() {
            if let ModuleDefId::TraitId(id) = item {
                calls.extend(id.trait_items(db).macro_calls().map(|(_, call)| call));
            }
        }
    }
    // One that rust-analyzer does not know is no mistake of the program.
    let is_known = |call: &MacroCallId| !matches!(call.loc(db).def.kind, MacroDefKind::UnimplementedBuiltIn(_));
    calls.into_iter().filter(is_known).filter_map(|call| Some((call, wrong_in_call(db, call, map.recursion_limit()).clone()?))).collect()
}

/// A query, so that a new item in the crate expands none of its other macros again:
/// rust-analyzer keeps what 512 of them wrote, and a large project has thousands.
#[salsa::tracked(returns(ref))]
fn wrong_in_call(db: &dyn HirDatabase, call: MacroCallId, deepest: u32) -> Option<String> {
    wrong_in_macro(db, call, deepest)
}
