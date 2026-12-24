//! Makes a function's steps shorter before they become machine code: copies
//! small functions into it, and keeps the fields of a struct in registers.
//!
//! Needed because Rust is written in layers. A `for` loop over a `Vec` calls
//! ten functions for each item, and each takes a reference to a struct. None of
//! it is left in a release, and all of it in a debug build.
//!
//! How to read it: `fill` puts the real types in, `copy_in` the functions that
//! are called. Then the others run in turns, until none finds anything:
//! `separate` gives each value a local, `once` looks through references,
//! `merge` makes one local of two, `split` gives each field a local, `ways`
//! leaves out questions with a known answer, `unused` steps that nobody needs,
//! `same` works nothing out twice, `ranges` knows which sums always fit,
//! `choose` works a `bool` out without a jump, and `jumps` puts the blocks in
//! order.
//!
//! What the program does stays the same to the letter: each panic comes where
//! it came, with the same text and the same place in the source.

mod choose;
mod copy_in;
mod fill;
mod intrinsic;
mod jumps;
mod locals;
mod merge;
mod once;
mod paths;
mod ranges;
mod same;
mod separate;
mod split;
mod types;
mod unused;
mod visit;
mod waits;
mod ways;

use std::cell::{Cell, RefCell};
use std::sync::{Arc, OnceLock};

use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::code::{Bodies, number_of_constant, written};
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Convention, Inlining, Instance, Resolved, What, World};
use jumps::{Before, before_each};
use locals::{About, about_locals, count_again};
use split::HasParts;
use waits::Late;
pub use waits::may_wait;

/// A function's steps with everything in them known, ready for machine code.
#[derive(Clone, Debug)]
pub struct Short<'db> {
    pub steps: Steps<'db>,
    /// The functions that were copied in, also where nothing of one is left: an
    /// edit of it changes this one.
    pub copied: Vec<Instance<'db>>,
    weight: usize,
    /// Whether a call of it may take long, once the steps of another function
    /// depended on it.
    waits: Arc<OnceLock<bool>>,
    /// Whether an edit can change these steps while the program runs.
    is_live: bool,
    /// Whether `steps` are all there are, and not `only_calls`.
    pub is_whole: bool,
}

/// A function with more steps than this is called, and not copied.
const STEPS_AT_MOST: usize = 60;
/// The same for one with `#[inline]`, for a closure and for one with
/// `#[inline(always)]`.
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
/// How many functions, each called by the one before, are looked into.
const DEPTH_AT_MOST: usize = 200;
/// How often the parts take turns.
const TURNS_AT_MOST: usize = 24;
/// How many steps `ways` may copy in one function, and in how many turns: each
/// copy can show it another one, once around a loop at a time.
const COPIED_STEPS_AT_MOST: usize = 400;
const COPYING_TURNS_AT_MOST: usize = 12;

