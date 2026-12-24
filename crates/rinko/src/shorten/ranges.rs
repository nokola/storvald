//! Knows between which numbers a local is at each place, and takes the check
//! from the sums that always fit.
//!
//! Needed because in `for x in 1..WIDTH { row[x - 1] + row[x + 1] }` no sum can
//! overflow, and a sum with a check is one that machine code can neither move
//! out of a loop nor put into an address.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::Checks;
use super::jumps::{Before, before_each};
use super::locals::About;
use super::types::{low_bytes, type_of_operand, type_of_place};
use super::visit;
use crate::steps::*;
use crate::world::{Resolved, World};

/// A function with more blocks times numbers than this stays as it is.
const BLOCKS_TIMES_NUMBERS_AT_MOST: usize = 40_000;
/// After so many looks at a loop, a number that still grows can be any.
const LOOKS_UNTIL_ANY: usize = 3;
const LOOKS_AT_MOST: usize = 12;
const LOOKS_AGAIN_AT_MOST: usize = 6;

/// Both ends are in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range {
    low: i128,
    high: i128,
}

impl Range {
    fn only(number: i128) -> Range {
        Range { low: number, high: number }
    }

    fn is_empty(self) -> bool {
        self.low > self.high
    }

    fn is_in(self, other: Range) -> bool {
        other.low <= self.low && self.high <= other.high
    }

    fn with(self, other: Range) -> Range {
        Range { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    fn within(self, other: Range) -> Range {
        Range { low: self.low.max(other.low), high: self.high.min(other.high) }
    }

    /// Of all four corners.
    fn product(self, other: Range) -> Range {
        let corner = |one: i128, other: i128| one.saturating_mul(other);
        let corners: [i128; 4] = [corner(self.low, other.low), corner(self.low, other.high), corner(self.high, other.low), corner(self.high, other.high)];
        Range { low: corners.into_iter().min().unwrap_or(i128::MIN), high: corners.into_iter().max().unwrap_or(i128::MAX) }
    }
}

const BOOL: Range = Range { low: 0, high: 1 };

/// What is known at one place, by a local's number in `Finder`.
type Known = Vec<Range>;

/// `a < b`, and the local that has the answer.
#[derive(Clone)]
struct Question<'db> {
    answer: LocalId,
    op: BinaryOp,
    left: Operand<'db>,
    right: Operand<'db>,
}

/// By `BlockId`.
struct Ways<'a, 'db> {
    blocks: &'a [Block<'db>],
    /// The blocks that lead there.
    from: Vec<Vec<BlockId>>,
    /// Of a block that a loop starts with: by its place in `Known`, whether the
    /// loop sets the number.
    set_again: Vec<Option<Vec<bool>>>,
    /// `None`: no way leads there.
    at_start: Vec<Option<Known>>,
    /// What is known on each way out.
    out: Vec<Vec<(BlockId, Known)>>,
}

struct Finder<'a, 'db> {
    world: &'a World<'db>,
    checks: &'a Checks,
    locals: &'a [Local<'db>],
    /// By `LocalId`: its place in `Known`, when it is a number that only steps
    /// change.
    numbers: Vec<Option<u32>>,
    /// By its place in `Known`: all that its type can be.
    any: Known,
}

/// Whether anything is different now.
pub(super) fn leave_out_checks<'db>(world: &World<'db>, steps: &mut Steps<'db>, checks: &Checks, about: &[About]) -> bool {
    if !steps.blocks.iter().flat_map(|block| &block.steps).any(|step| checked_sum(step, checks).is_some()) {
        return false;
    }
    let locals: Vec<Local<'db>> = std::mem::take(&mut steps.locals);
    let mut find = Finder { world, checks, locals: &locals, numbers: vec![None; locals.len()], any: Vec::new() };
    for (index, (local, about)) in locals.iter().zip(about).enumerate() {
        if !about.is_borrowed
            && let Some(any) = find.any_of(local.ty)
        {
            find.numbers[index] = Some(find.any.len() as u32);
            find.any.push(any);
        }
    }
    let mut has_changed: bool = false;
    if find.any.len() * steps.blocks.len() <= BLOCKS_TIMES_NUMBERS_AT_MOST
        && let Some(at_start) = find.at_start(steps)
    {
        for (block, known) in steps.blocks.iter_mut().zip(at_start) {
            // No way leads there.
            let Some(mut known) = known else { continue };
            for step in &mut block.steps {
                has_changed |= find.leave_out(step, &known);
                find.step(&step.kind, step.span, &mut known);
            }
        }
    }
    steps.locals = locals;
    has_changed
}

