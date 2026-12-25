//! The ways between blocks, for `build`, which leaves many that do nothing, and
//! for `shorten`, which makes more of them.

use super::visit::{for_each_target, targets};
use super::*;

/// The blocks that a way leads to, each before those after it where there is no
/// loop. `next_of`: those that a block's end leads to.
pub fn in_order(count: usize, next_of: impl Fn(BlockId) -> Vec<BlockId>) -> Vec<BlockId> {
    let mut is_seen: Vec<bool> = vec![false; count];
    is_seen[START.0 as usize] = true;
    let mut order: Vec<BlockId> = Vec::with_capacity(count);
    // A block, and those after it that are still to be looked at.
    let mut way: Vec<(BlockId, Vec<BlockId>)> = vec![(START, next_of(START))];
    while let Some((block, left)) = way.last_mut() {
        let block: BlockId = *block;
        match left.pop() {
            None => {
                order.push(block);
                way.pop();
            }
            Some(to) if !std::mem::replace(&mut is_seen[to.0 as usize], true) => way.push((to, next_of(to))),
            Some(_) => {}
        }
    }
    order.reverse();
    order
}

/// The blocks that `end` leads to.
pub fn next_of(end: &End<'_>) -> Vec<BlockId> {
    let mut next: Vec<BlockId> = Vec::new();
    for_each_target(end, |to| next.push(to));
    next
}

/// By `BlockId`: how many ways lead there. The function's start has one more.
fn ways_to(blocks: &[Block<'_>]) -> Vec<u32> {
    let mut ways: Vec<u32> = vec![0; blocks.len()];
    ways[START.0 as usize] = 1;
    let mut left: Vec<BlockId> = vec![START];
    let mut is_seen: Vec<bool> = vec![false; blocks.len()];
    is_seen[START.0 as usize] = true;
    while let Some(id) = left.pop() {
        for_each_target(&blocks[id.0 as usize].end, |to| {
            ways[to.0 as usize] += 1;
            if !std::mem::replace(&mut is_seen[to.0 as usize], true) {
                left.push(to);
            }
        });
    }
    ways
}

/// Leads each way past the blocks that do nothing, but for those that `stays`
/// says yes to. Whether anything is different now.
pub fn skip_empty(blocks: &mut [Block<'_>], stays: impl Fn(BlockId, &Block<'_>) -> bool) -> bool {
    let next: Vec<Option<BlockId>> = (0..)
        .map(BlockId)
        .zip(blocks.iter())
        .map(|(id, block)| match block.end {
            End::Goto(to) if block.steps.is_empty() && !stays(id, block) => Some(to),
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
    for block in blocks {
        targets(&mut block.end, |to| {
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

/// Makes one block of two that always follow each other. No way leads to the
/// second one then. Whether anything is different now.
pub fn join(blocks: &mut [Block<'_>]) -> bool {
    let mut has_changed: bool = false;
    let ways: Vec<u32> = ways_to(blocks);
    for index in 0..blocks.len() {
        if ways[index] == 0 {
            continue;
        }
        while let End::Goto(next) = blocks[index].end
            && next.0 as usize != index
            && next != START
            && ways[next.0 as usize] == 1
        {
            let block = &mut blocks[next.0 as usize];
            let taken = Block { steps: std::mem::take(&mut block.steps), end: std::mem::replace(&mut block.end, End::Unreachable { why: None }), ..*block };
            let into = &mut blocks[index];
            into.steps.extend(taken.steps);
            (into.end, into.end_span, into.end_at_panic) = (taken.end, taken.end_span, taken.end_at_panic);
            has_changed = true;
        }
    }
    has_changed
}

/// Puts the blocks into an order where each comes after all that every way to it
/// leads through, and leaves out those that no way leads to. Returns, by their new
/// `BlockId`, the old ones. `None`: nothing is different.
pub fn put_in_order(blocks: &mut Vec<Block<'_>>) -> Option<Vec<BlockId>> {
    let order: Vec<BlockId> = in_order(blocks.len(), |id| next_of(&blocks[id.0 as usize].end));
    if order.len() == blocks.len() && order.iter().zip(0..).all(|(old, new)| old.0 == new) {
        return None;
    }
    let mut numbers: Vec<BlockId> = vec![START; blocks.len()];
    for (new, old) in (0..).zip(&order) {
        numbers[old.0 as usize] = BlockId(new);
    }
    let mut old: Vec<Option<Block<'_>>> = std::mem::take(blocks).into_iter().map(Some).collect();
    *blocks = order.iter().filter_map(|id| old[id.0 as usize].take()).collect();
    for block in blocks {
        targets(&mut block.end, |to| *to = numbers[to.0 as usize]);
    }
    Some(order)
}
