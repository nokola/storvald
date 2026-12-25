//! Makes the steps shorter without a change in what they do: leaves out blocks
//! that no way leads to, and joins those that always follow each other.

use super::OpenBlock;
use super::drops::reachable_blocks;
use crate::steps::visit::for_each_target;
use crate::steps::*;

/// Gives the blocks in the order they run, as far as there is one. `Err`: a
/// block that can run has no end.
///
/// `has_cleanups`: whether a panic drops anything at all.
pub fn tidy<'db>(open: Vec<OpenBlock<'db>>, has_cleanups: bool) -> Result<Vec<Block<'db>>, String> {
    if reachable_blocks(&open).iter().any(|id| open[id.0 as usize].end.is_none()) {
        return Err("steps that stop nowhere".to_string());
    }
    let at_starts: Vec<Option<CleanupId>> = open.iter().map(|block| block.start_at_panic).collect();
    let closed = |OpenBlock { steps, end, end_span, end_at_panic, .. }| Block { steps, end: end.unwrap_or(End::Unreachable { why: None }), end_span, end_at_panic };
    let mut blocks: Vec<Block<'db>> = open.into_iter().map(closed).collect();
    jumps::skip_empty(&mut blocks, |id, _| at_starts[id.0 as usize].is_some());
    jumps::join(&mut blocks);
    let order: Option<Vec<BlockId>> = jumps::put_in_order(&mut blocks);
    if has_cleanups {
        note_ways_back(&mut blocks, |to| at_starts[order.as_ref().map_or(to, |order| order[to.0 as usize]).0 as usize]);
    }
    Ok(blocks)
}

/// Notes what a panic drops on every way back to a loop's start.
///
/// `at_start`: `OpenBlock::start_at_panic` of a block.
fn note_ways_back(blocks: &mut Vec<Block<'_>>, at_start: impl Fn(BlockId) -> Option<CleanupId>) {
    for index in 0..blocks.len() {
        let mut back_to: Option<BlockId> = None;
        for_each_target(&blocks[index].end, |to| {
            if to.0 as usize <= index {
                back_to = Some(to);
            }
        });
        let Some(to) = back_to else { continue };
        let end_at_panic: Option<CleanupId> = at_start(to);
        let next = BlockId(blocks.len() as u32);
        let block: &mut Block<'_> = &mut blocks[index];
        match &mut block.end {
            End::Drop { then, .. } | End::Call(Call { then: Some(then), .. }) => {
                // The way back starts when the drop is done, and has a list of
                // its own.
                *then = next;
                let end_span: Span = block.end_span;
                blocks.push(Block { steps: Vec::new(), end: End::Goto(to), end_span, end_at_panic });
            }
            _ => block.end_at_panic = end_at_panic,
        }
    }
}
