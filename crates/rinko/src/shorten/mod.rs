//! Makes a function's steps shorter before they become machine code: copies
//! small functions into it, and keeps the fields of a struct in registers.
//!
//! Needed because Rust is written in layers. A `for` loop over a `Vec` calls
//! ten functions for each item, and each takes a reference to a struct. None of
//! it is left in a release, and all of it in a debug build.
//!
//! How to read it: `circles` has the order in which functions are made. `fill`
//! puts the real types in, `copy_in` the functions that are called. Then the
//! others run in turns, until none finds anything: `separate` gives each value
//! a local, `once` looks through references, `merge` makes one local of two,
//! `split` gives each field a local, `ways` leaves out questions with a known
//! answer, `unused` steps that nobody needs, `same` works nothing out twice,
//! `ranges` knows which sums always fit, `choose` works a `bool` out without a
//! jump, and `jumps` puts the blocks in order. After that `loops` writes loops
//! out, only for the function's own machine code.
//!
//! What the program does stays the same to the letter: each panic comes where
//! it came, with the same text and the same place in the source.

mod choose;
mod circles;
mod copy_in;
mod fill;
mod intrinsic;
mod jumps;
mod locals;
mod loops;
mod merge;
mod once;
mod paths;
mod ranges;
mod same;
mod separate;
mod split;
mod types;
mod unused;
mod waits;
mod ways;

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use crate::code::{Bodies, number_of_constant, written};
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Convention, Inlining, Instance, Resolved, Signature, What, World, any_in};
use jumps::{Before, before_each};
pub use circles::{MadeShort, ReadSteps, circles};
pub(crate) use loops::{Unrolled, unrolled};
use circles::Unfinished;
use locals::{About, about_locals, count_again};
use split::HasParts;
use waits::Late;

/// A function's steps with everything in them known, ready for machine code.
#[derive(Clone, Debug)]
pub struct Short<'db> {
    pub steps: Steps<'db>,
    /// The functions that were copied in, also where nothing of one is left: an
    /// edit of it changes this one.
    pub copied: Vec<Instance<'db>>,
    /// What it called and dropped before others were copied in.
    pub uses: Box<[Instance<'db>]>,
    /// Those that it only calls because of the steps they have: too many, say.
    /// The same of a drop that does something, and of a constant that takes
    /// code to know.
    pub passed_over: Box<[Instance<'db>]>,
    weight: usize,
    /// Whether its steps can take the place of a call. Of a drop: whether it
    /// does nothing. Of a constant: whether one block makes its value.
    can_be_copied: bool,
    /// Whether a call of it may take long.
    pub waits: bool,
    /// Whether it is no Rust function to those that call it: a panic must not
    /// come out of it.
    is_foreign: bool,
    /// Whether an edit can change these steps while the program runs.
    is_live: bool,
    /// Whether it still has its steps (`without_steps`).
    pub is_whole: bool,
}

/// A function with more steps than this is called, and not copied.
const STEPS_AT_MOST: usize = 60;
/// The same for one with `#[inline]`, for a closure and what gets one, and for
/// one with `#[inline(always)]`.
const ASKED_STEPS_AT_MOST: usize = 120;
const CLOSURE_STEPS_AT_MOST: usize = 200;
const ALWAYS_STEPS_AT_MOST: usize = 400;
/// A function that has grown to so many steps gets only tiny ones copied in.
const GROWN_STEPS: usize = 4000;
const TINY_STEPS: usize = 8;
/// A constant with more steps than this is made once, and read from memory.
const CONSTANT_STEPS_AT_MOST: usize = 8;
/// A call is worth so many steps: what goes into registers and comes back.
const CALL_STEPS: usize = 5;
/// How often the parts take turns.
const TURNS_AT_MOST: usize = 24;
/// How many steps `ways` may copy in one function, and in how many turns: each
/// copy can show it another one, once around a loop at a time.
const COPIED_STEPS_AT_MOST: usize = 400;
const COPYING_TURNS_AT_MOST: usize = 12;

/// How many steps a function may have to be copied into others. `None`: it is
/// always called.
fn steps_to_copy<'db>(world: &World<'db>, instance: &Instance<'db>, is_compiled: bool) -> Option<usize> {
    match (instance.what, is_compiled) {
        (What::Function(id), _) => match (world.inlining(id), is_compiled) {
            (Inlining::Never, _) | (Inlining::Unsaid, true) => None,
            // Only where the closure is written can one call it: that is one
            // place in most cases.
            (Inlining::Unsaid, false) if instance.args.types().any(|ty| any_in(ty, &mut |part| matches!(part.kind(), TyKind::Closure(..)))) => Some(CLOSURE_STEPS_AT_MOST),
            (Inlining::Unsaid, false) => Some(STEPS_AT_MOST),
            (Inlining::Asked, _) => Some(ASKED_STEPS_AT_MOST),
            (Inlining::Always, _) => Some(ALWAYS_STEPS_AT_MOST),
        },
        (What::Closure(_), _) => Some(CLOSURE_STEPS_AT_MOST),
        (What::ClosureByValue(_) | What::CallThroughPointer(_) | What::Constructor(_) | What::Clone(_) | What::Derived { .. }, _) => Some(STEPS_AT_MOST),
        _ => None,
    }
}

