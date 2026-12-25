//! Arithmetic on numbers that are known while the code is made.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;
use rustc_type_ir::{FloatTy, IntTy};

use crate::steps::BinaryOp;

/// The number with its sign, from its lowest bytes.
fn with_sign(bits: u128, size: u64) -> i128 {
    let shift: u32 = 128 - size as u32 * 8;
    (bits << shift) as i128 >> shift
}

/// `size`: of `one`, in bytes. A comparison gives 0 or 1. `None` too where
/// Rust would panic.
pub(crate) fn calculated(op: BinaryOp, one: u128, other: u128, size: u64, ty: Ty<'_>) -> Option<u128> {
    let truth = |is_it: bool| Some(u128::from(is_it));
    let compared = |order: Option<std::cmp::Ordering>| match op {
        BinaryOp::Eq => Some(order.is_some_and(|it| it.is_eq())),
        BinaryOp::Ne => Some(!order.is_some_and(|it| it.is_eq())),
        BinaryOp::Lt => Some(order.is_some_and(|it| it.is_lt())),
        BinaryOp::Le => Some(order.is_some_and(|it| it.is_le())),
        BinaryOp::Gt => Some(order.is_some_and(|it| it.is_gt())),
        BinaryOp::Ge => Some(order.is_some_and(|it| it.is_ge())),
        _ => None,
    };
    if let TyKind::Float(kind) = ty.kind() {
        let (one_float, other_float): (f64, f64) = match kind {
            FloatTy::F32 => (f64::from(f32::from_bits(one as u32)), f64::from(f32::from_bits(other as u32))),
            FloatTy::F64 => (f64::from_bits(one as u64), f64::from_bits(other as u64)),
            _ => return None,
        };
        if let Some(is_it) = compared(one_float.partial_cmp(&other_float)) {
            return truth(is_it);
        }
        // Each is rounded to its own size once: that is exact for the first four,
        // and a remainder needs no rounding.
        let value: f64 = match op {
            BinaryOp::Add => one_float + other_float,
            BinaryOp::Sub => one_float - other_float,
            BinaryOp::Mul => one_float * other_float,
            BinaryOp::Div => one_float / other_float,
            BinaryOp::Rem => one_float % other_float,
            _ => return None,
        };
        return bits_of_float(value, kind);
    }
    if let BinaryOp::Shl | BinaryOp::Shr = op {
        let by: u32 = u32::try_from(other).ok().filter(|by| u64::from(*by) < size * 8)?;
        let value: u128 = match (op, ty.kind()) {
            (BinaryOp::Shl, _) => one << by,
            (_, TyKind::Int(_)) => (with_sign(one, size) >> by) as u128,
            _ => one >> by,
        };
        return Some(low_bytes(value, size));
    }
    if let BinaryOp::AddWraps | BinaryOp::SubWraps | BinaryOp::MulWraps = op {
        let value: u128 = match op {
            BinaryOp::AddWraps => one.wrapping_add(other),
            BinaryOp::SubWraps => one.wrapping_sub(other),
            _ => one.wrapping_mul(other),
        };
        return Some(low_bytes(value, size));
    }
    let value: u128 = match ty.kind() {
        TyKind::Int(_) => {
            let (one, other): (i128, i128) = (with_sign(one, size), with_sign(other, size));
            if let Some(is_it) = compared(Some(one.cmp(&other))) {
                return truth(is_it);
            }
            let value: i128 = match op {
                BinaryOp::Add => one.checked_add(other)?,
                BinaryOp::Sub => one.checked_sub(other)?,
                BinaryOp::Mul => one.checked_mul(other)?,
                BinaryOp::Div => one.checked_div(other)?,
                BinaryOp::Rem => one.checked_rem(other)?,
                BinaryOp::BitXor => one ^ other,
                BinaryOp::BitAnd => one & other,
                BinaryOp::BitOr => one | other,
                _ => return None,
            };
            if with_sign(value as u128, size) != value {
                return None;
            }
            value as u128
        }
        _ => {
            if let Some(is_it) = compared(Some(one.cmp(&other))) {
                return truth(is_it);
            }
            match op {
                BinaryOp::Add => one.checked_add(other)?,
                BinaryOp::Sub => one.checked_sub(other)?,
                BinaryOp::Mul => one.checked_mul(other)?,
                BinaryOp::Div => one.checked_div(other)?,
                BinaryOp::Rem => one.checked_rem(other)?,
                BinaryOp::BitXor => one ^ other,
                BinaryOp::BitAnd => one & other,
                BinaryOp::BitOr => one | other,
                _ => return None,
            }
        }
    };
    if size < 16 && !matches!(ty.kind(), TyKind::Int(_)) && value >> (size * 8) != 0 {
        return None;
    }
    Some(low_bytes(value, size))
}

/// The bits of a float that was worked out here. `None`: of a kind that never
/// is.
///
/// Needed because `f64::NAN` is `0.0 / 0.0`: the processor gives that a minus
/// sign, and rustc does not. So does `fmod` of Linux for `1.0 % 0.0`.
fn bits_of_float(value: f64, kind: FloatTy) -> Option<u128> {
    let value: f64 = if value.is_nan() { f64::NAN } else { value };
    match kind {
        FloatTy::F32 => Some(u128::from((value as f32).to_bits())),
        FloatTy::F64 => Some(u128::from(value.to_bits())),
        _ => None,
    }
}

/// The low bytes of a number that has `size` of them.
pub(crate) fn low_bytes(bits: u128, size: u64) -> u128 {
    if size >= 16 { bits } else { bits & ((1 << (size * 8)) - 1) }
}

/// `as` from a number of one type to another of `size` bytes.
pub(crate) fn cast_number(bits: u128, from: Ty<'_>, to: Ty<'_>, size: u64) -> Option<u128> {
    let from_size: u64 = match from.kind() {
        TyKind::Int(IntTy::I8) => 1,
        TyKind::Int(IntTy::I16) => 2,
        TyKind::Int(IntTy::I32) => 4,
        TyKind::Int(IntTy::I64 | IntTy::Isize) => 8,
        _ => 16,
    };
    let is_whole = |ty: Ty<'_>| matches!(ty.kind(), TyKind::Int(_) | TyKind::Uint(_) | TyKind::Bool | TyKind::Char);
    match (from.kind(), to.kind()) {
        _ if is_whole(from) && is_whole(to) => Some(low_bytes(with_sign(bits, from_size) as u128, size)),
        (TyKind::Float(FloatTy::F32), TyKind::Float(kind @ FloatTy::F64)) => bits_of_float(f64::from(f32::from_bits(bits as u32)), kind),
        (TyKind::Float(FloatTy::F64), TyKind::Float(kind @ FloatTy::F32)) => bits_of_float(f64::from_bits(bits as u64), kind),
        (_, TyKind::Float(kind)) if is_whole(from) => {
            let is_signed: bool = matches!(from.kind(), TyKind::Int(_));
            let value: i128 = with_sign(bits, from_size);
            Some(match (kind, is_signed) {
                (FloatTy::F32, true) => u128::from((value as f32).to_bits()),
                (FloatTy::F32, false) => u128::from((bits as f32).to_bits()),
                (FloatTy::F64, true) => u128::from((value as f64).to_bits()),
                (FloatTy::F64, false) => u128::from((bits as f64).to_bits()),
                _ => return None,
            })
        }
        _ => None,
    }
}
