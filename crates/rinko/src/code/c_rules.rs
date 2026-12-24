//! How C functions take and return values, on each kind of computer.
//!
//! Follows `x86_win64.rs`, `x86_64.rs` and `aarch64.rs` of
//! `rustc_target::callconv` (MIT or Apache-2.0).

use cranelift_codegen::ir::{AbiParam, ArgumentPurpose, Type, types};
use hir_def::EnumVariantId;
use hir_ty::layout::Variants;
use rustc_abi::{BackendRepr, FieldsShape, Integer, Primitive};
use smallvec::{SmallVec, smallvec};

use super::pass::{Pass, PieceAt, extended_to_32, int_of_size};
use super::shape::{Shape, type_of};
use super::target::{CRules, Target};
use crate::refusal::Refusal;
use crate::world::{TypeLayout, World};

type Done<T> = Result<T, Refusal>;

pub(crate) fn passes<'db>(world: &World<'db>, target: &Target, params: &[TypeLayout<'db>], returned: &TypeLayout<'db>) -> Done<(Vec<Pass>, Pass)> {
    match target.rules {
        CRules::WindowsX64 => {
            let returns: Pass = windows_x64(world, returned, true);
            Ok((params.iter().map(|of| windows_x64(world, of, false)).collect(), returns))
        }
        CRules::SystemVX64 => {
            let mut left = RegistersLeft { ints: 6, floats: 8 };
            let returns: Pass = system_v_x64(world, returned, true, &mut left)?;
            Ok((params.iter().map(|of| system_v_x64(world, of, false, &mut left)).collect::<Done<_>>()?, returns))
        }
        CRules::Arm64 | CRules::AppleArm64 => {
            let is_apple: bool = target.rules == CRules::AppleArm64;
            Ok((params.iter().map(|of| arm64(world, of, false, is_apple)).collect::<Done<_>>()?, arm64(world, returned, true, is_apple)?))
        }
    }
}

const ADDRESS: Type = types::I64;

fn windows_x64(world: &World<'_>, of: &TypeLayout<'_>, is_returned: bool) -> Pass {
    let data_layout = world.data_layout();
    let size: u64 = of.size_bytes();
    if of.has_no_bytes() {
        // C has no such type. rustc passes an address, as Clang does.
        return if is_returned { Pass::Nothing } else { Pass::Address(AbiParam::new(ADDRESS)) };
    }
    match of.repr() {
        BackendRepr::Scalar(one) => match one.primitive() {
            Primitive::Int(Integer::I128, _) if is_returned => Pass::Pieces(smallvec![(0, AbiParam::new(types::I8X16))]),
            _ if size > 8 => Pass::Address(AbiParam::new(ADDRESS)),
            _ => Pass::One(extended_to_32(one, type_of(one, data_layout))),
        },
        BackendRepr::SimdVector { .. } => match Shape::of(&of.layout, data_layout) {
            Shape::One(vector) => Pass::One(AbiParam::new(vector)),
            _ => Pass::Address(AbiParam::new(ADDRESS)),
        },
        _ => match size {
            1 | 2 | 4 | 8 => Pass::Pieces(smallvec![(0, AbiParam::new(int_of_size(size)))]),
            _ => Pass::Address(AbiParam::new(ADDRESS)),
        },
    }
}

struct RegistersLeft {
    ints: usize,
    floats: usize,
}

/// What 8 bytes of a value hold. A mix of both counts as numbers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Int,
    Float,
}

fn system_v_x64<'db>(world: &World<'db>, of: &TypeLayout<'db>, is_returned: bool, left: &mut RegistersLeft) -> Done<Pass> {
    if of.has_no_bytes() {
        return Ok(Pass::Nothing);
    }
    let data_layout = world.data_layout();
    let size: u64 = of.size_bytes();
    let mut classes: [Option<Class>; 2] = [None; 2];
    let fits: bool = size <= 16 && !matches!(of.repr(), BackendRepr::SimdVector { .. }) && classify(world, of, 0, &mut classes)?;
    let ints: usize = classes.iter().filter(|class| **class == Some(Class::Int)).count();
    let floats: usize = classes.iter().filter(|class| **class == Some(Class::Float)).count();
    let has_room: bool = is_returned || (ints <= left.ints && floats <= left.floats);
    if fits && has_room && !is_returned {
        left.ints -= ints;
        left.floats -= floats;
    }
    if !of.layout.is_aggregate() {
        return Ok(match (of.repr(), Shape::of(&of.layout, data_layout)) {
            (BackendRepr::Scalar(one), Shape::One(ty)) if !is_returned || one.is_bool() => Pass::One(extended_to_32(one, ty)),
            (_, Shape::One(ty)) => Pass::One(AbiParam::new(ty)),
            _ => Pass::Address(AbiParam::new(ADDRESS)),
        });
    }
    if !fits || !has_room {
        if is_returned {
            left.ints -= 1;
            return Ok(Pass::Address(AbiParam::new(ADDRESS)));
        }
        let bytes: u32 = size.next_multiple_of(8) as u32;
        return Ok(Pass::Stack(AbiParam::special(ADDRESS, ArgumentPurpose::StructArgument(bytes))));
    }
    let mut pieces: SmallVec<[PieceAt; 2]> = SmallVec::new();
    for (index, class) in classes.iter().enumerate() {
        let at: u64 = index as u64 * 8;
        let bytes: u64 = size.saturating_sub(at).min(8);
        let ty: Type = match class {
            None => continue,
            Some(Class::Int) => int_of_size(bytes),
            Some(Class::Float) if bytes == 4 => types::F32,
            Some(Class::Float) => types::F64,
        };
        pieces.push((at as u32, AbiParam::new(ty)));
    }
    Ok(Pass::Pieces(pieces))
}