impl<'db> Short<'db> {
    /// The same without its steps and its lists. `None`: others need them, to copy
    /// them.
    pub fn without_steps(&self) -> Option<Short<'db>> {
        if self.can_be_copied || !self.is_whole {
            return None;
        }
        let steps = Steps { locals: Vec::new(), param_count: 0, blocks: Vec::new(), flag_count: 0, closures: Vec::new(), cleanups: Vec::new(), copied: Vec::new() };
        Some(Short { steps, copied: Vec::new(), uses: Box::default(), passed_over: Box::default(), is_whole: false, ..*self })
    }

    /// Whether one that passed this function over might copy it now. With more steps than
    /// before it is still passed over.
    ///
    /// `before`: its steps when that one was made. `None`: it had none.
    pub fn is_new_to_copy(&self, before: Option<&Short<'db>>) -> bool {
        self.can_be_copied && before.is_none_or(|before| !before.can_be_copied || self.weight < before.weight)
    }
}

/// What machine code adds to the steps, by the function they were written in.
pub(crate) struct Checks {
    /// By `CopiedId`.
    functions: Vec<FunctionChecks>,
}

#[derive(Clone, Copy)]
struct FunctionChecks {
    is_for_overflow: bool,
    /// Its steps are Rinko's own (`written`): an index in them is never wrong.
    is_written: bool,
}

impl Checks {
    pub fn of<'db>(world: &World<'db>, instance: &Instance<'db>, copied: &[Copied<'db>]) -> Checks {
        let of = |instance: &Instance<'db>| FunctionChecks { is_for_overflow: world.checks_overflow(instance), is_written: instance.what.body().is_none() };
        Checks { functions: std::iter::once(instance).chain(copied.iter().map(|copied| &copied.instance)).map(of).collect() }
    }

    pub fn are_for_overflow(&self, span: Span) -> bool {
        self.functions[span.within.0 as usize].is_for_overflow
    }

    pub fn is_written(&self, span: Span) -> bool {
        self.functions[span.within.0 as usize].is_written
    }
}

/// One of those that take turns. `About` is right for the steps it gets.
type Job<'a, 'db> = &'a dyn Fn(&mut Steps<'db>, &mut Vec<About>, &Before) -> bool;

pub(crate) struct Shortener<'a, 'db> {
    pub world: &'a World<'db>,
    pub bodies: &'a dyn Bodies<'db>,
    /// Those that are being made, by this thread.
    unfinished: RefCell<FxHashMap<Instance<'db>, Unfinished<'db>>>,
    /// See `Short::passed_over`: of the function that is being made.
    passed_over: RefCell<Vec<Instance<'db>>>,
    has_parts: HasParts<'db>,
}

impl<'a, 'db> Shortener<'a, 'db> {
    pub fn new(world: &'a World<'db>, bodies: &'a dyn Bodies<'db>) -> Shortener<'a, 'db> {
        Shortener { world, bodies, unfinished: RefCell::default(), passed_over: RefCell::default(), has_parts: HasParts::default() }
    }

