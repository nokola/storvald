//! The types of places and operands.

use hir_def::EnumVariantId;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::steps::*;
use crate::world::World;

/// `None`: a part of an array that is no single item, or a type that can't be
/// worked out.
pub(super) fn type_of_place<'db>(world: &World<'db>, locals: &[Local<'db>], place: &Place<'db>) -> Option<Ty<'db>> {
    type_of_path(world, locals[place.local.0 as usize].ty, &place.path)
}

pub(super) fn type_of_path<'db>(world: &World<'db>, ty: Ty<'db>, path: &[Part<'db>]) -> Option<Ty<'db>> {
    let start: (Ty<'db>, Option<EnumVariantId>) = (ty, None);
    let (ty, variant) = path.iter().try_fold(start, |(ty, variant), part| next_type(world, ty, variant, *part))?;
    // An enum taken as one of its variants is no value.
    variant.is_none().then_some(ty)
}

/// The type after one part of a path, and the variant that an enum is taken as
/// from there on.
pub(super) fn next_type<'db>(world: &World<'db>, ty: Ty<'db>, variant: Option<EnumVariantId>, part: Part<'db>) -> Option<(Ty<'db>, Option<EnumVariantId>)> {
    let next: Ty<'db> = match part {
        Part::Variant(id) => return Some((ty, Some(id))),
        Part::Deref => ty.builtin_deref(true).or_else(|| ty.boxed_ty())?,
        Part::Field(field) => world.field_type(ty, variant, field).ok()?,
        Part::Index(_) | Part::IndexInside { .. } | Part::ConstantIndex { .. } => match ty.kind() {
            TyKind::Array(item, _) | TyKind::Slice(item) => item,
            _ => return None,
        },
        Part::As(to) => to,
        Part::Subslice { .. } => match ty.kind() {
            TyKind::Slice(_) | TyKind::Str => ty,
            _ => return None,
        },
    };
    Some((next, None))
}

pub(super) fn type_of_operand<'db>(world: &World<'db>, locals: &[Local<'db>], operand: &Operand<'db>) -> Option<Ty<'db>> {
    match operand {
        Operand::Copy(place) | Operand::Move(place) => type_of_place(world, locals, place),
        Operand::Constant(constant) => match constant {
            Constant::Bits { ty, .. } | Constant::NoBytes(ty) | Constant::Param { ty, .. } | Constant::Static { ty, .. } | Constant::Promoted { ty, .. } | Constant::PromotedOf { ty, .. } => Some(*ty),
            Constant::Named(named) => Some(named.ty),
            Constant::Str(_) | Constant::Bytes(_) | Constant::CStr(_) => None,
        },
    }
}

/// A type whose value is a number that steps can have written in them.
pub(super) fn is_number(ty: Ty<'_>) -> bool {
    matches!(ty.kind(), TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_))
}

/// The low bytes of a number that has `size_bytes`.
pub(super) fn low_bytes(bits: u128, size_bytes: u64) -> u128 {
    if size_bytes >= 16 { bits } else { bits & ((1 << (size_bytes * 8)) - 1) }
}
