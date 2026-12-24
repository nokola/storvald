//! Functions and statics of live code that go by a name of their own:
//! `#[no_mangle]`, `#[export_name = "…"]`.
//!
//! Needed because a declaration in an `extern` block can mean one of them, and
//! then no library has it.

use base_db::Crate;
use hir_def::nameres::crate_def_map;
use hir_def::src::HasSource;
use hir_def::{AssocItemId, FunctionId, Lookup, ModuleDefId, StaticId};
use hir_ty::next_solver::GenericArgs;
use rustc_hash::FxHashMap;
use syntax::ast::HasAttrs;

use super::{Instance, What, World};

#[derive(Default)]
pub(super) struct Exported {
    functions: FxHashMap<String, FunctionId>,
    statics: FxHashMap<String, StaticId>,
}

impl<'db> World<'db> {
    /// The live function that this name means in an `extern` block.
    pub(super) fn exported_function(&self, name: &str) -> Option<Instance<'db>> {
        let id: FunctionId = *self.exported().functions.get(name)?;
        Some(Instance::new(What::Function(id), GenericArgs::empty()))
    }

    pub(super) fn exported_static(&self, name: &str) -> Option<StaticId> {
        self.exported().statics.get(name).copied()
    }

    fn exported(&self) -> &Exported {
        self.exported.get_or_init(|| {
            let mut exported = Exported::default();
            self.live.iter().for_each(|krate| self.find_exported(*krate, &mut exported));
            exported
        })
    }

    fn find_exported(&self, krate: Crate, exported: &mut Exported) {
        for (_, module) in crate_def_map(self.db, krate).modules() {
            let mut functions: Vec<FunctionId> = Vec::new();
            for def in module.scope.declarations() {
                match def {
                    ModuleDefId::FunctionId(id) => functions.push(id),
                    ModuleDefId::StaticId(id) => {
                        let source = id.lookup(self.db).source(self.db);
                        exported.statics.extend(exported_name(&source.value).map(|name| (name, id)));
                    }
                    _ => {}
                }
            }
            let of_impls = module.scope.impls().flat_map(|id| id.impl_items(self.db).items.iter());
            functions.extend(of_impls.filter_map(|(_, item)| match item {
                AssocItemId::FunctionId(id) => Some(*id),
                _ => None,
            }));
            for id in functions {
                let source = id.lookup(self.db).source(self.db);
                exported.functions.extend(exported_name(&source.value).map(|name| (name, id)));
            }
        }
    }
}

fn exported_name(item: &(impl HasAttrs + syntax::ast::HasName)) -> Option<String> {
    item.attrs().filter_map(|attr| attr.meta()).find_map(|meta| {
        let text: String = meta.to_string();
        // `unsafe(no_mangle)` since the edition of 2024.
        let text: &str = text.strip_prefix("unsafe").map_or(text.as_str(), |text| text.trim().trim_start_matches('(').trim_end_matches(')')).trim();
        match text.strip_prefix("export_name") {
            Some(value) => Some(value.trim_start().strip_prefix('=')?.trim().trim_matches('"').to_string()),
            None if text == "no_mangle" => item.name().map(|name| name.text().to_string()),
            None => None,
        }
    })
}
