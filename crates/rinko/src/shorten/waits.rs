//! Which functions may take long: they wait for a key, for the next frame, for
//! another thread.
//!
//! Needed because an edit has to show at the next call. `main` may be in its
//! loop all day, and would go on with the steps of the old `draw` when it had
//! them copied in. A call by name gets the new ones.

use std::sync::Arc;

use base_db::{CrateOrigin, LangCrateOrigin};
use hir_def::{HasModule, ItemContainerId, Lookup};
use rustc_hash::FxHashMap;

use super::{Short, Shortener, visit};
use crate::code::Bodies;
use crate::steps::*;
use crate::world::{Instance, Resolved, What, World};

/// Modules of `std` whose functions wait for nothing.
const QUICK_MODULES: [&str; 10] = ["alloc", "ascii", "collections", "error", "ffi", "hash", "num", "path", "random", "time"];

/// What functions of an `extern` block that wait for nothing start with: they
/// ask for memory, copy it, or calculate.
const QUICK_FOREIGN: [&str; 22] = [
    "__rust_", "rinko_alloc", "rinko_dealloc", "rinko_realloc", "mem", "strlen", "llvm.", "acos", "asin", "atan", "cbrt", "cos", "erf", "exp", "fdim", "fmod", "hypot", "ldexp", "log", "pow", "sin", "tan",
];

/// Whether a call may take long.
enum Waits<'db> {
    Yes,
    No,
    /// When this function does.
    As(Instance<'db>),
}

fn waits<'db>(world: &World<'db>, call: &Call<'db>) -> Waits<'db> {
    let Callee::Known(resolved) = &call.what else { return Waits::Yes };
    let does: bool = match &**resolved {
        Resolved::Made(instance) => return Waits::As(*instance),
        Resolved::Nothing => false,
        Resolved::ThroughTable { .. } => true,
        // It runs a function that it gets the address of.
        Resolved::Intrinsic { name, .. } => name == "catch_unwind",
        Resolved::Foreign { name, .. } => !QUICK_FOREIGN.iter().any(|start| name.starts_with(start)),
        Resolved::Compiled { instance, .. } => !is_quick(world, instance),
    };
    if does { Waits::Yes } else { Waits::No }
}

fn calls<'a, 'db>(steps: &'a Steps<'db>) -> impl Iterator<Item = &'a Call<'db>> {
    steps.blocks.iter().filter_map(|block| match &block.end {
        End::Call(call) => Some(call),
        _ => None,
    })
}

/// The blocks of a function that it may get to late: after it has been running
/// for long, or never to come back.
///
/// Worked out in two parts. The first looks at the function alone, and is
/// enough for a loop that prints or sleeps. The second looks into all that it
/// calls.
#[derive(Default)]
pub(super) struct Late {
    by_itself: Option<Vec<bool>>,
    with_calls: Option<Vec<bool>>,
}

impl<'db> Shortener<'_, 'db> {
    pub(super) fn is_late(&self, late: &mut Late, steps: &mut Steps<'db>, block: BlockId) -> bool {
        let index: usize = block.0 as usize;
        if late.by_itself.get_or_insert_with(|| late_blocks(steps, |call| matches!(waits(self.world, call), Waits::Yes)))[index] {
            return true;
        }
        late.with_calls.get_or_insert_with(|| {
            late_blocks(steps, |call| match waits(self.world, call) {
                Waits::Yes => true,
                Waits::No => false,
                Waits::As(instance) => self.function_waits(instance),
            })
        })[index]
    }

    fn function_waits(&self, instance: Instance<'db>) -> bool {
        let mut look = Look::default();
        let waits: bool = self.finds_wait(instance, &mut look);
        if !waits && !look.has_open {
            look.seen.values().for_each(|short| _ = short.waits.set(false));
        }
        waits
    }

    /// Whether a way leads from the function to a call that may take long.
    fn finds_wait(&self, instance: Instance<'db>, look: &mut Look<'db>) -> bool {
        let Some(short) = self.known(instance) else {
            // One that calls itself does not wait for that alone.
            let is_open: bool = self.is_open(&instance);
            look.has_open |= is_open;
            return !is_open;
        };
        if let Some(known) = short.waits.get() {
            return *known;
        }
        if look.seen.insert(instance, short.clone()).is_some() {
            return false;
        }
        let waits: bool = calls(&short.steps).any(|call| match waits(self.world, call) {
            Waits::Yes => true,
            Waits::No => false,
            Waits::As(inner) => self.finds_wait(inner, look),
        });
        if waits {
            _ = short.waits.set(true);
        }
        waits
    }
}

