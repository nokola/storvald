//! Which locals of an `async` block a future keeps while it waits, and which
//! of them can share their memory.
//!
//! Follows `coroutine/layout.rs` of rustc_mir_transform (MIT or Apache-2.0).
//! It keeps a little more: a borrowed local for as long as its scope is open.

use rustc_index::bit_set::DenseBitSet;

use super::Made;
use super::coroutines::Wait;
use super::scopes::ScopeId;
use crate::steps::visit::{Access, for_each_target, places_of_cleanup, places_of_end, places_of_step};
use crate::steps::*;

/// The locals that are kept, and where. Numbers are indexes into `locals`.
pub struct KeptLocals {
    pub locals: Vec<LocalId>,
    pub at_waits: Vec<Vec<u32>>,
    pub together: Vec<(u32, u32)>,
}

type Set = DenseBitSet<usize>;

/// What a step or a block's end does to locals. The reads come first.
#[derive(Default)]
struct Touched {
    reads: Vec<LocalId>,
    /// `true`: all of the local, so what it had before is gone.
    writes: Vec<(LocalId, bool)>,
}

/// `never`: locals that each call sets anew. `flags`: by flag, the local that
/// is a copy of it.
pub fn find_kept(made: &mut Made<'_>, never: &[LocalId], flags: &[LocalId]) -> KeptLocals {
    let count: usize = made.locals.len();
    let mut borrowed: Set = DenseBitSet::new_empty(count);
    let touched: Vec<Vec<Touched>> = touched_by_blocks(made, flags, &mut borrowed);
    let live_after: Vec<Set> = live_after_blocks(made, &touched);

    let mut kept: Set = DenseBitSet::new_empty(count);
    let mut at_waits: Vec<Vec<usize>> = Vec::with_capacity(made.waits.len());
    for wait in &made.waits {
        let mut here: Set = live_after[wait.block.0 as usize].clone();
        for local in borrowed.iter().filter(|&local| is_there(made, local, wait)) {
            here.insert(local);
        }
        never.iter().for_each(|local| _ = here.remove(local.0 as usize));
        kept.union(&here);
        at_waits.push(here.iter().collect());
    }
    let locals: Vec<usize> = kept.iter().collect();
    let number_of = |local: usize| locals.binary_search(&local).expect("every wait's locals are in the list") as u32;
    KeptLocals {
        at_waits: at_waits.iter().map(|here| here.iter().map(|&local| number_of(local)).collect()).collect(),
        together: find_together(made, &locals, &touched, &live_after),
        locals: locals.iter().map(|&local| LocalId(local as u32)).collect(),
    }
}

/// Whether a reference to the local may still be in use while it waits.
fn is_there(made: &Made<'_>, local: usize, wait: &Wait) -> bool {
    local < wait.locals as usize && made.scopes.is_inside(wait.scope, made.homes[local])
}

fn touched_by_blocks(made: &mut Made<'_>, flags: &[LocalId], borrowed: &mut Set) -> Vec<Vec<Touched>> {
    let mut all: Vec<Vec<Touched>> = Vec::with_capacity(made.blocks.len());
    let Made { blocks, cleanups, .. } = made;
    for block in blocks {
        let mut touched: Vec<Touched> = Vec::with_capacity(block.steps.len() + 1);
        for step in &mut block.steps {
            let mut now = Touched::default();
            now.add_cleanups(cleanups, step.at_panic, flags);
            places_of_step(&mut step.kind, &mut |place, access| now.add(place, access, borrowed));
            touched.push(now);
        }
        let mut now = Touched::default();
        now.add_cleanups(cleanups, block.end_at_panic, flags);
        if let Some(end) = &mut block.end {
            if let End::Drop { flag: Some(flag), .. } = end {
                now.reads.push(flags[flag.0 as usize]);
            }
            places_of_end(end, &mut |place, access| now.add(place, access, borrowed));
        }
        touched.push(now);
        all.push(touched);
    }
    all
}

impl Touched {
    fn add(&mut self, place: &Place<'_>, access: Access, borrowed: &mut Set) {
        for part in &place.path {
            if let Part::Index(index) = part {
                self.reads.push(*index);
            }
        }
        let is_behind_pointer: bool = place.path.contains(&Part::Deref);
        match access {
            Access::Write if !is_behind_pointer => return self.writes.push((place.local, place.path.is_empty())),
            Access::Address if !is_behind_pointer => _ = borrowed.insert(place.local.0 as usize),
            _ => {}
        }
        self.reads.push(place.local);
    }

    fn add_cleanups(&mut self, all: &mut [Cleanup<'_>], mut next: Option<CleanupId>, flags: &[LocalId]) {
        while let Some(id) = next {
            let cleanup: &mut Cleanup<'_> = &mut all[id.0 as usize];
            // Its parts are written into it right before it is dropped.
            let has_parts: bool = !cleanup.parts.is_empty();
            places_of_cleanup(cleanup, &mut |place, access| if !(has_parts && access == Access::AtPanic) { self.reads.push(place.local) });
            self.reads.extend(cleanup.flag.map(|flag| flags[flag.0 as usize]));
            next = cleanup.then;
        }
    }

    /// From the locals that are needed after it to those needed before it.
    fn go_back(&self, live: &mut Set) {
        for &(local, is_whole) in &self.writes {
            if is_whole {
                live.remove(local.0 as usize);
            }
        }
        self.reads.iter().for_each(|local| _ = live.insert(local.0 as usize));
    }
}

/// By block, the locals that something after it reads.
fn live_after_blocks(made: &Made<'_>, touched: &[Vec<Touched>]) -> Vec<Set> {
    let count: usize = made.blocks.len();
    let mut before: Vec<Set> = vec![DenseBitSet::new_empty(made.locals.len()); count];
    let mut after: Vec<Set> = before.clone();
    let mut is_new: bool = true;
    while std::mem::take(&mut is_new) {
        for block in (0..count).rev() {
            let Some(end) = &made.blocks[block].end else { continue };
            for_each_target(end, |to| _ = after[block].union(&before[to.0 as usize]));
            let mut live: Set = after[block].clone();
            touched[block].iter().rev().for_each(|now| now.go_back(&mut live));
            is_new |= before[block].union(&live);
        }
    }
    after
}

/// The pairs that must not share memory: one has a value that is still needed
/// while the other one gets its own.
fn find_together(made: &Made<'_>, locals: &[usize], touched: &[Vec<Touched>], live_after: &[Set]) -> Vec<(u32, u32)> {
    let mut found: Vec<(u32, u32)> = Vec::new();
    let mut add = |one: usize, other: usize| {
        if let (Ok(one), Ok(other)) = (locals.binary_search(&one), locals.binary_search(&other))
            && one != other
        {
            found.push((one.min(other) as u32, one.max(other) as u32));
        }
    };
    for (index, &one) in locals.iter().enumerate() {
        for &other in &locals[index + 1..] {
            let (home, other_home): (ScopeId, ScopeId) = (made.homes[one], made.homes[other]);
            if made.scopes.is_inside(home, other_home) || made.scopes.is_inside(other_home, home) {
                add(one, other);
            }
        }
    }
    // A value may be needed a little after its scope has ended: the last value
    // of a block, before it is moved to where it goes.
    for (block, touched) in touched.iter().enumerate() {
        let mut live: Set = live_after[block].clone();
        for now in touched.iter().rev() {
            for &(written, _) in &now.writes {
                live.iter().for_each(|other| add(written.0 as usize, other));
                now.reads.iter().for_each(|read| add(written.0 as usize, read.0 as usize));
            }
            now.go_back(&mut live);
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}
