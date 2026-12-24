//! What the values of the project's own types look like in memory.
//!
//! Needed when an edit changes a type: a running program has values of the old
//! kind.

use hir_def::{AdtId, EnumVariantId, HasModule, VariantId};
use hir_ty::next_solver::{SolverDefId, Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::{Definition, TypeLayout, World};
use crate::refusal::caught;

/// A type of the project that the program has values of.
#[derive(Clone, Debug)]
pub struct LiveType<'db> {
    /// As `World::type_name` writes it.
    pub name: String,
    pub shape: Shape,
    pub definition: Definition<'db>,
}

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
    /// What the source sets it to, for an enum that has such numbers.
    pub number: Option<i128>,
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
    /// The project's own types whose layout anyone asked this `World` for, but
    /// for those the source has no more.
    pub fn live_types(&self) -> Vec<LiveType<'db>> {
        let asked: Vec<TypeLayout<'db>> = self.layouts.borrow().values().filter_map(|found| found.clone().ok()).collect();
        asked.iter().filter(|one| self.is_live_adt(one.ty)).filter_map(|one| caught(|| Ok(self.live_type_of(one))).ok()?).collect()
    }

    /// `None`: it is no struct, union or enum, or does not compile.
    pub fn live_type(&self, ty: Ty<'db>) -> Option<LiveType<'db>> {
        self.live_type_of(&self.layout(ty).ok()?)
    }

    fn live_type_of(&self, of: &TypeLayout<'db>) -> Option<LiveType<'db>> {
        let definition: Definition<'db> = self.definition(of.ty)?;
        let mut shape: Shape = self.shape(of)?;
        for (shape, variant) in shape.variants.iter_mut().zip(&definition.variants) {
            shape.number = variant.number;
        }
        Some(LiveType { name: self.type_name(of.ty), shape, definition })
    }

    /// Whether a type that an older source had takes these arguments now too.
    pub fn has_right_args(&self, ty: Ty<'db>) -> bool {
        let TyKind::Adt(adt, args) = ty.kind() else { return true };
        self.arg_count(SolverDefId::AdtId(adt.def_id())) == args.as_slice().len()
    }

    /// Whether it is a struct, a union or an enum of the project.
    pub fn is_live_adt(&self, ty: Ty<'db>) -> bool {
        matches!(ty.kind(), TyKind::Adt(adt, _) if self.is_live(adt.def_id().krate(self.db)))
    }

    /// `None`: no struct, union or enum, or one with a part that does not
    /// compile.
    fn shape(&self, of: &TypeLayout<'db>) -> Option<Shape> {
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
            rustc_layout::Variants::Multiple { tag, tag_encoding, tag_field, .. } => format!("{tag:?} {tag_encoding:?} {tag_field:?}"),
            _ => String::new(),
        };
        Some(Shape { size_bytes: of.size_bytes(), align_bytes: of.align_bytes(), variants, tag })
    }

    fn variant_shape(&self, of: &TypeLayout<'db>, id: VariantId, variant: Option<EnumVariantId>) -> Option<VariantShape> {
        let fields = id.fields(self.db).fields().iter().zip(0u32..).map(|((_, field), at)| {
            let ty: Ty<'db> = self.field_type(of.ty, variant, at).ok()?;
            Some(FieldShape { name: field.name.as_str().to_string(), ty: self.type_name(ty), offset_bytes: of.field_offset_bytes(at) })
        });
        Some(VariantShape { name: variant.map(|it| self.enum_variant_name(it)).unwrap_or_default(), number: None, fields: fields.collect::<Option<_>>()? })
    }
}
