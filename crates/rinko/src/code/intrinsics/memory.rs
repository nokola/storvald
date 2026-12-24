//! Reading, writing, copying and comparing memory.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};

use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::pointer::Pointer;
use crate::code::shape::Shape;
use crate::code::spot::Spot;
use crate::world::TypeLayout;

/// Up to here a copy of a known size is written out, and is not a call.
const WRITTEN_OUT_BYTES: u64 = 64;

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_memory(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        match ask.name {
            "copy" | "copy_nonoverlapping" => {
                let (from, to): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
                self.copy_items(ask, to, from, ask.name == "copy")
            }
            "volatile_copy_memory" | "volatile_copy_nonoverlapping_memory" => {
                let (to, from): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
                self.copy_items(ask, to, from, ask.name == "volatile_copy_memory")
            }
            "write_bytes" | "volatile_set_memory" => {
                let item: TypeLayout<'db> = self.asked_layout(ask, 0)?;
                let (to, byte, count): (Value, Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?, self.asked_one(ask, 2)?);
                if !item.has_no_bytes() {
                    let bytes: Value = self.times(count, item.size_bytes());
                    let byte: Value = self.int_as(byte, false, types::I32);
                    let pointer: Type = self.pointer();
                    self.call_foreign("memset", &[pointer], &[to, byte, bytes]);
                }
                Ok(Did::It)
            }
            "read_via_copy" | "volatile_load" | "unaligned_volatile_load" => {
                let item: TypeLayout<'db> = self.asked_layout(ask, 0)?;
                let from: Value = self.asked_one(ask, 0)?;
                let held: Held<'db> = self.read(&Spot::at(Pointer::new(from), item));
                self.store(ask.to, &held)?;
                Ok(Did::It)
            }
            "write_via_move" | "volatile_store" | "unaligned_volatile_store" | "nontemporal_store" => {
                let to: Value = self.asked_one(ask, 0)?;
                let held: Held<'db> = self.asked_held(ask, 1)?;
                self.write(Pointer::new(to), &held)?;
                Ok(Did::It)
            }
            // `*b = x`, without a copy of `x` on the stack.
            "write_box_via_move" => {
                let (boxed, value): (Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?);
                let to: Spot<'db> = self.behind(&boxed)?;
                let to: Pointer = to.pointer().ok_or_else(|| self.refuse_type("a write into", &boxed.of))?;
                self.write(to, &value)?;
                self.store(ask.to, &boxed)?;
                Ok(Did::It)
            }
            "transmute" | "transmute_unchecked" => {
                let held: Held<'db> = self.asked_held(ask, 0)?;
                let held: Held<'db> = self.as_layout(&held, ask.to.of.clone())?;
                self.store(ask.to, &held)?;
                Ok(Did::It)
            }
            "typed_swap_nonoverlapping" => self.swap(ask),
            "raw_eq" => self.is_same_memory(ask),
            "compare_bytes" => {
                let args: [Value; 3] = [self.asked_one(ask, 0)?, self.asked_one(ask, 1)?, self.asked_one(ask, 2)?];
                let order: Value = self.call_foreign("memcmp", &[types::I32], &args)[0];
                self.give(ask, order)
            }
            "prefetch_read_data" | "prefetch_write_data" | "prefetch_read_instruction" | "prefetch_write_instruction" => Ok(Did::It),
            _ => Ok(Did::Not),
        }
    }

    /// The third argument is how many items.
    fn copy_items(&mut self, ask: &Ask<'_, 'db>, to: Value, from: Value, may_overlap: bool) -> Done<Did> {
        let item: TypeLayout<'db> = self.asked_layout(ask, 0)?;
        let count: Value = self.asked_one(ask, 2)?;
        let size: u64 = item.size_bytes();
        if size == 0 {
            return Ok(Did::It);
        }
        if let Some(bytes) = self.known_number(count).and_then(|count| (count as u64).checked_mul(size)).filter(|bytes| *bytes <= WRITTEN_OUT_BYTES) {
            self.move_bytes(Pointer::new(to), Pointer::new(from), bytes);
            return Ok(Did::It);
        }
        let bytes: Value = self.times(count, size);
        let pointer: Type = self.pointer();
        self.call_foreign(if may_overlap { "memmove" } else { "memcpy" }, &[pointer], &[to, from, bytes]);
        Ok(Did::It)
    }

    /// Reads all before it writes any: the two may overlap.
    fn move_bytes(&mut self, to: Pointer, from: Pointer, count: u64) {
        let mut parts: Vec<(u64, Value)> = Vec::new();
        let mut done: u64 = 0;
        for ty in [types::I8X16, types::I64, types::I32, types::I16, types::I8] {
            while count - done >= u64::from(ty.bytes()) {
                let from: Pointer = from.plus(self, done);
                parts.push((done, from.load(self, ty)));
                done += u64::from(ty.bytes());
            }
        }
        for (at, part) in parts {
            let to: Pointer = to.plus(self, at);
            to.store(self, part);
        }
    }

    fn swap(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let of: TypeLayout<'db> = self.asked_layout(ask, 0)?;
        let one = Pointer::new(self.asked_one(ask, 0)?);
        let other = Pointer::new(self.asked_one(ask, 1)?);
        let mut first: Held<'db> = self.read(&Spot::at(one, of.clone()));
        let second: Held<'db> = self.read(&Spot::at(other, of.clone()));
        if self.shape(&of) == Shape::Memory {
            let space: Pointer = self.stack_space(of.size_bytes(), of.align_bytes())?;
            self.copy_bytes(space, one, of.size_bytes());
            first = Held::at(space, of);
        }
        self.write(one, &second)?;
        self.write(other, &first)?;
        Ok(Did::It)
    }

    fn is_same_memory(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let size: u64 = self.asked_layout(ask, 0)?.size_bytes();
        let (one, other): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
        let as_number: Option<Type> = match size {
            0 => return self.give_bool(ask, true),
            1 | 2 | 4 | 8 | 16 => Type::int(size as u16 * 8),
            _ => None,
        };
        let is_same: Value = match as_number {
            Some(ty) => {
                let (one, other): (Value, Value) = (Pointer::new(one).load(self, ty), Pointer::new(other).load(self, ty));
                self.bcx.ins().icmp(IntCC::Equal, one, other)
            }
            None => {
                let size: Value = self.usize(size);
                let order: Value = self.call_foreign("memcmp", &[types::I32], &[one, other, size])[0];
                self.bcx.ins().icmp_imm_u(IntCC::Equal, order, 0)
            }
        };
        self.give(ask, is_same)
    }
}
