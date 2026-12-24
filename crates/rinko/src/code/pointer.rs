//! An address that is still in parts, so that a field of a local becomes one
//! instruction and not three.
//!
//! Follows `pointer.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::{InstBuilder, MemFlagsData, StackSlot, Type, Value, types};

use super::maker::Maker;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pointer {
    base: Base,
    offset_bytes: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    Address(Value),
    Stack(StackSlot),
    /// The address of something without bytes: any one that is not 0 and has
    /// the alignment.
    Nowhere(i64),
}

/// How Rinko reads and writes memory: it never traps where Rust is right, and
/// a packed struct's fields can be at any address.
fn flags() -> MemFlagsData {
    MemFlagsData::new().with_notrap()
}

impl Pointer {
    pub fn new(address: Value) -> Pointer {
        Pointer { base: Base::Address(address), offset_bytes: 0 }
    }

    pub fn stack(slot: StackSlot) -> Pointer {
        Pointer { base: Base::Stack(slot), offset_bytes: 0 }
    }

    pub fn nowhere(align_bytes: u64) -> Pointer {
        Pointer { base: Base::Nowhere(align_bytes as i64), offset_bytes: 0 }
    }

    pub fn is_same(&self, other: &Pointer) -> bool {
        self.base == other.base && self.offset_bytes == other.offset_bytes
    }

    /// Both start from one address. Two that do not can still meet.
    pub fn has_same_base(&self, other: &Pointer) -> bool {
        self.base == other.base
    }

    /// The stack slot that it is the start of.
    pub fn slot(&self) -> Option<StackSlot> {
        match self.base {
            Base::Stack(slot) if self.offset_bytes == 0 => Some(slot),
            _ => None,
        }
    }

    pub fn is_nowhere(&self) -> bool {
        matches!(self.base, Base::Nowhere(_))
    }

    pub fn address(self, make: &mut Maker<'_, '_>) -> Value {
        let ty: Type = make.pointer();
        match self.base {
            Base::Address(address) if self.offset_bytes == 0 => address,
            Base::Address(address) => make.bcx.ins().iadd_imm_s(address, i64::from(self.offset_bytes)),
            Base::Stack(slot) => make.bcx.ins().stack_addr(ty, slot, self.offset_bytes),
            Base::Nowhere(at) => make.bcx.ins().iconst(ty, at + i64::from(self.offset_bytes)),
        }
    }

    pub fn plus(self, make: &mut Maker<'_, '_>, bytes: u64) -> Pointer {
        self.shifted(make, bytes as i64)
    }

    /// As `plus`, or back when `bytes` is below 0.
    pub fn shifted(self, make: &mut Maker<'_, '_>, bytes: i64) -> Pointer {
        let together: Option<i32> = i32::try_from(bytes).ok().and_then(|bytes| self.offset_bytes.checked_add(bytes));
        match together {
            Some(offset_bytes) => Pointer { offset_bytes, ..self },
            None => {
                let address: Value = self.address(make);
                Pointer::new(make.bcx.ins().iadd_imm_s(address, bytes))
            }
        }
    }

    pub fn plus_value(self, make: &mut Maker<'_, '_>, bytes: Value) -> Pointer {
        match self.base {
            Base::Address(address) => Pointer { base: Base::Address(make.bcx.ins().iadd(address, bytes)), offset_bytes: self.offset_bytes },
            _ => {
                let address: Value = self.address(make);
                Pointer::new(make.bcx.ins().iadd(address, bytes))
            }
        }
    }

    pub fn load(self, make: &mut Maker<'_, '_>, ty: Type) -> Value {
        let pointer: Type = make.pointer();
        match self.base {
            // A processor reads them into a whole register anyway.
            Base::Address(address) if ty == types::I8 || ty == types::I16 => {
                let wide: Value = match ty {
                    types::I8 => make.bcx.ins().uload8(types::I64, flags(), address, self.offset_bytes),
                    _ => make.bcx.ins().uload16(types::I64, flags(), address, self.offset_bytes),
                };
                let value: Value = make.bcx.ins().ireduce(ty, wide);
                make.wide.insert(value, wide);
                value
            }
            Base::Address(address) => make.bcx.ins().load(ty, flags(), address, self.offset_bytes),
            Base::Stack(slot) => make.bcx.ins().stack_load(pointer, ty, slot, self.offset_bytes),
            Base::Nowhere(_) => {
                let address: Value = self.address(make);
                make.bcx.ins().load(ty, flags(), address, 0)
            }
        }
    }

    pub fn store(self, make: &mut Maker<'_, '_>, value: Value) {
        let pointer: Type = make.pointer();
        match self.base {
            Base::Address(address) => {
                make.bcx.ins().store(flags(), value, address, self.offset_bytes);
            }
            Base::Stack(slot) => {
                make.bcx.ins().stack_store(pointer, value, slot, self.offset_bytes);
            }
            Base::Nowhere(_) => {
                let address: Value = self.address(make);
                make.bcx.ins().store(flags(), value, address, 0);
            }
        }
    }
}
