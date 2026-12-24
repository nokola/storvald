//! Intrinsics that steps can say in another way: a question about a type is a
//! number, a `transmute` the same bytes as another type. All others stay
//! calls, but need not end a block.

use hir_def::CallableDefId;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::fill::{Done, Filler};
use super::types::low_bytes;
use crate::code::is_same_in_registers;
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Instance, Resolved, World};

/// What a call becomes.
enum Became<'db> {
    /// It returns this.
    Value(Value<'db>),
    Set(Place<'db>, Value<'db>),
    Nothing,
    /// Nothing comes after it.
    End,
    /// As it is.
    Same,
    /// A call that ends its block: machine code may find that nothing comes
    /// after it, or it runs code of the program's own.
    SameAtEnd,
}

impl<'db> Filler<'_, 'db> {
    pub fn intrinsic(&mut self, name: &str, instance: Instance<'db>, call: Call<'db>, block: &mut Block<'db>) -> Done<()> {
        if name == "const_eval_select" {
            return self.at_run_time(instance, call, block);
        }
        let became: Became<'db> = self.became(name, instance, &call)?;
        let end = |then: Option<BlockId>| then.map_or(End::Unreachable { why: None }, End::Goto);
        let kind: StepKind<'db> = match became {
            Became::Value(value) => StepKind::Set { to: call.to, value },
            Became::Set(to, value) => StepKind::Set { to, value },
            Became::Nothing => {
                block.end = end(call.then);
                return Ok(());
            }
            Became::End => {
                block.end = End::Unreachable { why: None };
                return Ok(());
            }
            Became::Same if call.then.is_some() => {
                block.end = end(call.then);
                let call = Call { then: None, ..call };
                block.steps.push(Step { kind: StepKind::Intrinsic(call), span: block.end_span, at_panic: block.end_at_panic });
                return Ok(());
            }
            Became::Same | Became::SameAtEnd => {
                block.end = End::Call(call);
                return Ok(());
            }
        };
        if let StepKind::Set { to, value } = &kind {
            self.note_number(to, value);
        }
        block.steps.push(Step::new(kind, block.end_span));
        block.end = end(call.then);
        Ok(())
    }

    fn became(&mut self, name: &str, instance: Instance<'db>, call: &Call<'db>) -> Done<Became<'db>> {
        let missing = || Refusal::anywhere(format!("`{name}` with other types"));
        let asked = || instance.args.as_slice().first().and_then(|arg| arg.ty()).ok_or_else(missing);
        let number = |number: Constant<'db>| Ok(Became::Value(Value::Use(Operand::Constant(number))));
        match name {
            "unreachable" | "abort" => Ok(Became::End),
            "assume" | "cold_path" | "forget" => Ok(Became::Nothing),
            "is_val_statically_known" | "ub_checks" => number(self.bool(false)),
            "overflow_checks" => number(self.bool(self.world.has_debug_assertions(self.world.krate))),
            "size_of" => number(self.usize(self.size_bytes(asked()?)?)),
            "align_of" | "min_align_of" => number(self.usize(self.world.layout(asked()?)?.align_bytes())),
            "size_of_val" | "align_of_val" | "min_align_of_val" if self.world.layout(asked()?)?.is_sized() => {
                let of = self.world.layout(asked()?)?;
                number(self.usize(if name == "size_of_val" { of.size_bytes() } else { of.align_bytes() }))
            }
            "needs_drop" => number(self.bool(self.world.needs_drop(asked()?))),
            "variant_count" => number(self.usize(self.world.enum_variants(asked()?).map_or(0, |variants| variants.len() as u64))),
            "likely" | "unlikely" => Ok(match call.args.first() {
                Some(condition) => Became::Value(Value::Use(condition.clone())),
                None => Became::Same,
            }),
            "transmute" | "transmute_unchecked" => Ok(self.transmuted(call)),
            "read_via_copy" => Ok(match call.args.first().and_then(behind) {
                Some(place) => Became::Value(Value::Use(Operand::Copy(place))),
                None => Became::Same,
            }),
            "write_via_move" => Ok(match call.args.as_slice() {
                [pointer, value] if let Some(place) = behind(pointer) => Became::Set(place, Value::Use(value.clone())),
                _ => Became::Same,
            }),
            "discriminant_value" if self.world.enum_variants(asked()?).is_some() => Ok(match call.args.first().and_then(behind) {
                Some(place) => Became::Value(Value::Discriminant(place)),
                None => Became::Same,
            }),
            "assert_inhabited" if !self.world.layout(asked()?)?.is_uninhabited() => Ok(Became::Nothing),
            "assert_inhabited" | "assert_zero_valid" | "assert_mem_uninitialized_valid" | "catch_unwind" => Ok(Became::SameAtEnd),
            _ => Ok(Became::Same),
        }
    }

    /// The same place as another type, where that needs no memory of its own.
    fn transmuted(&self, call: &Call<'db>) -> Became<'db> {
        let [value @ (Operand::Copy(place) | Operand::Move(place))] = call.args.as_slice() else { return Became::Same };
        let to: Option<Ty<'db>> = super::types::type_of_place(self.world, &self.locals, &call.to);
        let (Some(from), Some(to)) = (self.type_of(value), to) else { return Became::Same };
        let (Ok(from_layout), Ok(to_layout)) = (self.world.layout(from), self.world.layout(to)) else { return Became::Same };
        if from == to {
            return Became::Value(Value::Use(value.clone()));
        }
        if from_layout.size_bytes() != to_layout.size_bytes() || !is_same_in_registers(self.world, &from_layout, &to_layout) {
            return Became::Same;
        }
        let place: Place<'db> = place.then(Part::As(to));
        Became::Value(Value::Use(match value {
            Operand::Move(_) => Operand::Move(place),
            _ => Operand::Copy(place),
        }))
    }

    /// `const_eval_select(args, in_a_const, while_it_runs)`: calls the last one.
    fn at_run_time(&mut self, instance: Instance<'db>, call: Call<'db>, block: &mut Block<'db>) -> Done<()> {
        let function: Option<Ty<'db>> = instance.args.as_slice().get(2).and_then(|arg| arg.ty());
        let tuple: Option<&Operand<'db>> = call.args.first();
        if let Some(TyKind::FnDef(id, types)) = function.map(|ty| ty.kind())
            && let CallableDefId::FunctionId(id) = id.0
            && let Some(args) = tuple.and_then(|tuple| self.items(tuple))
        {
            return self.call_of(id, types, args, call.to, call.then, block);
        }
        block.end = End::Call(call);
        Ok(())
    }

    /// A tuple's items one by one.
    fn items(&self, tuple: &Operand<'db>) -> Option<Vec<Operand<'db>>> {
        let ty: Ty<'db> = self.type_of(tuple)?;
        let TyKind::Tuple(items) = ty.kind() else { return None };
        let count: u32 = items.as_slice().len() as u32;
        match tuple {
            Operand::Copy(place) => Some((0..count).map(|field| Operand::Copy(place.then(Part::Field(field)))).collect()),
            Operand::Move(place) => Some((0..count).map(|field| Operand::Move(place.then(Part::Field(field)))).collect()),
            Operand::Constant(_) => (count == 0).then(Vec::new),
        }
    }
}

/// What the intrinsic answers, when all that it is asked with is known.
pub(super) fn worked_out<'db>(world: &World<'db>, call: &Call<'db>) -> Option<Constant<'db>> {
    let Callee::Known(resolved) = &call.what else { return None };
    let Resolved::Intrinsic { name, .. } = &**resolved else { return None };
    let [Operand::Constant(Constant::Bits { bits: one, ty }), Operand::Constant(Constant::Bits { bits: other, .. })] = call.args.as_slice() else { return None };
    if !matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_)) {
        return None;
    }
    let bits: u128 = match name.as_str() {
        "unchecked_add" | "wrapping_add" => one.wrapping_add(*other),
        "unchecked_sub" | "wrapping_sub" => one.wrapping_sub(*other),
        "unchecked_mul" | "wrapping_mul" => one.wrapping_mul(*other),
        _ => return None,
    };
    Some(Constant::Bits { bits: low_bytes(bits, world.layout(*ty).ok()?.size_bytes()), ty: *ty })
}

/// What a pointer points at.
fn behind<'db>(pointer: &Operand<'db>) -> Option<Place<'db>> {
    match pointer {
        Operand::Copy(place) | Operand::Move(place) => Some(place.then(Part::Deref)),
        Operand::Constant(_) => None,
    }
}
