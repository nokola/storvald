//! Finds the first pattern that matches with as few tests as it can: one test
//! speaks for every pattern that asks about the same place.
//!
//! Follows `builder/matches/mod.rs`, `buckets.rs` and `test.rs` of
//! rustc_mir_build (MIT or Apache-2.0).

use std::cmp::Ordering;

use hir_def::{EnumVariantId, FunctionId};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::IntoKind;

use super::patterns::{Is, Taken, Test, Variable, Wanted};
use super::places::OpenPlace;
use super::types::is_scalar;
use super::{Builder, Done};
use crate::steps::*;

/// A pattern while the tests are chosen.
pub struct Candidate<'db> {
    /// What is still to be tested. Alternatives come last.
    tests: Vec<Test<'db>>,
    variables: Vec<Taken<'db>>,
    has_guard: bool,
    /// The alternatives it was split into.
    parts: Vec<Candidate<'db>>,
    matched: Option<Matched>,
}

#[derive(Clone, Copy)]
pub struct Matched {
    /// Every test has passed here.
    pub start: BlockId,
    /// Goes on with the next pattern, when the guard says no.
    pub otherwise: BlockId,
}

/// One way for a pattern to match, with the variables on that way.
pub struct Way<'db> {
    pub matched: Matched,
    pub variables: Vec<Variable<'db>>,
}

/// An answer to a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Yes,
    No,
    Variant(EnumVariantId),
    Bits(u128),
}

type Buckets<'c, 'db> = Vec<(Answer, Vec<&'c mut Candidate<'db>>)>;

impl<'db> Candidate<'db> {
    pub fn new(wanted: Wanted<'db>, has_guard: bool) -> Candidate<'db> {
        let mut candidate =
            Candidate { tests: wanted.tests, variables: wanted.variables, has_guard, parts: Vec::new(), matched: None };
        candidate.sort();
        candidate
    }

    /// Every way to match, the first alternative first.
    pub fn into_ways(self) -> Vec<Way<'db>> {
        let mut ways: Vec<Way<'db>> = Vec::new();
        self.add_ways(&mut Vec::new(), &mut ways);
        ways
    }

    /// `outer`: the variables of what this one is an alternative in.
    fn add_ways(self, outer: &mut Vec<Vec<Taken<'db>>>, ways: &mut Vec<Way<'db>>) {
        outer.push(self.variables);
        if let (true, Some(matched)) = (self.parts.is_empty(), self.matched) {
            let mut variables: Vec<Variable<'db>> = Vec::new();
            let mut levels = outer.iter().map(Vec::as_slice).filter(|level| !level.is_empty());
            if let Some(first) = levels.next() {
                add_variables(first, &mut levels, &mut variables);
            }
            ways.push(Way { matched, variables });
        }
        for part in self.parts {
            part.add_ways(outer, ways);
        }
        outer.pop();
    }

    fn sort(&mut self) {
        self.tests.sort_by_key(|test| matches!(test, Test::Any(_)));
    }

    /// Whether only alternatives are left to test.
    fn starts_with_alternatives(&self) -> bool {
        matches!(self.tests.first(), Some(Test::Any(_)))
    }

    /// Runs `each` on every alternative that is not split any further.
    fn for_each_end(&mut self, each: &mut dyn FnMut(&mut Candidate<'db>) -> Done<()>) -> Done<()> {
        if self.parts.is_empty() {
            return each(self);
        }
        for part in &mut self.parts {
            part.for_each_end(each)?;
        }
        Ok(())
    }
}

/// `deeper`: the variables of the alternatives inside, one level each.
fn add_variables<'a, 'db: 'a>(
    level: &'a [Taken<'db>],
    deeper: &mut dyn Iterator<Item = &'a [Taken<'db>]>,
    all: &mut Vec<Variable<'db>>,
) {
    for taken in level {
        match taken {
            Taken::One(variable) => all.push(variable.clone()),
            Taken::OfAlternative => {
                if let Some(level) = deeper.next() {
                    add_variables(level, deeper, all);
                }
            }
        }
    }
}

