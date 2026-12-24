//! Gives each value of a local its own local, where no place reads both.
//!
//! Needed because the others look through a local only when it has one value,
//! and `ways` makes copies of blocks that all set the same locals.
//!
//! Also says which locals may be read before anything has set them, for all
//! that the ways through the function tell: the fields of an enum's variant
//! that `split` made locals of.

use super::jumps::Before;
use super::locals::About;
use super::visit::{self, Access};
use crate::steps::*;

/// A value of a local: what one step sets, or what comes into a block. Those
/// that some place may both read are one group.
type ValueId = u32;
const NO_VALUE: ValueId = ValueId::MAX;

/// Whether anything is different now. Writes `About::may_be_unset`.
pub(super) fn separate(steps: &mut Steps<'_>, about: &mut [About], before: &Before) -> bool {
    let at_panic: ReadAtPanic = ReadAtPanic::of(&steps.cleanups);
    note_unset(steps, about, before, &at_panic);
    let asked: Asked = Asked::of(about, &at_panic);
    if asked.locals.is_empty() {
        return false;
    }
    let comes_in: Sets = comes_in(steps, &asked, &at_panic);
    for (index, local) in asked.locals.iter().enumerate() {
        about[local.0 as usize].may_be_unset = comes_in.has(START, index) && local.0 as usize > steps.param_count;
    }
    let mut values = Values::of(steps, &asked, &comes_in, &at_panic);
    let names: Vec<LocalId> = values.names(steps, &asked);
    let has_changed: bool = steps.locals.len() > about.len();
    if has_changed {
        values.walk(steps, &asked, &at_panic, |place, value| {
            if let Some(name) = names.get(value as usize) {
                *place = *name;
            }
        });
    }
    has_changed
}

/// Of the locals that one step sets: notes whether something reads one where a
/// way leads to that does not go through that step.
///
/// The others count as unset. Needed because a job after this one may leave out
/// a step that sets one, and nobody would have looked at the one that is left.
fn note_unset(steps: &mut Steps<'_>, about: &mut [About], before: &Before, at_panic: &ReadAtPanic) {
    let mut set_in: Vec<Option<BlockId>> = vec![None; about.len()];
    set_in[1..=steps.param_count].fill(Some(START));
    about.iter_mut().for_each(|about| about.may_be_unset = about.writes > 1);
    for (index, block) in (0..).zip(&mut steps.blocks) {
        let is_last: bool = matches!(block.end, End::Return);
        let mut note = |local: &mut LocalId, is_set: bool| {
            let about: &mut About = &mut about[local.0 as usize];
            let set_in: &mut Option<BlockId> = &mut set_in[local.0 as usize];
            match set_in {
                _ if about.may_be_unset => {}
                // What every way here leads through stands before it.
                None if is_set => *set_in = Some(BlockId(index)),
                None => about.may_be_unset = true,
                Some(set_in) => about.may_be_unset = !before.comes_before(*set_in, BlockId(index)),
            }
        };
        accesses(block, at_panic, &mut note);
        if is_last {
            // The caller reads it.
            note(&mut RETURNED.clone(), false);
        }
    }
}

/// The locals that a panic reads, to put together what it drops.
struct ReadAtPanic {
    /// By `CleanupId`: for it, and for those after it. Empty: there are none.
    locals: Vec<Vec<LocalId>>,
}

impl ReadAtPanic {
    fn of(cleanups: &[Cleanup<'_>]) -> ReadAtPanic {
        if cleanups.iter().all(|cleanup| cleanup.parts.is_empty()) {
            return ReadAtPanic { locals: Vec::new() };
        }
        let from_there_on = |first: u32| {
            let mut locals: Vec<LocalId> = Vec::new();
            let mut next: Option<CleanupId> = Some(CleanupId(first));
            while let Some(id) = next {
                let cleanup: &Cleanup<'_> = &cleanups[id.0 as usize];
                locals.extend(cleanup.parts.iter().filter_map(|part| match &part.value {
                    Operand::Copy(place) | Operand::Move(place) => Some(place.local),
                    Operand::Constant(_) => None,
                }));
                next = cleanup.then;
            }
            locals
        };
        ReadAtPanic { locals: (0..cleanups.len() as u32).map(from_there_on).collect() }
    }

    fn each(&self, at_panic: Option<CleanupId>, each: &mut dyn FnMut(&mut LocalId, bool)) {
        let locals: Option<&Vec<LocalId>> = at_panic.and_then(|id| self.locals.get(id.0 as usize));
        locals.into_iter().flatten().for_each(|local| each(&mut local.clone(), false));
    }
}

/// The locals to look at: those that more than one step sets.
struct Asked {
    locals: Vec<LocalId>,
    /// By `LocalId`: its place in `locals`.
    numbers: Vec<Option<u32>>,
}

impl Asked {
    fn of(about: &[About], at_panic: &ReadAtPanic) -> Asked {
        let mut asked = Asked { locals: Vec::new(), numbers: vec![None; about.len()] };
        for (id, about) in (0..).map(LocalId).zip(about) {
            // A list of drops names one local, wherever the panic comes.
            if about.writes > 1 && !about.is_borrowed && id != RETURNED && !at_panic.locals.iter().flatten().any(|read| *read == id) {
                asked.numbers[id.0 as usize] = Some(asked.locals.len() as u32);
                asked.locals.push(id);
            }
        }
        asked
    }

