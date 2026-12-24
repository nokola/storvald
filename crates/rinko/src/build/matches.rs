//! `match`, `if let` and every other place where a pattern decides where to go
//! on: the variables of a pattern, a guard, the arms.
//!
//! Follows `builder/matches/mod.rs` of rustc_mir_build (MIT or Apache-2.0).
//! `decide` chooses the tests.

use hir_def::hir::{BinaryOp as WrittenOp, Expr, ExprId, LogicOp, MatchArm, PatId, UnaryOp};
use hir_def::signatures::EnumSignature;
use hir_def::{EnumId, EnumVariantId};
use hir_expand::name::Name;
use hir_ty::ByRef;
use hir_ty::next_solver::Ty;
use rustc_ast_ir::Mutability;

use super::decide::{Candidate, Way};
use super::places::{OpenPlace, Use};
use super::scopes::ScopeIndex;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    pub fn write_match(&mut self, to: &Place<'db>, value: ExprId, arms: &[MatchArm]) -> Done<()> {
        let value = Adjusted::fully(self, value);
        self.promote_for(value, arms.iter().map(|arm| arm.pat))?;
        let open: OpenPlace<'db> = self.open_place(value, Use::Later)?;
        let mut candidates: Vec<Candidate<'db>> = Vec::with_capacity(arms.len());
        for arm in arms {
            candidates.push(Candidate::new(self.wanted(arm.pat, open.clone())?, arm.guard.is_some()));
        }
        let missing: Option<EnumVariantId> = self.variant_without_arm(&candidates);
        let otherwise: BlockId = self.decide(&mut candidates)?;
        self.start(otherwise);
        // Some arm always matches, but while the person still writes them.
        let why: Option<Box<str>> = missing.map(|id| format!("no arm for `{}`", self.name_of_variant(id)).into());
        self.end(End::Unreachable { why });

        let around: ScopeIndex = self.top_scope();
        let mut ends: Vec<BlockId> = Vec::with_capacity(arms.len());
        for (arm, candidate) in arms.iter().zip(candidates) {
            self.write_arm(to, arm, candidate, around)?;
            ends.push(self.made.current);
        }
        self.join_all(&ends);
        Ok(())
    }

    /// `Handler::Saved`.
    fn name_of_variant(&self, id: EnumVariantId) -> String {
        let of: EnumId = id.loc(self.db).parent;
        let name: Option<Name> = of.enum_variants(self.db).variant_name_by_id(id);
        format!("{}::{}", EnumSignature::of(self.db, of).name.as_str(), name.as_ref().map_or("", Name::as_str))
    }

    fn write_arm(&mut self, to: &Place<'db>, arm: &MatchArm, candidate: Candidate<'db>, around: ScopeIndex) -> Done<()> {
        self.in_temporary_scope(|builder| {
            let scope: ScopeIndex = builder.top_scope();
            builder.with_variables_in(Some(scope), |builder| {
                builder.declare_variables(arm.pat);
                let body = Adjusted::fully(builder, arm.expr);
                let Some(guard) = arm.guard else {
                    builder.bind(candidate, None, around)?;
                    return builder.write(to, body);
                };
                // What the guard borrows, and a `let` in it, live as long as
                // the arm.
                builder.in_temporary_scope(|builder| {
                    builder.bind(candidate, Some(guard), around)?;
                    builder.write(to, body)
                })
            })
        })
    }

    /// Goes on where all of `ends` meet. Dead ones don't count.
    fn join_all(&mut self, ends: &[BlockId]) {
        let mut open: Vec<BlockId> = ends.to_vec();
        open.retain(|&end| !self.made.blocks[end.0 as usize].is_dead);
        match open.as_slice() {
            [] => self.stop(),
            &[only] => self.start(only),
            _ => {
                let together: BlockId = self.new_block();
                for end in open {
                    self.start(end);
                    self.goto(together);
                }
                self.start(together);
            }
        }
    }

    /// Takes a value apart with a pattern that always matches.
    pub fn take_apart(&mut self, pat: PatId, open: OpenPlace<'db>) -> Done<()> {
        let mut candidates = [Candidate::new(self.wanted(pat, open)?, false)];
        let otherwise: BlockId = self.decide(&mut candidates)?;
        self.start(otherwise);
        self.end(End::Unreachable { why: None });
        let [candidate] = candidates;
        self.bind(candidate, None, 0)
    }

    /// A condition, or a part of one with `&&`. Goes on where it is met.
    ///
    /// Must be inside of `in_condition`, which gets the other way.
    pub fn condition_term(&mut self, id: ExprId) -> Done<()> {
        if !self.adjustments(id).is_empty() {
            return self.plain_condition(id);
        }
        self.at(id, |builder| match builder.store[id] {
            Expr::Let { pat, expr } => {
                builder.declare_variables(pat);
                builder.condition_let(pat, Adjusted::fully(builder, expr))
            }
            Expr::BinaryOp { op: Some(WrittenOp::LogicOp(LogicOp::And)), lhs, rhs } => {
                builder.condition_term(lhs)?;
                builder.condition_term(rhs)
            }
            Expr::BinaryOp { op: Some(WrittenOp::LogicOp(LogicOp::Or)), lhs, rhs } => {
                let here: ScopeIndex = builder.top_scope();
                let first_fails: BlockId = builder.in_condition(here, |builder| builder.condition_term(lhs))?;
                let first_met: BlockId = builder.made.current;
                builder.start(first_fails);
                builder.condition_term(rhs)?;
                builder.join_all(&[first_met, builder.made.current]);
                Ok(())
            }
            Expr::UnaryOp { expr, op: UnaryOp::Not } if builder.infer.expr_ty(expr).is_bool() => {
                let here: ScopeIndex = builder.top_scope();
                let not_met: BlockId = builder.in_condition(here, |builder| {
                    builder.in_temporary_scope(|builder| builder.condition_term(expr))
                })?;
                builder.fail_condition();
                builder.start(not_met);
                Ok(())
            }
            _ => builder.plain_condition(id),
        })
    }

    /// A `bool`. What it needed on the way is dropped before anything else
    /// runs.
    fn plain_condition(&mut self, id: ExprId) -> Done<()> {
        let condition = Adjusted::fully(self, id);
        let value: Operand<'db> = if self.is_quiet(condition)? {
            self.operand(condition, Use::Now)?
        } else {
            let answer: LocalId = self.new_temp(self.types.bool());
            self.in_temporary_scope(|builder| builder.write(&Place::of(answer), condition))?;
            Operand::Copy(Place::of(answer))
        };
        if !self.is_dead() {
            let (met, not_met) = (self.new_block(), self.new_block());
            self.at(id, |builder| builder.end(End::Switch { value, targets: vec![(0, not_met)], otherwise: met }));
            self.start(not_met);
            self.fail_condition();
            self.start(met);
        }
        Ok(())
    }

    /// `let pattern = value` as a condition. The caller declares the
    /// variables.
    pub fn condition_let(&mut self, pat: PatId, value: Adjusted) -> Done<()> {
        self.promote_for(value, std::iter::once(pat))?;
        let open: OpenPlace<'db> = self.open_place(value, Use::Later)?;
        let mut candidates = [Candidate::new(self.wanted(pat, open)?, false)];
        let otherwise: BlockId = self.decide(&mut candidates)?;
        self.start(otherwise);
        self.fail_condition();
        let [candidate] = candidates;
        self.bind(candidate, None, 0)
    }

    /// Gives the variables of a matched pattern their values and runs the
    /// guard. Goes on where the arm starts.
    ///
    /// `around`: the scope the `match` is in. A guard that says no leaves all
    /// inside it.
    fn bind(&mut self, candidate: Candidate<'db>, guard: Option<ExprId>, around: ScopeIndex) -> Done<()> {
        let ways: Vec<Way<'db>> = candidate.into_ways();
        let last: usize = ways.len().saturating_sub(1);
        let mut ends: Vec<BlockId> = Vec::with_capacity(ways.len());
        // Each way gives the same variables a value. Only one of them may ask
        // for their drops.
        for (index, way) in ways.into_iter().rev().enumerate() {
            self.start(way.matched.start);
            self.bind_way(way, guard, around, index == last)?;
            ends.push(self.made.current);
        }
        self.join_all(&ends);
        Ok(())
    }

    fn bind_way(&mut self, way: Way<'db>, guard: Option<ExprId>, around: ScopeIndex, asks_for_drops: bool) -> Done<()> {
        if let Some(guard) = guard {
            self.run_guard(&way, guard, around, asks_for_drops)?;
        }
        for variable in way.variables {
            let local: LocalId = self.declare_variable(variable.id);
            match variable.mode {
                // The guard needed it, so it has its value.
                ByRef::Yes(_) if guard.is_some() => continue,
                ByRef::Yes(_) => self.set(Place::of(local), Value::Address(variable.from)),
                ByRef::No => {
                    let value: Operand<'db> = self.consume(variable.from, variable.ty);
                    self.set(Place::of(local), Value::Use(value));
                }
            }
            if asks_for_drops {
                self.drop_at_end_of(self.made.scopes.variables, local);
            }
        }
        Ok(())
    }

    /// Runs a guard on the values where they are: nothing moves before it says
    /// yes.
    fn run_guard(&mut self, way: &Way<'db>, guard: ExprId, around: ScopeIndex, asks_for_drops: bool) -> Done<()> {
        let outer: usize = self.made.by_reference.len();
        for variable in &way.variables {
            let local: LocalId = self.declare_variable(variable.id);
            let ty: Ty<'db> = self.made.locals[local.0 as usize].ty;
            let seen: Place<'db> = match variable.mode {
                ByRef::No => variable.from.clone(),
                ByRef::Yes(_) => {
                    self.set(Place::of(local), Value::Address(variable.from.clone()));
                    Place::of(local)
                }
            };
            let reference: LocalId = self.set_temp(self.types.reference(ty, Mutability::Not), Value::Address(seen));
            self.made.by_reference.push((variable.id, reference));
        }
        let not_met: BlockId = self.in_condition(around, |builder| {
            let scope: ScopeIndex = builder.top_scope();
            let outer: Option<ScopeIndex> = builder.made.guard_scope.replace(scope);
            builder.with_variables_in(Some(scope), |builder| builder.condition_term(guard))?;
            builder.made.guard_scope = outer;
            Ok(())
        })?;
        if !asks_for_drops {
            self.forget_arm_drops();
        }
        self.made.by_reference.truncate(outer);
        let met: BlockId = self.made.current;
        self.start(not_met);
        if !self.is_dead() {
            self.goto(way.matched.otherwise);
        }
        self.start(met);
        Ok(())
    }
}