impl<'db> Builder<'db> {
    /// A variant that no pattern asks for, and none takes without asking.
    ///
    /// Looks only at the enum itself, not at enums inside its fields.
    pub fn variant_without_arm(&self, candidates: &[Candidate<'db>]) -> Option<EnumVariantId> {
        let mut asked: Vec<EnumVariantId> = Vec::new();
        let mut of_place: Option<&Place<'db>> = None;
        for candidate in candidates.iter().filter(|candidate| !candidate.has_guard) {
            let alternatives: Vec<&[Test<'db>]> = match candidate.tests.first()? {
                Test::Any(all) => all.iter().map(|one| one.tests.as_slice()).collect(),
                Test::Is { .. } => vec![&candidate.tests],
            };
            for tests in alternatives {
                let Test::Is { place, is: Is::Variant(id), .. } = tests.first()? else { return None };
                if *of_place.get_or_insert(place) != place {
                    return None;
                }
                asked.push(*id);
            }
        }
        let of = asked.first()?.loc(self.db).parent;
        of.enum_variants(self.db).variants.values().map(|&(id, _)| id).find(|id| !asked.contains(id))
    }

    /// Writes the tests that find the first pattern that matches, from the
    /// current block on. Gives the block where none does.
    pub fn decide(&mut self, candidates: &mut [Candidate<'db>]) -> Done<BlockId> {
        let start: BlockId = self.made.current;
        let mut all: Vec<&mut Candidate<'db>> = candidates.iter_mut().collect();
        self.match_from(start, &mut all)
    }

    fn match_from<'c>(&mut self, mut start: BlockId, mut rest: &mut [&'c mut Candidate<'db>]) -> Done<BlockId> {
        loop {
            let Some(first) = rest.first_mut() else { return Ok(start) };
            if first.tests.is_empty() {
                let otherwise: BlockId = self.new_block();
                first.matched = Some(Matched { start, otherwise });
                start = otherwise;
                rest = &mut rest[1..];
            } else if rest.iter().any(|candidate| candidate.starts_with_alternatives()) {
                (start, rest) = self.match_alternatives(start, rest)?;
            } else {
                (start, rest) = self.match_by_one_test(start, rest)?;
            }
        }
    }

    /// Splits patterns into their alternatives, so that `1 | 2 => a, 3 => b`
    /// is one test.
    fn match_alternatives<'b, 'c>(
        &mut self,
        start: BlockId,
        candidates: &'b mut [&'c mut Candidate<'db>],
    ) -> Done<(BlockId, &'b mut [&'c mut Candidate<'db>])> {
        // One with more to test after its alternatives has to be the last.
        let count: usize = candidates
            .iter()
            .position(|candidate| candidate.starts_with_alternatives() && candidate.tests.len() > 1)
            .map_or(candidates.len(), |index| index + 1);
        let (now, later) = candidates.split_at_mut(count);
        let mut split: Vec<&mut Candidate<'db>> = Vec::new();
        for candidate in now.iter_mut() {
            if !candidate.starts_with_alternatives() {
                split.push(candidate);
                continue;
            }
            if let Test::Any(alternatives) = candidate.tests.remove(0) {
                let has_guard: bool = candidate.has_guard;
                candidate.parts = alternatives.into_iter().map(|one| Candidate::new(one, has_guard)).collect();
                split.extend(candidate.parts.iter_mut());
            }
        }
        let otherwise: BlockId = self.match_from(start, &mut split)?;
        for candidate in now.iter_mut() {
            self.join_plain_parts(candidate);
        }
        if let Some(last) = now.last_mut() {
            self.match_after_alternatives(last)?;
        }
        Ok((otherwise, later))
    }

    /// Alternatives that give no variables all go on in one block.
    fn join_plain_parts(&mut self, candidate: &mut Candidate<'db>) {
        let is_plain = |part: &Candidate<'db>| part.parts.is_empty() && part.variables.is_empty();
        if candidate.parts.is_empty() || candidate.has_guard || !candidate.parts.iter().all(is_plain) {
            return;
        }
        let start: BlockId = self.new_block();
        for part in std::mem::take(&mut candidate.parts) {
            if let Some(matched) = part.matched {
                self.link(matched.start, start);
                candidate.matched = Some(Matched { start, otherwise: matched.otherwise });
            }
        }
    }

    /// The tests that are left once an alternative has matched.
    fn match_after_alternatives(&mut self, candidate: &mut Candidate<'db>) -> Done<()> {
        if candidate.tests.is_empty() {
            return Ok(());
        }
        let mut last_otherwise: Option<BlockId> = None;
        candidate.for_each_end(&mut |end| {
            last_otherwise = end.matched.map(|matched| matched.otherwise);
            Ok(())
        })?;
        let tests: Vec<Test<'db>> = std::mem::take(&mut candidate.tests);
        candidate.for_each_end(&mut |end| {
            let Some(matched) = end.matched.take() else { return Ok(()) };
            end.tests = tests.clone();
            let has_guard: bool = end.has_guard;
            let failed: BlockId = self.match_from(matched.start, &mut [end])?;
            // Without a guard the alternatives after this one have the same
            // tests left: none of them can pass where these did not.
            let next: BlockId = if has_guard { matched.otherwise } else { last_otherwise.unwrap_or(matched.otherwise) };
            self.link(failed, next);
            Ok(())
        })
    }

    fn link(&mut self, from: BlockId, to: BlockId) {
        let span: Span = self.span();
        self.end_at(from, End::Goto(to), span);
    }

    /// Makes the first test of the first pattern, for every pattern after it
    /// that the answer says something about.
    fn match_by_one_test<'b, 'c>(
        &mut self,
        start: BlockId,
        mut candidates: &'b mut [&'c mut Candidate<'db>],
    ) -> Done<(BlockId, &'b mut [&'c mut Candidate<'db>])> {
        let Some(Test::Is { place, ty, is, .. }) = candidates[0].tests.first() else {
            return Err(self.refuse("a pattern of a kind it does not know"));
        };
        let (place, ty, is) = (place.clone(), *ty, is.clone());
        let mut buckets: Buckets<'_, 'db> = Vec::new();
        while let Some(candidate) = candidates.first_mut() {
            let Some(answer) = self.answer_for(&place, ty, &is, candidate, &buckets) else { break };
            let (candidate, rest) = candidates.split_first_mut().expect("has a first");
            match buckets.iter_mut().find(|(known, _)| *known == answer) {
                Some((_, bucket)) => bucket.push(candidate),
                None => buckets.push((answer, vec![candidate])),
            }
            candidates = rest;
        }
        let otherwise: BlockId = self.new_block();
        let mut targets: Vec<(Answer, BlockId)> = Vec::with_capacity(buckets.len());
        for (answer, mut bucket) in buckets {
            let block: BlockId = self.new_block();
            let left: BlockId = self.match_from(block, &mut bucket)?;
            self.link(left, otherwise);
            targets.push((answer, block));
        }
        self.start(start);
        self.make_test(&place, ty, &is, &targets, otherwise)?;
        Ok((otherwise, candidates))
    }

    /// With which answer to the test this pattern can still match. Takes the
    /// test off the pattern when the answer settles it. `None`: with more than
    /// one, or the test says nothing about it.
    fn answer_for(
        &self,
        place: &Place<'db>,
        ty: Ty<'db>,
        test: &Is<'db>,
        candidate: &mut Candidate<'db>,
        before: &Buckets<'_, 'db>,
    ) -> Option<Answer> {
        let of_place = |test: &Test<'db>| match test {
            Test::Is { place: tested, is, .. } if tested == place => Some(is.clone()),
            _ => None,
        };
        let index: usize = candidate.tests.iter().position(|test| of_place(test).is_some())?;
        let wanted: Is<'db> = of_place(&candidate.tests[index])?;
        let (answer, is_settled) = match (test, &wanted) {
            (Is::Variant(_), &Is::Variant(id)) => (Answer::Variant(id), true),
            (Is::Bits(_), &Is::Bits(bits)) => {
                // A range before it that has the number would lose its turn.
                let may_have = |test: &Test<'db>| of_place(test).is_some_and(|is| self.has(&is, bits, ty) != Some(false));
                let is_taken: bool = before
                    .iter()
                    .filter(|(answer, _)| *answer == Answer::No)
                    .any(|(_, bucket)| bucket.iter().any(|candidate| candidate.tests.iter().any(may_have)));
                if is_taken {
                    return None;
                }
                (Answer::Bits(bits), true)
            }
            (Is::Bits(_), range @ Is::Range { .. }) => {
                let is_apart: bool = before.iter().all(|(answer, _)| match *answer {
                    Answer::Bits(bits) => self.has(range, bits, ty) == Some(false),
                    _ => true,
                });
                if !is_apart {
                    return None;
                }
                (Answer::No, false)
            }
            (&Is::Length { count: tested, or_more }, &Is::Length { count, or_more: more_wanted }) => {
                match (or_more, tested.cmp(&count), more_wanted) {
                    (false, Ordering::Equal, false) | (true, Ordering::Equal, true) => (Answer::Yes, true),
                    (false, Ordering::Less, _) | (_, Ordering::Greater, false) => (Answer::No, false),
                    (true, Ordering::Less, _) | (true, Ordering::Equal, false) => (Answer::Yes, false),
                    (false, Ordering::Equal, true) | (_, Ordering::Greater, true) => return None,
                }
            }
            (Is::Range { from, to, has_end }, Is::Range { from: from2, to: to2, has_end: has_end2 })
                if (from, to, has_end) == (from2, to2, has_end2) =>
            {
                (Answer::Yes, true)
            }
            (range @ Is::Range { .. }, &Is::Bits(bits)) if self.has(range, bits, ty) == Some(false) => {
                (Answer::No, false)
            }
            (Is::Equal(tested), Is::Equal(constant)) => {
                let is_by_name: bool = [tested, constant].iter().any(|one| matches!(one, Constant::Named(_)));
                if tested == constant {
                    (Answer::Yes, true)
                } else if is_by_name {
                    return None;
                } else {
                    (Answer::No, false)
                }
            }
            (Is::PointsTo { into: tested, .. }, Is::PointsTo { into, .. }) if tested == into => (Answer::Yes, true),
            _ => return None,
        };
        if is_settled && let Test::Is { mut then, .. } = candidate.tests.remove(index) {
            candidate.tests.append(&mut then);
            candidate.sort();
        }
        Some(answer)
    }

