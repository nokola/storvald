//! Which names a body has, with all that macros put there.
//!
//! Needed because the steps change with what one of them stands for: another
//! parameter of a function, another value of a constant, a new function that
//! hides one with the same name.

use hir_def::expr_store::ExpressionStore;
use hir_def::expr_store::path::{GenericArg, GenericArgs, Path};
use hir_def::hir::type_ref::TypeRef;
use hir_def::hir::{Array, Expr, ExprId, Pat};
use hir_def::{AdtId, CallableDefId, FunctionId, HasModule, ItemContainerId, Lookup};
use hir_ty::InferenceResult;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{DbInterner, Ty, TyKind};
use intern::Symbol;
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::IntoKind;
use rustc_type_ir::{TypeSuperVisitable, TypeVisitor};

use super::calls::constants_among_arguments;
use crate::steps::Names;

pub(super) fn names_in<'db>(store: &ExpressionStore, infer: &InferenceResult<'db>, db: &'db dyn HirDatabase) -> Names {
    let mut found = Found::default();
    store.exprs().for_each(|(_, expr)| found.expr(expr));
    for (_, pattern) in store.pats() {
        if let Pat::Path(path) | Pat::Record { path, .. } | Pat::TupleStruct { path, .. } = pattern {
            found.path(path);
        }
    }
    found.lengths.extend(constant_arguments(store, infer, db));
    // A new constant of that name makes a pattern of the variable.
    found.names.extend(store.bindings().map(|(_, variable)| variable.name.symbol().clone()));
    let mut written = Found::default();
    for (_, ty) in store.types.iter() {
        match ty {
            TypeRef::Path(path) => written.path(path),
            TypeRef::Array(array) => written.lengths.push(array.len.expr),
            _ => {}
        }
    }
    let lengths: Vec<ExprId> = found.lengths.into_iter().chain(written.lengths).collect();
    let mut in_lengths = Found { lengths, ..Found::default() };
    while let Some(length) = in_lengths.lengths.pop() {
        in_lengths.expr(&store[length]);
        store.walk_child_exprs(length, |part| in_lengths.lengths.push(part));
    }
    // The length can be the size of a type, and `offset_of!` has the type in no
    // expression.
    let has_offset: bool = store.exprs().any(|(_, expr)| matches!(expr, Expr::OffsetOf(_)));
    if has_offset || !in_lengths.names.is_empty() {
        in_lengths.names.extend(written.names.iter().cloned());
    }
    found.names.extend(written.names);
    Names { all: found.names.into_iter().collect(), in_lengths: in_lengths.names.into_iter().collect(), functions: functions_in(store, infer, db), types: types_in(infer, db), files: Box::default() }
}

/// The arguments that are generic parameters of the function in truth.
fn constant_arguments<'db>(store: &ExpressionStore, infer: &InferenceResult<'db>, db: &'db dyn HirDatabase) -> Vec<ExprId> {
    let mut found: Vec<ExprId> = Vec::new();
    for (_, expr) in store.exprs() {
        if let Expr::Call { callee, args } = expr
            && let TyKind::FnDef(id, _) = infer.expr_ty(*callee).kind()
            && let CallableDefId::FunctionId(id) = id.0
        {
            found.extend(constants_among_arguments(db, id, args.len()).iter().filter_map(|place| args.get(*place as usize)));
        }
    }
    found
}

fn functions_in<'db>(store: &ExpressionStore, infer: &InferenceResult<'db>, db: &'db dyn HirDatabase) -> Box<[FunctionId]> {
    let named = infer.expression_types().filter_map(|(_, ty)| match ty.kind() {
        TyKind::FnDef(id, _) => if let CallableDefId::FunctionId(id) = id.0 { Some(id) } else { None },
        _ => None,
    });
    let called = store.exprs().filter_map(|(expr, _)| Some(infer.method_resolution(expr)?.0));
    let is_plain = |id: &FunctionId| !matches!(id.lookup(db).container, ItemContainerId::TraitId(_));
    named.chain(called).filter(is_plain).collect::<FxHashSet<FunctionId>>().into_iter().collect()
}

fn types_in<'db>(infer: &InferenceResult<'db>, db: &'db dyn HirDatabase) -> Box<[AdtId]> {
    let expressions = infer.expression_types().map(|(_, ty)| ty);
    let patterns = infer.pattern_types().map(|(_, ty)| ty);
    let variables = infer.binding_types().map(|(_, ty)| ty);
    let adjusted = infer.expr_adjustments.values().flatten().map(|one| one.target.as_ref());
    let mut found = Types { db, seen: FxHashSet::default(), types: FxHashSet::default() };
    expressions.chain(patterns).chain(variables).chain(adjusted).for_each(|ty| found.visit_ty(ty));
    found.types.into_iter().collect()
}

/// Finds the project's types that a type has in it.
struct Types<'db> {
    db: &'db dyn HirDatabase,
    seen: FxHashSet<Ty<'db>>,
    types: FxHashSet<AdtId>,
}

impl<'db> TypeVisitor<DbInterner<'db>> for Types<'db> {
    type Result = ();

    fn visit_ty(&mut self, ty: Ty<'db>) {
        if !self.seen.insert(ty) {
            return;
        }
        let id: Option<AdtId> = match ty.kind() {
            TyKind::Adt(of, _) => Some(of.def_id()),
            // `Kind::Named` as a function.
            TyKind::FnDef(id, _) => match id.0 {
                CallableDefId::StructId(id) => Some(id.into()),
                CallableDefId::EnumVariantId(id) => Some(id.lookup(self.db).parent.into()),
                CallableDefId::FunctionId(_) => None,
            },
            _ => None,
        };
        self.types.extend(id.filter(|id| id.krate(self.db).data(self.db).origin.is_local()));
        ty.super_visit_with(self);
    }
}

#[derive(Default)]
struct Found {
    names: FxHashSet<Symbol>,
    /// The expressions that make a type what it is.
    lengths: Vec<ExprId>,
}

impl Found {
    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Path(path) | Expr::RecordLit { path, .. } => self.path(path),
            Expr::MethodCall { method_name, generic_args, .. } => {
                self.names.insert(method_name.symbol().clone());
                generic_args.iter().for_each(|args| self.generic(args));
            }
            Expr::Array(Array::Repeat { repeat, .. }) => self.lengths.push(*repeat),
            _ => {}
        }
    }

    fn path(&mut self, path: &Path) {
        for segment in path.segments().iter() {
            self.names.insert(segment.name.symbol().clone());
            segment.args_and_bindings.iter().for_each(|args| self.generic(args));
        }
    }

    fn generic(&mut self, args: &GenericArgs) {
        self.lengths.extend(args.args.iter().filter_map(|arg| if let GenericArg::Const(value) = arg { Some(value.expr) } else { None }));
    }
}
