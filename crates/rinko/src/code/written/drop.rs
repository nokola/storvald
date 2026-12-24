//! What happens when a value goes away: its own `Drop`, then the same for each
//! of its parts.
//!
//! Follows `elaborate_drop.rs` and `shim.rs` of `rustc_mir_transform` (MIT or
//! Apache-2.0).

use hir_def::{AdtId, EnumVariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::writer::Writer;
use crate::refusal::Refusal;
use crate::steps::*;

/// Where each is, and what a panic in its drop has to drop.
type FieldsToDrop<'db> = Vec<(Place<'db>, Option<CleanupId>)>;

impl<'db> Writer<'_, 'db> {
    /// Drops what the one parameter, a `*mut` to `ty`, points at.
    pub fn drop_of(&mut self, ty: Ty<'db>) -> Result<(), Refusal> {
        let this: Place<'db> = self.param(0).then(Part::Deref);
        match ty.kind() {
            _ if !self.world.needs_drop(ty) => {}
            TyKind::Adt(adt, _) if adt.is_box() => {
                let of: Ty<'db> = ty.boxed_ty().ok_or_else(|| Refusal::anywhere("a `Box` of nothing"))?;
                if self.world.needs_drop(of) {
                    self.drop(this.then(Part::Deref), DropWhat::All);
                }
                self.drop(this, DropWhat::BoxMemory);
            }
            TyKind::Adt(adt, _) if matches!(adt.def_id(), AdtId::EnumId(_)) => {
                // Its own `Drop` may make another variant of it.
                let parts = Cleanup { what: CleanupWhat::DropParts, ..Cleanup::new(this, None, None) };
                let at_panic: Option<CleanupId> = if self.has_noticed_field(ty)? { self.add_cleanup(parts) } else { None };
                self.own_drop(ty, at_panic)?;
                self.drop_parts(ty)?;
            }
            TyKind::Adt(..) => {
                let (fields, all) = self.fields_to_drop(&this, ty, None)?;
                self.own_drop(ty, all)?;
                self.drop_fields(fields);
            }
            TyKind::Tuple(_) | TyKind::Closure(..) => self.drop_parts(ty)?,
            TyKind::Array(item, _) => {
                let whole: Place<'db> = self.local(Ty::new_ptr(self.world.interner(), ty, Mutability::Mut));
                self.set(whole.clone(), Value::Address(this));
                self.drop_items(item, |to| Value::Cast { how: Cast::Unsize, from: Operand::Move(whole), to });
            }
            TyKind::Slice(item) => self.drop_items(item, |_| Value::Address(this)),
            // Machine code asks the table.
            TyKind::Dynamic(..) => self.drop(this, DropWhat::All),
            _ => return Err(Refusal::anywhere(format!("a drop of `{}`", self.world.type_name(ty)))),
        }
        Ok(())
    }

    /// Drops what the fields behind the one parameter hold.
    pub fn drop_parts(&mut self, ty: Ty<'db>) -> Result<(), Refusal> {
        let this: Place<'db> = self.param(0).then(Part::Deref);
        if self.world.enum_variants(ty).is_none() {
            let (fields, _) = self.fields_to_drop(&this, ty, None)?;
            self.drop_fields(fields);
            return Ok(());
        }
        self.for_variant_of(&this, ty, |write, variant| {
            let (fields, _) = write.fields_to_drop(&this.then(Part::Variant(variant)), ty, Some(variant))?;
            write.drop_fields(fields);
            Ok(())
        })
    }

    /// `at_panic`: the fields, which are dropped after it anyway.
    fn own_drop(&mut self, ty: Ty<'db>, at_panic: Option<CleanupId>) -> Result<(), Refusal> {
        if self.world.drop_impl(ty)?.is_none() {
            return Ok(());
        }
        let drop = self.world.lang_items().Drop_drop.ok_or_else(|| Refusal::anywhere("a drop without `core`"))?;
        let reference: Ty<'db> = self.reference(ty, Mutability::Mut);
        let this: Place<'db> = self.local(reference);
        self.set(this.clone(), Value::Address(self.param(0).then(Part::Deref)));
        let nowhere: Place<'db> = self.local(self.unit());
        self.at_panic = at_panic;
        self.call_function(drop, &[ty.into()], vec![Operand::Move(this)], nowhere);
        self.at_panic = None;
        Ok(())
    }

    /// The fields that need a drop, each with the ones after it, for a panic
    /// in its own. Then all of them, for a panic before the first.
    fn fields_to_drop(&mut self, of: &Place<'db>, ty: Ty<'db>, variant: Option<EnumVariantId>) -> Result<(FieldsToDrop<'db>, Option<CleanupId>), Refusal> {
        // Which field a union holds only its owner knows.
        if matches!(ty.kind(), TyKind::Adt(adt, _) if matches!(adt.def_id(), AdtId::UnionId(_))) {
            return Ok((Vec::new(), None));
        }
        let mut fields: FieldsToDrop<'db> = Vec::new();
        let mut then: Option<CleanupId> = None;
        for (index, field) in self.field_types(ty, variant)?.into_iter().enumerate().rev() {
            if self.world.needs_drop(field) {
                let place: Place<'db> = of.then(Part::Field(index as u32));
                fields.push((place.clone(), then));
                then = self.cleanup(place, field, then);
            }
        }
        fields.reverse();
        Ok((fields, then))
    }

    fn drop_fields(&mut self, fields: FieldsToDrop<'db>) {
        for (place, then) in fields {
            self.at_panic = then;
            self.drop(place, DropWhat::All);
        }
        self.at_panic = None;
    }

    fn has_noticed_field(&self, ty: Ty<'db>) -> Result<bool, Refusal> {
        for variant in self.world.enum_variants(ty).unwrap_or_default() {
            if self.field_types(ty, Some(variant))?.into_iter().any(|field| self.world.has_effect_when_dropped(field)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Drops one item after the other. `all`: the address of all of them, as
    /// the type it gets. Those that are left are a slice of their own, which a
    /// panic in one drops.
    fn drop_items(&mut self, item: Ty<'db>, all: impl FnOnce(Ty<'db>) -> Value<'db>) {
        let interner = self.world.interner();
        let items: Ty<'db> = Ty::new_slice(interner, item);
        let left: Place<'db> = self.local(Ty::new_ptr(interner, items, Mutability::Mut));
        let count: Place<'db> = self.local(self.usize());
        let first: Place<'db> = self.local(Ty::new_ptr(interner, item, Mutability::Mut));
        self.set(left.clone(), all(Ty::new_ptr(interner, items, Mutability::Mut)));
        let (again, after): (BlockId, BlockId) = (self.new_block(), self.new_block());
        self.end(End::Goto(again));
        self.go_on_in(again);
        let all_left: Place<'db> = left.then(Part::Deref);
        self.set(count.clone(), Value::Len(all_left.clone()));
        self.end_and_go_on(|next| End::Switch { value: Operand::Copy(count), targets: vec![(0, after)], otherwise: next });
        self.set(first.clone(), Value::Address(all_left.then(Part::ConstantIndex { offset: 0, from_end: false })));
        self.set(left, Value::Address(all_left.then(Part::Subslice { from: 1, to: 0, from_end: true })));
        self.at_panic = self.cleanup(all_left, items, None);
        self.drop(first.then(Part::Deref), DropWhat::All);
        self.at_panic = None;
        self.end(End::Goto(again));
        self.go_on_in(after);
    }
}