    /// Whether a range has a number. `None`: an end of it is a name.
    fn has(&self, is: &Is<'db>, bits: u128, ty: Ty<'db>) -> Option<bool> {
        let Is::Range { from, to, has_end } = is else { return Some(false) };
        let known = |bound: &Option<Constant<'db>>| match bound {
            None => Some(None),
            Some(Constant::Bits { bits, .. }) => Some(Some(*bits)),
            Some(_) => None,
        };
        let (from, to) = (known(from)?, known(to)?);
        let is_after_start: bool = from.is_none_or(|from| self.types.order(from, bits, ty) != Ordering::Greater);
        let is_before_end: bool = to.is_none_or(|to| match self.types.order(bits, to, ty) {
            Ordering::Less => true,
            Ordering::Equal => *has_end,
            Ordering::Greater => false,
        });
        Some(is_after_start && is_before_end)
    }

    /// Writes a test, and where to go on with each answer.
    fn make_test(
        &mut self,
        place: &Place<'db>,
        ty: Ty<'db>,
        is: &Is<'db>,
        targets: &[(Answer, BlockId)],
        otherwise: BlockId,
    ) -> Done<()> {
        let target = |wanted: Answer| {
            targets.iter().find(|(answer, _)| *answer == wanted).map_or(otherwise, |&(_, block)| block)
        };
        let (yes, no) = (target(Answer::Yes), target(Answer::No));
        match is {
            Is::Variant(id) => {
                let number_ty: Ty<'db> = self.types.discriminant(id.loc(self.db).parent.into());
                let mut listed: Vec<(u128, BlockId)> = Vec::with_capacity(targets.len());
                for &(answer, block) in targets {
                    if let Answer::Variant(id) = answer {
                        listed.push((self.variant_number(id, number_ty)?, block));
                    }
                }
                let number: LocalId = self.set_temp(number_ty, Value::Discriminant(place.clone()));
                let value = Operand::Copy(Place::of(number));
                self.end(End::Switch { value, targets: listed, otherwise: no });
            }
            Is::Bits(_) => {
                let mut listed: Vec<(u128, BlockId)> = Vec::with_capacity(targets.len());
                for &(answer, block) in targets {
                    if let Answer::Bits(bits) = answer {
                        listed.push((bits, block));
                    }
                }
                let mut otherwise: BlockId = no;
                // A `bool` that is not the one is the other.
                if ty.is_bool()
                    && listed.len() == 2
                    && let Some((_, block)) = listed.pop()
                {
                    otherwise = block;
                }
                let value = Operand::Copy(place.clone());
                self.end(End::Switch { value, targets: listed, otherwise });
            }
            Is::Equal(constant) => {
                let answer: LocalId = self.compare(place, ty, constant)?;
                self.branch(answer, yes, no);
            }
            Is::Range { from, to, has_end } => {
                let read = Operand::Copy(place.clone());
                if let Some(from) = from {
                    let left = Operand::Constant(from.clone());
                    let answer: LocalId = self.answer(BinaryOp::Le, left, read.clone());
                    let next: BlockId = if to.is_some() { self.new_block() } else { yes };
                    self.branch(answer, next, no);
                    self.start(next);
                }
                if let Some(to) = to {
                    let op: BinaryOp = if *has_end { BinaryOp::Le } else { BinaryOp::Lt };
                    let answer: LocalId = self.answer(op, read, Operand::Constant(to.clone()));
                    self.branch(answer, yes, no);
                }
            }
            &Is::Length { count, or_more } => {
                let usize_ty: Ty<'db> = self.types.usize();
                let length: LocalId = self.set_temp(usize_ty, Value::Len(place.clone()));
                let length = Operand::Copy(Place::of(length));
                if or_more {
                    let least = Operand::Constant(Constant::Bits { bits: count.into(), ty: usize_ty });
                    let answer: LocalId = self.answer(BinaryOp::Ge, length, least);
                    self.branch(answer, yes, no);
                } else {
                    self.end(End::Switch { value: length, targets: vec![(count.into(), yes)], otherwise: no });
                }
            }
            &Is::PointsTo { into, mutability, target } => {
                let reference_ty: Ty<'db> = self.types.reference(ty, mutability);
                let reference: LocalId = self.set_temp(reference_ty, Value::Address(place.clone()));
                let open: OpenPlace<'db> = self.deref_call(Operand::Move(Place::of(reference)), ty, target, mutability)?;
                let pointed: Place<'db> = self.settle(&open).expect("starts at a local");
                self.set(Place::of(into), Value::Address(pointed));
                self.goto(yes);
            }
        }
        Ok(())
    }

    fn answer(&mut self, op: BinaryOp, left: Operand<'db>, right: Operand<'db>) -> LocalId {
        self.set_temp(self.types.bool(), Value::Binary { op, left, right })
    }

    fn branch(&mut self, answer: LocalId, yes: BlockId, no: BlockId) {
        let value = Operand::Copy(Place::of(answer));
        self.end(End::Switch { value, targets: vec![(0, no)], otherwise: yes });
    }

    /// The number that says that an enum holds this variant.
    fn variant_number(&mut self, id: EnumVariantId, ty: Ty<'db>) -> Done<u128> {
        match self.types.variant_number(id, ty) {
            Some(number) => Ok(number),
            None => Err(self.refuse("an enum whose variants' numbers it can't work out")),
        }
    }

    /// Whether what a place holds equals a constant, as a `bool` local.
    fn compare(&mut self, place: &Place<'db>, ty: Ty<'db>, constant: &Constant<'db>) -> Done<LocalId> {
        let read = Operand::Copy(place.clone());
        let constant = Operand::Constant(constant.clone());
        let ty: Ty<'db> = self.types.normalize(ty);
        if is_scalar(ty) {
            return Ok(self.answer(BinaryOp::Eq, read, constant));
        }
        let Some(eq) = self.types.interner().lang_items().PartialEq_eq else {
            return Err(self.refuse("a program without `core`"));
        };
        // Text and bytes: the place holds a reference already, and so does the
        // constant. Of all others a reference is made.
        let is_reference: bool = ty.is_ref();
        let held: Ty<'db> = ty.builtin_deref(false).unwrap_or(ty);
        let reference_ty: Ty<'db> = self.types.reference(held, Mutability::Not);
        let left: Value<'db> = if is_reference { Value::Use(read) } else { Value::Address(place.clone()) };
        let left: LocalId = self.set_temp(reference_ty, left);
        let right: Value<'db> = match (&constant, held.kind()) {
            (Operand::Constant(Constant::Bytes(_)), TyKind::Slice(_)) => {
                Value::Cast { how: Cast::Unsize, from: constant, to: reference_ty }
            }
            (Operand::Constant(Constant::Str(_) | Constant::Bytes(_)), _) => Value::Use(constant),
            _ if is_reference => Value::Use(constant),
            _ => Value::Address(Place::of(self.set_temp(ty, Value::Use(constant)))),
        };
        let right: LocalId = self.set_temp(reference_ty, right);
        Ok(self.call_eq(eq, held, left, right))
    }

    /// `PartialEq::eq(left, right)` of two references to a `ty`.
    fn call_eq(&mut self, eq: FunctionId, ty: Ty<'db>, left: LocalId, right: LocalId) -> LocalId {
        let answer: LocalId = self.new_temp(self.types.bool());
        let args: GenericArgs<'db> = GenericArgs::new_from_slice(&[ty.into(), ty.into()]);
        let operands: Vec<Operand<'db>> = vec![Operand::Copy(Place::of(left)), Operand::Copy(Place::of(right))];
        self.call(Callee::Function { id: eq, args }, operands, Place::of(answer));
        answer
    }
}
