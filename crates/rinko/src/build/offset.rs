//! `offset_of!`.

use std::cell::OnceCell;

use hir_def::hir::OffsetOf;
use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use hir_ty::{LifetimeElisionKind, LifetimeLoweringMode, TyLoweringContext};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::{Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// `offset_of!(Point, x.y)`: how far the field is from a value's start.
    ///
    /// Needs no value: a field of one that would start at address 0 has its
    /// offset as its address.
    pub fn write_offset(&mut self, to: &Place<'db>, of: &OffsetOf) -> Done<()> {
        let whole: Ty<'db> = self.container(of);
        // A pointer to a type with a slice at its end has to have a length:
        // none is needed for a field before that.
        let is_sized: bool = self.types.has_known_size(whole);
        let start_ty: Ty<'db> = self.pointer(if is_sized { whole } else { self.types.unit() });
        let usize_ty: Ty<'db> = self.types.usize();
        let zero = Operand::Constant(Constant::Bits { bits: 0, ty: usize_ty });
        let start: LocalId = self.set_temp(start_ty, Value::Cast { how: Cast::Pointer, from: zero, to: start_ty });

        let mut place: Place<'db> = Place::of(start).then(Part::Deref);
        if !is_sized {
            place.path.push(Part::As(whole));
        }
        let mut ty: Ty<'db> = whole;
        let mut variant: Option<EnumVariantId> = None;
        for name in &of.fields {
            let part: Option<Part<'db>> = self.part_by_name(ty, variant, name);
            let Some(part) = part else { return Err(self.mistake("`offset_of!` of an unknown field")) };
            place.path.push(part);
            if let Part::Variant(id) = part {
                variant = Some(id);
            } else if let Part::Field(field) = part {
                let found: Option<Ty<'db>> = self.types.field(ty, variant.take(), field);
                ty = found.ok_or_else(|| self.mistake("`offset_of!` of an unknown field"))?;
            }
        }
        let address: LocalId = self.set_temp(self.pointer(ty), Value::Address(place));
        let address = Operand::Copy(Place::of(address));
        self.set(to.clone(), Value::Cast { how: Cast::Pointer, from: address, to: usize_ty });
        Ok(())
    }

    fn pointer(&self, to: Ty<'db>) -> Ty<'db> {
        Ty::new_ptr(self.types.interner(), to, Mutability::Not)
    }

    /// rust-analyzer does not note the type in the macro: it is read here.
    fn container(&mut self, of: &OffsetOf) -> Ty<'db> {
        let (db, store, owner) = (self.db, self.store, self.store_owner);
        let generic_def = self.owner.generic_def(db);
        let generics = OnceCell::new();
        let ty: Ty<'db> = self.names.at(db, owner, self.here, |resolver| {
            let (elision, lifetimes) = (LifetimeElisionKind::Infer, LifetimeLoweringMode::LateParam);
            TyLoweringContext::new(db, resolver, store, owner, generic_def, &generics, elision, lifetimes)
                .lower_ty(of.container)
        });
        self.types.normalize(ty)
    }

    fn part_by_name(&self, ty: Ty<'db>, variant: Option<EnumVariantId>, name: &hir_expand::name::Name) -> Option<Part<'db>> {
        let field_of = |variant: VariantId| Some(Part::Field(variant.fields(self.db).field(name)?.into_raw().into_u32()));
        match (ty.kind(), variant) {
            (_, Some(variant)) => field_of(variant.into()),
            (TyKind::Adt(def, _), None) => match def.def_id() {
                AdtId::EnumId(id) => Some(Part::Variant(id.enum_variants(self.db).variant(name)?)),
                id => field_of(VariantId::from_non_enum(id)?),
            },
            (TyKind::Tuple(_), None) => Some(Part::Field(name.as_tuple_index()? as u32)),
            _ => None,
        }
    }
}
