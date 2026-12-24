//! Blocks and their statements.
//!
//! Follows `builder/block.rs` and `builder/expr/stmt.rs` of rustc_mir_build
//! (MIT or Apache-2.0).

use hir_def::hir::{ExprId, PatId, Statement};
use hir_ty::next_solver::Ty;
use span::Edition;

use super::places::{OpenPlace, Use};
use super::scopes::ScopeIndex;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// `{ statements; tail }`. What its variables hold is dropped at its end,
    /// the last one first.
    pub fn block(&mut self, to: &Place<'db>, block: ExprId, statements: &[Statement], tail: Option<ExprId>) -> Done<()> {
        self.in_scope(|builder| {
            // Each `let` opens a scope for the rest of the block.
            let mut open_count: usize = 0;
            let outer: Option<ScopeIndex> = builder.made.scopes.variables;
            for statement in statements {
                match *statement {
                    Statement::Let { pat, type_ref, initializer, else_branch } => {
                        let is_super: bool = builder.spans.is_super_let(pat, type_ref.is_some());
                        let before: ScopeIndex = builder.top_scope();
                        builder.push_scope();
                        open_count += 1;
                        builder.made.scopes.variables = Some(builder.top_scope());
                        match (initializer, else_branch) {
                            (Some(value), _) if is_super => builder.super_let(pat, value)?,
                            (Some(value), None) => builder.plain_let(pat, value)?,
                            (Some(value), Some(other)) => builder.let_else(pat, value, other, before)?,
                            (None, _) => builder.declare_later(pat),
                        }
                    }
                    Statement::Expr { expr, .. } => builder.expression_statement(expr)?,
                    Statement::Item(_) => {}
                }
            }
            if let Some(tail) = tail {
                let edition: Edition = builder.spans.edition(block);
                let tail = Adjusted::fully(builder, tail);
                // Before edition 2024 what the last expression borrows lives
                // on until the end of the statement around the block.
                if edition >= Edition::Edition2024 {
                    builder.in_temporary_scope(|builder| builder.write(to, tail))?;
                } else {
                    builder.write(to, tail)?;
                }
            }
            for _ in 0..open_count {
                builder.pop_scope();
            }
            builder.made.scopes.variables = outer;
            Ok(())
        })
    }

    fn expression_statement(&mut self, expr: ExprId) -> Done<()> {
        let expr = Adjusted::fully(self, expr);
        self.in_temporary_scope(|builder| {
            if builder.type_of(expr) == builder.types.unit() {
                let nothing: Place<'db> = builder.unit_place();
                return builder.write(&nothing, expr);
            }
            builder.temporary(expr, builder.top_scope())?;
            Ok(())
        })
    }

    /// `let x;`
    fn declare_later(&mut self, pat: PatId) {
        self.declare_variables(pat);
        let mut locals: Vec<LocalId> = Vec::new();
        self.add_variables(pat, &mut locals);
        for local in locals {
            self.made.set_later.push(local);
            self.drop_at_end_of(self.made.scopes.variables, local);
        }
    }

    /// Adds the variables of a pattern, from left to right. Every alternative
    /// of `Ok(x) | Err(x)` has them all: the first one says the order.
    fn add_variables(&mut self, pat: PatId, all: &mut Vec<LocalId>) {
        if let hir_def::hir::Pat::Bind { id, .. } = self.store[pat] {
            let local: LocalId = self.declare_variable(id);
            if !all.contains(&local) {
                all.push(local);
            }
        }
        self.store[pat].walk_child_pats(|child| self.add_variables(child, all));
    }

    /// `let pattern = value;`
    fn plain_let(&mut self, pat: PatId, value: ExprId) -> Done<()> {
        self.extend_value(value, self.made.scopes.variables, Some(pat));
        self.in_temporary_scope(|builder| builder.value_into_pattern(pat, value))
    }

    fn value_into_pattern(&mut self, pat: PatId, value: ExprId) -> Done<()> {
        let value = Adjusted::fully(self, value);
        self.declare_variables(pat);
        if let Some(variable) = self.plain_variable(pat) {
            let local: LocalId = self.declare_variable(variable);
            self.write(&Place::of(local), value)?;
            self.drop_at_end_of(self.made.scopes.variables, local);
            return Ok(());
        }
        self.promote_for(value, std::iter::once(pat))?;
        let open: OpenPlace<'db> = self.open_place(value, Use::Later)?;
        self.take_apart(pat, open)
    }

    /// `super let`: its variables, and what its value borrows, live as long as
    /// the temporaries around the block, or as the variable that the block's
    /// value is for.
    fn super_let(&mut self, pat: PatId, value: ExprId) -> Done<()> {
        let extended: Option<Option<ScopeIndex>> = self.scope_of_super_let(pat);
        if let Some(scope) = extended {
            self.extend_value(value, scope, Some(pat));
        }
        let scope: Option<ScopeIndex> = extended.unwrap_or(self.made.scopes.temporaries);
        if scope.is_none()
            && let Some(variable) = self.plain_variable(pat)
        {
            return self.lasting_variable(variable, value);
        }
        self.with_variables_in(scope, |builder| builder.value_into_pattern(pat, value))
    }

    /// `let pattern = value else { other };`
    fn let_else(&mut self, pat: PatId, value: ExprId, other: ExprId, before: ScopeIndex) -> Done<()> {
        self.extend_value(value, self.made.scopes.variables, Some(pat));
        let not_met: BlockId = self.in_condition(before, |builder| {
            builder.in_temporary_scope(|builder| {
                builder.declare_variables(pat);
                builder.condition_let(pat, Adjusted::fully(builder, value))
            })
        })?;
        let met: BlockId = self.made.current;
        self.start(not_met);
        // The variables do not exist here: leave their scope for a moment.
        let scope = self.take_top_scope();
        let ty: Ty<'db> = self.infer.expr_ty(other);
        let nowhere: LocalId = self.new_temp(ty);
        let other = Adjusted::fully(self, other);
        self.in_temporary_scope(|builder| builder.write(&Place::of(nowhere), other))?;
        if !self.is_dead() {
            self.end(End::Unreachable { why: None });
        }
        self.put_back_scope(scope);
        self.start(met);
        Ok(())
    }
}