    fn number(&self, local: LocalId) -> Option<usize> {
        self.numbers[local.0 as usize].map(|number| number as usize)
    }
}

/// Goes through the locals that a block names, in the order in which it runs.
/// With whether it sets the whole local, and does not read it.
fn accesses(block: &mut Block<'_>, at_panic: &ReadAtPanic, each: &mut dyn FnMut(&mut LocalId, bool)) {
    fn of_place(place: &mut Place<'_>, access: Access, each: &mut dyn FnMut(&mut LocalId, bool)) {
        for part in &mut place.path {
            if let Part::Index(index) = part {
                each(index, false);
            }
        }
        each(&mut place.local, access == Access::Write && place.path.is_empty());
    }
    for step in &mut block.steps {
        at_panic.each(step.at_panic, each);
        visit::places_of_step(&mut step.kind, &mut |place, access| of_place(place, access, each));
    }
    at_panic.each(block.end_at_panic, each);
    visit::places_of_end(&mut block.end, &mut |place, access| of_place(place, access, each));
}

/// For each block some of the locals in `Asked`, a bit each.
struct Sets {
    words: Vec<u64>,
    words_per_block: usize,
}

impl Sets {
    fn new(blocks: usize, locals: usize) -> Sets {
        let words_per_block: usize = locals.div_ceil(64);
        Sets { words: vec![0; blocks * words_per_block], words_per_block }
    }

    fn of(&self, block: usize) -> &[u64] {
        &self.words[block * self.words_per_block..][..self.words_per_block]
    }

    fn has(&self, block: BlockId, index: usize) -> bool {
        self.of(block.0 as usize)[index / 64] >> (index % 64) & 1 == 1
    }

    fn add(&mut self, block: usize, index: usize) {
        self.words[block * self.words_per_block + index / 64] |= 1 << (index % 64);
    }

    fn all(&self, block: usize) -> impl Iterator<Item = u32> {
        (0..).zip(self.of(block)).flat_map(|(at, word)| (0..64).filter(move |bit| word >> bit & 1 == 1).map(move |bit: u32| at * 64 + bit))
    }
}

/// The locals that a place in the block, or after it, reads before anything
/// sets them again.
fn comes_in(steps: &mut Steps<'_>, asked: &Asked, at_panic: &ReadAtPanic) -> Sets {
    let count: usize = steps.blocks.len();
    let mut comes_in = Sets::new(count, asked.locals.len());
    let mut is_set = Sets::new(count, asked.locals.len());
    for (index, block) in steps.blocks.iter_mut().enumerate() {
        accesses(block, at_panic, &mut |local, sets| {
            if let Some(number) = asked.number(*local) {
                match sets {
                    true => is_set.add(index, number),
                    false if !is_set.has(BlockId(index as u32), number) => comes_in.add(index, number),
                    false => {}
                }
            }
        });
    }
    let words: usize = comes_in.words_per_block;
    let mut is_over: bool = false;
    while !is_over {
        is_over = true;
        for (index, block) in steps.blocks.iter_mut().enumerate().rev() {
            visit::targets(&mut block.end, |to| {
                for word in 0..words {
                    let more: u64 = comes_in.words[to.0 as usize * words + word] & !is_set.words[index * words + word];
                    let known: &mut u64 = &mut comes_in.words[index * words + word];
                    is_over &= more & !*known == 0;
                    *known |= more;
                }
            });
        }
    }
    comes_in
}

/// All values of the locals, in groups.
struct Values {
    /// By `ValueId`: another value of the same group, or itself.
    same_as: Vec<ValueId>,
    /// By `ValueId`: its local's place in `Asked`.
    of: Vec<u32>,
    /// By `BlockId`: the values that come in, in the order of `Asked`.
    first_in: Vec<ValueId>,
    comes_in: Vec<Vec<u32>>,
}

impl Values {
    fn of(steps: &mut Steps<'_>, asked: &Asked, comes_in: &Sets, at_panic: &ReadAtPanic) -> Values {
        let mut values = Values { same_as: Vec::new(), of: Vec::new(), first_in: Vec::new(), comes_in: (0..steps.blocks.len()).map(|block| comes_in.all(block).collect()).collect() };
        for block in 0..steps.blocks.len() {
            values.first_in.push(values.of.len() as ValueId);
            for at in 0..values.comes_in[block].len() {
                values.add(values.comes_in[block][at]);
            }
        }
        // What goes out of each block is what comes into the next ones.
        let mut now: Vec<ValueId> = vec![NO_VALUE; asked.locals.len()];
        for index in 0..steps.blocks.len() {
            values.start(index, &mut now);
            accesses(&mut steps.blocks[index], at_panic, &mut |local, sets| {
                if let Some(number) = asked.number(*local).filter(|_| sets) {
                    now[number] = values.add(number as u32);
                }
            });
            visit::targets(&mut steps.blocks[index].end, |to| {
                for at in 0..values.comes_in[to.0 as usize].len() {
                    let number: u32 = values.comes_in[to.0 as usize][at];
                    values.join(values.first_in[to.0 as usize] + at as u32, now[number as usize]);
                }
            });
        }
        values
    }