/// How many steps a function may have to be copied into others. `None`: it is
/// always called.
fn steps_to_copy(world: &World<'_>, what: What<'_>, is_compiled: bool) -> Option<usize> {
    match (what, is_compiled) {
        (What::Function(id), _) => match (world.inlining(id), is_compiled) {
            (Inlining::Never, _) | (Inlining::Unsaid, true) => None,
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
    /// What the functions that call this one want to know of it: which others it
    /// calls (`waits`). `None`: they need all of its steps, to copy them or to
    /// look into them.
    pub fn only_calls(&self, world: &World<'db>, instance: &Instance<'db>) -> Option<Short<'db>> {
        let is_looked_into: bool = matches!(instance.what, What::Const(_) | What::Drop(_));
        if is_looked_into || !self.is_whole || self.weight <= steps_to_copy(world, instance.what, false).unwrap_or(0) {
            return None;
        }
        let calls = self.steps.blocks.iter().filter(|block| matches!(block.end, End::Call(_)));
        let blocks: Vec<Block<'db>> = calls.map(|block| Block { steps: Vec::new(), end: block.end.clone(), end_span: block.end_span, end_at_panic: None }).collect();
        let steps = Steps { locals: Vec::new(), param_count: 0, blocks, flag_count: 0, closures: Vec::new(), cleanups: Vec::new(), scopes: Vec::new() };
        Some(Short { steps, copied: Vec::new(), weight: self.weight, waits: self.waits.clone(), is_live: self.is_live, is_whole: false })
    }
}

/// What machine code adds to the steps of each scope.
pub(crate) struct Checks {
    /// By `ScopeId`.
    scopes: Vec<ScopeChecks>,
}

#[derive(Clone, Copy)]
struct ScopeChecks {
    is_for_overflow: bool,
    /// Its steps are Rinko's own (`written`): an index in them is never wrong.
    is_written: bool,
}

impl Checks {
    pub fn of<'db>(world: &World<'db>, instance: &Instance<'db>, scopes: &[Scope<'db>]) -> Checks {
        let of = |instance: &Instance<'db>| ScopeChecks { is_for_overflow: world.checks_overflow(instance), is_written: instance.what.body().is_none() };
        Checks { scopes: std::iter::once(instance).chain(scopes.iter().map(|scope| &scope.instance)).map(of).collect() }
    }

    pub fn are_for_overflow(&self, span: Span) -> bool {
        self.scopes[span.scope.0 as usize].is_for_overflow
    }

    pub fn is_written(&self, span: Span) -> bool {
        self.scopes[span.scope.0 as usize].is_written
    }
}

/// One of those that take turns. `About` is right for the steps it gets.
type Job<'a, 'db> = &'a dyn Fn(&mut Steps<'db>, &mut Vec<About>, &Before) -> bool;

pub(crate) struct Shortener<'a, 'db> {
    pub world: &'a World<'db>,
    pub bodies: &'a dyn Bodies<'db>,
    /// The functions whose steps are being made, each called by the one
    /// before.
    open: RefCell<Vec<Instance<'db>>>,
    has_parts: HasParts<'db>,
}

impl<'a, 'db> Shortener<'a, 'db> {
    pub fn new(world: &'a World<'db>, bodies: &'a dyn Bodies<'db>) -> Shortener<'a, 'db> {
        Shortener { world, bodies, open: RefCell::default(), has_parts: HasParts::default() }
    }

