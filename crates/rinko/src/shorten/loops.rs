//! Writes parts of a loop more than once, where that makes its machine code
//! quicker: four turns behind one question whether there are so many left and
//! whether all their indexes are inside of the list, or one turn behind one
//! question for its indexes. Sums that go into one number get one check then.
//!
//! Only for the function's own machine code: whoever copies the function in
//! gets the steps without it. So nothing is written out twice.

mod additions;
mod question;
mod sums;

use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::IntoKind;
use smallvec::SmallVec;

use self::question::{Asker, Moves, Question, Side};
use self::sums::{Sum, Sums};
use super::jumps::in_loops;
use super::locals::{About, about_locals};
use super::ranges::Range;
use super::types::type_of_operand;
use super::unused::can_panic;
use super::Checks;
use crate::steps::visit::Access;
use crate::steps::*;
use crate::world::World;

/// So many indexes of one list are worth a question for all of them.
const INDEXES_AT_LEAST: usize = 3;
/// How often a loop is written out.
const TURNS: usize = 4;
/// A loop with more steps than this is not written out.
const TURN_STEPS_AT_MOST: usize = 48;
/// So many steps that ask whether a loop goes on are cheaper than a jump to
/// them.
const TEST_STEPS_AT_MOST: usize = 4;
/// Indexes farther apart than this are not asked for together.
const APART_AT_MOST: u64 = 1 << 29;

/// Steps for machine code alone.
pub(crate) struct Unrolled<'db> {
    pub steps: Steps<'db>,
    /// The blocks from this one on hardly ever run.
    pub first_rare: usize,
}

/// `None`: nothing in there gets quicker.
pub(crate) fn unrolled<'db>(world: &World<'db>, checks: &Checks, steps: &Steps<'db>) -> Option<Unrolled<'db>> {
    let leads_back = |(from, block): (u32, &Block<'db>)| visit::leads_to_one_of(&block.end, |to| to.0 <= from);
    // The sums are those of machines with 64 bits.
    if world.data_layout().pointer_size().bytes() != 8 || !(0..).zip(&steps.blocks).any(leads_back) {
        return None;
    }
    let mut steps: Steps<'db> = steps.clone();
    let has_moved: bool = put_tests_last(&mut steps);
    let count: usize = steps.blocks.len();
    let is_in_loop: Vec<bool> = in_loops(&mut steps);
    let about: Vec<About> = about_locals(&mut steps);
    let finder = Finder { world, checks, about: &about };
    (0..count).for_each(|index| finder.put_pointers_first(&mut steps, index));
    let mut rare: Vec<Rare<'db>> = Vec::new();
    for index in (0..count).filter(|index| is_in_loop[*index]) {
        let id = BlockId(index as u32);
        let Some(plan) = finder.many_turns(&mut steps, id).or_else(|| finder.one_turn(&mut steps, id)) else { continue };
        rare.push(Rare { of: id, is_loop: !plan.tests.is_empty(), block: write(world, &mut steps, id, plan) });
    }
    let first_rare: usize = steps.blocks.len();
    let Steps { blocks, locals, cleanups, .. } = &mut steps;
    let mut has_rows: bool = false;
    for (index, block) in blocks.iter_mut().enumerate() {
        has_rows |= (index >= count || is_in_loop[index]) && finder.check_once(&mut block.steps, locals, cleanups);
    }
    for Rare { of, is_loop, mut block } in rare {
        let id = BlockId(steps.blocks.len() as u32);
        let End::Switch { targets, .. } = &mut steps.blocks[of.0 as usize].end else { continue };
        targets[0].1 = id;
        // The last turns of a loop ask no more whether there are many left.
        visit::targets(&mut block.end, |to| {
            if is_loop && *to == of {
                *to = id;
            }
        });
        steps.blocks.push(block);
    }
    (has_moved || has_rows || steps.blocks.len() > count).then_some(Unrolled { steps, first_rare })
}

/// Has each turn of a loop end with the question whether there is another one,
/// in place of a jump to it. So a loop without a way around in it is one block.
fn put_tests_last(steps: &mut Steps<'_>) -> bool {
    let mut has_changed: bool = false;
    for index in 0..steps.blocks.len() {
        let End::Goto(to) = steps.blocks[index].end else { continue };
        let first: &Block<'_> = &steps.blocks[to.0 as usize];
        if to.0 as usize > index || first.steps.len() > TEST_STEPS_AT_MOST || !matches!(first.end, End::Switch { .. }) {
            continue;
        }
        let first: Block<'_> = first.clone();
        let block: &mut Block<'_> = &mut steps.blocks[index];
        block.steps.extend(first.steps);
        *block = Block { steps: std::mem::take(&mut block.steps), ..first };
        has_changed = true;
    }
    has_changed
}

/// What is written in place of a block of a loop.
struct Plan<'db> {
    /// The block's steps, as often as it is to run.
    steps: Vec<Step<'db>>,
    /// The questions come after so many of them.
    first: usize,
    questions: Vec<Question<'db>>,
    /// The indexes that the questions answer for.
    inside: Vec<Inside<'db>>,
    /// What these are told from. Needed because the cells around one cell then
    /// take one register, and not one for each row.
    bases: Vec<Sum<'db>>,
    /// Steps that ask whether there is another turn, where the questions
    /// answer that.
    tests: Vec<usize>,
}

