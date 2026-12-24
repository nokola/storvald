//! A pattern as the tests that a value has to pass and the variables it gives.
//!
//! Follows `builder/matches/match_pair.rs` of rustc_mir_build (MIT or
//! Apache-2.0).

use hir_def::hir::{BindingId, Expr, ExprId, Pat, PatId, RangeOp, RecordFieldPat};
use hir_def::resolver::ValueNs;
use hir_def::{EnumVariantId, VariantId};
use hir_ty::consteval::try_const_usize;
use hir_ty::method_resolution::CandidateId;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use hir_ty::ByRef;
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::IntoKind;

use super::places::OpenPlace;
use super::{Builder, Done};
use crate::refusal::Refusal;
use crate::steps::*;

/// What a value has to be for a pattern to match, and what the pattern takes
/// of it.
#[derive(Clone, Debug, Default)]
pub struct Wanted<'db> {
    pub tests: Vec<Test<'db>>,
    pub variables: Vec<Taken<'db>>,
}

#[derive(Clone, Debug)]
pub enum Test<'db> {
    /// The place holds what `is` says. `then`: tests that only make sense
    /// after that.
    Is { place: Place<'db>, ty: Ty<'db>, is: Is<'db>, then: Vec<Test<'db>> },
    /// One of these matches, the first that does.
    Any(Vec<Wanted<'db>>),
}

#[derive(Clone, Debug)]
pub enum Is<'db> {
    Variant(EnumVariantId),
    /// A number, `bool` or `char`, as its bits.
    Bits(u128),
    /// Any constant Rinko does not know the value of here, and floats.
    Equal(Constant<'db>),
    Range { from: Option<Constant<'db>>, to: Option<Constant<'db>>, has_end: bool },
    /// A slice with that many items, or at least that many.
    Length { count: u64, or_more: bool },
    /// Always. `into` gets what `Deref::deref` of the place gives, for the
    /// tests after this one.
    PointsTo { into: LocalId, mutability: Mutability, target: Ty<'db> },
}

/// A variable, and where its value is.
#[derive(Clone, Debug)]
pub enum Taken<'db> {
    One(Variable<'db>),
    /// Here belong the variables of the alternative that matched.
    OfAlternative,
}

#[derive(Clone, Debug)]
pub struct Variable<'db> {
    pub id: BindingId,
    pub from: Place<'db>,
    pub ty: Ty<'db>,
    pub mode: ByRef,
}

