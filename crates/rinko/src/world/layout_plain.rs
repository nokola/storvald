//! The layouts of numbers, pointers and other types without fields.
//!
//! Follows `layout.rs` of rustc_ty_utils and of ra_ap_hir-analysis (MIT or
//! Apache-2.0).

use hir_ty::next_solver::{Const, Pattern, PatternKind, Ty, TyKind};
use rustc_ast_ir::{FloatTy, IntTy, UintTy};
use rustc_index::IndexVec;
use rustc_layout::{AddressSpace, BackendRepr, FieldsShape, Float, Integer, Niche, Primitive, Scalar, Size, WrappingRange};
use rustc_type_ir::inherent::IntoKind;

use super::layout_query::{Layout, NoLayout, Query};

pub(super) fn layout<'db>(query: &Query<'db>, ty: Ty<'db>) -> Result<Layout, NoLayout> {
    let data_layout = query.data_layout;
    let number = |size: Integer, is_signed: bool| Layout::scalar(data_layout, any_value(query, Primitive::Int(size, is_signed)));
    let up_to = |size: Integer, end: u128| {
        let value: Primitive = Primitive::Int(size, false);
        Layout::scalar(data_layout, Scalar::Initialized { value, valid_range: WrappingRange { start: 0, end } })
    };
    Ok(match ty.kind() {
        TyKind::Bool => up_to(Integer::I8, 1),
        TyKind::Char => up_to(Integer::I32, char::MAX as u128),
        TyKind::Int(IntTy::Isize) => number(data_layout.ptr_sized_integer(), true),
        TyKind::Int(IntTy::I8) => number(Integer::I8, true),
        TyKind::Int(IntTy::I16) => number(Integer::I16, true),
        TyKind::Int(IntTy::I32) => number(Integer::I32, true),
        TyKind::Int(IntTy::I64) => number(Integer::I64, true),
        TyKind::Int(IntTy::I128) => number(Integer::I128, true),
        TyKind::Uint(UintTy::Usize) => number(data_layout.ptr_sized_integer(), false),
        TyKind::Uint(UintTy::U8) => number(Integer::I8, false),
        TyKind::Uint(UintTy::U16) => number(Integer::I16, false),
        TyKind::Uint(UintTy::U32) => number(Integer::I32, false),
        TyKind::Uint(UintTy::U64) => number(Integer::I64, false),
        TyKind::Uint(UintTy::U128) => number(Integer::I128, false),
        TyKind::Float(size) => {
            let size: Float = match size {
                FloatTy::F16 => Float::F16,
                FloatTy::F32 => Float::F32,
                FloatTy::F64 => Float::F64,
                FloatTy::F128 => Float::F128,
            };
            Layout::scalar(data_layout, any_value(query, Primitive::Float(size)))
        }
        TyKind::Str => query.calculator.layout_of_array_like::<_, _, ()>(&number(Integer::I8, false), None)?,
        TyKind::Ref(_, to, _) => pointer(query, to, never_zero(query, AddressSpace::ZERO)),
        TyKind::RawPtr(to, _) => pointer(query, to, any_value(query, Primitive::Pointer(AddressSpace::ZERO))),
        TyKind::FnPtr(..) => Layout::scalar(data_layout, never_zero(query, data_layout.instruction_address_space)),
        TyKind::FnDef(..) => Layout::unit(data_layout, true),
        TyKind::Dynamic(..) | TyKind::Foreign(_) => Layout::unit(data_layout, false),
        TyKind::Never => Layout::never_type(data_layout),
        TyKind::Pat(whole, pattern) => limited(query, whole, pattern)?,
        TyKind::Error(_) => return Err(NoLayout::mistake("type contains an error")),
        TyKind::Param(_) | TyKind::Alias(..) | TyKind::Infer(_) | TyKind::Bound(..) | TyKind::Placeholder(_) => {
            return Err(NoLayout::new("a part of it is not known"));
        }
        _ => return Err(NoLayout::new("Rinko does not know this kind of type")),
    })
}

fn any_value(query: &Query<'_>, value: Primitive) -> Scalar {
    let size: Size = value.size(query.data_layout);
    Scalar::Initialized { value, valid_range: WrappingRange::full(size) }
}

fn never_zero(query: &Query<'_>, space: AddressSpace) -> Scalar {
    let value = Primitive::Pointer(space);
    let end: u128 = value.size(query.data_layout).unsigned_int_max();
    Scalar::Initialized { value, valid_range: WrappingRange { start: 1, end } }
}

/// A pointer to `to`: an address, and a length or a table beside it where that
/// needs one.
fn pointer<'db>(query: &Query<'db>, to: Ty<'db>, address: Scalar) -> Layout {
    let beside: Scalar = match query.tail(to).kind() {
        TyKind::Slice(_) | TyKind::Str => any_value(query, Primitive::Int(query.data_layout.ptr_sized_integer(), false)),
        TyKind::Dynamic(..) => never_zero(query, AddressSpace::ZERO),
        _ => return Layout::scalar(query.data_layout, address),
    };
    Layout::scalar_pair(query.data_layout, address, beside)
}

/// A type that has fewer values than the one it is made of: the number inside
/// a `NonZero`, the pointer inside a `NonNull`.
fn limited<'db>(query: &Query<'db>, whole: Ty<'db>, pattern: Pattern<'db>) -> Result<Layout, NoLayout> {
    let none = || NoLayout::new("Rinko does not know which values it can have");
    let mut layout: Layout = (*query.of_part(whole)?).clone();
    let (BackendRepr::Scalar(scalar) | BackendRepr::ScalarPair { a: scalar, .. }) = &mut layout.backend_repr else { return Err(none()) };
    let range_of = |pattern: Pattern<'db>| match pattern.kind() {
        PatternKind::Range { start, end } => Ok(WrappingRange { start: bits(query, start)?, end: bits(query, end)? }),
        _ => Err(none()),
    };
    *scalar.valid_range_mut() = match pattern.kind() {
        PatternKind::NotNull => WrappingRange { start: 1, end: scalar.valid_range(query.data_layout).end },
        PatternKind::Range { .. } => range_of(pattern)?,
        // Everything but a gap in the middle. The upper part goes on at the
        // lower one.
        PatternKind::Or(parts) => {
            let &[one, other] = parts.as_slice() else { return Err(none()) };
            let (one, other) = (range_of(one)?, range_of(other)?);
            let lowest: u128 = layout.size.truncate(layout.size.signed_int_min() as u128);
            let (lower, upper) = if one.start == lowest { (one, other) } else { (other, one) };
            WrappingRange { start: upper.start, end: lower.end }
        }
    };
    let (value, valid_range) = (scalar.primitive(), scalar.valid_range(query.data_layout));
    layout.largest_niche = Some(Niche { offset: Size::ZERO, value, valid_range });
    layout.fields = FieldsShape::Arbitrary { offsets: IndexVec::from_raw(vec![Size::ZERO]), in_memory_order: IndexVec::from_raw(vec![super::FieldIndex(0)]) };
    Ok(layout)
}

fn bits<'db>(query: &Query<'db>, value: Const<'db>) -> Result<u128, NoLayout> {
    let found: Option<u128> = value.try_to_value().and_then(|value| value.try_to_bits(query.db, query.env.as_ref(query.db)));
    found.ok_or_else(|| NoLayout::new("Rinko does not know which values it can have"))
}