    /// The short steps of a function. `None`: it has none, or they are being
    /// made right now.
    pub fn short(&self, instance: Instance<'db>) -> Option<Arc<Short<'db>>> {
        if let Some(unfinished) = self.unfinished.borrow().get(&instance) {
            return unfinished.short.clone();
        }
        if !self.bodies.has_short(&instance) {
            self.make_with_all_it_needs(instance);
        }
        self.bodies.short(&instance).flatten()
    }

    /// The same without any other function copied in.
    pub fn alone(&self, instance: Instance<'db>) -> Result<Steps<'db>, Refusal> {
        let mut short: Short<'db> = self.begin(instance)?;
        self.settle(&mut short.steps, &instance);
        Ok(short.steps)
    }

    /// Reads a function's steps, and puts in what its type parameters stand
    /// for.
    fn begin(&self, instance: Instance<'db>) -> Result<Short<'db>, Refusal> {
        self.world.refuse_endless_type(&instance)?;
        let signature: Signature<'db> = self.world.signature(&instance)?;
        let mut steps: Steps<'db> = match instance.what.body() {
            Some(key) => {
                let built: Arc<Built<'db>> = self.bodies.built(key)?;
                let (steps, args) = own_steps(&instance, &built)?;
                fill::filled(self, instance, steps, args)?
            }
            None => fill::filled(self, instance, &written::steps(self.world, &instance)?, GenericArgs::empty())?,
        };
        jumps::tidy(&mut steps);
        let is_foreign: bool = !matches!(signature.convention, Convention::Rust | Convention::RustCall) || signature.is_variadic;
        let uses: Box<[Instance<'db>]> = self.uses(&steps).into_boxed_slice();
        Ok(Short { steps, copied: Vec::new(), uses, passed_over: Box::default(), weight: 0, can_be_copied: false, waits: false, is_foreign, is_live: waits::is_live(self.world, &instance), is_whole: true })
    }

    fn copy_and_settle(&self, short: &mut Short<'db>, instance: &Instance<'db>) {
        self.leave_out_drops(&mut short.steps);
        self.copy_calls(short);
        self.settle(&mut short.steps, instance);
        short.weight = weight(&short.steps);
        short.can_be_copied = self.can_be_copied(short, instance);
        // They are kept for as long as the project is open.
        short.steps.blocks.iter_mut().for_each(|block| block.steps.shrink_to_fit());
    }

    fn settle(&self, steps: &mut Steps<'db>, instance: &Instance<'db>) {
        let checks = Checks::of(self.world, instance, &steps.copied);
        let room: Cell<usize> = Cell::new(COPIED_STEPS_AT_MOST);
        // Each returns whether anything is different now.
        let jobs: [Job<'_, 'db>; 7] = [
            &|steps, about, before| separate::separate(steps, about, before),
            &|steps, about, _| once::look_through(self.world, steps, about),
            &|steps, about, _| unused::leave_out_unused(self.world, steps, &checks, about),
            &|steps, about, before| same::reuse(self.world, steps, &checks, about, before),
            &|steps, about, _| merge::merge(steps, about),
            &|steps, about, _| split::split(self.world, steps, about, &self.has_parts),
            &|steps, about, _| ways::follow(self.world, steps, about, &room),
        ];
        let last_jobs: [Job<'_, 'db>; 2] = [&|steps, about, _| ranges::leave_out_checks(self.world, steps, &checks, about), &|steps, about, _| choose::choose(self.world, steps, about)];
        jumps::tidy(steps);
        let mut about: Vec<About> = about_locals(steps);
        // How many of them in a row had nothing to do.
        let mut idle: usize = 0;
        let mut is_settled: bool = false;
        for turn in 0..TURNS_AT_MOST {
            if turn == COPYING_TURNS_AT_MOST {
                room.set(0);
            }
            let before: Before = before_each(steps);
            let mut run = |job: Job<'_, 'db>| {
                let has_changed: bool = job(steps, &mut about, &before);
                if has_changed {
                    count_again(steps, &mut about);
                }
                has_changed
            };
            for job in jobs {
                idle = if run(job) { 0 } else { idle + 1 };
                if idle >= jobs.len() {
                    break;
                }
            }
            if idle >= jobs.len() {
                if !last_jobs.into_iter().any(run) {
                    is_settled = true;
                    break;
                }
                idle = 0;
            }
            if jumps::tidy(steps) {
                count_again(steps, &mut about);
                idle = 0;
            }
        }
        debug_assert!(is_settled, "two of the jobs undo each other's work in `{}`", self.world.name(instance));
        jumps::leave_out_unnamed(steps);
    }

    // ---- which functions are copied

    fn copy_calls(&self, into: &mut Short<'db>) {
        let Short { steps, copied, is_live, .. } = into;
        let calls: Vec<(BlockId, Resolved<'db>)> = calls_to_copy(steps);
        // Some are only found to be late now, while all calls are still there.
        let mut late = Late::default();
        let calls = calls.into_iter().filter_map(|(at, resolved)| {
            if let Resolved::Made(instance) = &resolved
                && waits::is_live(self.world, instance)
                && self.is_late(&mut late, steps, at)
            {
                return None;
            }
            let (instance, short) = self.to_copy(&resolved)?;
            // An edit of it has to show at the next call.
            if short.is_live && self.is_late(&mut late, steps, at) {
                self.pass_over(instance);
                return None;
            }
            Some((at, instance, short))
        });
        let calls: Vec<(BlockId, Instance<'db>, Arc<Short<'db>>)> = calls.collect();
        if calls.is_empty() {
            return;
        }
        let about: Vec<About> = about_locals(steps);
        let mut weight: usize = weight(steps);
        for (at, instance, short) in calls {
            let is_too_much: bool = weight + short.weight > GROWN_STEPS && short.weight > TINY_STEPS;
            if is_too_much || !copy_in::copy_in(self.world, steps, &about, at, instance, &short) {
                self.pass_over(instance);
            } else {
                weight += short.weight;
                *is_live |= short.is_live;
                for one in std::iter::once(&instance).chain(&short.copied) {
                    if !copied.contains(one) {
                        copied.push(*one);
                    }
                }
            }
        }
    }

    /// Leaves out the drops that do nothing: of an iterator over numbers.
    fn leave_out_drops(&self, steps: &mut Steps<'db>) {
        for index in 0..steps.blocks.len() {
            let End::Drop { place, what: DropWhat::All, then, .. } = &steps.blocks[index].end else { continue };
            let does_nothing = |ty: Ty<'db>| {
                let drop: Instance<'db> = Instance::whole(What::Drop(ty));
                // Not in a circle: which one is made first says nothing there.
                let is_done: bool = !self.unfinished.borrow().contains_key(&drop);
                let short: Option<Arc<Short<'db>>> = is_done.then(|| self.short(drop)).flatten();
                let does_nothing: bool = short.is_some_and(|short| short.can_be_copied);
                if !does_nothing {
                    self.pass_over(drop);
                }
                does_nothing
            };
            if types::type_of_place(self.world, &steps.locals, place).is_some_and(does_nothing) {
                steps.blocks[index].end = End::Goto(*then);
            }
        }
    }

    // ---- constants

    /// The steps that make the constant's value, when they are one block that
    /// calls nothing.
    fn simple(&self, constant: &NamedConst<'db>) -> Option<Arc<Short<'db>>> {
        let constant: Instance<'db> = Instance::new(What::Const(constant.id), constant.args);
        let short: Option<Arc<Short<'db>>> = self.short(constant).filter(|short| short.can_be_copied);
        if short.is_none() {
            self.pass_over(constant);
        }
        short
    }

    /// The bits of a constant that is a number. `None`: it takes code to know.
    fn number_of(&self, constant: &NamedConst<'db>) -> Option<u128> {
        let instance: Instance<'db> = Instance::new(What::Const(constant.id), constant.args);
        number_of_constant(self.world, self.bodies, &instance).or_else(|| match self.simple(constant)?.steps.blocks[0].steps.as_slice() {
            [Step { kind: StepKind::Set { to, value: Value::Use(Operand::Constant(Constant::Bits { bits, .. })) }, .. }] if to.path.is_empty() => Some(*bits),
            _ => None,
        })
    }

    /// The parts of a small struct that is a constant, each with where it
    /// goes.
    fn parts_of(&self, constant: &NamedConst<'db>) -> Option<Vec<ConstantPart<'db>>> {
        let short: Arc<Short<'db>> = self.simple(constant)?;
        if short.steps.locals.len() > 1 || short.weight > CONSTANT_STEPS_AT_MOST {
            self.pass_over(Instance::new(What::Const(constant.id), constant.args));
            return None;
        }
        let part = |step: &Step<'db>| {
            let mut has_place: bool = false;
            visit::operands_of_step(&mut step.kind.clone(), &mut |operand| has_place |= !matches!(operand, Operand::Constant(_)));
            match &step.kind {
                StepKind::Set { to, value: value @ (Value::Use(_) | Value::Aggregate { .. }) } if !has_place => Some((to.path.to_vec(), value.clone())),
                _ => None,
            }
        };
        short.steps.blocks[0].steps.iter().map(part).collect()
    }

    /// The steps to copy instead of the call. `None`: it stays a call.
    fn to_copy(&self, resolved: &Resolved<'db>) -> Option<(Instance<'db>, Arc<Short<'db>>)> {
        let instance: Instance<'db> = self.can_copy(resolved)?;
        let short: Option<Arc<Short<'db>>> = self.short(instance).filter(|short| short.can_be_copied);
        if short.is_none() {
            self.pass_over(instance);
            if matches!(resolved, Resolved::Compiled { .. }) {
                // rustc made its code.
                self.bodies.forget_steps(&instance);
            }
        }
        Some((instance, short?))
    }

    /// The function that is called, if one like it can be copied.
    fn can_copy(&self, resolved: &Resolved<'db>) -> Option<Instance<'db>> {
        let (instance, is_compiled): (Instance<'db>, bool) = match resolved {
            Resolved::Made(instance) => (*instance, false),
            Resolved::Compiled { instance, .. } => (*instance, true),
            _ => return None,
        };
        steps_to_copy(self.world, &instance, is_compiled).map(|_| instance)
    }

    fn can_be_copied(&self, short: &Short<'db>, instance: &Instance<'db>) -> bool {
        let blocks: &[Block<'db>] = &short.steps.blocks;
        match instance.what {
            What::Drop(_) => !short.is_live && matches!(blocks, [Block { steps, end: End::Return, .. }] if steps.is_empty()),
            What::Const(_) => matches!(blocks, [Block { end: End::Return, .. }]),
            _ => !short.is_foreign && steps_to_copy(self.world, instance, false).is_some_and(|most| short.weight <= most) && !blocks.iter().any(|block| matches!(block.end, End::Refused(_))),
        }
    }

    fn pass_over(&self, instance: Instance<'db>) {
        let mut all = self.passed_over.borrow_mut();
        if !all.contains(&instance) {
            all.push(instance);
        }
    }
}

fn calls_to_copy<'db>(steps: &Steps<'db>) -> Vec<(BlockId, Resolved<'db>)> {
    let call = |(at, block): (u32, &Block<'db>)| match &block.end {
        End::Call(Call { what: Callee::Known(resolved), then: Some(_), .. }) => Some((BlockId(at), Resolved::clone(resolved))),
        _ => None,
    };
    (0..).zip(&steps.blocks).filter_map(call).collect()
}

/// Where in a constant it goes, and what it is.
type ConstantPart<'db> = (Vec<Part<'db>>, Value<'db>);

/// How much code it makes, about.
fn weight(steps: &Steps<'_>) -> usize {
    let of_block = |block: &Block<'_>| {
        let of_end: usize = match &block.end {
            End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => 0,
            End::Switch { targets, .. } => targets.len(),
            End::Drop { .. } => CALL_STEPS,
            End::Call(call) => CALL_STEPS + call.args.len(),
        };
        block.steps.len() + of_end
    };
    steps.blocks.iter().map(of_block).sum()
}

/// The steps of an instance, and what the type parameters in them stand for.
pub(crate) fn own_steps<'a, 'db>(instance: &Instance<'db>, built: &'a Built<'db>) -> Result<(&'a Steps<'db>, GenericArgs<'db>), Refusal> {
    match (instance.what, &built.coroutine) {
        (What::Promoted { index, .. }, _) => {
            let steps: &Steps<'db> = built.promoted.get(index as usize).ok_or_else(|| Refusal::anywhere("a borrowed constant that is not there"))?;
            Ok((steps, instance.args))
        }
        // Its steps name the parameters of the function around the block.
        (What::Drop(ty), Some(coroutine)) => match ty.kind() {
            TyKind::Coroutine(_, args) => Ok((&coroutine.at_drop, args)),
            _ => Ok((&coroutine.at_drop, instance.args)),
        },
        _ => Ok((&built.steps, instance.args)),
    }
}
