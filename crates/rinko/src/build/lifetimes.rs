//! How long a temporary lives: until the end of its statement, or in
//! `let x = &f();` as long as `x`.
//!
//! Follows `check/region.rs` of rustc_hir_analysis (MIT or Apache-2.0).

use hir_def::CallableDefId;
use hir_def::hir::{Array, BindingAnnotation, Expr, ExprId, Pat, PatId, Statement, UnaryOp};
use hir_ty::next_solver::TyKind;
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::scopes::ScopeIndex;
use super::{Adjusted, Builder};

/// Expressions whose value lives longer than its statement when it needs a
/// place of its own, and until the end of which scope. `None`: as long as the
/// program.
#[derive(Default)]
pub struct Extended {
    exprs: FxHashMap<ExprId, Option<ScopeIndex>>,
    /// The same for the variables of a `super let`.
    super_lets: FxHashMap<PatId, Option<ScopeIndex>>,
}

impl<'db> Builder<'db> {
    /// The scope that drops this expression's value, if it is a temporary.
    pub fn scope_of_temporary(&self, expr: ExprId) -> Option<ScopeIndex> {
        match self.made.extended.exprs.get(&expr) {
            Some(&scope) => scope,
            None => self.made.scopes.temporaries,
        }
    }

    /// Lets temporaries of a `let`'s value live as long as its variables:
    /// `&f()`, `Point { x: &f() }`, `Some(&f())`.
    pub fn extend_value(&mut self, value: ExprId, scope: Option<ScopeIndex>, pattern: Option<PatId>) {
        self.extend_borrowed(value, scope);
        if pattern.is_some_and(|pat| self.says_ref(pat, &[BindingAnnotation::Ref, BindingAnnotation::RefMut])) {
            self.extend_places(value, scope);
        }
    }

    /// The scope for the variables of a `super let`, when the block around it
    /// is a value that lives longer.
    pub fn scope_of_super_let(&self, pattern: PatId) -> Option<Option<ScopeIndex>> {
        self.made.extended.super_lets.get(&pattern).copied()
    }

    /// Whether a pattern itself says `ref` or `ref mut`: then the value is
    /// borrowed as with a `&` before it.
    pub fn says_ref(&self, pat: PatId, which: &[BindingAnnotation]) -> bool {
        match &self.store[pat] {
            &Pat::Bind { id, .. } => which.contains(&self.store[id].mode),
            Pat::Ref { .. } => false,
            other => {
                let mut found: bool = false;
                other.walk_child_pats(|child| found |= self.says_ref(child, which));
                found
            }
        }
    }

    fn extend_borrowed(&mut self, expr: ExprId, scope: Option<ScopeIndex>) {
        match &self.store[expr] {
            &Expr::Ref { expr, .. } => {
                self.extend_borrowed(expr, scope);
                self.extend_places(expr, scope);
            }
            Expr::RecordLit { fields, .. } => {
                for field in fields {
                    self.extend_borrowed(field.expr, scope);
                }
            }
            Expr::Array(Array::ElementList { elements: parts }) | Expr::Tuple { exprs: parts } => {
                for &part in parts {
                    self.extend_borrowed(part, scope);
                }
            }
            &Expr::Cast { expr, .. } => self.extend_borrowed(expr, scope),
            Expr::Block { statements, tail, .. } => {
                if let &Some(tail) = tail {
                    self.extend_borrowed(tail, scope);
                }
                for statement in statements {
                    if let &Statement::Let { pat, type_ref, .. } = statement
                        && self.spans.is_super_let(pat, type_ref.is_some())
                    {
                        self.made.extended.super_lets.insert(pat, scope);
                    }
                }
            }
            &Expr::If { then_branch, else_branch, .. } => {
                self.extend_borrowed(then_branch, scope);
                if let Some(other) = else_branch {
                    self.extend_borrowed(other, scope);
                }
            }
            Expr::Match { arms, .. } => {
                for arm in arms {
                    self.extend_borrowed(arm.expr, scope);
                }
            }
            Expr::Call { callee, args } if self.is_constructor(*callee) => {
                for &arg in args {
                    self.extend_borrowed(arg, scope);
                }
            }
            _ => {}
        }
    }

    /// The expression and what it is a part of: in `&f().x[0]` all of `f()`
    /// lives longer.
    fn extend_places(&mut self, expr: ExprId, scope: Option<ScopeIndex>) {
        self.made.extended.exprs.insert(expr, scope);
        match self.store[expr] {
            Expr::Ref { expr, .. }
            | Expr::UnaryOp { expr, op: UnaryOp::Deref }
            | Expr::Field { expr, .. }
            | Expr::Index { base: expr, .. } => self.extend_places(expr, scope),
            _ => {}
        }
    }

    /// `Some` or `Point` as a function.
    pub fn is_constructor(&self, callee: ExprId) -> bool {
        let Expr::Path(_) = self.store[callee] else { return false };
        match self.type_of(Adjusted::plain(callee)).kind() {
            TyKind::FnDef(id, _) => !matches!(id.0, CallableDefId::FunctionId(_)),
            _ => false,
        }
    }
}
