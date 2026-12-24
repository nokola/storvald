//! What a program can ask about a type.

use std::hash::{DefaultHasher, Hash, Hasher};

use cranelift_codegen::ir::Value;
use hir_ty::next_solver::Ty;
use rustc_layout::{BackendRepr, Scalar};

use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::spot::{Spot, SpotForm};
use crate::world::TypeLayout;

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_types(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        match ask.name {
            "size_of" | "min_align_of" | "align_of" => {
                let of: TypeLayout<'db> = self.asked_layout(ask, 0)?;
                self.give_usize(ask, if ask.name == "size_of" { of.size_bytes() } else { of.align_bytes() })
            }
            "size_of_val" | "align_of_val" | "min_align_of_val" => {
                let pointer: Held<'db> = self.asked_held(ask, 0)?;
                let behind: Spot<'db> = self.behind(&pointer)?;
                let extra: Option<Value> = match behind.form {
                    SpotForm::AtWide(_, extra) => Some(extra),
                    _ => None,
                };
                let (size, align): (Value, Value) = self.size_and_align(&behind.of, extra)?;
                self.give(ask, if ask.name == "size_of_val" { size } else { align })
            }
            "needs_drop" => {
                let ty: Ty<'db> = self.asked_type(ask, 0)?;
                let needs_drop: bool = self.world.needs_drop(ty);
                self.give_bool(ask, needs_drop)
            }
            "type_name" => {
                let ty: Ty<'db> = self.asked_type(ask, 0)?;
                let name: String = self.world.type_name_to_show(ty);
                let text: Held<'db> = self.text(&name)?;
                self.store(ask.to, &text)?;
                Ok(Did::It)
            }
            "type_id" => self.type_number(ask),
            "variant_count" => {
                let ty: Ty<'db> = self.asked_type(ask, 0)?;
                self.give_usize(ask, self.world.enum_variants(ty).map_or(0, |variants| variants.len() as u64))
            }
            "offset_of" => self.offset_of(ask),
            "discriminant_value" => {
                let reference: Held<'db> = self.asked_held(ask, 0)?;
                let spot: Spot<'db> = self.behind(&reference)?;
                let held: Held<'db> = match self.world.enum_variants(spot.of.ty) {
                    Some(_) => {
                        let held: Held<'db> = self.read(&spot);
                        self.discriminant_of(&held)?
                    }
                    None => {
                        let zero: Value = self.bool(false);
                        Held::one(zero, ask.to.of.clone())
                    }
                };
                self.store(ask.to, &held)?;
                Ok(Did::It)
            }
            "assert_inhabited" | "assert_zero_valid" | "assert_mem_uninitialized_valid" => self.assert_valid(ask),
            _ => Ok(Did::Not),
        }
    }

    /// `TypeId`: 16 bytes, different for each type, and rustc's own for a type
    /// that compiled code may have too.
    fn type_number(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let ty: Ty<'db> = self.asked_type(ask, 0)?;
        let number: u128 = self.world.compiled_type_id(ty).unwrap_or_else(|| type_number_of(&self.world.type_identity(ty)));
        let at: crate::code::pointer::Pointer = self.stack_space(16, 16)?;
        for half in 0..2_u64 {
            let bits: Value = self.int(cranelift_codegen::ir::types::I64, number >> (half * 64) & u128::from(u64::MAX));
            let to = at.plus(self, half * 8);
            to.store(self, bits);
        }
        self.store(ask.to, &Held::at(at, ask.to.of.clone()))?;
        Ok(Did::It)
    }

    /// The arguments: which variant, which field.
    fn offset_of(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let of: TypeLayout<'db> = self.asked_layout(ask, 0)?;
        let (variant, field): (Value, Value) = (self.asked_one(ask, 0)?, self.asked_one(ask, 1)?);
        let (Some(variant), Some(field)) = (self.known_number(variant), self.known_number(field)) else { return Ok(Did::Not) };
        let of: TypeLayout<'db> = match self.world.enum_variants(of.ty).and_then(|variants| variants.get(variant as usize).copied()) {
            Some(id) => self.world.variant_layout(&of, id),
            None => of,
        };
        self.give_usize(ask, of.field_offset_bytes(field as u32))
    }

    fn assert_valid(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let of: TypeLayout<'db> = self.asked_layout(ask, 0)?;
        let name: String = self.world.type_name_to_show(of.ty);
        let text: String = match ask.name {
            _ if of.layout.is_uninhabited() => format!("attempted to instantiate uninhabited type `{name}`"),
            "assert_zero_valid" if !can_be_zero(&of) => format!("attempted to zero-initialize type `{name}`, which is invalid"),
            _ => return Ok(Did::It),
        };
        self.panic_for_good(&text)?;
        Ok(Did::End)
    }
}

/// Whether a value that is 0 all over is one of the type.
fn can_be_zero(of: &TypeLayout<'_>) -> bool {
    let allows_zero = |scalar: Scalar| match scalar {
        Scalar::Initialized { valid_range, .. } => valid_range.contains(0),
        Scalar::Union { .. } => true,
    };
    match of.layout.backend_repr {
        BackendRepr::Scalar(one) => allows_zero(one),
        BackendRepr::ScalarPair { a: one, b: other, .. } => allows_zero(one) && allows_zero(other),
        _ => of.layout.largest_niche.is_none_or(|niche| niche.valid_range.contains(0)),
    }
}

/// A hash of the type's name.
fn type_number_of(name: &str) -> u128 {
    let half = |which: u8| -> u128 {
        let mut hasher = DefaultHasher::new();
        (which, name).hash(&mut hasher);
        u128::from(hasher.finish())
    };
    half(1) << 64 | half(2)
}
