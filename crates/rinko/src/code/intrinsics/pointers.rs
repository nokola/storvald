//! Addresses, and what is kept beside them: a length or a table.

use cranelift_codegen::ir::{InstBuilder, Value};
use hir_ty::next_solver::Ty;

use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::shape::Shape;
use crate::world::TypeLayout;

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_pointers(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        match ask.name {
            "offset" => {
                let pointer: Ty<'db> = self.asked_type(ask, 0)?;
                let to: Ty<'db> = pointer.builtin_deref(true).ok_or_else(|| self.refuse(format!("`offset` of `{}`", self.world.type_name(pointer))))?;
                self.moved_pointer(ask, to)
            }
            "arith_offset" => {
                let to: Ty<'db> = self.asked_type(ask, 0)?;
                self.moved_pointer(ask, to)
            }
            // `FnPtr::addr`: `World::resolve` sends it here.
            "rinko_fn_ptr_addr" => {
                let address: Value = self.asked_one(ask, 0)?;
                self.give(ask, address)
            }
            "ptr_mask" => {
                let (pointer, mask): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
                let masked: Value = self.bcx.ins().band(pointer, mask);
                self.give(ask, masked)
            }
            "ptr_offset_from" | "ptr_offset_from_unsigned" => {
                let size: u64 = self.asked_layout(ask, 0)?.size_bytes();
                let (pointer, base): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
                let bytes: Value = self.bcx.ins().isub(pointer, base);
                let items: Value = match size {
                    0 | 1 => bytes,
                    _ if size.is_power_of_two() => self.bcx.ins().sshr_imm_u(bytes, i64::from(size.trailing_zeros())),
                    _ => self.bcx.ins().sdiv_imm_s(bytes, size as i64),
                };
                self.give(ask, items)
            }
            "slice_get_unchecked" => {
                let item: TypeLayout<'db> = self.asked_layout(ask, 2)?;
                let slice: Held<'db> = self.asked_held(ask, 0)?;
                let (start, _): (Value, Value) = self.two(&slice)?;
                let index: Value = self.asked_one(ask, 1)?;
                let bytes: Value = self.times(index, item.size_bytes());
                let at: Value = self.bcx.ins().iadd(start, bytes);
                self.give(ask, at)
            }
            "aggregate_raw_ptr" => {
                let address: Value = self.asked_one(ask, 0)?;
                let Shape::Two(..) = self.shape(&ask.to.of) else { return self.give(ask, address) };
                let extra: Value = self.asked_one(ask, 1)?;
                self.store(ask.to, &Held::two(address, extra, ask.to.of.clone()))?;
                Ok(Did::It)
            }
            "ptr_metadata" => {
                let pointer: Held<'db> = self.asked_held(ask, 0)?;
                match self.shape(&pointer.of) {
                    Shape::Two(..) => {
                        let (_, extra): (Value, Value) = self.two(&pointer)?;
                        self.give(ask, extra)
                    }
                    _ => Ok(Did::It),
                }
            }
            "vtable_size" | "vtable_align" => {
                let table: Value = self.asked_one(ask, 0)?;
                let entry: usize = if ask.name == "vtable_size" { crate::code::table::SIZE_ENTRY } else { crate::code::table::ALIGN_ENTRY };
                let number: Value = self.table_entry(table, entry);
                self.give(ask, number)
            }
            _ => Ok(Did::Not),
        }
    }

    /// The second argument is how many items to go on.
    fn moved_pointer(&mut self, ask: &Ask<'_, 'db>, to: Ty<'db>) -> Done<Did> {
        let size: u64 = self.world.layout(to)?.size_bytes();
        let (pointer, count): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
        let bytes: Value = self.times(count, size);
        let moved: Value = self.bcx.ins().iadd(pointer, bytes);
        self.give(ask, moved)
    }
}