    fn add(&mut self, number: u32) -> ValueId {
        self.of.push(number);
        self.same_as.push(self.same_as.len() as ValueId);
        self.same_as.len() as ValueId - 1
    }

    /// The value of each local where the block starts.
    fn start(&self, block: usize, now: &mut [ValueId]) {
        now.fill(NO_VALUE);
        for (value, number) in (self.first_in[block]..).zip(&self.comes_in[block]) {
            now[*number as usize] = value;
        }
    }

    /// The one that stands for the whole group.
    fn group(&mut self, value: ValueId) -> ValueId {
        let mut at: ValueId = value;
        while self.same_as[at as usize] != at {
            let next: ValueId = self.same_as[at as usize];
            self.same_as[at as usize] = self.same_as[next as usize];
            at = next;
        }
        at
    }

    fn join(&mut self, one: ValueId, other: ValueId) {
        if other != NO_VALUE {
            let (one, other): (ValueId, ValueId) = (self.group(one), self.group(other));
            self.same_as[one.max(other) as usize] = one.min(other);
        }
    }

    /// By `ValueId`: the local for it. Makes the new ones. The first group of
    /// each keeps the old one: for a parameter that is what the caller gives.
    fn names(&mut self, steps: &mut Steps<'_>, asked: &Asked) -> Vec<LocalId> {
        let mut names: Vec<Option<LocalId>> = vec![None; self.of.len()];
        let mut is_taken: Vec<bool> = vec![false; asked.locals.len()];
        let mut all: Vec<LocalId> = Vec::with_capacity(self.of.len());
        for value in 0..self.of.len() as ValueId {
            let number: usize = self.of[value as usize] as usize;
            let own: LocalId = asked.locals[number];
            let group: ValueId = self.group(value);
            let name: LocalId = match names[group as usize] {
                Some(name) => name,
                None if !std::mem::replace(&mut is_taken[number], true) => own,
                None => {
                    steps.locals.push(steps.locals[own.0 as usize].clone());
                    // Not one that may be unset: only the values that come in at
                    // the start are, and those are the first group.
                    LocalId(steps.locals.len() as u32 - 1)
                }
            };
            names[group as usize] = Some(name);
            all.push(name);
        }
        all
    }

    /// Names again each local with the value that it has there.
    fn walk(&self, steps: &mut Steps<'_>, asked: &Asked, at_panic: &ReadAtPanic, mut each: impl FnMut(&mut LocalId, ValueId)) {
        let mut now: Vec<ValueId> = vec![NO_VALUE; asked.locals.len()];
        let mut next: ValueId = self.comes_in.iter().map(|all| all.len() as u32).sum();
        for index in 0..steps.blocks.len() {
            self.start(index, &mut now);
            accesses(&mut steps.blocks[index], at_panic, &mut |local, sets| {
                let Some(number) = asked.number(*local) else { return };
                if sets {
                    now[number] = next;
                    next += 1;
                }
                each(local, now[number]);
            });
        }
    }
}
