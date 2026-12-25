//! Goes through every place that a step, a block's end or a list of drops
//! names.

use crate::steps::*;

/// What is done with a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Its value is read, by a copy or a move.
    Read,
    /// Which variant it holds, or how many items it has.
    Ask,
    Write,
    /// Its address is taken: from then on it can be read and change without a
    /// step that names it.
    Address,
    /// Its address goes to what drops it. Nothing reads it after that.
    Drop,
    /// The same, for a drop when a panic comes. Such a place stays as it is.
    AtPanic,
}

type Each<'a, 'db> = &'a mut dyn FnMut(&mut Place<'db>, Access);

pub fn places_of_step<'db>(kind: &mut StepKind<'db>, each: Each<'_, 'db>) {
    match kind {
        StepKind::SetFlag { .. } => {}
        StepKind::Set { to, value } => {
            places_of_value(value, each);
            each(to, Access::Write);
        }
        StepKind::Intrinsic(call) => places_of_call(call, each),
    }
}

fn places_of_value<'db>(value: &mut Value<'db>, each: Each<'_, 'db>) {
    match value {
        Value::Address(place) => each(place, Access::Address),
        Value::Len(place) | Value::Discriminant(place) => each(place, Access::Ask),
        _ => operands_of_value(value, &mut |operand| place_of_operand(operand, each)),
    }
}

pub fn places_of_end<'db>(end: &mut End<'db>, each: Each<'_, 'db>) {
    match end {
        End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => {}
        End::Switch { value, .. } => place_of_operand(value, each),
        End::Drop { place, .. } => each(place, Access::Drop),
        End::Call(call) => places_of_call(call, each),
    }
}

fn places_of_call<'db>(call: &mut Call<'db>, each: Each<'_, 'db>) {
    operands_of_call(call, &mut |operand| place_of_operand(operand, each));
    each(&mut call.to, Access::Write);
}

fn place_of_operand<'db>(operand: &mut Operand<'db>, each: Each<'_, 'db>) {
    if let Operand::Copy(place) | Operand::Move(place) = operand {
        each(place, Access::Read);
    }
}

/// All of them.
pub fn places<'db>(steps: &mut Steps<'db>, each: Each<'_, 'db>) {
    for block in &mut steps.blocks {
        for step in &mut block.steps {
            places_of_step(&mut step.kind, each);
        }
        places_of_end(&mut block.end, each);
    }
    steps.cleanups.iter_mut().for_each(|cleanup| places_of_cleanup(cleanup, each));
}

pub fn places_of_cleanup<'db>(cleanup: &mut Cleanup<'db>, each: Each<'_, 'db>) {
    cleanup.parts.iter_mut().for_each(|part| place_of_operand(&mut part.value, each));
    each(&mut cleanup.place, Access::AtPanic);
}

pub fn operands_of_step<'db>(kind: &mut StepKind<'db>, each: &mut dyn FnMut(&mut Operand<'db>)) {
    match kind {
        StepKind::SetFlag { .. } => {}
        StepKind::Set { value, .. } => operands_of_value(value, each),
        StepKind::Intrinsic(call) => operands_of_call(call, each),
    }
}

pub fn operands_of_end<'db>(end: &mut End<'db>, each: &mut dyn FnMut(&mut Operand<'db>)) {
    match end {
        End::Switch { value, .. } => each(value),
        End::Call(call) => operands_of_call(call, each),
        _ => {}
    }
}

fn operands_of_value<'db>(value: &mut Value<'db>, each: &mut dyn FnMut(&mut Operand<'db>)) {
    match value {
        Value::Use(from) | Value::Repeat { item: from, .. } | Value::Cast { from, .. } | Value::Not(from) | Value::Negate(from) => each(from),
        Value::Binary { left, right, .. } => {
            each(left);
            each(right);
        }
        Value::Aggregate { fields, .. } => fields.iter_mut().for_each(each),
        Value::Address(_) | Value::Len(_) | Value::Discriminant(_) => {}
    }
}

/// The same, only to look at.
pub fn for_each_operand<'a, 'db>(value: &'a Value<'db>, each: &mut impl FnMut(&'a Operand<'db>)) {
    match value {
        Value::Use(operand)
        | Value::Repeat { item: operand, .. }
        | Value::Cast { from: operand, .. }
        | Value::Not(operand)
        | Value::Negate(operand) => each(operand),
        Value::Binary { left, right, .. } => {
            each(left);
            each(right);
        }
        Value::Aggregate { fields, .. } => fields.iter().for_each(each),
        Value::Address(_) | Value::Len(_) | Value::Discriminant(_) => {}
    }
}

fn operands_of_call<'db>(call: &mut Call<'db>, each: &mut dyn FnMut(&mut Operand<'db>)) {
    if let Callee::Pointer(pointer) = &mut call.what {
        each(pointer);
    }
    call.args.iter_mut().for_each(each);
}

/// The blocks that `end` goes to.
pub fn targets(end: &mut End<'_>, mut each: impl FnMut(&mut BlockId)) {
    match end {
        End::Goto(to) | End::Drop { then: to, .. } => each(to),
        End::Switch { targets, otherwise, .. } => {
            targets.iter_mut().for_each(|(_, to)| each(to));
            each(otherwise);
        }
        End::Call(call) => call.then.iter_mut().for_each(each),
        End::Return | End::Unreachable { .. } | End::Refused(_) => {}
    }
}

/// The same, only to look at.
pub fn for_each_target(end: &End<'_>, mut each: impl FnMut(BlockId)) {
    match end {
        End::Goto(to) | End::Drop { then: to, .. } => each(*to),
        End::Switch { targets, otherwise, .. } => {
            targets.iter().for_each(|&(_, to)| each(to));
            each(*otherwise);
        }
        End::Call(call) => call.then.into_iter().for_each(each),
        End::Return | End::Unreachable { .. } | End::Refused(_) => {}
    }
}

/// Whether `end` goes to a block that `is_one` says yes to.
pub fn leads_to_one_of(end: &End<'_>, is_one: impl Fn(BlockId) -> bool) -> bool {
    let mut is_found: bool = false;
    for_each_target(end, |to| is_found |= is_one(to));
    is_found
}

/// Whether the place is in the local itself, and not behind an address.
pub fn is_in_local(place: &Place<'_>) -> bool {
    !place.path.contains(&Part::Deref)
}

/// The locals that say which item of a list the place is in.
pub fn indexes_in(place: &Place<'_>) -> impl Iterator<Item = LocalId> {
    place.path.iter().filter_map(|part| match part {
        Part::Index(local) => Some(*local),
        _ => None,
    })
}
