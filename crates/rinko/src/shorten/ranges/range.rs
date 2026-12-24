//! A row of whole numbers, from the lowest to the highest.

use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::steps::BinaryOp;
use crate::world::World;

/// Both ends are in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub low: i128,
    pub high: i128,
}

impl Range {
    /// All numbers of a type. `None`: it is no whole number, or too large a
    /// one to work with here.
    pub fn of_type<'db>(world: &World<'db>, ty: Ty<'db>) -> Option<Range> {
        let is_signed: bool = match ty.kind() {
            TyKind::Bool => return Some(BOOL),
            TyKind::Char => return Some(Range { low: 0, high: i128::from(u32::from(char::MAX)) }),
            TyKind::Int(_) => true,
            TyKind::Uint(_) => false,
            _ => return None,
        };
        let bits: u64 = world.layout(ty).ok()?.size_bytes() * 8;
        Some(match (bits, is_signed) {
            (65.., _) => return None,
            (_, true) => Range { low: -(1 << (bits - 1)), high: (1 << (bits - 1)) - 1 },
            (_, false) => Range { low: 0, high: (1 << bits) - 1 },
        })
    }

    /// How far it is from one number of this type to another that wraps to
    /// it, the shorter way around.
    pub fn nearest(self, way: i64) -> i64 {
        let count: i128 = self.high - self.low + 1;
        let way: i128 = i128::from(way).rem_euclid(count);
        (if way > count / 2 { way - count } else { way }) as i64
    }

    pub fn only(number: i128) -> Range {
        Range { low: number, high: number }
    }

    pub fn is_empty(self) -> bool {
        self.low > self.high
    }

    pub fn is_in(self, other: Range) -> bool {
        other.low <= self.low && self.high <= other.high
    }

    pub fn with(self, other: Range) -> Range {
        Range { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    pub fn within(self, other: Range) -> Range {
        Range { low: self.low.max(other.low), high: self.high.min(other.high) }
    }

    /// Of all four corners.
    pub fn product(self, other: Range) -> Range {
        let corner = |one: i128, other: i128| one.saturating_mul(other);
        let corners: [i128; 4] = [corner(self.low, other.low), corner(self.low, other.high), corner(self.high, other.low), corner(self.high, other.high)];
        Range { low: corners.into_iter().min().unwrap_or(i128::MIN), high: corners.into_iter().max().unwrap_or(i128::MAX) }
    }
}

pub const BOOL: Range = Range { low: 0, high: 1 };

/// Before it is cut to what the type can be.
pub fn sum(op: BinaryOp, one: Range, other: Range) -> Range {
    match op {
        BinaryOp::Add | BinaryOp::AddWraps => Range { low: one.low + other.low, high: one.high + other.high },
        BinaryOp::Sub | BinaryOp::SubWraps => Range { low: one.low - other.high, high: one.high - other.low },
        _ => one.product(other),
    }
}

/// Without a number at one of its ends.
pub fn without(range: Range, number: i128) -> Range {
    Range { low: range.low + i128::from(range.low == number), high: range.high - i128::from(range.high == number) }
}
