//! How a type sits in registers: as one of them, as two, or not at all.

use cranelift_codegen::ir::{Type, types};
use hir_ty::layout::Layout;
use rustc_abi::{BackendRepr, Float, Integer, Primitive, Scalar, TargetDataLayout};

/// The largest vector that machine code holds in one register on every
/// computer Rinko makes code for. Longer ones stay in memory.
const VECTOR_BYTES: u64 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// It has no bytes.
    Nothing,
    One(Type),
    /// The number: how many bytes after the start the second part is.
    Two(Type, Type, u32),
    /// Larger, or without a fixed size: machine code knows its address.
    Memory,
}

/// Which registers of a value are a part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Nothing,
    Whole,
    First,
    Second,
}

impl Shape {
    pub fn of(layout: &Layout, data_layout: &TargetDataLayout) -> Shape {
        let ty = |scalar: Scalar| type_of(scalar, data_layout);
        match layout.backend_repr {
            BackendRepr::Scalar(one) => Shape::One(ty(one)),
            BackendRepr::ScalarPair(first, second) => {
                let at: u64 = first.size(data_layout).align_to(second.align(data_layout).abi).bytes();
                Shape::Two(ty(first), ty(second), at as u32)
            }
            BackendRepr::SimdVector { element, count } if layout.size.bytes() == VECTOR_BYTES => ty(element).by(count as u32).map_or(Shape::Memory, Shape::One),
            BackendRepr::Memory { sized: true } if layout.size.bytes() == 0 => Shape::Nothing,
            _ => Shape::Memory,
        }
    }

    /// The registers with the part that starts `at` bytes in. `None`: only
    /// memory has it as a part.
    pub fn piece(self, at: u64, part: Shape) -> Option<Piece> {
        let is_same = |one: Type, other: Type| one.bytes() == other.bytes();
        match (self, part) {
            (_, Shape::Nothing) => Some(Piece::Nothing),
            (Shape::One(whole), Shape::One(part)) if at == 0 && is_same(whole, part) => Some(Piece::Whole),
            (Shape::Two(first, _, _), Shape::One(part)) if at == 0 && is_same(first, part) => Some(Piece::First),
            (Shape::Two(_, second, second_at), Shape::One(part)) if at == u64::from(second_at) && is_same(second, part) => Some(Piece::Second),
            (Shape::Two(first, second, second_at), Shape::Two(part_first, part_second, part_at)) => {
                (at == 0 && second_at == part_at && is_same(first, part_first) && is_same(second, part_second)).then_some(Piece::Whole)
            }
            _ => None,
        }
    }

    pub fn is_in_registers(self) -> bool {
        matches!(self, Shape::One(_) | Shape::Two(..))
    }
}

pub(crate) fn type_of(scalar: Scalar, data_layout: &TargetDataLayout) -> Type {
    match scalar.primitive() {
        Primitive::Int(size, _) => match size {
            Integer::I8 => types::I8,
            Integer::I16 => types::I16,
            Integer::I32 => types::I32,
            Integer::I64 => types::I64,
            Integer::I128 => types::I128,
        },
        Primitive::Float(size) => match size {
            Float::F16 => types::F16,
            Float::F32 => types::F32,
            Float::F64 => types::F64,
            Float::F128 => types::F128,
        },
        Primitive::Pointer(_) => match data_layout.pointer_size().bits() {
            32 => types::I32,
            _ => types::I64,
        },
    }
}
