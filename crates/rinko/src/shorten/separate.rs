//! Gives each value of a local its own local, where no place reads both.
//!
//! Needed because the others look through a local only when it has one value,
//! and `ways` makes copies of blocks that all set the same locals.
//!
//! Also says which locals may be read before anything has set them, for all
//! that the ways through the function tell: the fields of an enum's variant
//! that `split` made locals of.

use super::locals::{About, about_locals};
use super::visit::{self, Access};
use crate::steps::*;

pub(super) struct Separated {
    pub has_changed: bool,
    /// By `LocalId`.
    pub may_be_unset: Vec<bool>,
}

/// A value of a local: what one step sets, or what comes into a block. Those
/// that some place may both read are one group.
type ValueId = u32;
const NO_VALUE: ValueId = ValueId::MAX;

pub(super) fn separate(steps: &mut Steps<'_>) -> Separated {
    let about: Vec<About> = about_locals(steps);
    let asked: Asked = Asked::of(steps, &about);
    let mut may_be_unset: Vec<bool> = vec![false; steps.locals.len()];
    if asked.locals.is_empty() {
        return Separated { has_changed: false, may_be_unset };
    }
    let comes_in: Vec<Set> = comes_in(steps, &asked);
    for (index, local) in asked.locals.iter().enumerate() {
        may_be_unset[local.0 as usize] = comes_in[START.0 as usize].has(index) && local.0 as usize > steps.param_count;
    }
    let is_split: Vec<bool> = asked.locals.iter().map(|local| about[local.0 as usize].writes > 1 && !about[local.0 as usize].is_borrowed).collect();
    if !is_split.contains(&true) {
        return Separated { has_changed: false, may_be_unset };
    }
    let mut values = Values::of(steps, &asked, &comes_in);
    let names: Vec<LocalId> = values.names(steps, &asked, &is_split, &mut may_be_unset);
    let has_changed: bool = may_be_unset.len() > about.len();
    if has_changed {
        values.walk(steps, &asked, |place, value| {
            if let Some(name) = names.get(value as usize) {
                *place = *name;
            }
        });
    }
    Separated { has_changed, may_be_unset }
}

/// The locals to look at: not those that one block sets first and that no
/// other block names.
struct Asked {
    locals: Vec<LocalId>,
    /// By `LocalId`: its place in `locals`.
    numbers: Vec<Option<u32>>,
}

impl Asked {
    fn of(steps: &mut Steps<'_>, about: &[About]) -> Asked {
        /// The block that names it, when that is only one so far.
        #[derive(Clone, Copy, PartialEq)]
        enum Named {
            Nowhere,
            OnlyIn(usize),
            InMore,
        }
        let mut named: Vec<Named> = vec![Named::Nowhere; about.len()];
        named[1..=steps.param_count].fill(Named::InMore);
        for (index, block) in steps.blocks.iter_mut().enumerate() {
            accesses(block, &mut |local, is_set| {
                let named: &mut Named = &mut named[local.0 as usize];
                *named = match *named {
                    Named::Nowhere if is_set => Named::OnlyIn(index),
                    Named::OnlyIn(block) if block == index => Named::OnlyIn(index),
                    _ => Named::InMore,
                };
            });
        }
        let mut asked = Asked { locals: Vec::new(), numbers: vec![None; about.len()] };
        for (id, (named, about)) in (0..).zip(named.into_iter().zip(about)) {
            let is_param: bool = (1..=steps.param_count).contains(&(id as usize));
            // One that comes from outside and stays as it is.
            if LocalId(id) == RETURNED || (about.writes <= 1 && (is_param || named != Named::InMore)) {
                continue;
            }
            asked.numbers[id as usize] = Some(asked.locals.len() as u32);
            asked.locals.push(LocalId(id));
        }
        asked
    }

    fn number(&self, local: LocalId) -> Option<usize> {
        self.numbers[local.0 as usize].map(|number| number as usize)
    }
}

/// Goes through the locals that a block names, in the order in which it runs.
/// With whether it sets the whole local, and does not read it.
fn accesses(block: &mut Block<'_>, each: &mut dyn FnMut(&mut LocalId, bool)) {
    let mut place = |place: &mut Place<'_>, access: Access| {
        for part in &mut place.path {
            if let Part::Index(index) = part {
                each(index, false);
            }
        }
        each(&mut place.local, access == Access::Write && place.path.is_empty());
    };
    block.steps.iter_mut().for_each(|step| visit::places_of_step(&mut step.kind, &mut place));
    visit::places_of_end(&mut block.end, &mut place);
}

