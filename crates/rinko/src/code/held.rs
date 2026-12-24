//! A value in the middle of the work: in registers, or still in memory.
//!
//! Follows `value_and_place.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::{InstBuilder, MemFlagsData, StackSlot, StackSlotData, StackSlotKind, Type, Value, types};

use super::maker::{Done, Maker};
use super::pointer::Pointer;
use super::shape::{Piece, Shape};
use crate::world::TypeLayout;

#[derive(Clone, Debug)]
pub(crate) struct Held<'db> {
    pub form: Form,
    pub of: TypeLayout<'db>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Form {
    /// It has no bytes.
    Nothing,
    One(Value),
    Two(Value, Value),
    /// In memory that nothing writes to until the value is used.
    At(Pointer),
    /// The same for a slice, `str` or `dyn` value: with its length or table.
    AtWide(Pointer, Value),
}

impl<'db> Held<'db> {
    pub fn one(value: Value, of: TypeLayout<'db>) -> Held<'db> {
        Held { form: Form::One(value), of }
    }

    pub fn two(first: Value, second: Value, of: TypeLayout<'db>) -> Held<'db> {
        Held { form: Form::Two(first, second), of }
    }

    pub fn at(pointer: Pointer, of: TypeLayout<'db>) -> Held<'db> {
        Held { form: Form::At(pointer), of }
    }
}

/// The stack's own alignment on every computer Rinko makes code for.
const STACK_ALIGN_BYTES: u64 = 16;

/// Up to here a copy is written out, and is not a call of `memcpy`.
const WRITTEN_OUT_BYTES: u64 = 128;

impl<'db> Maker<'_, 'db> {
    pub fn shape(&self, of: &TypeLayout<'db>) -> Shape {
        Shape::of(&of.layout, self.world.data_layout())
    }

    /// The value in its one register.
    pub fn one(&mut self, held: &Held<'db>) -> Done<Value> {
        match (held.form, self.shape(&held.of)) {
            (Form::One(value), _) => Ok(value),
            (Form::At(at), Shape::One(ty)) => Ok(at.load(self, ty)),
            (Form::At(_), _) | (Form::Two(..) | Form::Nothing | Form::AtWide(..), _) => Err(self.refuse_type("a value of one register", &held.of)),
        }
    }

    /// The value in its two registers.
    pub fn two(&mut self, held: &Held<'db>) -> Done<(Value, Value)> {
        match (held.form, self.shape(&held.of)) {
            (Form::Two(first, second), _) => Ok((first, second)),
            (Form::At(at), Shape::Two(first, second, second_at)) => {
                let one: Value = at.load(self, first);
                let other: Pointer = at.plus(self, u64::from(second_at));
                Ok((one, other.load(self, second)))
            }
            _ => Err(self.refuse_type("a value of two registers", &held.of)),
        }
    }

    /// The value in its registers, when it fits in them.
    pub fn in_registers(&mut self, held: Held<'db>) -> Held<'db> {
        let Form::At(at) = held.form else { return held };
        let form: Form = match self.shape(&held.of) {
            Shape::Nothing => Form::Nothing,
            Shape::One(ty) => Form::One(at.load(self, ty)),
            Shape::Two(first, second, second_at) => {
                let one: Value = at.load(self, first);
                let other: Pointer = at.plus(self, u64::from(second_at));
                Form::Two(one, other.load(self, second))
            }
            Shape::Memory => held.form,
        };
        Held { form, of: held.of }
    }

    /// The part of a value that starts `at` bytes in, as a value of its own.
    /// `part` with the whole's size is the same bytes as another type.
    pub fn part(&mut self, held: &Held<'db>, at: u64, part: TypeLayout<'db>) -> Done<Held<'db>> {
        let part_shape: Shape = self.shape(&part);
        let form: Form = match (held.form, self.shape(&held.of).piece(at, part_shape)) {
            (_, Some(Piece::Nothing)) => Form::Nothing,
            (Form::At(pointer), _) => Form::At(pointer.plus(self, at)),
            (Form::One(value), Some(Piece::Whole)) | (Form::Two(value, _), Some(Piece::First)) | (Form::Two(_, value), Some(Piece::Second)) => {
                let Shape::One(ty) = part_shape else { return Err(self.refuse_type("a part of a value", &part)) };
                Form::One(self.as_type(value, ty))
            }
            (Form::Two(first, second), Some(Piece::Whole)) => {
                let Shape::Two(first_ty, second_ty, _) = part_shape else { return Err(self.refuse_type("a part of a value", &part)) };
                Form::Two(self.as_type(first, first_ty), self.as_type(second, second_ty))
            }
            (Form::One(_) | Form::Two(..) | Form::Nothing, _) => {
                let pointer: Pointer = self.in_memory(held)?;
                Form::At(pointer.plus(self, at))
            }
            (Form::AtWide(..), _) => return Err(self.refuse_type("a part of a value without a fixed size", &held.of)),
        };
        Ok(self.in_registers(Held { form, of: part }))
    }

    pub fn field(&mut self, held: &Held<'db>, field: u32) -> Done<Held<'db>> {
        let part: TypeLayout<'db> = self.world.field(&held.of, None, field)?;
        self.part(held, held.of.field_offset_bytes(field), part)
    }

    /// The same bytes as another type of the same size.
    pub fn as_layout(&mut self, held: &Held<'db>, to: TypeLayout<'db>) -> Done<Held<'db>> {
        if let (Form::Nothing, false) = (held.form, to.has_no_bytes()) {
            return Err(self.refuse_type("no bytes as a value", &to));
        }
        self.part(held, 0, to)
    }

    /// The value's address. A value in registers is written to the stack.
    pub fn in_memory(&mut self, held: &Held<'db>) -> Done<Pointer> {
        match held.form {
            Form::At(at) | Form::AtWide(at, _) => Ok(at),
            Form::Nothing => Ok(Pointer::nowhere(held.of.align_bytes())),
            Form::One(_) | Form::Two(..) => {
                let slot: Pointer = self.stack_space(held.of.size_bytes(), held.of.align_bytes())?;
                self.write(slot, held)?;
                Ok(slot)
            }
        }
    }

    /// Writes the value to memory.
    pub fn write(&mut self, to: Pointer, held: &Held<'db>) -> Done<()> {
        match self.in_registers(held.clone()).form {
            Form::Nothing => {}
            Form::One(value) => to.store(self, value),
            Form::Two(first, second) => {
                let Shape::Two(_, _, second_at) = self.shape(&held.of) else { return Err(self.refuse_type("a value of two registers", &held.of)) };
                to.store(self, first);
                let other: Pointer = to.plus(self, u64::from(second_at));
                other.store(self, second);
            }
            Form::At(from) if from.is_same(&to) => {}
            Form::At(from) => self.copy_bytes(to, from, held.of.size_bytes()),
            Form::AtWide(..) => return Err(self.refuse_type("a copy of a value without a fixed size", &held.of)),
        }
        Ok(())
    }

    /// Copies memory. The two may be the same place, but not overlap.
    pub fn copy_bytes(&mut self, to: Pointer, from: Pointer, count: u64) {
        if count > WRITTEN_OUT_BYTES {
            let (to, from): (Value, Value) = (to.address(self), from.address(self));
            let count: Value = self.usize(count);
            return self.call_memcpy(to, from, count);
        }
        let mut done: u64 = 0;
        for ty in [types::I8X16, types::I64, types::I32, types::I16, types::I8] {
            while count - done >= u64::from(ty.bytes()) {
                let from: Pointer = from.plus(self, done);
                let value: Value = from.load(self, ty);
                let to: Pointer = to.plus(self, done);
                to.store(self, value);
                done += u64::from(ty.bytes());
            }
        }
    }

    pub fn stack_space(&mut self, size_bytes: u64, align_bytes: u64) -> Done<Pointer> {
        if size_bytes == 0 {
            return Ok(Pointer::nowhere(align_bytes));
        }
        let extra: u64 = if align_bytes > STACK_ALIGN_BYTES { align_bytes } else { 0 };
        let size: u32 = u32::try_from(size_bytes + extra).ok().filter(|size| *size <= i32::MAX as u32).ok_or_else(|| self.refuse(format!("a value of {size_bytes} bytes on the stack")))?;
        let align_shift: u8 = align_bytes.min(STACK_ALIGN_BYTES).trailing_zeros() as u8;
        let slot = self.bcx.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, size, align_shift));
        if extra == 0 {
            return Ok(Pointer::stack(slot));
        }
        let start: Value = Pointer::stack(slot).address(self);
        let up: Value = self.bcx.ins().iadd_imm_s(start, align_bytes as i64 - 1);
        Ok(Pointer::new(self.bcx.ins().band_imm_s(up, -(align_bytes as i64))))
    }

    /// Room for a byte or an address.
    pub fn small_slot(&mut self, size_bytes: u32) -> StackSlot {
        self.bcx.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, size_bytes, size_bytes.trailing_zeros() as u8))
    }

    /// The same bits in a register of another type.
    pub fn as_type(&mut self, value: Value, to: Type) -> Value {
        match self.bcx.func.dfg.value_type(value) == to {
            true => value,
            false => {
                let flags = MemFlagsData::new().with_endianness(cranelift_codegen::ir::Endianness::Little);
                self.bcx.ins().bitcast(to, flags, value)
            }
        }
    }
}
