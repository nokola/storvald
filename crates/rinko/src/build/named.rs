//! Which names a body has, with all that macros put there.
//!
//! Needed because the steps change with what one of them stands for: another
//! parameter of a function, another value of a constant, a new function that
//! hides one with the same name.

use hir_def::expr_store::ExpressionStore;
use hir_def::expr_store::path::Path;
use hir_def::hir::type_ref::TypeRef;
use hir_def::hir::{Expr, Pat};
use hir_expand::name::Name;
use intern::Symbol;
use rustc_hash::FxHashSet;

pub(super) fn names_in(store: &ExpressionStore) -> Box<[Symbol]> {
    let mut found: FxHashSet<Symbol> = FxHashSet::default();
    let mut add = |name: &Name| _ = found.insert(name.symbol().clone());
    for (_, expr) in store.exprs() {
        match expr {
            Expr::Path(path) | Expr::RecordLit { path, .. } => of_path(path, &mut add),
            Expr::MethodCall { method_name, .. } => add(method_name),
            _ => {}
        }
    }
    for (_, pattern) in store.pats() {
        if let Pat::Path(path) | Pat::Record { path, .. } | Pat::TupleStruct { path, .. } = pattern {
            of_path(path, &mut add);
        }
    }
    // A new constant of that name makes a pattern of the variable.
    store.bindings().for_each(|(_, variable)| add(&variable.name));
    for (_, ty) in store.types.iter() {
        if let TypeRef::Path(path) = ty {
            of_path(path, &mut add);
        }
    }
    found.into_iter().collect()
}

fn of_path(path: &Path, add: &mut impl FnMut(&Name)) {
    path.segments().iter().for_each(|segment| add(segment.name));
}
