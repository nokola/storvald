//! Memory that several threads work on.
//!
//! Every one is as strict as `Ordering::SeqCst`: more than what was asked for
//! is always right.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{AtomicRmwOp, InstBuilder, MemFlagsData, Type, Value};

use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::shape::Shape;
use crate::world::TypeLayout;

/// The widest number that a processor changes in one go.
const WIDEST_BITS: u32 = 64;

impl<'db> Maker<'_, 'db> {
    pub(super) fn atomic(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        if let "atomic_fence" | "atomic_singlethreadfence" = ask.name {
            self.bcx.ins().fence();
            return Ok(Did::It);
        }
        let of: TypeLayout<'db> = self.asked_layout(ask, 0)?;
        let ty: Type = match self.shape(&of) {
            Shape::One(ty) if ty.is_int() && ty.bits() <= WIDEST_BITS => ty,
            _ => return Err(self.refuse_type(&format!("`{}` of", ask.name), &of)),
        };
        let flags: MemFlagsData = MemFlagsData::trusted();
        let at: Value = self.asked_one(ask, 0)?;
        let op: AtomicRmwOp = match ask.name {
            "atomic_load" => {
                let value: Value = self.bcx.ins().atomic_load(ty, flags, at);
                return self.give(ask, value);
            }
            "atomic_store" => {
                let value: Value = self.asked_one(ask, 1)?;
                self.bcx.ins().atomic_store(flags, value, at);
                return Ok(Did::It);
            }
            "atomic_cxchg" | "atomic_cxchgweak" => {
                let (expected, new): (Value, Value) = (self.asked_one(ask, 1)?, self.asked_one(ask, 2)?);
                let old: Value = self.bcx.ins().atomic_cas(flags, at, expected, new);
                let is_done: Value = self.bcx.ins().icmp(IntCC::Equal, old, expected);
                self.store(ask.to, &Held::two(old, is_done, ask.to.of.clone()))?;
                return Ok(Did::It);
            }
            "atomic_xchg" => AtomicRmwOp::Xchg,
            "atomic_xadd" => AtomicRmwOp::Add,
            "atomic_xsub" => AtomicRmwOp::Sub,
            "atomic_and" => AtomicRmwOp::And,
            "atomic_nand" => AtomicRmwOp::Nand,
            "atomic_or" => AtomicRmwOp::Or,
            "atomic_xor" => AtomicRmwOp::Xor,
            "atomic_max" => AtomicRmwOp::Smax,
            "atomic_min" => AtomicRmwOp::Smin,
            "atomic_umax" => AtomicRmwOp::Umax,
            "atomic_umin" => AtomicRmwOp::Umin,
            _ => return Ok(Did::Not),
        };
        let by: Value = self.asked_one(ask, 1)?;
        let old: Value = self.bcx.ins().atomic_rmw(ty, flags, op, at, by);
        self.give(ask, old)
    }
}
