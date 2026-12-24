//! Which variant an enum holds, and values made of all their fields.
//!
//! Follows `discriminant.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value};
use hir_def::{EnumVariantId, VariantId};
use hir_ty::layout::Variants;
use hir_ty::next_solver::Ty;
use rustc_abi::{Primitive, TagEncoding};
use rustc_index::Idx;

use super::held::{Form, Held};
use super::maker::{Done, Maker};
use super::pointer::Pointer;
use super::shape::{Piece, Shape};
use super::spot::{Spot, SpotForm};
use crate::steps::{Aggregate, Operand};
use crate::world::TypeLayout;

/// A number to write beside the fields: which variant they are of.
struct Tag {
    at: u64,
    ty: Type,
    bits: u128,
}

impl<'db> Maker<'_, 'db> {
    pub fn discriminant_of(&mut self, held: &Held<'db>) -> Done<Held<'db>> {
        let of: TypeLayout<'db> = held.of.clone();
        let to: TypeLayout<'db> = self.world.layout(self.world.discriminant_type(of.ty))?;
        let Shape::One(ty) = self.shape(&to) else { return Err(self.refuse_type("the number of a variant", &of)) };
        let (tag, tag_field, encoding) = match &of.layout.variants {
            Variants::Empty => return Ok(Held::one(self.int(ty, 0), to)),
            Variants::Single { index } => {
                let bits: u128 = match self.world.enum_variants(of.ty) {
                    Some(variants) => self.world.discriminant(variants[index.0])? as u128,
                    None => 0,
                };
                return Ok(Held::one(self.int(ty, bits), to));
            }
            Variants::Multiple { tag, tag_field, tag_encoding, .. } => (*tag, *tag_field, tag_encoding.clone()),
        };
        let at: u64 = of.layout.fields.offset(tag_field.index()).bytes();
        let tag_value: Value = self.scalar_at(held, at, super::shape::type_of(tag, self.world.data_layout()))?;
        let number: Value = match encoding {
            TagEncoding::Direct => {
                let is_signed: bool = matches!(tag.primitive(), Primitive::Int(_, true));
                self.int_as(tag_value, is_signed, ty)
            }
            TagEncoding::Niche { untagged_variant, niche_variants, niche_start } => {
                let first: u64 = niche_variants.start.0 as u64;
                let count_after_first: u64 = niche_variants.last.0 as u64 - first;
                let tag_ty: Type = self.type_of(tag_value);
                let start: Value = self.int(tag_ty, niche_start);
                // The variants that are told by a number the type itself
                // never has: they follow each other from `niche_start` on.
                let (is_tagged, tagged): (Value, Value) = match count_after_first {
                    0 => (self.bcx.ins().icmp(IntCC::Equal, tag_value, start), self.int(ty, u128::from(first))),
                    _ => {
                        let relative: Value = self.bcx.ins().isub(tag_value, start);
                        let last: Value = self.int(tag_ty, u128::from(count_after_first));
                        let is_tagged: Value = self.bcx.ins().icmp(IntCC::UnsignedLessThanOrEqual, relative, last);
                        let relative: Value = self.int_as(relative, false, ty);
                        let first: Value = self.int(ty, u128::from(first));
                        (is_tagged, self.bcx.ins().iadd(relative, first))
                    }
                };
                let untagged: Value = self.int(ty, untagged_variant.0 as u128);
                self.bcx.ins().select(is_tagged, tagged, untagged)
            }
        };
        Ok(Held::one(number, to))
    }

    /// One number or address out of a value.
    fn scalar_at(&mut self, held: &Held<'db>, at: u64, ty: Type) -> Done<Value> {
        match (held.form, self.shape(&held.of).piece(at, Shape::One(ty))) {
            (Form::One(value), Some(Piece::Whole)) | (Form::Two(value, _), Some(Piece::First)) | (Form::Two(_, value), Some(Piece::Second)) => Ok(self.as_type(value, ty)),
            _ => {
                let start: Pointer = self.in_memory(held)?;
                let start: Pointer = start.plus(self, at);
                Ok(start.load(self, ty))
            }
        }
    }

    /// `None`: nothing has to be written for this variant.
    fn tag_of(&mut self, of: &TypeLayout<'db>, variant: EnumVariantId) -> Done<Option<Tag>> {
        let index: usize = self.world.variant_index(variant);
        let Variants::Multiple { tag, tag_field, tag_encoding, .. } = &of.layout.variants else { return Ok(None) };
        let bits: u128 = match tag_encoding {
            TagEncoding::Direct => self.world.discriminant(variant)? as u128,
            TagEncoding::Niche { untagged_variant, .. } if untagged_variant.0 == index => return Ok(None),
            TagEncoding::Niche { niche_variants, niche_start, .. } => (index as u128).wrapping_sub(niche_variants.start.0 as u128).wrapping_add(*niche_start),
        };
        Ok(Some(Tag { at: of.layout.fields.offset(tag_field.index()).bytes(), ty: super::shape::type_of(*tag, self.world.data_layout()), bits }))
    }

    /// Makes a value of all its fields, in `to`.
    pub fn aggregate(&mut self, to: &Spot<'db>, of: &Aggregate<'db>, fields: &[Operand<'db>]) -> Done<()> {
        let mut values: Vec<Held<'db>> = Vec::with_capacity(fields.len());
        for field in fields {
            values.push(self.operand(field)?);
        }
        let (ty, variant): (Ty<'db>, Option<EnumVariantId>) = match of {
            Aggregate::Array(ty) | Aggregate::Tuple(ty) | Aggregate::Closure(ty) | Aggregate::Union { ty, .. } => (*ty, None),
            Aggregate::Adt { variant: VariantId::EnumVariantId(id), ty } => (*ty, Some(*id)),
            Aggregate::Adt { ty, .. } => (*ty, None),
        };
        let whole: TypeLayout<'db> = self.layout(ty)?;
        let (part, tag): (TypeLayout<'db>, Option<Tag>) = match variant {
            Some(variant) => (self.world.variant_layout(&whole, variant), self.tag_of(&whole, variant)?),
            None => (whole.clone(), None),
        };
        let first_field: u32 = if let Aggregate::Union { field, .. } = of { *field } else { 0 };
        let places: Vec<u64> = (0..fields.len() as u32).map(|index| part.field_offset_bytes(first_field + index)).collect();
        if let SpotForm::At(start) = to.form {
            return self.write_fields(start, &places, &values, tag);
        }
        if let Some(held) = self.fields_in_registers(&whole, &places, &values, &tag) {
            return self.store(to, &held);
        }
        let space: Pointer = self.stack_space(whole.size_bytes(), whole.align_bytes())?;
        self.write_fields(space, &places, &values, tag)?;
        let held: Held<'db> = self.in_registers(Held::at(space, whole));
        self.store(to, &held)
    }

    fn write_fields(&mut self, start: Pointer, places: &[u64], values: &[Held<'db>], tag: Option<Tag>) -> Done<()> {
        for (at, value) in places.iter().zip(values) {
            let to: Pointer = start.plus(self, *at);
            self.write(to, value)?;
        }
        if let Some(tag) = tag {
            let number: Value = self.int(tag.ty, tag.bits);
            let to: Pointer = start.plus(self, tag.at);
            to.store(self, number);
        }
        Ok(())
    }

    /// The fields put together without memory, where each is a register of the
    /// whole.
    fn fields_in_registers(&mut self, whole: &TypeLayout<'db>, places: &[u64], values: &[Held<'db>], tag: &Option<Tag>) -> Option<Held<'db>> {
        let shape: Shape = self.shape(whole);
        let (first_ty, second_ty): (Type, Option<Type>) = match shape {
            Shape::One(ty) => (ty, None),
            Shape::Two(first, second, _) => (first, Some(second)),
            _ => return None,
        };
        let mut first: Option<Value> = None;
        let mut second: Option<Value> = None;
        for (at, held) in places.iter().zip(values) {
            match (shape.piece(*at, self.shape(&held.of))?, held.form) {
                (Piece::Nothing, _) => {}
                (Piece::Whole, Form::Two(one, other)) => (first, second) = (Some(one), Some(other)),
                (Piece::Whole | Piece::First, Form::One(value)) => first = Some(value),
                (Piece::Second, Form::One(value)) => second = Some(value),
                _ => return None,
            }
        }
        if let Some(tag) = tag {
            let piece: Piece = shape.piece(tag.at, Shape::One(tag.ty))?;
            let number: Value = self.int(tag.ty, tag.bits);
            match piece {
                Piece::Second => second = Some(number),
                _ => first = Some(number),
            }
        }
        // What a variant leaves open can be anything.
        let first: Value = first.unwrap_or_else(|| self.zero(first_ty));
        let first: Value = self.as_type(first, first_ty);
        Some(match second_ty {
            None => Held::one(first, whole.clone()),
            Some(ty) => {
                let second: Value = second.unwrap_or_else(|| self.zero(ty));
                let second: Value = self.as_type(second, ty);
                Held::two(first, second, whole.clone())
            }
        })
    }

    pub fn zero(&mut self, ty: Type) -> Value {
        use cranelift_codegen::ir::types;
        match ty {
            types::F32 => self.bcx.ins().f32const(0.0),
            types::F64 => self.bcx.ins().f64const(0.0),
            _ if ty.is_int() => self.int(ty, 0),
            // A vector, or a float without instructions of its own.
            _ => {
                let low: Value = self.int(types::I128, 0);
                let bits: Value = if ty.bits() == 16 { self.int(types::I16, 0) } else { low };
                self.as_type(bits, ty)
            }
        }
    }
}
