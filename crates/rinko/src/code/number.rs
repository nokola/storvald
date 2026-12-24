//! Arithmetic and comparisons.
//!
//! Follows `num.rs` and `codegen_i128.rs` of rustc_codegen_cranelift (MIT or
//! Apache-2.0).

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::fold::calculated;
use super::held::{Form, Held};
use super::maker::{Done, Maker};
use super::panic::{overflow_text, zero_text};
use crate::steps::{BinaryOp, Constant, Operand};
use crate::world::TypeLayout;

/// What to do when a number grows too large.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overflow {
    Panics,
    /// Drops the bits that do not fit.
    Wraps,
}

pub(crate) fn is_signed(ty: Ty<'_>) -> bool {
    matches!(ty.kind(), TyKind::Int(_))
}

impl<'db> Maker<'_, 'db> {
    pub fn binary(&mut self, op: BinaryOp, left: &Operand<'db>, right: &Operand<'db>) -> Done<Held<'db>> {
        let one: Held<'db> = self.operand(left)?;
        let other: Held<'db> = self.operand(right)?;
        // A number written in the source is known to be right.
        let known: Option<u128> = match right {
            Operand::Constant(Constant::Bits { bits, .. }) => Some(*bits),
            _ => None,
        };
        let overflow: Overflow = if self.checks.are_for_overflow(self.span) { Overflow::Panics } else { Overflow::Wraps };
        self.calculate(op, &one, &other, overflow, known)
    }

    /// `known`: the right side's bits, where the source has them.
    pub fn calculate(&mut self, op: BinaryOp, left: &Held<'db>, right: &Held<'db>, overflow: Overflow, known: Option<u128>) -> Done<Held<'db>> {
        if let Some(known) = self.already_known(op, left, right)? {
            return Ok(known);
        }
        if let Some(value) = self.compared(op, left, right)? {
            let bool: TypeLayout<'db> = self.world.layout(self.world.interner().default_types().types.bool)?;
            return Ok(Held::one(value, bool));
        }
        let (one, other): (Value, Value) = (self.one(left)?, self.one(right)?);
        let value: Value = match left.of.ty.kind() {
            TyKind::Float(_) => self.float_arithmetic(op, one, other)?,
            _ => {
                let is_signed: bool = is_signed(left.of.ty);
                self.int_arithmetic(op, one, other, is_signed, overflow, known)?
            }
        };
        Ok(Held::one(value, left.of.clone()))
    }

    /// The result when both sides are written in the code: `size_of::<T>() ==
    /// 0` decides which of a generic function's ways are made at all.
    fn already_known(&mut self, op: BinaryOp, left: &Held<'db>, right: &Held<'db>) -> Done<Option<Held<'db>>> {
        let (Form::One(one), Form::One(other)) = (left.form, right.form) else { return Ok(None) };
        let (Some(one_bits), Some(other_bits)) = (self.known_number(one), self.known_number(other)) else { return Ok(None) };
        let ty: Type = self.type_of(one);
        let Some(bits) = calculated(op, one_bits, other_bits, u64::from(ty.bytes()), left.of.ty) else { return Ok(None) };
        Ok(Some(match conditions(op, false) {
            Some(_) => Held::one(self.bool(bits != 0), self.world.layout(self.world.interner().default_types().types.bool)?),
            None => Held::one(self.int(ty, bits), left.of.clone()),
        }))
    }

    /// `None`: `op` is no comparison.
    fn compared(&mut self, op: BinaryOp, left: &Held<'db>, right: &Held<'db>) -> Done<Option<Value>> {
        let Some((int, float)) = conditions(op, is_signed(left.of.ty)) else { return Ok(None) };
        if let (Form::Two(..), Form::Two(..)) = (left.form, right.form) {
            return self.wide_pointers_compared(int, left, right).map(Some);
        }
        if let TyKind::FnDef(..) | TyKind::Tuple(_) = left.of.ty.kind() {
            return Err(self.refuse_type("a comparison of", &left.of));
        }
        let (one, other): (Value, Value) = (self.one(left)?, self.one(right)?);
        let ty: Type = self.type_of(one);
        if ty == types::F16 || ty == types::F128 {
            return Err(self.refuse("`f16` and `f128` numbers"));
        }
        Ok(Some(match ty.is_float() {
            true => self.bcx.ins().fcmp(float, one, other),
            false => self.bcx.ins().icmp(int, one, other),
        }))
    }

    fn wide_pointers_compared(&mut self, condition: IntCC, left: &Held<'db>, right: &Held<'db>) -> Done<Value> {
        let (one, one_extra): (Value, Value) = self.two(left)?;
        let (other, other_extra): (Value, Value) = self.two(right)?;
        let ins = |make: &mut Self, condition: IntCC, one: Value, other: Value| make.bcx.ins().icmp(condition, one, other);
        let address: Value = ins(self, condition, one, other);
        let extra: Value = ins(self, condition, one_extra, other_extra);
        Ok(match condition {
            IntCC::Equal => self.bcx.ins().band(address, extra),
            IntCC::NotEqual => self.bcx.ins().bor(address, extra),
            _ => {
                let is_same: Value = ins(self, IntCC::Equal, one, other);
                self.bcx.ins().select(is_same, extra, address)
            }
        })
    }

    fn float_arithmetic(&mut self, op: BinaryOp, one: Value, other: Value) -> Done<Value> {
        let ty: Type = self.type_of(one);
        if ty != types::F32 && ty != types::F64 {
            return Err(self.refuse("`f16` and `f128` numbers"));
        }
        Ok(match op {
            BinaryOp::Add => self.bcx.ins().fadd(one, other),
            BinaryOp::Sub => self.bcx.ins().fsub(one, other),
            BinaryOp::Mul => self.bcx.ins().fmul(one, other),
            BinaryOp::Div => self.bcx.ins().fdiv(one, other),
            BinaryOp::Rem => self.call_foreign(if ty == types::F32 { "fmodf" } else { "fmod" }, &[ty], &[one, other])[0],
            _ => return Err(self.refuse(format!("`{op:?}` of floats"))),
        })
    }

    fn int_arithmetic(&mut self, op: BinaryOp, one: Value, other: Value, is_signed: bool, overflow: Overflow, known: Option<u128>) -> Done<Value> {
        let ty: Type = self.type_of(one);
        let is_checked: bool = overflow == Overflow::Panics;
        Ok(match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul if is_checked => {
                let (value, has_overflow): (Value, Value) = self.with_overflow(op, one, other, is_signed)?;
                self.panic_if(has_overflow, overflow_text(op))?;
                value
            }
            BinaryOp::Add | BinaryOp::AddWraps => self.bcx.ins().iadd(one, other),
            // An address can have a number added to it, but not taken away.
            BinaryOp::Sub | BinaryOp::SubWraps if let Some(known) = known.filter(|_| ty.bits() < 128) => {
                let below_zero: Value = self.int(ty, known.wrapping_neg() & (u128::MAX >> (128 - ty.bits())));
                self.bcx.ins().iadd(one, below_zero)
            }
            BinaryOp::Sub | BinaryOp::SubWraps => self.bcx.ins().isub(one, other),
            BinaryOp::Mul | BinaryOp::MulWraps => self.bcx.ins().imul(one, other),
            BinaryOp::Div | BinaryOp::Rem => {
                self.check_division(op, one, other, is_signed, known)?;
                self.divided(op, one, other, is_signed)
            }
            BinaryOp::BitXor => self.bcx.ins().bxor(one, other),
            BinaryOp::BitAnd => self.bcx.ins().band(one, other),
            BinaryOp::BitOr => self.bcx.ins().bor(one, other),
            BinaryOp::Shl | BinaryOp::Shr => {
                if is_checked && known.is_none_or(|known| known >= u128::from(ty.bits())) {
                    let is_too_far: Value = self.is_at_least(other, u128::from(ty.bits()));
                    self.panic_if(is_too_far, overflow_text(op))?;
                }
                self.shifted(op, one, other, is_signed)
            }
            _ => return Err(self.refuse(format!("`{op:?}` of numbers"))),
        })
    }

    /// As a number without a sign.
    fn is_at_least(&mut self, value: Value, least: u128) -> Value {
        let ty: Type = self.type_of(value);
        // One of 8 bits is always below 256.
        if ty.bits() < 128 && least >> ty.bits() != 0 {
            return self.bool(false);
        }
        let least: Value = self.int(ty, least);
        self.bcx.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, value, least)
    }

    /// Bits of `by` that would shift too far are dropped.
    pub fn shifted(&mut self, op: BinaryOp, value: Value, by: Value, is_signed: bool) -> Value {
        let by: Value = match self.type_of(by) {
            types::I128 => self.bcx.ins().ireduce(types::I64, by),
            _ => by,
        };
        match (op, is_signed) {
            (BinaryOp::Shl, _) => self.bcx.ins().ishl(value, by),
            (_, true) => self.bcx.ins().sshr(value, by),
            (_, false) => self.bcx.ins().ushr(value, by),
        }
    }

    fn check_division(&mut self, op: BinaryOp, one: Value, other: Value, is_signed: bool, known: Option<u128>) -> Done<()> {
        let ty: Type = self.type_of(one);
        if known.is_none_or(|known| known == 0) {
            let zero: Value = self.int(ty, 0);
            let is_zero: Value = self.bcx.ins().icmp(IntCC::Equal, other, zero);
            self.panic_if(is_zero, zero_text(op))?;
        }
        let minus_one: u128 = u128::MAX >> (128 - ty.bits());
        if is_signed && known.is_none_or(|known| known == minus_one) {
            let minus_one: Value = self.int(ty, minus_one);
            let smallest: Value = self.int(ty, 1 << (ty.bits() - 1));
            let is_minus_one: Value = self.bcx.ins().icmp(IntCC::Equal, other, minus_one);
            let is_smallest: Value = self.bcx.ins().icmp(IntCC::Equal, one, smallest);
            let is_too_large: Value = self.bcx.ins().band(is_minus_one, is_smallest);
            self.panic_if(is_too_large, overflow_text(op))?;
        }
        Ok(())
    }

    pub fn divided(&mut self, op: BinaryOp, one: Value, other: Value, is_signed: bool) -> Value {
        let ty: Type = self.type_of(one);
        if ty == types::I128 {
            let name: &str = match (op, is_signed) {
                (BinaryOp::Div, false) => "__udivti3",
                (BinaryOp::Div, true) => "__divti3",
                (_, false) => "__umodti3",
                (_, true) => "__modti3",
            };
            return self.call_with_i128(name, &[one, other]);
        }
        match (op, is_signed) {
            (BinaryOp::Div, false) => self.bcx.ins().udiv(one, other),
            (BinaryOp::Div, true) => self.bcx.ins().sdiv(one, other),
            (_, false) => self.bcx.ins().urem(one, other),
            (_, true) => self.bcx.ins().srem(one, other),
        }
    }

    /// The number without the bits that do not fit, and whether there were
    /// any.
    pub fn with_overflow(&mut self, op: BinaryOp, one: Value, other: Value, is_signed: bool) -> Done<(Value, Value)> {
        let is_wide: bool = self.type_of(one) == types::I128;
        Ok(match (op, is_signed) {
            (BinaryOp::Add, false) => self.bcx.ins().uadd_overflow(one, other),
            (BinaryOp::Add, true) => self.bcx.ins().sadd_overflow(one, other),
            (BinaryOp::Sub, false) => self.bcx.ins().usub_overflow(one, other),
            (BinaryOp::Sub, true) => self.bcx.ins().ssub_overflow(one, other),
            (BinaryOp::Mul, _) if is_wide => self.wide_product(one, other, is_signed),
            (BinaryOp::Mul, false) => self.bcx.ins().umul_overflow(one, other),
            (BinaryOp::Mul, true) => self.bcx.ins().smul_overflow(one, other),
            _ => return Err(self.refuse(format!("`{op:?}` with overflow"))),
        })
    }

    /// `i128` times `i128`, and whether it is too large.
    ///
    /// Done on the sizes of the numbers, without their signs: of two parts of
    /// 64 bits each, at most one may have an upper one.
    fn wide_product(&mut self, one: Value, other: Value, is_signed: bool) -> (Value, Value) {
        let product: Value = self.bcx.ins().imul(one, other);
        let signs: Value = self.bcx.ins().bxor(one, other);
        let (one, other): (Value, Value) = match is_signed {
            true => (self.size_of_number(one), self.size_of_number(other)),
            false => (one, other),
        };
        let (one_low, one_high): (Value, Value) = self.bcx.ins().isplit(one);
        let (other_low, other_high): (Value, Value) = self.bcx.ins().isplit(other);
        let has_one: Value = self.bcx.ins().icmp_imm_u(IntCC::NotEqual, one_high, 0);
        let has_other: Value = self.bcx.ins().icmp_imm_u(IntCC::NotEqual, other_high, 0);
        let has_both: Value = self.bcx.ins().band(has_one, has_other);
        // The parts that come 64 bits higher: at most one of them is not 0.
        let cross_one: (Value, Value) = self.bcx.ins().umul_overflow(one_high, other_low);
        let cross_other: (Value, Value) = self.bcx.ins().umul_overflow(one_low, other_high);
        let cross: Value = self.bcx.ins().iadd(cross_one.0, cross_other.0);
        let high: Value = self.bcx.ins().umulhi(one_low, other_low);
        let sum: (Value, Value) = self.bcx.ins().uadd_overflow(high, cross);
        let mut has_overflow: Value = has_both;
        for one in [cross_one.1, cross_other.1, sum.1] {
            has_overflow = self.bcx.ins().bor(has_overflow, one);
        }
        if is_signed {
            // The size must also leave room for the sign. A product that is
            // negative may be larger by one.
            let low: Value = self.bcx.ins().imul(one_low, other_low);
            let size: Value = self.bcx.ins().iconcat(low, sum.0);
            let (_, signs_high): (Value, Value) = self.bcx.ins().isplit(signs);
            let is_negative: Value = self.bcx.ins().ushr_imm_u(signs_high, 63);
            let limit: Value = self.int(types::I128, i128::MAX as u128);
            let is_negative: Value = self.bcx.ins().uextend(types::I128, is_negative);
            let limit: Value = self.bcx.ins().iadd(limit, is_negative);
            let is_too_large: Value = self.bcx.ins().icmp(IntCC::UnsignedGreaterThan, size, limit);
            has_overflow = self.bcx.ins().bor(has_overflow, is_too_large);
        }
        (product, has_overflow)
    }

    /// A signed number without its sign.
    fn size_of_number(&mut self, value: Value) -> Value {
        let ty: Type = self.type_of(value);
        let zero: Value = self.int(ty, 0);
        let is_negative: Value = self.bcx.ins().icmp(IntCC::SignedLessThan, value, zero);
        let negated: Value = self.bcx.ins().isub(zero, value);
        self.bcx.ins().select(is_negative, negated, value)
    }

    /// Calls one of the functions every compiled Rust program has for `i128`.
    ///
    /// They follow C's convention, which on Windows takes one by its address
    /// and gives it back in a vector register.
    pub fn call_with_i128(&mut self, name: &str, args: &[Value]) -> Value {
        if self.target.rules != super::target::CRules::WindowsX64 {
            return self.call_foreign(name, &[types::I128], args)[0];
        }
        let args: Vec<Value> = args.iter().map(|arg| self.by_address(*arg)).collect();
        let returned: Value = self.call_foreign(name, &[types::I64X2], &args)[0];
        self.as_type(returned, types::I128)
    }

    /// An `i128` as Windows passes it. Any other value as it is.
    pub fn by_address(&mut self, value: Value) -> Value {
        if self.type_of(value) != types::I128 {
            return value;
        }
        let slot = self.bcx.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(cranelift_codegen::ir::StackSlotKind::ExplicitSlot, 16, 4));
        let slot = super::pointer::Pointer::stack(slot);
        slot.store(self, value);
        slot.address(self)
    }

    pub fn not(&mut self, operand: &Operand<'db>) -> Done<Held<'db>> {
        let held: Held<'db> = self.operand(operand)?;
        let value: Value = self.one(&held)?;
        let value: Value = match held.of.ty.kind() {
            TyKind::Bool if let Some(known) = self.known_number(value) => self.bool(known == 0),
            TyKind::Bool => self.bcx.ins().icmp_imm_u(IntCC::Equal, value, 0),
            _ => self.bcx.ins().bnot(value),
        };
        Ok(Held::one(value, held.of))
    }

    pub fn negated(&mut self, operand: &Operand<'db>) -> Done<Held<'db>> {
        let held: Held<'db> = self.operand(operand)?;
        let value: Value = self.one(&held)?;
        let ty: Type = self.type_of(value);
        if ty == types::F16 || ty == types::F128 {
            return Err(self.refuse("`f16` and `f128` numbers"));
        }
        if ty.is_float() {
            return Ok(Held::one(self.bcx.ins().fneg(value), held.of));
        }
        if self.checks.are_for_overflow(self.span) && !matches!(operand, Operand::Constant(_)) {
            let smallest: Value = self.int(ty, 1 << (ty.bits() - 1));
            let is_smallest: Value = self.bcx.ins().icmp(IntCC::Equal, value, smallest);
            self.panic_if(is_smallest, "attempt to negate with overflow")?;
        }
        let zero: Value = self.int(ty, 0);
        Ok(Held::one(self.bcx.ins().isub(zero, value), held.of))
    }
}

pub(crate) fn conditions(op: BinaryOp, is_signed: bool) -> Option<(IntCC, FloatCC)> {
    Some(match (op, is_signed) {
        (BinaryOp::Eq, _) => (IntCC::Equal, FloatCC::Equal),
        (BinaryOp::Ne, _) => (IntCC::NotEqual, FloatCC::NotEqual),
        (BinaryOp::Lt, true) => (IntCC::SignedLessThan, FloatCC::LessThan),
        (BinaryOp::Lt, false) => (IntCC::UnsignedLessThan, FloatCC::LessThan),
        (BinaryOp::Le, true) => (IntCC::SignedLessThanOrEqual, FloatCC::LessThanOrEqual),
        (BinaryOp::Le, false) => (IntCC::UnsignedLessThanOrEqual, FloatCC::LessThanOrEqual),
        (BinaryOp::Gt, true) => (IntCC::SignedGreaterThan, FloatCC::GreaterThan),
        (BinaryOp::Gt, false) => (IntCC::UnsignedGreaterThan, FloatCC::GreaterThan),
        (BinaryOp::Ge, true) => (IntCC::SignedGreaterThanOrEqual, FloatCC::GreaterThanOrEqual),
        (BinaryOp::Ge, false) => (IntCC::UnsignedGreaterThanOrEqual, FloatCC::GreaterThanOrEqual),
        _ => return None,
    })
}
