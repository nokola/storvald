//! Checks a row of sums once. Where `for one in list { sum += one }` is written
//! out four times, four numbers go into `sum`, and one question is enough: what
//! got too large stays too large.
//!
//! Only for numbers without a sign: one below 0 can bring a sum back.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::IntoKind;
use smallvec::{SmallVec, smallvec};

use super::super::locals::About;
use super::super::ranges::Range;
use super::super::types::type_of_operand;
use super::super::unused::can_panic;
use super::super::visit;
use super::Finder;
use crate::steps::*;

/// Fewer are as quick with a check each.
const SUMS_AT_LEAST: usize = 3;

/// Sums from one place in the source, each of the one before and another
/// number.
struct Row<'db> {
    ty: Ty<'db>,
    start: Operand<'db>,
    /// The step of each sum, and what it adds.
    sums: Vec<(usize, Operand<'db>)>,
    /// The locals that hold the last result.
    results: SmallVec<[LocalId; 4]>,
    span: Span,
    at_panic: Option<CleanupId>,
    /// What a panic drops or writes down: it has to be as it was at the first
    /// sum.
    at_panic_uses: SmallVec<[LocalId; 4]>,
}

/// `to = left + right`, with a check.
struct Checked<'a, 'db> {
    to: LocalId,
    left: &'a Operand<'db>,
    right: &'a Operand<'db>,
}