impl<'db> Builder<'db> {
    /// Reads the pattern against a value at `open`.
    pub fn wanted(&mut self, pat: PatId, open: OpenPlace<'db>) -> Done<Wanted<'db>> {
        let mut wanted = Wanted::default();
        self.add_wanted(pat, open, &mut wanted.tests, &mut wanted.variables)?;
        Ok(wanted)
    }

    fn add_wanted(
        &mut self,
        pat: PatId,
        mut open: OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        let adjustments = self.infer.pat_adjustment(pat).unwrap_or(&[]);
        for (index, adjustment) in adjustments.iter().enumerate() {
            let held: Ty<'db> = adjustment.source.as_ref();
            if held.is_ref() {
                open = open.then(Part::Deref);
                continue;
            }
            // A type with a `Deref` of its own.
            if index + 1 < adjustments.len() {
                return Err(self.refuse("a pattern through more than one `Deref`"));
            }
            let target: Ty<'db> = self.infer.pat_ty(pat);
            return self.add_deref(pat, &open, held, target, tests, |builder, open, then| {
                builder.add_wanted_here(pat, open, then, variables)
            });
        }
        self.add_wanted_here(pat, open, tests, variables)
    }

    /// `add_wanted` once the steps through references are done.
    fn add_wanted_here(
        &mut self,
        pat: PatId,
        open: OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        let ty: Ty<'db> = self.infer.pat_ty(pat);
        match &self.store[pat] {
            Pat::Wild | Pat::Rest => {}
            Pat::Missing | Pat::NotNull => return Err(self.mistake("a pattern is missing here")),
            &Pat::Bind { id, subpat } => {
                if let Some(inner) = subpat {
                    self.add_wanted(inner, open.clone(), tests, variables)?;
                }
                self.add_variable(pat, id, &open, ty, variables);
            }
            Pat::Tuple { args, ellipsis } => {
                let TyKind::Tuple(fields) = self.types.normalize(ty).kind() else {
                    return Err(self.mistake("a tuple pattern for no tuple"));
                };
                let count: usize = fields.as_slice().len();
                self.add_fields(args, *ellipsis, count, &open, tests, variables)?;
            }
            Pat::TupleStruct { args, ellipsis, .. } => {
                let variant: VariantId = self.pattern_variant(pat)?;
                let count: usize = variant.fields(self.db).len();
                self.add_variant(variant, &open, ty, tests, |builder, open, tests| {
                    builder.add_fields(args, *ellipsis, count, &open, tests, variables)
                })?;
            }
            Pat::Record { args, .. } => {
                let variant: VariantId = self.pattern_variant(pat)?;
                self.add_variant(variant, &open, ty, tests, |builder, open, tests| {
                    builder.add_named_fields(args, variant, &open, tests, variables)
                })?;
            }
            Pat::Path(path) => match self.infer.variant_resolution_for_pat(pat) {
                Some(variant) => self.add_variant(variant, &open, ty, tests, |_, _, _| Ok(()))?,
                None => {
                    if let Some(constant) = self.pattern_constant(pat, path, ty)? {
                        self.add_test(&open, ty, Is::Equal(constant), tests)?;
                    }
                }
            },
            &Pat::Lit(literal) => {
                let is: Is<'db> = self.test_of_literal(literal, ty)?;
                self.add_test(&open, ty, is, tests)?;
            }
            &Pat::Range { start, end, range_type } => {
                let from: Option<Constant<'db>> = start.map(|bound| self.range_bound(bound, ty)).transpose()?;
                let to: Option<Constant<'db>> = end.map(|bound| self.range_bound(bound, ty)).transpose()?;
                if from.is_some() || to.is_some() {
                    let has_end: bool = range_type == RangeOp::Inclusive;
                    self.add_test(&open, ty, Is::Range { from, to, has_end }, tests)?;
                }
            }
            Pat::Or(alternatives) => self.add_alternatives(alternatives, &open, tests, variables)?,
            &Pat::Ref { pat: inner, .. } => {
                // Rust's `match` took the `&` off already where this one only
                // answers to it.
                let open = if self.infer.is_skipped_ref_pat(pat) { open } else { open.then(Part::Deref) };
                self.add_wanted(inner, open, tests, variables)?;
            }
            &Pat::Box { inner } => self.add_wanted(inner, open.then(Part::Deref), tests, variables)?,
            &Pat::Deref { inner } => {
                if self.types.normalize(ty).is_box() {
                    return self.add_wanted(inner, open.then(Part::Deref), tests, variables);
                }
                let target: Ty<'db> = self.infer.type_of_pat_with_adjust(inner);
                self.add_deref(inner, &open, ty, target, tests, |builder, open, then| {
                    builder.add_wanted(inner, open, then, variables)
                })?;
            }
            Pat::Slice { prefix, slice, suffix } => {
                self.add_items(prefix, *slice, suffix, ty, &open, tests, variables)?;
            }
            &Pat::Expr(target) => {
                let from: Place<'db> = self.place_at(&open)?;
                match &mut self.made.targets {
                    Some(targets) => targets.push((target, from)),
                    None => return Err(self.mistake("an expression where a pattern belongs")),
                }
            }
        }
        Ok(())
    }

    fn place_at(&mut self, open: &OpenPlace<'db>) -> Done<Place<'db>> {
        self.settle(open).ok_or_else(|| self.refuse("a variable its closure does not hold"))
    }

    fn add_variable(
        &mut self,
        pat: PatId,
        id: BindingId,
        open: &OpenPlace<'db>,
        ty: Ty<'db>,
        variables: &mut Vec<Taken<'db>>,
    ) {
        // Without a place its closure holds nothing of it, and so nothing uses
        // the variable.
        if let Some(from) = self.settle(open) {
            let mode: ByRef = self.infer.binding_mode(pat).map_or(ByRef::No, |mode| mode.0);
            variables.push(Taken::One(Variable { id, from, ty, mode }));
        }
    }

    fn test_of_literal(&mut self, literal: ExprId, ty: Ty<'db>) -> Done<Is<'db>> {
        let Expr::Literal(literal) = &self.store[literal] else {
            return Err(self.mistake("a pattern is missing here"));
        };
        Ok(match (self.literal(literal, ty, false), ty.kind()) {
            (Constant::Bits { bits, .. }, TyKind::Float(_)) => Is::Equal(Constant::Bits { bits, ty }),
            (Constant::Bits { bits, .. }, _) => Is::Bits(bits),
            (constant, _) => Is::Equal(constant),
        })
    }

    /// `a | b`.
    fn add_alternatives(
        &mut self,
        alternatives: &[PatId],
        open: &OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        let mut all: Vec<Wanted<'db>> = Vec::with_capacity(alternatives.len());
        for &alternative in alternatives {
            all.push(self.wanted(alternative, open.clone())?);
        }
        if all.iter().any(|one| !one.variables.is_empty()) {
            variables.push(Taken::OfAlternative);
        }
        tests.push(Test::Any(all));
        Ok(())
    }

    fn add_test(&mut self, open: &OpenPlace<'db>, ty: Ty<'db>, is: Is<'db>, tests: &mut Vec<Test<'db>>) -> Done<()> {
        let place: Place<'db> = self.place_at(open)?;
        tests.push(Test::Is { place, ty, is, then: Vec::new() });
        Ok(())
    }

    /// The test that the value is of this variant, with what `inside` wants
    /// of its fields. A struct needs no test.
    fn add_variant(
        &mut self,
        variant: VariantId,
        open: &OpenPlace<'db>,
        ty: Ty<'db>,
        tests: &mut Vec<Test<'db>>,
        inside: impl FnOnce(&mut Self, OpenPlace<'db>, &mut Vec<Test<'db>>) -> Done<()>,
    ) -> Done<()> {
        let VariantId::EnumVariantId(id) = variant else { return inside(self, open.clone(), tests) };
        let here: OpenPlace<'db> = open.clone().then(Part::Variant(id));
        if id.loc(self.db).parent.enum_variants(self.db).variants.len() == 1 {
            return inside(self, here, tests);
        }
        let place: Place<'db> = self.place_at(open)?;
        let mut then: Vec<Test<'db>> = Vec::new();
        inside(self, here, &mut then)?;
        tests.push(Test::Is { place, ty, is: Is::Variant(id), then });
        Ok(())
    }

    /// `(a, .., z)`: patterns for the first and for the last fields.
    fn add_fields(
        &mut self,
        pats: &[PatId],
        rest_at: Option<u32>,
        count: usize,
        open: &OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        let rest_at: usize = rest_at.map_or(pats.len(), |index| index as usize);
        let skipped: usize = count.saturating_sub(pats.len());
        for (index, &pat) in pats.iter().enumerate() {
            let field: usize = if index < rest_at { index } else { index + skipped };
            self.add_wanted(pat, open.clone().then(Part::Field(field as u32)), tests, variables)?;
        }
        Ok(())
    }

    /// `{ name, size: 1, .. }`.
    fn add_named_fields(
        &mut self,
        args: &[RecordFieldPat],
        variant: VariantId,
        open: &OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        for arg in args {
            let Some(field) = variant.fields(self.db).field(&arg.name) else {
                return Err(self.mistake("a field the struct does not have"));
            };
            let field = Part::Field(field.into_raw().into_u32());
            self.add_wanted(arg.pat, open.clone().then(field), tests, variables)?;
        }
        Ok(())
    }

    /// `[first, .., last]`.
    #[allow(clippy::too_many_arguments, reason = "the three parts of the pattern and the four of every other one")]
    fn add_items(
        &mut self,
        prefix: &[PatId],
        rest: Option<PatId>,
        suffix: &[PatId],
        ty: Ty<'db>,
        open: &OpenPlace<'db>,
        tests: &mut Vec<Test<'db>>,
        variables: &mut Vec<Taken<'db>>,
    ) -> Done<()> {
        let least: u64 = (prefix.len() + suffix.len()) as u64;
        // Items of an array count from its start, so that two patterns that
        // take the same item agree on its name.
        let count: Option<u64> = match self.types.normalize(ty).kind() {
            TyKind::Array(_, count) => match rest {
                Some(_) => try_const_usize(self.db, count).and_then(|count| u64::try_from(count).ok()),
                None => Some(least),
            },
            _ => None,
        };
        let is_slice: bool = matches!(self.types.normalize(ty).kind(), TyKind::Slice(_));
        let mut then: Vec<Test<'db>> = Vec::new();
        for (index, &pat) in prefix.iter().enumerate() {
            let item = Part::ConstantIndex { offset: index as u64, from_end: false };
            self.add_wanted(pat, open.clone().then(item), &mut then, variables)?;
        }
        if let Some(rest) = rest {
            let (from, back) = (prefix.len() as u64, suffix.len() as u64);
            let middle = match count {
                Some(count) => Part::subslice(from, count.saturating_sub(back), false),
                None => Part::subslice(from, back, true),
            };
            let middle: Part<'db> = middle.ok_or_else(|| Refusal::anywhere("a part of so long an array"))?;
            self.add_wanted(rest, open.clone().then(middle), &mut then, variables)?;
        }
        for (index, &pat) in suffix.iter().enumerate() {
            let back: u64 = (suffix.len() - index) as u64;
            let item = match count {
                Some(count) => Part::ConstantIndex { offset: count.saturating_sub(back), from_end: false },
                None => Part::ConstantIndex { offset: back, from_end: true },
            };
            self.add_wanted(pat, open.clone().then(item), &mut then, variables)?;
        }
        if !is_slice || (rest.is_some() && least == 0) {
            tests.append(&mut then);
            return Ok(());
        }
        let place: Place<'db> = self.place_at(open)?;
        let is = Is::Length { count: least, or_more: rest.is_some() };
        tests.push(Test::Is { place, ty, is, then });
        Ok(())
    }

    /// The step into a value that has its own `Deref`, a `Vec` matched with
    /// `[a, b]`, with what `inside` wants of what it gives.
    fn add_deref(
        &mut self,
        inner: PatId,
        open: &OpenPlace<'db>,
        held: Ty<'db>,
        target: Ty<'db>,
        tests: &mut Vec<Test<'db>>,
        inside: impl FnOnce(&mut Self, OpenPlace<'db>, &mut Vec<Test<'db>>) -> Done<()>,
    ) -> Done<()> {
        let place: Place<'db> = self.place_at(open)?;
        let mutability: Mutability = if self.changes(inner) { Mutability::Mut } else { Mutability::Not };
        let into: LocalId = self.new_temp(self.types.reference(target, mutability));
        let mut then: Vec<Test<'db>> = Vec::new();
        inside(self, OpenPlace::of(into).then(Part::Deref), &mut then)?;
        tests.push(Test::Is { place, ty: held, is: Is::PointsTo { into, mutability, target }, then });
        Ok(())
    }

    /// Whether a pattern takes a `&mut` of anything.
    fn changes(&self, pat: PatId) -> bool {
        if self.infer.binding_mode(pat).is_some_and(|mode| mode.0 == ByRef::Yes(Mutability::Mut)) {
            return true;
        }
        let mut found: bool = false;
        self.store[pat].walk_child_pats(|child| found |= self.changes(child));
        found
    }

    fn pattern_variant(&mut self, pat: PatId) -> Done<VariantId> {
        self.infer
            .variant_resolution_for_pat(pat)
            .ok_or_else(|| self.mistake("a pattern of an unknown struct"))
    }

    /// A constant by name in a pattern. `None` for the `Self` of a struct
    /// without fields: every value is it.
    fn pattern_constant(
        &mut self,
        pat: PatId,
        path: &hir_def::expr_store::path::Path,
        ty: Ty<'db>,
    ) -> Done<Option<Constant<'db>>> {
        if let Some((CandidateId::ConstId(id), args)) = self.infer.assoc_resolutions_for_pat(pat) {
            return Ok(Some(self.named_constant(ConstBody::Const(id), args, ty)));
        }
        let hygiene = self.store.pat_path_hygiene(pat);
        let here = self.here;
        match self.names.resolve(self.db, self.store_owner, here, path, hygiene) {
            Some(ValueNs::ImplSelf(_)) => Ok(None),
            found => self.constant_by_name(found, ty).map(Some),
        }
    }

    fn constant_by_name(&mut self, found: Option<ValueNs>, ty: Ty<'db>) -> Done<Constant<'db>> {
        match found {
            Some(ValueNs::ConstId(id)) => Ok(self.named_constant(ConstBody::Const(id), GenericArgs::empty(), ty)),
            _ => Err(self.mistake("a name in a pattern that is no constant")),
        }
    }

    fn range_bound(&mut self, bound: ExprId, ty: Ty<'db>) -> Done<Constant<'db>> {
        match &self.store[bound] {
            Expr::Literal(literal) => Ok(self.literal(literal, ty, false)),
            Expr::Path(path) => {
                if let Some((CandidateId::ConstId(id), args)) = self.infer.assoc_resolutions_for_expr(bound) {
                    return Ok(self.named_constant(ConstBody::Const(id), args, ty));
                }
                let hygiene = self.store.expr_path_hygiene(bound);
                let here = self.here;
                let found = self.names.resolve(self.db, self.store_owner, here, path, hygiene);
                self.constant_by_name(found, ty)
            }
            _ => Err(self.refuse("a range pattern with a computed end")),
        }
    }
}
