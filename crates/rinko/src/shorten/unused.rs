//! Leaves out steps whose result nobody reads.

use hir_ty::next_solver::TyKind;
use rustc_type_ir::inherent::IntoKind;

use super::locals::{About, count_again, forget};
use super::merge::is_onto_itself;
use super::types::type_of_operand;
use super::visit;
use super::Checks;
use crate::steps::*;
use crate::world::World;

/// Intrinsics that do nothing but answer.
const ANSWERS: [&str; 22] = [
    "add_with_overflow",
    "aggregate_raw_ptr",
    "arith_offset",
    "bitreverse",
    "bswap",
    "ctlz",
    "ctpop",
    "cttz",
    "disjoint_bitor",
    "mul_with_overflow",
    "offset",
    "ptr_metadata",
    "ptr_offset_from",
    "ptr_offset_from_unsigned",
    "rinko_fn_ptr_addr",
    "saturating_add",
    "saturating_sub",
    "slice_get_unchecked",
    "sub_with_overflow",
    "three_way_compare",
    "transmute",
    "type_name",
];

/// Whether anything is different now.
pub(super) fn leave_out_unused<'db>(world: &World<'db>, steps: &mut Steps<'db>, checks: &Checks, about: &mut Vec<About>) -> bool {
    let mut has_changed: bool = leave_out_flags(steps);
    loop {
        let (mut is_over, mut is_counted): (bool, bool) = (true, true);
        let Steps { blocks, locals, .. } = steps;
        // The last one first: what only a step that goes was to read goes too.
        for block in blocks.iter_mut().rev() {
            let mut are_needed: Vec<bool> = vec![true; block.steps.len()];
            for (step, stays) in block.steps.iter_mut().zip(&mut are_needed).rev() {
                *stays = is_needed(world, locals, about, checks, step);
                if !*stays {
                    is_counted &= forget(about, step);
                    is_over = false;
                }
            }
            if are_needed.contains(&false) {
                let mut are_needed = are_needed.into_iter();
                block.steps.retain(|_| are_needed.next() == Some(true));
            }
        }
        if is_over {
            return has_changed;
        }
        has_changed = true;
        if !is_counted {
            count_again(steps, about);
        }
    }
}

/// Leaves out the steps that set a flag no drop asks for.
fn leave_out_flags(steps: &mut Steps<'_>) -> bool {
    let mut is_asked: Vec<bool> = vec![false; steps.flag_count];
    let mut is_seen: Vec<bool> = vec![false; steps.cleanups.len()];
    for block in &steps.blocks {
        if let End::Drop { flag: Some(flag), .. } = &block.end {
            is_asked[flag.0 as usize] = true;
        }
        for first in block.steps.iter().map(|step| step.at_panic).chain([block.end_at_panic]) {
            let mut next: Option<CleanupId> = first;
            while let Some(id) = next.filter(|id| !std::mem::replace(&mut is_seen[id.0 as usize], true)) {
                let cleanup: &Cleanup<'_> = &steps.cleanups[id.0 as usize];
                cleanup.flag.iter().for_each(|flag| is_asked[flag.0 as usize] = true);
                next = cleanup.then;
            }
        }
    }
    let mut has_changed: bool = false;
    for block in &mut steps.blocks {
        block.steps.retain(|step| {
            let is_needed: bool = !matches!(step.kind, StepKind::SetFlag { flag, .. } if !is_asked[flag.0 as usize]);
            has_changed |= !is_needed;
            is_needed
        });
    }
    has_changed
}

fn is_needed<'db>(world: &World<'db>, locals: &[Local<'db>], about: &[About], checks: &Checks, step: &Step<'db>) -> bool {
    let to: &Place<'db> = match &step.kind {
        StepKind::SetFlag { .. } => return true,
        StepKind::Set { to, .. } => to,
        StepKind::Intrinsic(call) => &call.to,
    };
    let local: &About = &about[to.local.0 as usize];
    if local.reads > 0 || local.is_borrowed || !visit::is_in_local(to) {
        return !is_onto_itself(step);
    }
    let mut has_index: bool = false;
    visit::places_of_step(&mut step.kind.clone(), &mut |place, _| has_index |= visit::indexes_in(place).next().is_some());
    if has_index && !checks.is_written(step.span) {
        return true;
    }
    match &step.kind {
        StepKind::Set { value, .. } => can_panic(world, locals, value, checks.are_for_overflow(step.span)),
        StepKind::Intrinsic(Call { what: Callee::Known(resolved), .. }) => match &**resolved {
            crate::world::Resolved::Intrinsic { name, .. } => !ANSWERS.contains(&name.as_str()),
            _ => true,
        },
        _ => true,
    }
}

fn can_panic<'db>(world: &World<'db>, locals: &[Local<'db>], value: &Value<'db>, checks_overflow: bool) -> bool {
    let is_whole = |operand: &Operand<'db>| type_of_operand(world, locals, operand).is_none_or(|ty| matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_)));
    match value {
        Value::Binary { op, left, .. } => match op {
            BinaryOp::Div | BinaryOp::Rem => is_whole(left),
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Shl | BinaryOp::Shr => checks_overflow && is_whole(left),
            _ => false,
        },
        Value::Negate(from) => checks_overflow && is_whole(from),
        _ => false,
    }
}