/// Some of the locals in `Asked`, a bit each.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Set(Vec<u64>);

impl Set {
    fn has(&self, index: usize) -> bool {
        self.0[index / 64] >> (index % 64) & 1 == 1
    }

    fn add(&mut self, index: usize) {
        self.0[index / 64] |= 1 << (index % 64);
    }

    fn all(&self) -> impl Iterator<Item = usize> {
        (0..).zip(&self.0).flat_map(|(at, word)| (0..64).filter(move |bit| word >> bit & 1 == 1).map(move |bit: usize| at * 64 + bit))
    }
}

/// By `BlockId`: the locals that a place there, or after it, reads before
/// anything sets them again.
fn comes_in(steps: &mut Steps<'_>, asked: &Asked) -> Vec<Set> {
    let nothing = Set(vec![0; asked.locals.len().div_ceil(64)]);
    let mut comes_in: Vec<Set> = vec![nothing.clone(); steps.blocks.len()];
    let mut is_set: Vec<Set> = vec![nothing.clone(); steps.blocks.len()];
    let mut next: Vec<Vec<BlockId>> = vec![Vec::new(); steps.blocks.len()];
    for (index, block) in steps.blocks.iter_mut().enumerate() {
        accesses(block, &mut |local, sets| {
            if let Some(number) = asked.number(*local) {
                match sets {
                    true => is_set[index].add(number),
                    false if !is_set[index].has(number) => comes_in[index].add(number),
                    false => {}
                }
            }
        });
        visit::targets(&mut block.end, |to| next[index].push(*to));
    }
    let mut is_over: bool = false;
    while !is_over {
        is_over = true;
        for index in (0..comes_in.len()).rev() {
            for to in &next[index] {
                for word in 0..nothing.0.len() {
                    let more: u64 = comes_in[to.0 as usize].0[word] & !is_set[index].0[word];
                    is_over &= more & !comes_in[index].0[word] == 0;
                    comes_in[index].0[word] |= more;
                }
            }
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
    fn of(steps: &mut Steps<'_>, asked: &Asked, comes_in: &[Set]) -> Values {
        let mut values = Values { same_as: Vec::new(), of: Vec::new(), first_in: Vec::new(), comes_in: comes_in.iter().map(|set| set.all().map(|number| number as u32).collect()).collect() };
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
            accesses(&mut steps.blocks[index], &mut |local, sets| {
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
    fn names(&mut self, steps: &mut Steps<'_>, asked: &Asked, is_split: &[bool], may_be_unset: &mut Vec<bool>) -> Vec<LocalId> {
        let mut names: Vec<Option<LocalId>> = vec![None; self.of.len()];
        let mut is_taken: Vec<bool> = vec![false; asked.locals.len()];
        let mut all: Vec<LocalId> = Vec::with_capacity(self.of.len());
        for value in 0..self.of.len() as ValueId {
            let number: usize = self.of[value as usize] as usize;
            let own: LocalId = asked.locals[number];
            let group: ValueId = self.group(value);
            let name: LocalId = match names[group as usize] {
                _ if !is_split[number] => own,
                Some(name) => name,
                None if !std::mem::replace(&mut is_taken[number], true) => own,
                None => {
                    steps.locals.push(steps.locals[own.0 as usize].clone());
                    // Only the values that come in at the start can be unset,
                    // and those are the first group.
                    may_be_unset.push(false);
                    LocalId(steps.locals.len() as u32 - 1)
                }
            };
            names[group as usize] = Some(name);
            all.push(name);
        }
        all
    }

    /// Names again each local with the value that it has there.
    fn walk(&self, steps: &mut Steps<'_>, asked: &Asked, mut each: impl FnMut(&mut LocalId, ValueId)) {
        let mut now: Vec<ValueId> = vec![NO_VALUE; asked.locals.len()];
        let mut next: ValueId = self.comes_in.iter().map(|all| all.len() as u32).sum();
        for index in 0..steps.blocks.len() {
            self.start(index, &mut now);
            accesses(&mut steps.blocks[index], &mut |local, sets| {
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