/// An index that needs no check.
struct Inside<'db> {
    step: usize,
    list: Place<'db>,
    index: LocalId,
    /// By its place in `Plan::bases`.
    base: usize,
    /// How far it is from there.
    plus: i32,
}

/// The block for when the answer is no.
struct Rare<'db> {
    /// The block that asks.
    of: BlockId,
    /// It is a whole turn, and goes on with itself.
    is_loop: bool,
    block: Block<'db>,
}

/// Has the block ask the plan's questions. The steps from there on follow in a
/// block of their own, without the checks that these answer. Returns the block
/// for when the answer is no: it has the same steps with their checks, so a
/// panic is the one it was.
fn write<'db>(world: &World<'db>, steps: &mut Steps<'db>, id: BlockId, plan: Plan<'db>) -> Block<'db> {
    let Plan { steps: mut all, first, questions, inside, bases, tests } = plan;
    let mut asked: Vec<Step<'db>> = Vec::new();
    let mut asker = Asker::new(world, &mut steps.locals, &mut asked, steps.blocks[id.0 as usize].end_span);
    let answer: Operand<'db> = asker.ask(&questions);
    let bases: Vec<LocalId> = bases.iter().map(|sum| asker.keep(sum)).collect();
    for Inside { step, list, index, base, plus } in inside {
        visit::places_of_step(&mut all[step].kind, &mut |place, _| {
            if list_of(place).is_some_and(|(known, local)| known == list && local == index) {
                place.path[1] = Part::IndexInside { index: bases[base], plus };
            }
        });
    }
    let quick: Vec<Step<'db>> = all.into_iter().enumerate().skip(first).filter(|(at, _)| !tests.contains(at)).map(|(_, step)| step).collect();
    let next = BlockId(steps.blocks.len() as u32);
    let block: &mut Block<'db> = &mut steps.blocks[id.0 as usize];
    let checked: Block<'db> = Block { steps: block.steps.split_off(first), ..block.clone() };
    block.steps.extend(asked);
    // The first target gets its number once it is known.
    block.end = End::Switch { value: answer, targets: vec![(0, next)], otherwise: next };
    block.end_at_panic = None;
    steps.blocks.push(Block { steps: quick, ..checked.clone() });
    checked
}

struct Finder<'a, 'db> {
    world: &'a World<'db>,
    checks: &'a Checks,
    about: &'a [About],
}

/// `list[first + 3]`, as the steps before it say.
struct Index<'db> {
    step: usize,
    local: LocalId,
    sum: Sum<'db>,
}

/// Indexes of one list that are apart by numbers known here.
struct Indexes<'db> {
    list: Place<'db>,
    all: Vec<Index<'db>>,
}

