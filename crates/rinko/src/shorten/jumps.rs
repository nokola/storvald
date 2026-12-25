//! The ways between blocks: puts them in order, and says which come before
//! others and which run again.

use crate::steps::*;

/// Whether anything is different now.
pub(super) fn tidy(steps: &mut Steps<'_>) -> bool {
    // With something to drop an empty one is the place where a loop is stopped.
    let has_skipped: bool = jumps::skip_empty(&mut steps.blocks, |_, block| block.end_at_panic.is_some());
    let has_joined: bool = jumps::join(&mut steps.blocks);
    jumps::put_in_order(&mut steps.blocks).is_some() || has_skipped || has_joined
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

/// Leaves out the locals that nothing names any more.
pub(super) fn leave_out_unnamed(steps: &mut Steps<'_>) {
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
