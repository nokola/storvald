//! Goes through every place that a step or a block's end names.

use crate::steps::*;

/// What a step does with a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Address,
}

type Each<'a, 'db> = &'a mut dyn FnMut(&mut Place<'db>, Access);

pub fn places_of_step<'db>(kind: &mut StepKind<'db>, each: Each<'_, 'db>) {
    let StepKind::Set { to, value } = kind else { return };
    match value {
        Value::Use(operand)
        | Value::Repeat { item: operand, .. }
        | Value::Cast { from: operand, .. }
        | Value::Not(operand)
        | Value::Negate(operand) => place_of_operand(operand, each),
        Value::Binary { left, right, .. } => {
            place_of_operand(left, each);
            place_of_operand(right, each);
        }
        Value::Aggregate { fields, .. } => fields.iter_mut().for_each(|field| place_of_operand(field, each)),
        Value::Address(place) => each(place, Access::Address),
        Value::Len(place) | Value::Discriminant(place) => each(place, Access::Read),
    }
    each(to, Access::Write);
}

pub fn places_of_end<'db>(end: &mut End<'db>, each: Each<'_, 'db>) {
    match end {
        End::Goto(_) | End::Return | End::Unreachable { .. } | End::Refused(_) => {}
        End::Switch { value, .. } => place_of_operand(value, each),
        End::Drop { place, .. } => each(place, Access::Read),
        End::Call(Call { what, args, to, .. }) => {
            if let Callee::Pointer(pointer) = what {
                place_of_operand(pointer, each);
            }
            args.iter_mut().for_each(|arg| place_of_operand(arg, each));
            each(to, Access::Write);
        }
    }
}

/// What a panic reads.
pub fn places_of_cleanup<'db>(cleanup: &mut Cleanup<'db>, each: Each<'_, 'db>) {
    if cleanup.parts.is_empty() {
        each(&mut cleanup.place, Access::Read);
    }
    cleanup.parts.iter_mut().for_each(|part| place_of_operand(&mut part.value, each));
}

fn place_of_operand<'db>(operand: &mut Operand<'db>, each: Each<'_, 'db>) {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => each(place, Access::Read),
        Operand::Constant(_) => {}
    }
}