impl<'db> Indexes<'db> {
    /// Tells each index from one of `bases`, or from a new one there. `first`:
    /// the first index, where the question is asked.
    fn tell_from(&self, first: &Sum<'db>, bases: &mut Vec<Sum<'db>>, into: &mut Vec<Inside<'db>>) {
        let near = |(at, base): (usize, &Sum<'db>)| Some((at, first.distance_from(base).filter(|way| way.unsigned_abs() < APART_AT_MOST)?));
        let (base, first_plus): (usize, i64) = bases.iter().enumerate().find_map(near).unwrap_or_else(|| {
            bases.push(first.clone());
            (bases.len() - 1, 0)
        });
        for one in &self.all {
            let plus: i64 = first_plus + one.sum.distance_from(&self.all[0].sum).unwrap_or_default();
            into.push(Inside { step: one.step, list: self.list.clone(), index: one.local, base, plus: plus as i32 });
        }
    }

    /// How far the lowest and the highest one are from the first.
    fn ends(&self) -> (i64, i64) {
        let distances = || self.all.iter().filter_map(|one| one.sum.distance_from(&self.all[0].sum));
        (distances().min().unwrap_or(0), distances().max().unwrap_or(0))
    }
}

/// How a loop that is one block asks whether there is another turn.
struct Test {
    /// The step that asks.
    step: usize,
    op: BinaryOp,
    /// Whether there is another turn when the answer is yes.
    goes_on: bool,
}

impl<'db> Finder<'_, 'db> {
    /// Moves the steps of a loop that make a pointer, the same one in each
    /// turn, in front of the loop. So the question before the turns can ask
    /// about the list that is there: a `Vec` makes its slice for each index.
    ///
    /// Only pointers: how far two indexes are apart is seen where both are
    /// made.
    fn put_pointers_first(&self, steps: &mut Steps<'db>, index: usize) {
        let id = BlockId(index as u32);
        if !visit::leads_to_one_of(&steps.blocks[index].end, |to| to == id) {
            return;
        }
        let mut ways_in = (0..steps.blocks.len()).filter(|from| *from != index && visit::leads_to_one_of(&steps.blocks[*from].end, |to| to == id));
        let (Some(from), None) = (ways_in.next(), ways_in.next()) else { return };
        // A call can set what they are made of. Behind a question they are made
        // for nothing now and then: they do nothing else.
        if !matches!(steps.blocks[from].end, End::Goto(_) | End::Switch { .. }) {
            return;
        }
        let mut changes: FxHashSet<LocalId> = steps.blocks[index].steps.iter().filter_map(|step| Some(target_of(step)?.local)).collect();
        let all: Vec<Step<'db>> = std::mem::take(&mut steps.blocks[index].steps);
        for mut step in all {
            let is_same: bool = self.is_same_each_turn(&mut step, &steps.locals, &changes);
            let to: usize = if is_same { from } else { index };
            if let (true, Some(place)) = (is_same, target_of(&step)) {
                changes.remove(&place.local);
            }
            steps.blocks[to].steps.push(step);
        }
    }

