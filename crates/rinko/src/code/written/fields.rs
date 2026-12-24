//! A type's variants and fields, for what goes through all of them.

use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::writer::Writer;
use crate::refusal::Refusal;
use crate::steps::*;

impl<'db> Writer<'_, 'db> {
    pub fn field_types(&self, ty: Ty<'db>, variant: Option<EnumVariantId>) -> Result<Vec<Ty<'db>>, Refusal> {
        let count: usize = match ty.kind() {
            TyKind::Adt(adt, _) => match (variant, adt.def_id()) {
                (Some(id), _) => VariantId::from(id).fields(self.world.db).fields().len(),
                (None, AdtId::StructId(id)) => VariantId::from(id).fields(self.world.db).fields().len(),
                (None, AdtId::UnionId(id)) => VariantId::from(id).fields(self.world.db).fields().len(),
                (None, AdtId::EnumId(_)) => 0,
            },
            TyKind::Tuple(items) => items.as_slice().len(),
            TyKind::Closure(_, args) => args.as_closure().tupled_upvars_ty().as_tuple().map_or(0, |items| items.as_slice().len()),
            _ => 0,
        };
        (0..count as u32).map(|field| self.world.field_type(ty, variant, field)).collect()
    }

    /// Which variant the enum at `place` holds, as the number behind it.
    pub fn discriminant(&mut self, place: &Place<'db>, ty: Ty<'db>) -> Place<'db> {
        let number: Place<'db> = self.local(self.world.discriminant_type(ty));
        self.set(number.clone(), Value::Discriminant(place.clone()));
        number
    }

    /// Runs `body` once for each variant, in the way that variant takes. All
    /// ways meet again after it.
    pub fn for_variant_of(&mut self, place: &Place<'db>, ty: Ty<'db>, mut body: impl FnMut(&mut Self, EnumVariantId) -> Result<(), Refusal>) -> Result<(), Refusal> {
        let variants: Vec<EnumVariantId> = self.world.enum_variants(ty).unwrap_or_default();
        let number: Place<'db> = self.discriminant(place, ty);
        let after: BlockId = self.new_block();
        let nowhere: BlockId = self.new_block();
        let mut targets: Vec<(u128, BlockId)> = Vec::with_capacity(variants.len());
        for variant in &variants {
            targets.push((self.world.discriminant(*variant)? as u128, self.new_block()));
        }
        self.end(End::Switch { value: Operand::Copy(number), targets: targets.clone(), otherwise: nowhere });
        for (variant, (_, block)) in variants.iter().zip(targets) {
            self.go_on_in(block);
            body(self, *variant)?;
            self.end(End::Goto(after));
        }
        self.go_on_in(after);
        Ok(())
    }
}
