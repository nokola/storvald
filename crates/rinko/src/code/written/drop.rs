//! What happens when a value goes away: its own `Drop`, then the same for each
//! of its parts.
//!
//! Follows `elaborate_drop.rs` and `shim.rs` of `rustc_mir_transform` (MIT or
//! Apache-2.0).

use hir_def::AdtId;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::writer::Writer;
use crate::refusal::Refusal;
use crate::steps::*;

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
            TyKind::Adt(adt, _) => {
                self.own_drop(ty)?;
                match adt.def_id() {
                    AdtId::StructId(_) => self.drop_fields(&this, ty, None)?,
                    // Which field a union holds only its owner knows.
                    AdtId::UnionId(_) => {}
                    AdtId::EnumId(_) => self.for_variant_of(&this, ty, |write, variant| write.drop_fields(&this.then(Part::Variant(variant)), ty, Some(variant)))?,
                }
            }
            TyKind::Tuple(_) | TyKind::Closure(..) => self.drop_fields(&this, ty, None)?,
            TyKind::Array(_, count) => {
                let count: Operand<'db> = self.usize_const(count)?;
                self.drop_items(&this, count)?;
            }
            TyKind::Slice(_) => {
                let count: Place<'db> = self.local(self.usize());
                self.set(count.clone(), Value::Len(this.clone()));
                self.drop_items(&this, Operand::Copy(count))?;
            }
            // Machine code asks the table.
            TyKind::Dynamic(..) => self.drop(this, DropWhat::All),
            _ => return Err(Refusal::anywhere(format!("a drop of `{}`", self.world.type_name(ty)))),
        }
        Ok(())
    }

    fn own_drop(&mut self, ty: Ty<'db>) -> Result<(), Refusal> {
        if self.world.drop_impl(ty)?.is_none() {
            return Ok(());
        }
        let drop = self.world.lang_items().Drop_drop.ok_or_else(|| Refusal::anywhere("a drop without `core`"))?;
        let reference: Ty<'db> = self.reference(ty, Mutability::Mut);
        let this: Place<'db> = self.local(reference);
        self.set(this.clone(), Value::Address(self.param(0).then(Part::Deref)));
        let nowhere: Place<'db> = self.local(self.unit());
        self.call_function(drop, &[ty.into()], vec![Operand::Move(this)], nowhere);
        Ok(())
    }

    fn drop_fields(&mut self, of: &Place<'db>, ty: Ty<'db>, variant: Option<hir_def::EnumVariantId>) -> Result<(), Refusal> {
        for (index, field) in self.field_types(ty, variant)?.into_iter().enumerate() {
            if self.world.needs_drop(field) {
                self.drop(of.then(Part::Field(index as u32)), DropWhat::All);
            }
        }
        Ok(())
    }

    fn drop_items(&mut self, of: &Place<'db>, count: Operand<'db>) -> Result<(), Refusal> {
        self.for_each(count, |write, index| {
            write.drop(of.then(Part::Index(index)), DropWhat::All);
            Ok(())
        })
    }
}