/// Finds out what each 8 bytes hold. `false`: a field is not where its
/// alignment asks for, so the whole goes through memory.
fn classify<'db>(world: &World<'db>, of: &TypeLayout<'db>, at: u64, classes: &mut [Option<Class>; 2]) -> Done<bool> {
    if of.has_no_bytes() {
        return Ok(true);
    }
    if !at.is_multiple_of(of.align_bytes()) {
        return Ok(false);
    }
    let class: Class = match of.repr() {
        BackendRepr::Scalar(one) if matches!(one.primitive(), Primitive::Float(_)) => Class::Float,
        BackendRepr::Scalar(_) => Class::Int,
        BackendRepr::SimdVector { .. } => Class::Float,
        _ => {
            for (part, offset) in parts(world, of)? {
                if !classify(world, &part, at + offset, classes)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
    };
    let last: u64 = (at + of.size_bytes() - 1) / 8;
    for one in &mut classes[(at / 8) as usize..=last as usize] {
        *one = Some(one.map_or(class, |before| before.min(class)));
    }
    Ok(true)
}

fn arm64<'db>(world: &World<'db>, of: &TypeLayout<'db>, is_returned: bool, is_apple: bool) -> Done<Pass> {
    if of.has_no_bytes() {
        return Ok(Pass::Nothing);
    }
    let data_layout = world.data_layout();
    let size: u64 = of.size_bytes();
    if !of.layout.is_aggregate() {
        return Ok(match (of.repr(), Shape::of(&of.layout, data_layout)) {
            (BackendRepr::Scalar(one), Shape::One(ty)) if is_apple => Pass::One(extended_to_32(one, ty)),
            (_, Shape::One(ty)) => Pass::One(AbiParam::new(ty)),
            _ => return Err(Refusal::anywhere("a vector in a call of C on this processor")),
        });
    }
    // Up to four floats of one kind go into float registers.
    let mut float: Option<Type> = None;
    if size <= 32 && only_floats(world, of, &mut float)?
        && let Some(ty) = float
        && size <= 4 * u64::from(ty.bytes())
    {
        let count: u32 = size as u32 / ty.bytes();
        return Ok(Pass::Pieces((0..count).map(|index| (index * ty.bytes(), AbiParam::new(ty))).collect()));
    }
    if size > 16 {
        return Ok(Pass::Address(AbiParam::new(ADDRESS)));
    }
    let align: u64 = if is_apple { of.align_bytes() } else { of.layout.unadjusted_abi_align.bytes() };
    Ok(Pass::Pieces(match size {
        _ if align == 16 && !is_returned => smallvec![(0, AbiParam::new(types::I128))],
        ..=8 => smallvec![(0, AbiParam::new(types::I64))],
        _ => smallvec![(0, AbiParam::new(types::I64)), (8, AbiParam::new(types::I64))],
    }))
}

/// Whether the type is made of floats of one kind alone. `float`: that kind.
fn only_floats<'db>(world: &World<'db>, of: &TypeLayout<'db>, float: &mut Option<Type>) -> Done<bool> {
    if of.has_no_bytes() {
        return Ok(true);
    }
    if let BackendRepr::Scalar(one) = of.repr() {
        let ty: Type = type_of(one, world.data_layout());
        return Ok(ty.is_float() && *float.get_or_insert(ty) == ty);
    }
    for (part, _) in parts(world, of)? {
        if !only_floats(world, &part, float)? {
            return Ok(false);
        }
    }
    Ok(!matches!(of.repr(), BackendRepr::SimdVector { .. }))
}

/// Every field of a type with its place in it. Of an enum: those of all its
/// variants, and its tag.
fn parts<'db>(world: &World<'db>, of: &TypeLayout<'db>) -> Done<Vec<(TypeLayout<'db>, u64)>> {
    let fields_of = |of: &TypeLayout<'db>, variant: Option<EnumVariantId>| -> Done<Vec<(TypeLayout<'db>, u64)>> {
        let count: usize = match &of.layout.fields {
            FieldsShape::Primitive => 0,
            fields => fields.count(),
        };
        (0..count as u32).map(|field| Ok((world.field(of, variant, field)?, of.field_offset_bytes(field)))).collect()
    };
    let Some(variants) = world.enum_variants(of.ty) else { return fields_of(of, None) };
    let mut found: Vec<(TypeLayout<'db>, u64)> = Vec::new();
    if let Variants::Multiple { tag, tag_field, .. } = &of.layout.variants {
        let types = &world.interner().default_types().types;
        let tag_ty = match tag.primitive() {
            Primitive::Int(Integer::I8, _) => types.u8,
            Primitive::Int(Integer::I16, _) => types.u16,
            Primitive::Int(Integer::I32, _) => types.u32,
            _ => types.u64,
        };
        found.push((world.layout(tag_ty)?, of.layout.fields.offset(rustc_index::Idx::index(*tag_field)).bytes()));
    }
    for variant in variants {
        found.extend(fields_of(&world.variant_layout(of, variant), Some(variant))?);
    }
    Ok(found)
}
