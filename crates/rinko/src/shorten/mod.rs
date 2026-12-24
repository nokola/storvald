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
//! and `jumps` puts the blocks in order.
//!
//! What the program does stays the same to the letter: each panic comes where
//! it came, with the same text and the same place in the source.

mod copy_in;
mod fill;
mod intrinsic;
mod jumps;
mod locals;
mod merge;
mod once;
mod paths;
mod separate;
mod split;
mod types;
mod unused;
mod visit;
mod waits;
mod ways;

use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::code::{Bodies, number_of_constant, written};
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Convention, Inlining, Instance, Resolved, What, World};
use locals::{About, about_locals};
use separate::Separated;
use waits::Late;

/// A function's steps with everything in them known, ready for machine code.
#[derive(Clone, Debug)]
pub struct Short<'db> {
    pub steps: Steps<'db>,
    /// The functions that were copied in, also where nothing of one is left: an
    /// edit of it changes this one.
    pub copied: Vec<Instance<'db>>,
    weight: usize,
    /// Whether a call of it may take long, once somebody asked.
    waits: OnceLock<bool>,
    /// Whether an edit can change these steps while the program runs.
    is_live: bool,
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
const TURNS_AT_MOST: usize = 12;
/// How many steps `ways` may copy in one function.
const COPIED_STEPS_AT_MOST: usize = 400;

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

pub(crate) struct Shortener<'a, 'db> {
    pub world: &'a World<'db>,
    pub bodies: &'a dyn Bodies<'db>,
    /// The functions whose steps are being made, each called by the one
    /// before.
    open: RefCell<Vec<Instance<'db>>>,
}

impl<'a, 'db> Shortener<'a, 'db> {
    pub fn new(world: &'a World<'db>, bodies: &'a dyn Bodies<'db>) -> Shortener<'a, 'db> {
        Shortener { world, bodies, open: RefCell::default() }
    }

    /// `from`: the function's steps as `build` or `written` has them. `args`:
    /// what the type parameters in them stand for. `copies`: whether other
    /// functions may be copied in.
    pub fn short(&self, instance: Instance<'db>, from: &Steps<'db>, args: GenericArgs<'db>, copies: bool) -> Result<Short<'db>, Refusal> {
        let mut steps: Steps<'db> = fill::filled(self, instance, from, args)?;
        jumps::tidy(&mut steps);
        let mut short = Short { steps, copied: Vec::new(), weight: 0, waits: OnceLock::new(), is_live: waits::is_live(self.world, &instance) };
        if copies {
            self.open.borrow_mut().push(instance);
            self.copy_calls(&mut short);
            self.leave_out_drops(&mut short.steps);
            self.open.borrow_mut().pop();
        }
        self.settle(&mut short.steps, &instance);
        short.weight = weight(&short.steps);
        Ok(short)
    }

    fn settle(&self, steps: &mut Steps<'db>, instance: &Instance<'db>) {
        let checks = Checks::of(self.world, instance, &steps.scopes);
        let mut room: usize = COPIED_STEPS_AT_MOST;
        jumps::tidy(steps);
        for _ in 0..TURNS_AT_MOST {
            let Separated { mut has_changed, may_be_unset } = separate::separate(steps);
            has_changed |= once::look_through(self.world, steps, &may_be_unset);
            has_changed |= unused::leave_out_unused(self.world, steps, &checks);
            has_changed |= merge::merge(self.world, steps, &may_be_unset);
            has_changed |= split::split(self.world, steps);
            has_changed |= ways::follow(self.world, steps, &mut room);
            if !has_changed {
                break;
            }
            jumps::tidy(steps);
        }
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
            (!short.is_live || !self.is_late(&mut late, steps, at)).then_some((at, instance, short))
        });
        let calls: Vec<(BlockId, Instance<'db>, Arc<Short<'db>>)> = calls.collect();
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
        let (instance, is_compiled): (Instance<'db>, bool) = match resolved {
            Resolved::Made(instance) => (*instance, false),
            Resolved::Compiled { instance, .. } => (*instance, true),
            _ => return None,
        };
        let at_most: usize = match (instance.what, is_compiled) {
            (What::Function(id), _) => match (self.world.inlining(id), is_compiled) {
                (Inlining::Never, _) | (Inlining::Unsaid, true) => return None,
                (Inlining::Unsaid, false) => STEPS_AT_MOST,
                (Inlining::Asked, _) => ASKED_STEPS_AT_MOST,
                (Inlining::Always, _) => ALWAYS_STEPS_AT_MOST,
            },
            (What::Closure(_), _) => CLOSURE_STEPS_AT_MOST,
            (What::ClosureByValue(_) | What::CallThroughPointer(_) | What::Constructor(_) | What::Clone(_) | What::Derived { .. }, _) => STEPS_AT_MOST,
            _ => return None,
        };
        let short: Arc<Short<'db>> = self.known(instance)?;
        let is_right: bool = short.weight <= at_most && !short.steps.blocks.iter().any(|block| matches!(block.end, End::Refused(_)));
        is_right.then_some((instance, short))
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
        let short: Option<Arc<Short<'db>>> = self.short_of(instance).map(Arc::new);
        self.bodies.keep_short(instance, &short);
        short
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
