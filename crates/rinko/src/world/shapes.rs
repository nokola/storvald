//! What the values of the project's own types look like in memory.
//!
//! Needed when an edit changes a type: a running program has values of the old
//! kind.

use hir_def::{AdtId, EnumVariantId, HasModule, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::{TypeLayout, World};

/// A struct, a union or an enum with its type arguments known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub size_bytes: u64,
    pub align_bytes: u64,
    /// One for a struct. Of an enum: each with its name.
    pub variants: Vec<VariantShape>,
    /// Where an enum keeps which variant it is, and what stands for each.
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantShape {
    pub name: String,
    pub fields: Vec<FieldShape>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldShape {
    pub name: String,
    /// As `World::type_name` writes it.
    pub ty: String,
    pub offset_bytes: u64,
}

impl<'db> World<'db> {
    /// The shapes of the project's own types whose layout anyone asked this
    /// `World` for, by name.
    pub fn live_shapes(&self) -> Vec<(String, Shape)> {
        let asked: Vec<TypeLayout<'db>> = self.layouts.borrow().values().filter_map(|found| found.clone().ok()).collect();
        asked.iter().filter(|one| self.is_live_adt(one.ty)).filter_map(|one| Some((self.type_name(one.ty), self.shape(one)?))).collect()
    }

    fn is_live_adt(&self, ty: Ty<'db>) -> bool {
        matches!(ty.kind(), TyKind::Adt(adt, _) if self.is_live(AdtId::from(adt.def_id()).krate(self.db)))
    }

    /// `None`: no struct, union or enum, or one with a part that does not
    /// compile.
    pub fn shape(&self, of: &TypeLayout<'db>) -> Option<Shape> {
        let TyKind::Adt(adt, _) = of.ty.kind() else { return None };
        let variants: Vec<VariantShape> = match adt.def_id() {
            AdtId::StructId(id) => vec![self.variant_shape(of, id.into(), None)?],
            AdtId::UnionId(id) => vec![self.variant_shape(of, id.into(), None)?],
            AdtId::EnumId(id) => {
                let all: Vec<EnumVariantId> = id.enum_variants(self.db).variants.values().map(|(variant, _)| *variant).collect();
                all.into_iter().map(|variant| self.variant_shape(&self.variant_layout(of, variant), variant.into(), Some(variant))).collect::<Option<_>>()?
            }
        };
        let tag: String = match &of.layout.variants {
            hir_ty::layout::Variants::Multiple { tag, tag_encoding, tag_field, .. } => format!("{tag:?} {tag_encoding:?} {tag_field:?}"),
            _ => String::new(),
        };
        Some(Shape { size_bytes: of.size_bytes(), align_bytes: of.align_bytes(), variants, tag })
    }

    fn variant_shape(&self, of: &TypeLayout<'db>, id: VariantId, variant: Option<EnumVariantId>) -> Option<VariantShape> {
        let fields = id.fields(self.db).fields().iter().zip(0u32..).map(|((_, field), at)| {
            let ty: Ty<'db> = self.field_type(of.ty, variant, at).ok()?;
            Some(FieldShape { name: field.name.as_str().to_string(), ty: self.type_name(ty), offset_bytes: of.field_offset_bytes(at) })
        });
        Some(VariantShape { name: variant.map(|it| self.enum_variant_name(it)).unwrap_or_default(), fields: fields.collect::<Option<_>>()? })
    }
}
