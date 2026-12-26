//! The definition of a type of the project, kept apart from the source it
//! came from.
//!
//! Needed when an edit changes the type: the program has values of the old
//! one, and rust-analyzer knows the new source alone.

use base_db::Crate;
use hir_def::attrs::AttrFlags;
use hir_def::item_tree::FieldsShape;
use hir_def::{AdtId, HasModule, VariantId};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_abi::{IntegerType, ReprFlags};
use rustc_type_ir::inherent::IntoKind;
use span::Edition;

use super::World;

/// A struct, a union or an enum with its type arguments filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition<'db> {
    pub ty: Ty<'db>,
    pub id: AdtId,
    pub krate: Crate,
    /// Without its module: `Enemy`.
    pub name: String,
    pub kind: DefinitionKind,
    /// Such as `#[repr(C, align(8))]`. Empty: none.
    pub repr: String,
    /// One for a struct or a union.
    pub variants: Vec<Variant<'db>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefinitionKind {
    Struct,
    Union,
    Enum,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant<'db> {
    /// As source writes it: `r#in`. Empty for a struct.
    pub name: String,
    /// What the source sets it to: `= 5`. `None`: nothing, or it can't be
    /// worked out.
    pub number: Option<i128>,
    pub form: FieldsShape,
    pub fields: Vec<Field<'db>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field<'db> {
    /// As source writes it. Of a tuple: `0`.
    pub name: String,
    pub ty: Ty<'db>,
}

impl<'db> World<'db> {
    /// `None`: no struct, union or enum, or one with a field whose type does
    /// not compile.
    pub fn definition(&self, ty: Ty<'db>) -> Option<Definition<'db>> {
        let TyKind::Adt(adt, _) = ty.kind() else { return None };
        let id: AdtId = adt.def_id();
        let krate: Crate = id.krate(self.db);
        let edition: Edition = krate.data(self.db).edition;
        let repr = AttrFlags::repr(self.db, id);
        let (name, kind, variants) = match id {
            AdtId::StructId(of) => (hir_def::signatures::StructSignature::of(self.db, of).name.clone(), DefinitionKind::Struct, vec![self.variant(ty, of.into(), edition)?]),
            AdtId::UnionId(of) => (hir_def::signatures::UnionSignature::of(self.db, of).name.clone(), DefinitionKind::Union, vec![self.variant(ty, of.into(), edition)?]),
            AdtId::EnumId(of) => {
                let all = &of.enum_variants(self.db).variants;
                let mut variants: Vec<Variant<'db>> = all.values().map(|(id, _)| self.variant(ty, (*id).into(), edition)).collect::<Option<_>>()?;
                // Only such an enum can have numbers of its own.
                let has_numbers: bool = variants.iter().all(|variant| variant.fields.is_empty()) || repr.is_some_and(|repr| repr.int.is_some());
                if has_numbers {
                    for (variant, (id, _)) in variants.iter_mut().zip(all.values()) {
                        variant.number = self.discriminant(*id).ok();
                    }
                }
                (hir_def::signatures::EnumSignature::of(self.db, of).name.clone(), DefinitionKind::Enum, variants)
            }
        };
        let repr: String = repr.map(|repr| repr_text(&repr)).unwrap_or_default();
        Some(Definition { ty, id, krate, name: name.as_str().to_string(), kind, repr, variants })
    }

    fn variant(&self, of: Ty<'db>, id: VariantId, edition: Edition) -> Option<Variant<'db>> {
        let (name, variant) = match id {
            VariantId::EnumVariantId(id) => (hir_def::Lookup::lookup(&id, self.db).name.display_no_db(edition).to_string(), Some(id)),
            _ => (String::new(), None),
        };
        let all = id.fields(self.db);
        let fields = all.fields().iter().zip(0u32..).map(|((_, field), at)| Some(Field { name: field.name.display_no_db(edition).to_string(), ty: self.field_type(of, variant, at).ok()? }));
        Some(Variant { name, number: None, form: all.shape, fields: fields.collect::<Option<_>>()? })
    }
}

fn repr_text(repr: &rustc_abi::ReprOptions) -> String {
    let mut words: Vec<String> = Vec::new();
    words.extend(repr.flags.contains(ReprFlags::IS_C).then(|| "C".to_string()));
    words.extend(repr.flags.contains(ReprFlags::IS_TRANSPARENT).then(|| "transparent".to_string()));
    words.extend(repr.flags.contains(ReprFlags::IS_SIMD).then(|| "simd".to_string()));
    words.extend(repr.int.map(|int| match int {
        IntegerType::Pointer(is_signed) => (if is_signed { "isize" } else { "usize" }).to_string(),
        IntegerType::Fixed(size, is_signed) => format!("{}{}", if is_signed { "i" } else { "u" }, size.size().bits()),
    }));
    words.extend(repr.align.map(|align| format!("align({})", align.bytes())));
    words.extend(repr.pack.map(|pack| format!("packed({})", pack.bytes())));
    match words.is_empty() {
        true => String::new(),
        false => format!("#[repr({})]", words.join(", ")),
    }
}
