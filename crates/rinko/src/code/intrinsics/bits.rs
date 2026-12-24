//! Arithmetic with other rules than `+` has, and work on single bits.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::number::is_signed;
use crate::steps::BinaryOp;

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_bits(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let of_one: bool = matches!(ask.name, "ctpop" | "ctlz" | "ctlz_nonzero" | "cttz" | "cttz_nonzero" | "bswap" | "bitreverse");
        let of_two: bool = matches!(
            ask.name,
            "rotate_left" | "rotate_right" | "add_with_overflow" | "sub_with_overflow" | "mul_with_overflow" | "saturating_add" | "saturating_sub" | "three_way_compare" | "disjoint_bitor" | "integer_min" | "integer_max"
        );
        let op: Option<BinaryOp> = plain_op(ask.name);
        if !of_one && !of_two && op.is_none() {
            return Ok(Did::Not);
        }
        let ty: Ty<'db> = self.asked_type(ask, 0)?;
        if !matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_) | TyKind::Bool | TyKind::Char) {
            return Err(self.refuse(format!("`{}` of `{}`", ask.name, self.world.type_name(ty))));
        }
        let one: Value = self.asked_one(ask, 0)?;
        if of_one {
            return self.of_one_number(ask, one);
        }
        let other: Value = self.asked_one(ask, 1)?;
        let is_signed: bool = is_signed(ty);
        let result: Value = match op {
            Some(BinaryOp::Add) => self.bcx.ins().iadd(one, other),
            Some(BinaryOp::Sub) => self.bcx.ins().isub(one, other),
            Some(BinaryOp::Mul) => self.bcx.ins().imul(one, other),
            Some(op @ (BinaryOp::Div | BinaryOp::Rem)) => self.divided(op, one, other, is_signed),
            Some(op) => self.shifted(op, one, other, is_signed),
            None => return self.of_two_numbers(ask, one, other, is_signed),
        };
        self.give(ask, result)
    }

    fn of_one_number(&mut self, ask: &Ask<'_, 'db>, value: Value) -> Done<Did> {
        let ty: Type = self.type_of(value);
        let result: Value = match ask.name {
            "ctpop" => self.bcx.ins().popcnt(value),
            "ctlz" | "ctlz_nonzero" => self.bcx.ins().clz(value),
            "cttz" | "cttz_nonzero" => self.bcx.ins().ctz(value),
            "bitreverse" => self.bcx.ins().bitrev(value),
            _ if ty.bits() == 8 => value,
            _ => self.bcx.ins().bswap(value),
        };
        let returns: Type = match self.shape(&ask.to.of) {
            crate::code::shape::Shape::One(ty) => ty,
            _ => ty,
        };
        let result: Value = self.int_as(result, false, returns);
        self.give(ask, result)
    }

    fn of_two_numbers(&mut self, ask: &Ask<'_, 'db>, one: Value, other: Value, is_signed: bool) -> Done<Did> {
        let result: Value = match ask.name {
            "rotate_left" => self.bcx.ins().rotl(one, other),
            "rotate_right" => self.bcx.ins().rotr(one, other),
            "disjoint_bitor" => self.bcx.ins().bor(one, other),
            "integer_min" | "integer_max" => {
                let condition: IntCC = match (ask.name == "integer_min", is_signed) {
                    (true, true) => IntCC::SignedLessThan,
                    (true, false) => IntCC::UnsignedLessThan,
                    (false, true) => IntCC::SignedGreaterThan,
                    (false, false) => IntCC::UnsignedGreaterThan,
                };
                let is_first: Value = self.bcx.ins().icmp(condition, one, other);
                self.bcx.ins().select(is_first, one, other)
            }
            "three_way_compare" => {
                let (more, less): (IntCC, IntCC) = match is_signed {
                    true => (IntCC::SignedGreaterThan, IntCC::SignedLessThan),
                    false => (IntCC::UnsignedGreaterThan, IntCC::UnsignedLessThan),
                };
                // `Less` is -1, `Equal` 0, `Greater` 1.
                let is_more: Value = self.bcx.ins().icmp(more, one, other);
                let is_less: Value = self.bcx.ins().icmp(less, one, other);
                self.bcx.ins().isub(is_more, is_less)
            }
            "saturating_add" => self.limited(BinaryOp::Add, one, other, is_signed)?,
            "saturating_sub" => self.limited(BinaryOp::Sub, one, other, is_signed)?,
            _ => {
                let op: BinaryOp = match ask.name {
                    "add_with_overflow" => BinaryOp::Add,
                    "sub_with_overflow" => BinaryOp::Sub,
                    _ => BinaryOp::Mul,
                };
                let (value, has_overflow): (Value, Value) = self.with_overflow(op, one, other, is_signed)?;
                self.store(ask.to, &Held::two(value, has_overflow, ask.to.of.clone()))?;
                return Ok(Did::It);
            }
        };
        self.give(ask, result)
    }

    /// The largest or smallest number where the result does not fit.
    pub(super) fn limited(&mut self, op: BinaryOp, one: Value, other: Value, is_signed: bool) -> Done<Value> {
        let ty: Type = self.type_of(one);
        let (value, has_overflow): (Value, Value) = self.with_overflow(op, one, other, is_signed)?;
        let all_ones: u128 = u128::MAX >> (128 - ty.bits());
        let limit: Value = match (is_signed, op) {
            (false, BinaryOp::Add) => self.int(ty, all_ones),
            (false, _) => self.int(ty, 0),
            (true, _) => {
                // It can only leave the range on the side `one` is on.
                let smallest: Value = self.int(ty, 1 << (ty.bits() - 1));
                let largest: Value = self.int(ty, all_ones >> 1);
                let zero: Value = self.int(ty, 0);
                let is_negative: Value = self.bcx.ins().icmp(IntCC::SignedLessThan, one, zero);
                self.bcx.ins().select(is_negative, smallest, largest)
            }
        };
        Ok(self.bcx.ins().select(has_overflow, limit, value))
    }
}

/// The ones that are an operator without its checks.
fn plain_op(name: &str) -> Option<BinaryOp> {
    Some(match name {
        "wrapping_add" | "unchecked_add" => BinaryOp::Add,
        "wrapping_sub" | "unchecked_sub" => BinaryOp::Sub,
        "wrapping_mul" | "unchecked_mul" => BinaryOp::Mul,
        "unchecked_div" | "exact_div" => BinaryOp::Div,
        "unchecked_rem" => BinaryOp::Rem,
        "unchecked_shl" => BinaryOp::Shl,
        "unchecked_shr" => BinaryOp::Shr,
        _ => return None,
    })
}