/// A search for a call that may take long.
#[derive(Default)]
struct Look<'db> {
    seen: FxHashMap<Instance<'db>, Arc<Short<'db>>>,
    /// Whether a function that is still being made is on the way: it may get
    /// such a call yet.
    has_open: bool,
}

/// Whether a call of this function may take long.
pub fn may_wait<'db>(world: &World<'db>, bodies: &dyn Bodies<'db>, instance: Instance<'db>) -> bool {
    Shortener::new(world, bodies).function_waits(instance)
}

impl<'db> Short<'db> {
    /// What `may_wait` said, if the steps of another function depend on it.
    pub fn waited(&self) -> Option<bool> {
        self.waits.get().copied()
    }

    pub fn calls(&self, instance: &Instance<'db>) -> bool {
        calls(&self.steps).any(|call| matches!(&call.what, Callee::Known(resolved) if matches!(&**resolved, Resolved::Made(to) if to == instance)))
    }
}

/// Whether a function that rustc compiled is known to wait for nothing.
fn is_quick<'db>(world: &World<'db>, instance: &Instance<'db>) -> bool {
    let What::Function(id) = instance.what else { return false };
    match id.krate(world.db).data(world.db).origin {
        CrateOrigin::Lang(LangCrateOrigin::Core | LangCrateOrigin::Alloc) => true,
        CrateOrigin::Lang(LangCrateOrigin::Std) => {
            let mut module = match id.lookup(world.db).container {
                ItemContainerId::ModuleId(module) => module,
                ItemContainerId::ImplId(within) => within.module(world.db),
                ItemContainerId::TraitId(within) => within.module(world.db),
                ItemContainerId::ExternBlockId(_) => return false,
            };
            // The one right below the crate says what it is about.
            while let Some(parent) = module.containing_module(world.db)
                && parent.containing_module(world.db).is_some()
            {
                module = parent;
            }
            module.name(world.db).is_some_and(|name| QUICK_MODULES.contains(&name.as_str()))
        }
        _ => false,
    }
}

/// By `BlockId`. `waits`: whether a call may take long.
fn late_blocks<'db>(steps: &mut Steps<'db>, waits: impl Fn(&Call<'db>) -> bool) -> Vec<bool> {
    let waits: Vec<bool> = steps.blocks.iter().map(|block| matches!(&block.end, End::Call(call) if waits(call))).collect();
    let next: Vec<Vec<usize>> = steps
        .blocks
        .iter_mut()
        .map(|block| {
            let mut next: Vec<usize> = Vec::new();
            visit::targets(&mut block.end, |to| next.push(to.0 as usize));
            next
        })
        .collect();
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); next.len()];
    next.iter().enumerate().for_each(|(from, next)| next.iter().for_each(|to| before[*to].push(from)));
    let after_waiting: Vec<bool> = reached(&next, (0..next.len()).filter(|from| waits[*from]).flat_map(|from| next[from].iter().copied()).collect());
    let returns: Vec<usize> = (0..next.len()).filter(|index| matches!(steps.blocks[*index].end, End::Return)).collect();
    let comes_back: Vec<bool> = reached(&before, returns);
    after_waiting.into_iter().zip(comes_back).map(|(is_after, comes_back)| is_after || !comes_back).collect()
}

/// Everything that a way leads to from one of `start`.
fn reached(next: &[Vec<usize>], start: Vec<usize>) -> Vec<bool> {
    let mut is_reached: Vec<bool> = vec![false; next.len()];
    let mut left: Vec<usize> = start;
    while let Some(index) = left.pop() {
        if !std::mem::replace(&mut is_reached[index], true) {
            left.extend(&next[index]);
        }
    }
    is_reached
}

/// Whether an edit can change the function's own steps while the program runs.
pub(super) fn is_live<'db>(world: &World<'db>, instance: &Instance<'db>) -> bool {
    instance.what.body().is_some() && world.crate_of(instance).is_some_and(|krate| world.is_live(krate))
}