/// The sum that a step works out with a check.
fn checked_sum<'a, 'db>(step: &'a Step<'db>, checks: &Checks) -> Option<(BinaryOp, &'a Operand<'db>, &'a Operand<'db>)> {
    match &step.kind {
        StepKind::Set { value: Value::Binary { op: op @ (BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul), left, right }, .. } if checks.are_for_overflow(step.span) => Some((*op, left, right)),
        _ => None,
    }
}

impl<'db> Finder<'_, 'db> {
    /// Takes the check from a sum, or writes the answer of a question.
    fn leave_out(&self, step: &mut Step<'db>, known: &Known) -> bool {
        if let StepKind::Set { value: value @ Value::Binary { .. }, .. } = &mut step.kind
            && let Some(answer) = self.decided(value, known)
        {
            *value = Value::Use(Operand::Constant(Constant::Bits { bits: u128::from(answer), ty: self.world.interner().default_types().types.bool }));
            return true;
        }
        let Some((op, left, right)) = checked_sum(step, self.checks) else { return false };
        let (Some(any), Some(one), Some(other)) = (type_of_operand(self.world, self.locals, left).and_then(|ty| self.any_of(ty)), self.range(left, known), self.range(right, known)) else { return false };
        if !sum(op, one, other).is_in(any) {
            return false;
        }
        if let StepKind::Set { value: Value::Binary { op, .. }, .. } = &mut step.kind {
            *op = match op {
                BinaryOp::Add => BinaryOp::AddWraps,
                BinaryOp::Sub => BinaryOp::SubWraps,
                _ => BinaryOp::MulWraps,
            };
        }
        true
    }

    fn decided(&self, value: &Value<'db>, known: &Known) -> Option<bool> {
        let Value::Binary { op: op @ (BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge), left, right } = value else { return None };
        let (one, other): (Range, Range) = (self.range(left, known)?, self.range(right, known)?);
        let (is_below, is_not_above): (bool, bool) = (one.high < other.low, one.high <= other.low);
        let (is_above, is_not_below): (bool, bool) = (one.low > other.high, one.low >= other.high);
        let decided = |is_yes: bool, is_no: bool| (is_yes || is_no).then_some(is_yes);
        match op {
            BinaryOp::Lt => decided(is_below, is_not_below),
            BinaryOp::Ge => decided(is_not_below, is_below),
            BinaryOp::Gt => decided(is_above, is_not_above),
            BinaryOp::Le => decided(is_not_above, is_above),
            BinaryOp::Eq => decided(is_not_above && is_not_below, is_below || is_above),
            _ => decided(is_below || is_above, is_not_above && is_not_below),
        }
    }

    /// All numbers of a type. `None`: it is no whole number, or too large a
    /// one to work with here.
    fn any_of(&self, ty: Ty<'db>) -> Option<Range> {
        let is_signed: bool = match ty.kind() {
            TyKind::Bool => return Some(BOOL),
            TyKind::Char => return Some(Range { low: 0, high: i128::from(u32::from(char::MAX)) }),
            TyKind::Int(_) => true,
            TyKind::Uint(_) => false,
            _ => return None,
        };
        let bits: u64 = self.world.layout(ty).ok()?.size_bytes() * 8;
        Some(match (bits, is_signed) {
            (65.., _) => return None,
            (_, true) => Range { low: -(1 << (bits - 1)), high: (1 << (bits - 1)) - 1 },
            (_, false) => Range { low: 0, high: (1 << bits) - 1 },
        })
    }

    // ---- the ways through the function

    /// By `BlockId`: what is known where the block starts. `None` in the list:
    /// no way leads there. `None`: too many loops.
    fn at_start(&self, steps: &mut Steps<'db>) -> Option<Vec<Option<Known>>> {
        let mut from: Vec<Vec<BlockId>> = vec![Vec::new(); steps.blocks.len()];
        for (index, block) in steps.blocks.iter_mut().enumerate() {
            visit::targets(&mut block.end, |to| {
                if !from[to.0 as usize].contains(&BlockId(index as u32)) {
                    from[to.0 as usize].push(BlockId(index as u32));
                }
            });
        }
        let set_again: Vec<Option<Vec<bool>>> = self.set_again(steps, &from);
        let mut ways = Ways { blocks: &steps.blocks, from, set_again, at_start: vec![None; steps.blocks.len()], out: vec![Vec::new(); steps.blocks.len()] };
        for look in 0..LOOKS_AT_MOST {
            if self.look(&mut ways, look) {
                // A number that was any so far in a loop is only as large as
                // the loop's own question lets it be.
                // It takes a look for each loop around it.
                (0..LOOKS_AGAIN_AT_MOST).find(|_| self.look_again(&mut ways));
                return Some(ways.at_start);
            }
        }
        None
    }

    /// Goes through all blocks. Whether nothing is new.
    fn look(&self, ways: &mut Ways<'_, 'db>, look: usize) -> bool {
        let mut is_over: bool = true;
        for index in 0..ways.blocks.len() {
            let Some(mut new) = self.comes_in(ways, index) else { continue };
            if let Some(old) = &ways.at_start[index] {
                old.iter().zip(&mut new).for_each(|(old, new)| *new = new.with(*old));
                if look >= LOOKS_UNTIL_ANY && ways.set_again[index].is_some() {
                    self.widen(old, &mut new);
                }
                if *old == new {
                    continue;
                }
            }
            is_over = false;
            ways.out[index] = self.ways_out(&ways.blocks[index], new.clone());
            ways.at_start[index] = Some(new);
        }
        is_over
    }

    /// Whether nothing is new.
    fn look_again(&self, ways: &mut Ways<'_, 'db>) -> bool {
        let mut is_over: bool = true;
        for index in 0..ways.blocks.len() {
            let new: Option<Known> = self.comes_in(ways, index);
            if new == ways.at_start[index] {
                continue;
            }
            is_over = false;
            ways.out[index] = new.clone().map_or_else(Vec::new, |new| self.ways_out(&ways.blocks[index], new));
            ways.at_start[index] = new;
        }
        is_over
    }

    /// What all ways to a block agree on.
    ///
    /// A number that a loop does not set is what it was before the loop. The
    /// way back would only say what was thought of it so far.
    fn comes_in(&self, ways: &Ways<'_, 'db>, index: usize) -> Option<Known> {
        let mut all: Option<Known> = (index == START.0 as usize).then(|| self.any.clone());
        let mut comes_back: Vec<&Known> = Vec::new();
        for from in &ways.from[index] {
            for (_, known) in ways.out[from.0 as usize].iter().filter(|(to, _)| to.0 as usize == index) {
                match &mut all {
                    _ if from.0 as usize >= index => comes_back.push(known),
                    None => all = Some(known.clone()),
                    Some(all) => all.iter_mut().zip(known).for_each(|(all, one)| *all = all.with(*one)),
                }
            }
        }
        let (Some(all), Some(set_again)) = (&mut all, &ways.set_again[index]) else { return all };
        for known in comes_back {
            for ((all, one), is_set) in all.iter_mut().zip(known).zip(set_again) {
                if *is_set {
                    *all = all.with(*one);
                }
            }
        }
        Some(std::mem::take(all))
    }

    fn set_again(&self, steps: &mut Steps<'db>, from: &[Vec<BlockId>]) -> Vec<Option<Vec<bool>>> {
        let before: Before = before_each(steps);
        let mut set_again: Vec<Option<Vec<bool>>> = vec![None; steps.blocks.len()];
        for first in 0..steps.blocks.len() {
            let back: Vec<BlockId> = from[first].iter().copied().filter(|from| from.0 as usize >= first).collect();
            if back.is_empty() {
                continue;
            }
            // One that has another way in: any number may be set.
            if !back.iter().all(|from| before.comes_before(BlockId(first as u32), *from)) {
                set_again[first] = Some(vec![true; self.any.len()]);
                continue;
            }
            let mut is_set: Vec<bool> = vec![false; self.any.len()];
            let mut is_seen: Vec<bool> = vec![false; steps.blocks.len()];
            let mut left: Vec<BlockId> = back;
            left.push(BlockId(first as u32));
            while let Some(block) = left.pop() {
                if std::mem::replace(&mut is_seen[block.0 as usize], true) {
                    continue;
                }
                self.note_set(&steps.blocks[block.0 as usize], &mut is_set);
                if block.0 as usize != first {
                    left.extend(&from[block.0 as usize]);
                }
            }
            set_again[first] = Some(is_set);
        }
        set_again
    }

    fn note_set(&self, block: &Block<'db>, is_set: &mut [bool]) {
        let mut note = |to: &Place<'db>| {
            if let Some(at) = self.numbers_at(Some(to.local)) {
                is_set[at] = true;
            }
        };
        for step in &block.steps {
            match &step.kind {
                StepKind::Set { to, .. } => note(to),
                StepKind::Intrinsic(call) => note(&call.to),
                StepKind::SetFlag { .. } => {}
            }
        }
        if let End::Call(call) = &block.end {
            note(&call.to);
        }
    }

    /// An end that still moves goes as far as the type lets it.
    fn widen(&self, old: &Known, new: &mut Known) {
        for ((old, new), any) in old.iter().zip(new).zip(&self.any) {
            if new.low < old.low {
                new.low = any.low;
            }
            if new.high > old.high {
                new.high = any.high;
            }
        }
    }

    fn ways_out(&self, block: &Block<'db>, mut known: Known) -> Vec<(BlockId, Known)> {
        let mut questions: Vec<Question<'db>> = Vec::new();
        for step in &block.steps {
            self.step(&step.kind, step.span, &mut known);
            note_question(&step.kind, &mut questions);
        }
        match &block.end {
            End::Goto(to) | End::Drop { then: to, .. } => vec![(*to, known)],
            End::Call(Call { to, then: Some(then), .. }) => {
                self.set(to, None, &mut known);
                vec![(*then, known)]
            }
            End::Switch { value, targets, otherwise } => self.ways_of_switch(value, targets, *otherwise, &questions, &known),
            _ => Vec::new(),
        }
    }

    fn ways_of_switch(&self, value: &Operand<'db>, targets: &[(u128, BlockId)], otherwise: BlockId, questions: &[Question<'db>], known: &Known) -> Vec<(BlockId, Known)> {
        let local: Option<LocalId> = whole_local(value);
        let ty: Option<Ty<'db>> = type_of_operand(self.world, self.locals, value);
        let question: Option<&Question<'db>> = questions.iter().find(|question| Some(question.answer) == local);
        let mut ways: Vec<(BlockId, Known)> = Vec::with_capacity(targets.len() + 1);
        let mut rest: Option<Known> = Some(known.clone());
        for (bits, to) in targets {
            let Some(number) = ty.and_then(|ty| self.number(*bits, ty)) else {
                ways.push((*to, known.clone()));
                continue;
            };
            let mut there: Option<Known> = narrowed(self.numbers_at(local), Range::only(number), known);
            if let (Some(question), 0 | 1) = (question, number) {
                there = there.and_then(|there| self.answered(question, number == 1, there));
                rest = rest.and_then(|rest| self.answered(question, number == 0, rest));
            }
            // The numbers at an end are gone from the rest.
            if let (Some(at), Some(known)) = (self.numbers_at(local), &mut rest) {
                known[at] = without(known[at], number);
            }
            ways.extend(there.map(|there| (*to, there)));
        }
        let is_there: bool = rest.as_ref().is_some_and(|rest| self.numbers_at(local).is_none_or(|at| !rest[at].is_empty()));
        ways.extend(rest.filter(|_| is_there).map(|rest| (otherwise, rest)));
        ways
    }

    /// What the answer to a question says about both sides. `None`: it can't
    /// be the answer.
    fn answered(&self, question: &Question<'db>, is_yes: bool, mut known: Known) -> Option<Known> {
        let (Some(left), Some(right)) = (self.range(&question.left, &known), self.range(&question.right, &known)) else { return Some(known) };
        let below = |one: Range, other: Range, by: i128| Range { low: one.low, high: one.high.min(other.high - by) };
        let above = |one: Range, other: Range, by: i128| Range { low: one.low.max(other.low + by), high: one.high };
        let (left, right): (Range, Range) = match (question.op, is_yes) {
            (BinaryOp::Lt, true) | (BinaryOp::Ge, false) => (below(left, right, 1), above(right, left, 1)),
            (BinaryOp::Le, true) | (BinaryOp::Gt, false) => (below(left, right, 0), above(right, left, 0)),
            (BinaryOp::Gt, true) | (BinaryOp::Le, false) => (above(left, right, 1), below(right, left, 1)),
            (BinaryOp::Ge, true) | (BinaryOp::Lt, false) => (above(left, right, 0), below(right, left, 0)),
            (BinaryOp::Eq, true) | (BinaryOp::Ne, false) => (left.within(right), left.within(right)),
            (BinaryOp::Ne, true) | (BinaryOp::Eq, false) => {
                let alone = |one: Range, other: Range| if other.low == other.high { without(one, other.low) } else { one };
                (alone(left, right), alone(right, left))
            }
            _ => return Some(known),
        };
        for (side, range) in [(&question.left, left), (&question.right, right)] {
            if range.is_empty() {
                return None;
            }
            if let Some(at) = self.numbers_at(whole_local(side)) {
                known[at] = known[at].within(range);
            }
        }
        Some(known)
    }

    // ---- one step

    fn step(&self, kind: &StepKind<'db>, span: Span, known: &mut Known) {
        match kind {
            StepKind::SetFlag { .. } => {}
            StepKind::Set { to, value } => {
                let new: Option<Range> = if self.numbers_at(Some(to.local)).is_some() { self.value(value, self.checks.are_for_overflow(span), known) } else { None };
                self.set(to, new, known);
            }
            StepKind::Intrinsic(call) => self.set(&call.to, self.length_asked(call), known),
        }
    }

    /// `new`: `None` is any number.
    fn set(&self, to: &Place<'db>, new: Option<Range>, known: &mut Known) {
        if let (Some(at), true) = (self.numbers_at(Some(to.local)), to.path.is_empty()) {
            let any: Range = self.any[at];
            known[at] = new.map(|new| new.within(any)).filter(|new| !new.is_empty()).unwrap_or(any);
        }
    }

    /// `None`: any number of its type.
    fn value(&self, value: &Value<'db>, is_checked: bool, known: &Known) -> Option<Range> {
        match value {
            Value::Use(from) => self.range(from, known),
            Value::Cast { how: Cast::Number, from, to } => {
                let (range, any): (Range, Range) = (self.range(from, known)?, self.any_of(*to)?);
                range.is_in(any).then_some(range)
            }
            Value::Len(place) => self.length_of(type_of_place(self.world, self.locals, place)?, *place.path == [Part::Deref] && self.is_reference(place.local)),
            Value::Binary { op, left, right } => {
                let (one, other): (Range, Range) = (self.range(left, known)?, self.range(right, known)?);
                let any: Range = self.any_of(type_of_operand(self.world, self.locals, left)?)?;
                self.binary(*op, one, other, any, is_checked)
            }
            _ => None,
        }
    }

    fn binary(&self, op: BinaryOp, one: Range, other: Range, any: Range, is_checked: bool) -> Option<Range> {
        let is_positive: bool = one.low >= 0 && other.low >= 0;
        // A shift by more bits than the type has takes some of them off.
        let fits_by: bool = is_positive && other.high < 64 && 1 << other.high <= any.high;
        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::AddWraps | BinaryOp::SubWraps | BinaryOp::MulWraps => {
                let sum: Range = sum(op, one, other);
                let panics: bool = is_checked && matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul);
                (panics || sum.is_in(any)).then_some(sum)
            }
            BinaryOp::Div if is_positive && other.low > 0 => Some(Range { low: one.low / other.high, high: one.high / other.low }),
            BinaryOp::Rem if is_positive && other.low > 0 => Some(Range { low: 0, high: one.high.min(other.high - 1) }),
            BinaryOp::BitAnd if is_positive => Some(Range { low: 0, high: one.high.min(other.high) }),
            BinaryOp::BitOr | BinaryOp::BitXor if is_positive => Some(Range { low: 0, high: (one.high.max(other.high) as u128 + 1).next_power_of_two() as i128 - 1 }),
            BinaryOp::Shr if fits_by => Some(Range { low: one.low >> other.high, high: one.high >> other.low }),
            BinaryOp::Shl if fits_by => Some(Range { low: one.low << other.low, high: one.high << other.high }).filter(|range| range.is_in(any)),
            _ => None,
        }
    }

    /// `slice.len()`: its bytes fit into an `isize`.
    fn length_asked(&self, call: &Call<'db>) -> Option<Range> {
        let Callee::Known(resolved) = &call.what else { return None };
        let (Resolved::Intrinsic { name, .. }, [from]) = (&**resolved, call.args.as_slice()) else { return None };
        let from: LocalId = whole_local(from).filter(|_| name == "ptr_metadata")?;
        self.length_of(self.locals[from.0 as usize].ty.builtin_deref(true)?, self.is_reference(from))
    }

    fn length_of(&self, list: Ty<'db>, is_reference: bool) -> Option<Range> {
        match list.kind() {
            TyKind::Array(_, count) => Some(Range::only(i128::from(self.world.usize_of(count).ok()?))),
            // A raw pointer can say any length.
            TyKind::Slice(item) if is_reference => {
                let most: Range = self.any_of(self.world.interner().default_types().types.isize)?;
                match self.world.layout(item).ok()?.size_bytes() {
                    0 => None,
                    size => Some(Range { low: 0, high: most.high / i128::from(size) }),
                }
            }
            _ => None,
        }
    }

    fn is_reference(&self, local: LocalId) -> bool {
        matches!(self.locals[local.0 as usize].ty.kind(), TyKind::Ref(..))
    }

    /// `None`: it is no whole number.
    fn range(&self, operand: &Operand<'db>, known: &Known) -> Option<Range> {
        match operand {
            Operand::Constant(Constant::Bits { bits, ty }) => self.number(*bits, *ty).map(Range::only),
            _ => match self.numbers_at(whole_local(operand)) {
                Some(at) => Some(known[at]),
                None => self.any_of(type_of_operand(self.world, self.locals, operand)?),
            },
        }
    }

    fn number(&self, bits: u128, ty: Ty<'db>) -> Option<i128> {
        let any: Range = self.any_of(ty)?;
        let bits: i128 = low_bytes(bits, self.world.layout(ty).ok()?.size_bytes()) as i128;
        // Below 0: the bits of the largest numbers without a sign.
        Some(if bits > any.high { bits - (any.high - any.low + 1) } else { bits })
    }

    fn numbers_at(&self, local: Option<LocalId>) -> Option<usize> {
        self.numbers[local?.0 as usize].map(|at| at as usize)
    }
}

