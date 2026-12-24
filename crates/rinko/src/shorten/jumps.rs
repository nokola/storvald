//! The ways between blocks: leaves out blocks that no way leads to, makes one
//! of two that always follow each other, and puts what is left in order.

use rustc_hash::FxHashMap;

use super::visit;
use crate::steps::*;

/// Whether anything is different now.
pub(super) fn tidy(steps: &mut Steps<'_>) -> bool {
    let has_skipped: bool = skip_empty(steps);
    let has_joined: bool = join(steps);
    put_in_order(steps) || has_skipped || has_joined
}

/// By `BlockId`: how many ways lead there. The function's start has one more.
pub(super) fn ways_to(steps: &mut Steps<'_>) -> Vec<u32> {
    let mut ways: Vec<u32> = vec![0; steps.blocks.len()];
    ways[START.0 as usize] = 1;
    let mut left: Vec<BlockId> = vec![START];
    let mut is_seen: Vec<bool> = vec![false; steps.blocks.len()];
    is_seen[START.0 as usize] = true;
    while let Some(id) = left.pop() {
        visit::targets(&mut steps.blocks[id.0 as usize].end, |to| {
            ways[to.0 as usize] += 1;
            if !std::mem::replace(&mut is_seen[to.0 as usize], true) {
                left.push(*to);
            }
        });
    }
    ways
}

/// Leads each way past the blocks that do nothing.
fn skip_empty(steps: &mut Steps<'_>) -> bool {
    let next: Vec<Option<BlockId>> = steps
        .blocks
        .iter()
        .map(|block| match block.end {
            // With something to drop it is the place where a loop is stopped.
            End::Goto(to) if block.steps.is_empty() && block.end_at_panic.is_none() => Some(to),
            _ => None,
        })
        .collect();
    let mut has_changed: bool = false;
    let end_of = |from: BlockId| {
        let mut at: BlockId = from;
        // `loop {}` leads to itself.
        for _ in 0..next.len() {
            match next[at.0 as usize] {
                Some(to) => at = to,
                None => return at,
            }
        }
        from
    };
    for block in &mut steps.blocks {
        visit::targets(&mut block.end, |to| {
            let end: BlockId = end_of(*to);
            has_changed |= end != *to;
            *to = end;
        });
        if let End::Switch { targets, otherwise, .. } = &block.end
            && targets.iter().all(|(_, to)| to == otherwise)
        {
            block.end = End::Goto(*otherwise);
            has_changed = true;
        }
    }
    has_changed
}

fn join(steps: &mut Steps<'_>) -> bool {
    let mut has_changed: bool = false;
    let ways: Vec<u32> = ways_to(steps);
    for index in 0..steps.blocks.len() {
        if ways[index] == 0 {
            continue;
        }
        while let End::Goto(next) = steps.blocks[index].end
            && next.0 as usize != index
            && next != START
            && ways[next.0 as usize] == 1
        {
            let block = &mut steps.blocks[next.0 as usize];
            let taken = Block { steps: std::mem::take(&mut block.steps), end: std::mem::replace(&mut block.end, End::Unreachable { why: None }), ..*block };
            let into = &mut steps.blocks[index];
            into.steps.extend(taken.steps);
            (into.end, into.end_span, into.end_at_panic) = (taken.end, taken.end_span, taken.end_at_panic);
            has_changed = true;
        }
    }
    has_changed
}

/// Puts the blocks into an order where each comes after all that every way to
/// it leads through.
fn put_in_order(steps: &mut Steps<'_>) -> bool {
    let order: Vec<BlockId> = in_order(steps);
    let mut numbers: Vec<Option<BlockId>> = vec![None; steps.blocks.len()];
    for (new, old) in (0..).zip(&order) {
        numbers[old.0 as usize] = Some(BlockId(new));
    }
    if order.len() == steps.blocks.len() && order.iter().zip(0..).all(|(old, new)| old.0 == new) {
        return false;
    }
    let mut old: Vec<Option<Block<'_>>> = std::mem::take(&mut steps.blocks).into_iter().map(Some).collect();
    steps.blocks = order.iter().filter_map(|id| old[id.0 as usize].take()).collect();
    for block in &mut steps.blocks {
        visit::targets(&mut block.end, |to| *to = numbers[to.0 as usize].unwrap_or(START));
    }
    true
}

/// The blocks that a way leads to, each one done before all that it leads to,
/// but for ways back.
fn in_order(steps: &mut Steps<'_>) -> Vec<BlockId> {
    let mut is_seen: Vec<bool> = vec![false; steps.blocks.len()];
    is_seen[START.0 as usize] = true;
    let mut order: Vec<BlockId> = Vec::with_capacity(steps.blocks.len());
    let mut way: Vec<(BlockId, Vec<BlockId>)> = vec![(START, next_of(steps, START))];
    while let Some((block, left)) = way.last_mut() {
        let block: BlockId = *block;
        match left.pop() {
            None => {
                order.push(block);
                way.pop();
            }
            Some(to) if !std::mem::replace(&mut is_seen[to.0 as usize], true) => way.push((to, next_of(steps, to))),
            Some(_) => {}
        }
    }
    order.reverse();
    order
}