    /// Whether the step makes a pointer of nothing that `changes`.
    ///
    /// A read of it before the step gets, from the second turn on, what the turn
    /// before has made: the same pointer. In the first turn nothing had set it.
    fn is_same_each_turn(&self, step: &mut Step<'db>, locals: &[Local<'db>], changes: &FxHashSet<LocalId>) -> bool {
        let Some(to) = target_of(step) else { return false };
        let is_pointer: bool = matches!(locals[to.local.0 as usize].ty.kind(), TyKind::RawPtr(..) | TyKind::Ref(..));
        if !is_pointer || !to.path.is_empty() || !self.about[to.local.0 as usize].has_one_value() || can_panic(self.world, locals, self.checks, step) {
            return false;
        }
        let mut is_same: bool = true;
        visit::places_of_step(&mut step.kind, &mut |place, access| {
            let reads_memory: bool = match access {
                Access::Write => return,
                Access::Address => place.path.iter().skip(1).any(|part| *part == Part::Deref),
                _ => !visit::is_in_local(place),
            };
            let has_index: bool = visit::indexes_in(place).next().is_some();
            is_same &= !reads_memory && !has_index && !changes.contains(&place.local) && !self.about[place.local.0 as usize].is_borrowed;
        });
        is_same
    }

    /// Many turns of a loop that is one block. `None`: it is another loop, or
    /// what it counts is not known here.
    fn many_turns(&self, steps: &mut Steps<'db>, id: BlockId) -> Option<Plan<'db>> {
        let block: &Block<'db> = &steps.blocks[id.0 as usize];
        if block.steps.len() > TURN_STEPS_AT_MOST {
            return None;
        }
        let test: Test = self.test(block, id)?;
        let mut all: Vec<Step<'db>> = std::iter::repeat_n(&block.steps, TURNS).flatten().cloned().collect();
        let tests: Vec<usize> = (0..TURNS - 1).map(|turn| turn * block.steps.len() + test.step).collect();
        let StepKind::Set { value: Value::Binary { left, .. }, .. } = &block.steps[test.step].kind else { return None };
        let (ty, any): (Ty<'db>, Range) = self.counted_type(type_of_operand(self.world, &steps.locals, left)?)?;

        let mut asked: SmallVec<[(Sum<'db>, Sum<'db>); TURNS]> = SmallVec::new();
        let lists: Vec<Indexes<'db>> = self.lists(&mut all, &steps.locals, &mut |at, step, sums| {
            if let StepKind::Set { value: Value::Binary { left, right, .. }, .. } = &step.kind
                && tests.contains(&at)
            {
                asked.extend(sums.of(left).zip(sums.of(right)));
            }
        });
        if asked.len() < tests.len() {
            return None;
        }
        let mut questions: Vec<Question<'db>> = vec![turns_question(&test, &asked, any, ty)?];
        let (mut inside, mut bases): (Vec<Inside<'db>>, Vec<Sum<'db>>) = (Vec::new(), Vec::new());
        for found in lists.into_iter().filter(|found| found.all.len() >= INDEXES_AT_LEAST && found.all[0].sum.is_known_at_start()) {
            let first: Sum<'db> = found.all[0].sum.clone();
            questions.push(list_question(&found, first.clone(), self.world));
            found.tell_from(&first, &mut bases, &mut inside);
        }
        Some(Plan { steps: all, first: 0, questions, inside, bases, tests })
    }

    /// In which type to count, and all its numbers. An address is a `usize`.
    fn counted_type(&self, ty: Ty<'db>) -> Option<(Ty<'db>, Range)> {
        let usize: Ty<'db> = self.world.interner().default_types().types.usize;
        let is_address: bool = matches!(ty.kind(), TyKind::RawPtr(..)) && self.world.layout(ty).ok()?.size_bytes() == 8;
        let ty: Ty<'db> = if is_address { usize } else { ty };
        Some((ty, Range::of_type(self.world, ty)?))
    }

    /// One turn, when many of its indexes are of one list.
    fn one_turn(&self, steps: &mut Steps<'db>, id: BlockId) -> Option<Plan<'db>> {
        let mut all: Vec<Step<'db>> = steps.blocks[id.0 as usize].steps.clone();
        let lists: Vec<Indexes<'db>> = self.lists(&mut all, &steps.locals, &mut |_, _, _| {});
        let found: Indexes<'db> = lists.into_iter().max_by_key(|found| found.all.len()).filter(|found| found.all.len() >= INDEXES_AT_LEAST)?;
        // The first index is there when the question is asked.
        let first: Sum<'db> = Sum::of((Place::of(found.all[0].local), 0));
        let (mut inside, mut bases): (Vec<Inside<'db>>, Vec<Sum<'db>>) = (Vec::new(), Vec::new());
        found.tell_from(&first, &mut bases, &mut inside);
        let questions: Vec<Question<'db>> = vec![list_question(&found, first, self.world)];
        Some(Plan { steps: all, first: found.all[0].step, questions, inside, bases, tests: Vec::new() })
    }

    /// How the block asks whether it runs again.
    fn test(&self, block: &Block<'db>, id: BlockId) -> Option<Test> {
        let End::Switch { value: Operand::Copy(value) | Operand::Move(value), targets, otherwise } = &block.end else { return None };
        let [(bits, to)] = targets.as_slice() else { return None };
        let goes_on: bool = match (*to == id, *otherwise == id) {
            (true, false) => *bits & 1 == 1,
            (false, true) => *bits & 1 == 0,
            _ => return None,
        };
        // Something may set the answer by its address before the end reads it.
        if self.about[value.local.0 as usize].is_borrowed {
            return None;
        }
        // Only the end reads the answer.
        let mut uses: Vec<(usize, Access)> = Vec::new();
        for (at, step) in block.steps.iter().enumerate() {
            visit::places_of_step(&mut step.kind.clone(), &mut |place, access| uses.extend((place.local == value.local).then_some((at, access))));
        }
        let [(step, Access::Write)] = uses[..] else { return None };
        match &block.steps[step].kind {
            StepKind::Set { to, value: Value::Binary { op, .. } } if to == value && value.path.is_empty() => Some(Test { step, op: *op, goes_on }),
            _ => None,
        }
    }

    /// The indexes in these steps that need a check each, by list. Calls
    /// `each` before each step, with what is known there.
    fn lists(&self, steps: &mut [Step<'db>], locals: &[Local<'db>], each: &mut dyn FnMut(usize, &Step<'db>, &Sums<'_, 'db>)) -> Vec<Indexes<'db>> {
        let mut sums = Sums::new(self.world, self.about, locals);
        let mut found: Vec<Indexes<'db>> = Vec::new();
        for (at, step) in steps.iter_mut().enumerate() {
            each(at, step, &sums);
            if !self.checks.is_written(step.span) {
                visit::places_of_step(&mut step.kind, &mut |place, _| self.note(place, at, &sums, &mut found));
            }
            sums.step(step, at);
        }
        found
    }

    fn note(&self, place: &Place<'db>, step: usize, sums: &Sums<'_, 'db>, found: &mut Vec<Indexes<'db>>) {
        let Some((list, local)) = list_of(place) else { return };
        // Another list, or another length, from there on.
        if self.about[list.local.0 as usize].is_borrowed || sums.has_set(list.local) || self.about[local.0 as usize].is_borrowed {
            return;
        }
        let one = Index { step, local, sum: sums.of_local(local) };
        let is_near = |known: &&mut Indexes<'db>| known.list == list && one.sum.distance_from(&known.all[0].sum).is_some_and(|distance| distance.unsigned_abs() < APART_AT_MOST);
        match found.iter_mut().find(is_near) {
            Some(known) => known.all.push(one),
            None => found.push(Indexes { list, all: vec![one] }),
        }
    }
}

/// What the step sets.
fn target_of<'a, 'db>(step: &'a Step<'db>) -> Option<&'a Place<'db>> {
    match &step.kind {
        StepKind::Set { to, .. } => Some(to),
        StepKind::Intrinsic(call) => Some(&call.to),
        StepKind::SetFlag { .. } => None,
    }
}

/// `(*list)[index]`: the list, and the local that is the index.
fn list_of<'db>(place: &Place<'db>) -> Option<(Place<'db>, LocalId)> {
    match place.path.as_slice() {
        [Part::Deref, Part::Index(index), ..] => Some((Place::of(place.local).then(Part::Deref), *index)),
        _ => None,
    }
}

/// Whether all these indexes are inside. `first`: the first of them.
fn list_question<'db>(found: &Indexes<'db>, first: Sum<'db>, world: &World<'db>) -> Question<'db> {
    let (lowest, highest): (i64, i64) = found.ends();
    let usize = world.interner().default_types().types.usize;
    let any = Range { low: 0, high: u64::MAX.into() };
    let low = Side::Sum(first.plus(&Sum::only(lowest as u64), 1));
    Question { ty: usize, any, low, high: Side::Length(found.list.clone()), way: highest.abs_diff(lowest), moves: Moves::Low, knows_order: false }
}

