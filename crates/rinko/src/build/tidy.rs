//! Makes the steps shorter without a change in what they do: leaves out blocks
//! that no way leads to, and joins those that always follow each other.

use super::OpenBlock;
use super::drops::reachable_blocks;
use super::moves::for_each_target;
use crate::steps::*;

/// Gives the blocks in the order they run, as far as there is one. `Err`: a
/// block that can run has no end.
pub fn tidy<'db>(mut blocks: Vec<OpenBlock<'db>>) -> Result<Vec<Block<'db>>, String> {
    skip_empty_blocks(&mut blocks);
    let order: Vec<BlockId> = reachable_blocks(&blocks);
    let is_joined: Vec<bool> = join_blocks(&mut blocks, &order)?;

    let mut new_ids: Vec<BlockId> = vec![START; blocks.len()];
    let kept: Vec<BlockId> = order.into_iter().filter(|block| !is_joined[block.0 as usize]).collect();
    for (index, block) in kept.iter().enumerate() {
        new_ids[block.0 as usize] = BlockId(index as u32);
    }
    let mut tidied: Vec<Block<'db>> = Vec::with_capacity(kept.len());
    for block in kept {
        let open: OpenBlock<'db> = std::mem::replace(&mut blocks[block.0 as usize], OpenBlock::new(true));
        let mut end: End<'db> = open.end.ok_or("steps that stop nowhere")?;
        for_each_target_mut(&mut end, |to| *to = new_ids[to.0 as usize]);
        tidied.push(Block { steps: open.steps, end, end_span: open.end_span, end_at_panic: None });
    }
    Ok(tidied)
}

/// Adds a block to the one before it where no other way leads to it. Gives, by
/// block, whether it is a part of another now.
fn join_blocks(blocks: &mut [OpenBlock<'_>], order: &[BlockId]) -> Result<Vec<bool>, String> {
    let mut ways_in: Vec<u32> = vec![0; blocks.len()];
    ways_in[START.0 as usize] = 1;
    for block in order {
        let end: &End<'_> = blocks[block.0 as usize].end.as_ref().ok_or("steps that stop nowhere")?;
        for_each_target(end, |to| ways_in[to.0 as usize] += 1);
    }
    let mut is_joined: Vec<bool> = vec![false; blocks.len()];
    for &block in order {
        if is_joined[block.0 as usize] {
            continue;
        }
        while let Some(End::Goto(next)) = blocks[block.0 as usize].end
            && next != block
            && ways_in[next.0 as usize] == 1
        {
            is_joined[next.0 as usize] = true;
            let next = std::mem::replace(&mut blocks[next.0 as usize], OpenBlock::new(true));
            let open = &mut blocks[block.0 as usize];
            open.steps.extend(next.steps);
            open.end = next.end;
            open.end_span = next.end_span;
        }
    }
    Ok(is_joined)
}

/// Has every way that leads to a block with nothing in it go to where that one
/// goes.
fn skip_empty_blocks(blocks: &mut [OpenBlock<'_>]) {
    let mut goes_to: Vec<BlockId> = Vec::with_capacity(blocks.len());
    for index in 0..blocks.len() as u32 {
        let mut to = BlockId(index);
        // An empty loop has no end to find.
        for _ in 0..blocks.len() {
            let block: &OpenBlock<'_> = &blocks[to.0 as usize];
            match block.end {
                Some(End::Goto(next)) if block.steps.is_empty() => to = next,
                _ => break,
            }
        }
        goes_to.push(to);
    }
    for block in blocks {
        let Some(end) = &mut block.end else { continue };
        for_each_target_mut(end, |to| *to = goes_to[to.0 as usize]);
        if let End::Switch { targets, otherwise, .. } = end
            && targets.iter().all(|(_, to)| to == otherwise)
        {
            *end = End::Goto(*otherwise);
        }
    }
}

fn for_each_target_mut(end: &mut End<'_>, mut each: impl FnMut(&mut BlockId)) {
    match end {
        End::Goto(to) | End::Drop { then: to, .. } => each(to),
        End::Switch { targets, otherwise, .. } => {
            targets.iter_mut().for_each(|(_, to)| each(to));
            each(otherwise);
        }
        End::Call(call) => call.then.iter_mut().for_each(each),
        End::Return | End::Unreachable { .. } => {}
    }
}