/// Which blocks every way to a block leads through.
pub(super) struct Before {
    /// By `BlockId`: the last one of them. The start leads through itself.
    last: Vec<BlockId>,
}

impl Before {
    /// Whether every way to `other` leads through `one`, or it is the same.
    pub fn comes_before(&self, one: BlockId, other: BlockId) -> bool {
        let mut at: BlockId = other;
        // `tidy` gives the blocks an order in which they come first.
        while at.0 > one.0 {
            at = self.last[at.0 as usize];
        }
        at == one
    }

    /// The last block that both have before them.
    fn both(&self, mut one: BlockId, mut other: BlockId) -> BlockId {
        while one != other {
            match one.0 > other.0 {
                true => one = self.last[one.0 as usize],
                false => other = self.last[other.0 as usize],
            }
        }
        one
    }
}

/// The blocks are in the order that `tidy` gives them.
pub(super) fn before_each(steps: &mut Steps<'_>) -> Before {
    const NOT_KNOWN: BlockId = BlockId(u32::MAX);
    let mut before = Before { last: vec![NOT_KNOWN; steps.blocks.len()] };
    before.last[START.0 as usize] = START;
    let mut is_over: bool = false;
    while !is_over {
        is_over = true;
        // Each way in can only move the last one further to the start.
        for (index, block) in (0..).zip(&mut steps.blocks) {
            visit::targets(&mut block.end, |to| {
                let known: BlockId = before.last[to.0 as usize];
                let last: BlockId = if known == NOT_KNOWN { BlockId(index) } else { before.both(known, BlockId(index)) };
                is_over &= known == last;
                before.last[to.0 as usize] = last;
            });
        }
    }
    before
}

/// By `BlockId`: whether it may run again. The blocks are in the order that
/// `tidy` gives them, so only a way back leads to an earlier one.
pub(super) fn in_loops(steps: &mut Steps<'_>) -> Vec<bool> {
    let mut is_in_loop: Vec<bool> = vec![false; steps.blocks.len()];
    for from in 0..steps.blocks.len() {
        let mut first: usize = from + 1;
        visit::targets(&mut steps.blocks[from].end, |to| first = first.min(to.0 as usize));
        is_in_loop[first..=from].fill(true);
    }
    is_in_loop
}

fn next_of(steps: &mut Steps<'_>, id: BlockId) -> Vec<BlockId> {
    let mut next: Vec<BlockId> = Vec::new();
    visit::targets(&mut steps.blocks[id.0 as usize].end, |to| next.push(*to));
    next
}

/// Leaves out the locals and the lists of drops that nothing names
/// any more.
pub(super) fn leave_out_unnamed(steps: &mut Steps<'_>) {
    leave_out_cleanups(steps);
    let mut is_named: Vec<bool> = vec![false; steps.locals.len()];
    is_named[..=steps.param_count].fill(true);
    visit::places(steps, &mut |place, _| {
        is_named[place.local.0 as usize] = true;
        visit::indexes_in(place).for_each(|index| is_named[index.0 as usize] = true);
    });
    if is_named.iter().all(|is_named| *is_named) {
        return;
    }
    let mut numbers: Vec<LocalId> = Vec::with_capacity(is_named.len());
    let mut count: u32 = 0;
    for is_named in &is_named {
        numbers.push(LocalId(count));
        count += u32::from(*is_named);
    }
    let mut index: usize = 0;
    steps.locals.retain(|_| {
        index += 1;
        is_named[index - 1]
    });
    visit::places(steps, &mut |place, _| {
        place.local = numbers[place.local.0 as usize];
        for part in &mut place.path {
            if let Part::Index(local) = part {
                *local = numbers[local.0 as usize];
            }
        }
    });
}

fn leave_out_cleanups(steps: &mut Steps<'_>) {
    if steps.cleanups.is_empty() {
        return;
    }
    let mut numbers: FxHashMap<CleanupId, CleanupId> = FxHashMap::default();
    let mut kept: Vec<Cleanup<'_>> = Vec::new();
    let old = std::mem::take(&mut steps.cleanups);
    let mut number_of = |id: &mut Option<CleanupId>| {
        // First the last one: each leads to one that has its number already.
        let mut new: Vec<CleanupId> = Vec::new();
        let mut next: Option<CleanupId> = *id;
        while let Some(one) = next.filter(|one| !numbers.contains_key(one)) {
            new.push(one);
            next = old[one.0 as usize].then;
        }
        for one in new.into_iter().rev() {
            let mut cleanup = old[one.0 as usize].clone();
            cleanup.then = cleanup.then.map(|then| numbers[&then]);
            numbers.insert(one, CleanupId(kept.len() as u32));
            kept.push(cleanup);
        }
        *id = id.map(|id| numbers[&id]);
    };
    for block in &mut steps.blocks {
        block.steps.iter_mut().for_each(|step| number_of(&mut step.at_panic));
        number_of(&mut block.end_at_panic);
    }
    steps.cleanups = kept;
}