impl<'db> Finder<'_, 'db> {
    /// Does it for all rows in these steps. Returns whether there are any.
    pub(super) fn check_once(&self, steps: &mut Vec<Step<'db>>, locals: &mut Vec<Local<'db>>, cleanups: &[Cleanup<'db>]) -> bool {
        let rows: Vec<Row<'db>> = self.rows(steps, locals, cleanups);
        let has_rows: bool = !rows.is_empty();
        for row in rows.into_iter().rev() {
            self.write_row(row, steps, locals);
        }
        has_rows
    }

    fn rows(&self, steps: &mut [Step<'db>], locals: &[Local<'db>], cleanups: &[Cleanup<'db>]) -> Vec<Row<'db>> {
        let mut rows: Vec<Row<'db>> = Vec::new();
        let mut open: Option<Row<'db>> = None;
        // The locals of 64 bits with a number that has 32 at most.
        let mut small: FxHashSet<LocalId> = FxHashSet::default();
        for (at, step) in steps.iter_mut().enumerate() {
            let goes_on: bool = match (self.checked(step), &mut open) {
                (Some(sum), Some(row)) if (step.span, step.at_panic) == (row.span, row.at_panic) => self.add(row, at, &sum, &small),
                (Some(_), _) => false,
                (None, Some(row)) => self.passes(row, step, locals),
                (None, None) => true,
            };
            if !goes_on {
                rows.extend(open.take());
                open = self.checked(step).and_then(|sum| self.row(at, step, &sum, locals, &small, cleanups));
            }
            self.note_small(step, locals, &mut small);
        }
        rows.extend(open);
        rows.retain(|row| row.sums.len() >= SUMS_AT_LEAST);
        rows
    }

    fn checked<'a>(&self, step: &'a Step<'db>) -> Option<Checked<'a, 'db>> {
        match &step.kind {
            StepKind::Set { to, value: Value::Binary { op: BinaryOp::Add, left, right } } if to.path.is_empty() && self.checks.are_for_overflow(step.span) => Some(Checked { to: to.local, left, right }),
            _ => None,
        }
    }

    /// A new row that starts with this sum.
    fn row(&self, at: usize, step: &Step<'db>, sum: &Checked<'_, 'db>, locals: &[Local<'db>], small: &FxHashSet<LocalId>, cleanups: &[Cleanup<'db>]) -> Option<Row<'db>> {
        let ty: Ty<'db> = type_of_operand(self.world, locals, sum.left)?;
        if !matches!(ty.kind(), TyKind::Uint(_)) {
            return None;
        }
        let (start, added): (&Operand<'db>, &Operand<'db>) = match self.is_wide(ty)? {
            true if is_small(sum.right, small) => (sum.left, sum.right),
            true if is_small(sum.left, small) => (sum.right, sum.left),
            true => return None,
            false => (sum.left, sum.right),
        };
        let mut at_panic_uses: SmallVec<[LocalId; 4]> = SmallVec::new();
        let mut next: Option<CleanupId> = step.at_panic;
        while let Some(id) = next {
            let mut cleanup: Cleanup<'db> = cleanups[id.0 as usize].clone();
            visit::places_of_cleanup(&mut cleanup, &mut |place, _| at_panic_uses.push(place.local));
            next = cleanup.then;
        }
        let row = Row { ty, start: start.clone(), sums: vec![(at, added.clone())], results: smallvec![sum.to], span: step.span, at_panic: step.at_panic, at_panic_uses };
        self.is_hidden(&row, sum.to).then_some(row)
    }

    /// Whether the sum is one more of the row.
    fn add(&self, row: &mut Row<'db>, at: usize, sum: &Checked<'_, 'db>, small: &FxHashSet<LocalId>) -> bool {
        let is_result = |operand: &Operand<'db>| whole_local(operand).is_some_and(|local| row.results.contains(&local));
        let added: &Operand<'db> = match (is_result(sum.left), is_result(sum.right)) {
            (true, _) => sum.right,
            (_, true) => sum.left,
            _ => return false,
        };
        if !self.is_hidden(row, sum.to) || (self.is_wide(row.ty) == Some(true) && !is_small(added, small)) {
            return false;
        }
        row.sums.push((at, added.clone()));
        row.results = smallvec![sum.to];
        true
    }

    /// Whether the step may run though a sum before it was too large: nothing
    /// shows that it did.
    fn passes(&self, row: &mut Row<'db>, step: &mut Step<'db>, locals: &[Local<'db>]) -> bool {
        let to: LocalId = match &step.kind {
            StepKind::Set { to, .. } if to.path.is_empty() => to.local,
            StepKind::Intrinsic(call) if call.to.path.is_empty() => call.to.local,
            _ => return false,
        };
        if !self.is_hidden(row, to) || can_panic(self.world, locals, self.checks, step) {
            return false;
        }
        let is_result = |local: &LocalId| row.results.contains(local);
        let is_copy: bool = matches!(&step.kind, StepKind::Set { value: Value::Use(from), .. } if whole_local(from).is_some_and(|local| is_result(&local)));
        // It could be the way to an item far outside of its list.
        let mut asks_for_result: bool = false;
        visit::places_of_step(&mut step.kind, &mut |place, access| {
            asks_for_result |= (access != visit::Access::Write && is_result(&place.local)) || place.path.iter().any(|part| matches!(part, Part::Index(index) | Part::IndexInside { index, .. } if is_result(index)));
        });
        if asks_for_result && !is_copy {
            return false;
        }
        row.results.retain(|local| *local != to);
        if is_copy {
            row.results.push(to);
        }
        true
    }

    /// Whether only steps see the local, and a panic does not.
    fn is_hidden(&self, row: &Row<'db>, local: LocalId) -> bool {
        !self.about.get(local.0 as usize).is_some_and(|about: &About| about.is_borrowed) && !row.at_panic_uses.contains(&local)
    }

    /// Whether no larger type is at hand. `None`: it has more than 64 bits.
    fn is_wide(&self, ty: Ty<'db>) -> Option<bool> {
        Some(Range::of_type(self.world, ty)?.high > u32::MAX.into())
    }

    fn note_small(&self, step: &Step<'db>, locals: &[Local<'db>], small: &mut FxHashSet<LocalId>) {
        let (to, value): (&Place<'db>, Option<&Value<'db>>) = match &step.kind {
            StepKind::SetFlag { .. } => return,
            StepKind::Set { to, value } => (to, Some(value)),
            StepKind::Intrinsic(call) => (&call.to, None),
        };
        let is_it: bool = to.path.is_empty()
            && match value {
                Some(Value::Use(from)) => is_small(from, small),
                Some(Value::Cast { how: Cast::Number, from, .. }) => type_of_operand(self.world, locals, from).and_then(|ty| Range::of_type(self.world, ty)).is_some_and(|range| range.low >= 0 && range.high <= u32::MAX.into()),
                _ => false,
            };
        if is_it {
            small.insert(to.local);
        } else {
            small.remove(&to.local);
        }
    }

    /// Writes the row's sums without a check, but for the last one.
    fn write_row(&self, row: Row<'db>, steps: &mut Vec<Step<'db>>, locals: &mut Vec<Local<'db>>) {
        let Some(is_wide) = self.is_wide(row.ty) else { return };
        let u64: Ty<'db> = self.world.interner().default_types().types.u64;
        // Where the sums are made: a smaller type has none that is too large
        // there.
        let ty: Ty<'db> = if is_wide { row.ty } else { u64 };
        let mut new = |ty: Ty<'db>, value: Value<'db>, into: &mut Vec<StepKind<'db>>| {
            locals.push(Local { ty, name: None });
            let to: Place<'db> = Place::of(LocalId(locals.len() as u32 - 1));
            into.push(StepKind::Set { to: to.clone(), value });
            Operand::Copy(to)
        };
        let widened = |from: Operand<'db>| if is_wide { Value::Use(from) } else { Value::Cast { how: Cast::Number, from, to: u64 } };
        let add = |op: BinaryOp, left: Operand<'db>, right: Operand<'db>| Value::Binary { op, left, right };

        let mut start: Vec<StepKind<'db>> = Vec::new();
        let first: Operand<'db> = new(ty, widened(row.start), &mut start);
        // `first` is not in it.
        let mut so_far: Option<Operand<'db>> = None;
        let mut written: Vec<(usize, Vec<StepKind<'db>>)> = Vec::new();
        let last: usize = row.sums.len() - 1;
        for (count, (at, added)) in row.sums.into_iter().enumerate() {
            let mut into: Vec<StepKind<'db>> = std::mem::take(&mut start);
            let added: Operand<'db> = new(ty, widened(added), &mut into);
            let added: Operand<'db> = match so_far {
                None => added,
                Some(before) => new(ty, add(BinaryOp::AddWraps, before, added), &mut into),
            };
            so_far = Some(added.clone());
            let result: Value<'db> = if is_wide {
                add(if count == last { BinaryOp::Add } else { BinaryOp::AddWraps }, first.clone(), added)
            } else {
                let mut all: Operand<'db> = new(ty, add(BinaryOp::AddWraps, first.clone(), added), &mut into);
                if count == last {
                    // Too large here when it is for the smaller type. The low
                    // bits stay as they are.
                    let count: u128 = Range::of_type(self.world, row.ty).map_or(0, |range| range.high as u128 + 1);
                    let rest = Operand::Constant(Constant::Bits { bits: u128::from(u64::MAX) + 1 - count, ty: u64 });
                    all = new(ty, add(BinaryOp::Add, all, rest), &mut into);
                }
                Value::Cast { how: Cast::Number, from: all, to: row.ty }
            };
            if let StepKind::Set { to, .. } = &steps[at].kind {
                into.push(StepKind::Set { to: to.clone(), value: result });
            }
            written.push((at, into));
        }
        for (at, into) in written.into_iter().rev() {
            let Step { span, at_panic, .. } = steps[at];
            steps.splice(at..=at, into.into_iter().map(|kind| Step { kind, span, at_panic }));
        }
    }
}

fn is_small(operand: &Operand<'_>, small: &FxHashSet<LocalId>) -> bool {
    match operand {
        Operand::Constant(Constant::Bits { bits, .. }) => *bits <= u32::MAX.into(),
        _ => whole_local(operand).is_some_and(|local| small.contains(&local)),
    }
}

fn whole_local(operand: &Operand<'_>) -> Option<LocalId> {
    match operand {
        Operand::Copy(place) | Operand::Move(place) if place.path.is_empty() => Some(place.local),
        _ => None,
    }
}
