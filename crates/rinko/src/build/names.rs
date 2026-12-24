//! What a name in an expression stands for.

use hir_def::expr_store::HygieneId;
use hir_def::expr_store::path::Path;
use hir_def::hir::{BindingId, Expr, ExprId};
use hir_def::resolver::{Resolver, ValueNs};
use hir_def::{ConstId, ConstParamId, ExpressionStoreOwnerId, StaticId, VariantId};
use hir_ty::db::HirDatabase;
use hir_ty::method_resolution::CandidateId;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::{Adjusted, Builder, Done};

#[derive(Clone, Copy, Debug)]
pub enum Meaning<'db> {
    Variable(BindingId),
    Static(StaticId),
    /// A constant, and the type arguments of what it is in.
    Constant(ConstId, GenericArgs<'db>),
    /// A `const N: usize` parameter.
    ConstParam(ConstParamId),
    /// A struct or a variant without fields.
    Unit(VariantId),
    /// A function, or `Some` as one: its type says it all.
    Function,
}

pub struct Names<'db> {
    resolver: Resolver<'db>,
    known: FxHashMap<ExprId, Meaning<'db>>,
}

impl<'db> Names<'db> {
    pub fn new(resolver: Resolver<'db>) -> Names<'db> {
        Names { resolver, known: FxHashMap::default() }
    }

    /// Runs `ask` with what the expression `at` can name.
    pub fn at<T>(
        &mut self,
        db: &'db dyn HirDatabase,
        owner: ExpressionStoreOwnerId,
        at: ExprId,
        ask: impl FnOnce(&Resolver<'db>) -> T,
    ) -> T {
        let guard = self.resolver.update_to_inner_scope(db, owner, at);
        let answer: T = ask(&self.resolver);
        self.resolver.reset_to_guard(guard);
        answer
    }

    /// What `path` names where the expression `at` is.
    pub fn resolve(
        &mut self,
        db: &'db dyn HirDatabase,
        owner: ExpressionStoreOwnerId,
        at: ExprId,
        path: &Path,
        hygiene: HygieneId,
    ) -> Option<ValueNs> {
        self.at(db, owner, at, |resolver| resolver.resolve_path_in_value_ns_fully(db, path, hygiene))
    }
}

impl<'db> Builder<'db> {
    /// What the path expression `expr` names.
    pub fn meaning(&mut self, expr: ExprId, path: &Path) -> Done<Meaning<'db>> {
        if let Some(&known) = self.names.known.get(&expr) {
            return Ok(known);
        }
        let meaning: Meaning<'db> = self.find_meaning(expr, path)?;
        self.names.known.insert(expr, meaning);
        Ok(meaning)
    }

    /// The variable that a plain name stands for.
    pub fn variable(&mut self, expr: Adjusted) -> Done<Option<BindingId>> {
        if expr.count > 0 {
            return Ok(None);
        }
        let Expr::Path(path) = &self.store[expr.id] else { return Ok(None) };
        Ok(match self.meaning(expr.id, path)? {
            Meaning::Variable(id) => Some(id),
            _ => None,
        })
    }

    fn find_meaning(&mut self, expr: ExprId, path: &Path) -> Done<Meaning<'db>> {
        if let Some((found, args)) = self.infer.assoc_resolutions_for_expr(expr) {
            return Ok(match found {
                CandidateId::ConstId(id) => Meaning::Constant(id, args),
                CandidateId::FunctionId(_) => Meaning::Function,
            });
        }
        if let TyKind::FnDef(..) = self.type_of(Adjusted::plain(expr)).kind()
            && !self.is_maybe_variable(path)
        {
            return Ok(Meaning::Function);
        }
        if let Some(variant) = self.infer.variant_resolution_for_expr(expr) {
            return Ok(Meaning::Unit(variant));
        }
        let hygiene: HygieneId = self.store.expr_path_hygiene(expr);
        let found: Option<ValueNs> = self.names.resolve(self.db, self.store_owner, expr, path, hygiene);
        let Some(found) = found else { return Err(self.mistake("a name nothing has")) };
        self.meaning_of(expr, found)
    }

    fn meaning_of(&mut self, expr: ExprId, found: ValueNs) -> Done<Meaning<'db>> {
        let ty: Ty<'db> = self.type_of(Adjusted::plain(expr));
        Ok(match found {
            ValueNs::LocalBinding(id) => Meaning::Variable(id),
            ValueNs::StaticId(id) => Meaning::Static(id),
            ValueNs::ConstId(id) => Meaning::Constant(id, GenericArgs::empty()),
            ValueNs::GenericParam(id) => Meaning::ConstParam(id),
            ValueNs::FunctionId(_) => Meaning::Function,
            // `Some` without its `(…)`.
            _ if matches!(ty.kind(), TyKind::FnDef(..)) => Meaning::Function,
            ValueNs::StructId(id) => Meaning::Unit(id.into()),
            ValueNs::EnumVariantId(id) => Meaning::Unit(id.into()),
            // `Self` of a struct without fields.
            ValueNs::ImplSelf(_) => match ty.kind() {
                TyKind::Adt(def, _) if let Some(variant) = VariantId::from_non_enum(def.def_id()) => {
                    Meaning::Unit(variant)
                }
                _ => return Err(self.mistake("`Self` that is no struct")),
            },
        })
    }

    /// A variable's name is one word: only then it can hide a function.
    fn is_maybe_variable(&self, path: &Path) -> bool {
        match path {
            Path::BarePath(path) => path.segments().len() <= 1,
            _ => false,
        }
    }
}