    /// `from`: the function's steps as `build` or `written` has them. `args`:
    /// what the type parameters in them stand for. `copies`: whether other
    /// functions may be copied in.
    pub fn short(&self, instance: Instance<'db>, from: &Steps<'db>, args: GenericArgs<'db>, copies: bool) -> Result<Short<'db>, Refusal> {
        let mut steps: Steps<'db> = fill::filled(self, instance, from, args)?;
        jumps::tidy(&mut steps);
        let mut short = Short { steps, copied: Vec::new(), weight: 0, waits: Arc::default(), is_live: waits::is_live(self.world, &instance), is_whole: true };
        if copies {
            self.open.borrow_mut().push(instance);
            self.copy_calls(&mut short);
            self.leave_out_drops(&mut short.steps);
            self.open.borrow_mut().pop();
        }
        self.settle(&mut short.steps, &instance);
        short.weight = weight(&short.steps);
        // They are kept for as long as the project is open.
        short.steps.blocks.iter_mut().for_each(|block| block.steps.shrink_to_fit());
        Ok(short)
    }

    fn settle(&self, steps: &mut Steps<'db>, instance: &Instance<'db>) {
        let checks = Checks::of(self.world, instance, &steps.scopes);
        let room: Cell<usize> = Cell::new(COPIED_STEPS_AT_MOST);
        // Each returns whether anything is different now.
        let jobs: [Job<'_, 'db>; 7] = [
            &|steps, about, before| separate::separate(steps, about, before),
            &|steps, about, _| once::look_through(self.world, steps, about),
            &|steps, about, _| unused::leave_out_unused(self.world, steps, &checks, about),
            &|steps, about, before| same::reuse(self.world, steps, &checks, about, before),
            &|steps, about, _| merge::merge(self.world, steps, about),
            &|steps, about, _| split::split(self.world, steps, about, &self.has_parts),
            &|steps, about, _| ways::follow(self.world, steps, about, &room),
        ];
        let last_jobs: [Job<'_, 'db>; 2] = [&|steps, about, _| ranges::leave_out_checks(self.world, steps, &checks, about), &|steps, _, _| choose::choose(self.world, steps)];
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
        // First those that no other thread has begun with. Once they are done,
        // the others may be there too.
        for (_, resolved) in &calls {
            if let Some((instance, _)) = self.can_copy(resolved)
                && self.bodies.is_first_at_short(&instance)
            {
                self.known(instance);
            }
        }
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
            (!short.is_live || !self.is_late(&mut late, steps, at)).then_some((at, instance, short))
        });
        let calls: Vec<(BlockId, Instance<'db>, Arc<Short<'db>>)> = calls.collect();
        if calls.is_empty() {
            return;
        }
        let about: Vec<About> = about_locals(steps);
        let mut weight: usize = weight(steps);
        for (at, instance, short) in calls {
            if weight + short.weight > GROWN_STEPS && short.weight > TINY_STEPS {
                continue;
            }
            if copy_in::copy_in(self.world, steps, &about, at, instance, &short) {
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
                let short: Option<Arc<Short<'db>>> = self.known(Instance::whole(What::Drop(ty)));
                short.is_some_and(|short| !short.is_live && matches!(short.steps.blocks.as_slice(), [Block { steps, end: End::Return, .. }] if steps.is_empty()))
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
        let short: Arc<Short<'db>> = self.known(Instance::new(What::Const(constant.id), constant.args))?;
        matches!(short.steps.blocks.as_slice(), [Block { end: End::Return, .. }]).then_some(short)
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
        let (instance, at_most): (Instance<'db>, usize) = self.can_copy(resolved)?;
        let short: Arc<Short<'db>> = self.known(instance)?;
        if matches!(resolved, Resolved::Compiled { .. }) {
            // rustc made its code.
            self.bodies.forget_steps(&instance);
        }
        let is_right: bool = short.weight <= at_most && !short.steps.blocks.iter().any(|block| matches!(block.end, End::Refused(_)));
        is_right.then_some((instance, short))
    }

    /// With how many steps it may have.
    fn can_copy(&self, resolved: &Resolved<'db>) -> Option<(Instance<'db>, usize)> {
        let (instance, is_compiled): (Instance<'db>, bool) = match resolved {
            Resolved::Made(instance) => (*instance, false),
            Resolved::Compiled { instance, .. } => (*instance, true),
            _ => return None,
        };
        Some((instance, steps_to_copy(self.world, instance.what, is_compiled)?))
    }

    /// The short steps of a function that something calls. `None`: they can't
    /// be made, or are being made right now.
    fn known(&self, instance: Instance<'db>) -> Option<Arc<Short<'db>>> {
        if let Some(known) = self.bodies.short(&instance) {
            return known;
        }
        if self.open.borrow().len() > DEPTH_AT_MOST || self.is_open(&instance) {
            return None;
        }
        self.bodies.make_short(instance, &mut || self.short_of(instance))
    }

    fn is_open(&self, instance: &Instance<'db>) -> bool {
        self.open.borrow().contains(instance)
    }

    fn short_of(&self, instance: Instance<'db>) -> Option<Short<'db>> {
        let signature = self.world.signature(&instance).ok()?;
        if !matches!(signature.convention, Convention::Rust | Convention::RustCall) || signature.is_variadic {
            return None;
        }
        match instance.what.body() {
            Some(key) => {
                let built: Arc<Built<'db>> = self.bodies.built(key)?;
                let (steps, args) = own_steps(&instance, &built).ok()?;
                self.short(instance, steps, args, true).ok()
            }
            None => self.short(instance, &written::steps(self.world, &instance).ok()?, GenericArgs::empty(), true).ok(),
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