/// Before it is cut to what the type can be.
fn sum(op: BinaryOp, one: Range, other: Range) -> Range {
    match op {
        BinaryOp::Add | BinaryOp::AddWraps => Range { low: one.low + other.low, high: one.high + other.high },
        BinaryOp::Sub | BinaryOp::SubWraps => Range { low: one.low - other.high, high: one.high - other.low },
        _ => one.product(other),
    }
}

/// `None`: the local is never in this range.
fn narrowed(at: Option<usize>, to: Range, known: &Known) -> Option<Known> {
    let mut known: Known = known.clone();
    if let Some(at) = at {
        known[at] = known[at].within(to);
        if known[at].is_empty() {
            return None;
        }
    }
    Some(known)
}

/// Without a number at one of its ends.
fn without(range: Range, number: i128) -> Range {
    Range { low: range.low + i128::from(range.low == number), high: range.high - i128::from(range.high == number) }
}

fn whole_local(operand: &Operand<'_>) -> Option<LocalId> {
    match operand {
        Operand::Copy(place) | Operand::Move(place) if place.path.is_empty() => Some(place.local),
        _ => None,
    }
}

/// Notes a comparison, and forgets those whose sides or answer change.
fn note_question<'db>(kind: &StepKind<'db>, questions: &mut Vec<Question<'db>>) {
    let to: &Place<'db> = match kind {
        StepKind::Set { to, .. } => to,
        StepKind::Intrinsic(call) => &call.to,
        StepKind::SetFlag { .. } => return,
    };
    let changed = |operand: &Operand<'db>| whole_local(operand) == Some(to.local);
    questions.retain(|question| question.answer != to.local && !changed(&question.left) && !changed(&question.right));
    if let StepKind::Set { value: Value::Binary { op: op @ (BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge), left, right }, .. } = kind
        && to.path.is_empty()
        && !changed(left)
        && !changed(right)
    {
        questions.push(Question { answer: to.local, op: *op, left: left.clone(), right: right.clone() });
    }
}