/// Whether the loop goes on after each of these turns. `asked`: what it asks
/// about, turn by turn. `None`: no single question says so.
fn turns_question<'db>(test: &Test, asked: &[(Sum<'db>, Sum<'db>)], any: Range, ty: Ty<'db>) -> Option<Question<'db>> {
    let (left, right): (Vec<&Sum<'db>>, Vec<&Sum<'db>>) = asked.iter().map(|(left, right)| (left, right)).unzip();
    let ((moves, way), low, high, knows_order) = match (test.op, test.goes_on) {
        (BinaryOp::Lt, true) | (BinaryOp::Ge, false) => (closing(&left, &right, any)?, left[0], right[0], false),
        (BinaryOp::Gt, true) | (BinaryOp::Le, false) => (closing(&right, &left, any)?, right[0], left[0], false),
        // They meet: one of them is the lower one then, whatever its number.
        (BinaryOp::Ne, true) | (BinaryOp::Eq, false) => match closing(&left, &right, any) {
            Some(found) => (found, left[0], right[0], true),
            None => (closing(&right, &left, any)?, right[0], left[0], true),
        },
        _ => return None,
    };
    Some(Question { ty, any, low: Side::Sum(low.clone()), high: Side::Sum(high.clone()), way, moves, knows_order })
}

/// Which side moves towards the other from turn to turn, and how far it gets.
/// Both are known before the first turn then: what a turn sets is another value
/// in the next one, and has no distance from it.
fn closing(low: &[&Sum<'_>], high: &[&Sum<'_>], any: Range) -> Option<(Moves, u64)> {
    let ways = |side: &[&Sum<'_>]| side.iter().map(|sum| Some(any.nearest(sum.distance_from(side[0])?))).collect::<Option<SmallVec<[i64; TURNS]>>>();
    let (low, high): (SmallVec<[i64; TURNS]>, SmallVec<[i64; TURNS]>) = (ways(low)?, ways(high)?);
    let (moves, ways) = if high.iter().all(|way| *way == 0) { (Moves::Low, low) } else if low.iter().all(|way| *way == 0) { (Moves::High, high.iter().map(|way| -way).collect()) } else { return None };
    let way: u64 = (*ways.last()?).try_into().ok()?;
    // Not in order: `at.wrapping_add(156)` of a `u8` passes the end on its way.
    (ways.is_sorted_by(|one, next| one < next) && way < APART_AT_MOST).then_some((moves, way))
}
