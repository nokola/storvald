//! How a type lies in memory: rustc's own rules, as rust-analyzer runs them.

use std::sync::Arc;

use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::next_solver::{Ty, TyKind};

use rustc_ast_ir::Mutability;
use rustc_index::IndexVec;
use rustc_layout::{BackendRepr, FieldsShape, Size, Variants};
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind, Ty as _};

use super::World;
use super::inside::Inside;
use super::layout_query::{FieldIndex, Laid, Layout, VariantIndex, layout_of};
use crate::refusal::Refusal;
use crate::steps::Span;

/// A type with its size, its alignment and where its fields are.
#[derive(Clone, Debug)]
pub struct TypeLayout<'db> {
    pub ty: Ty<'db>,
    pub layout: Arc<Layout>,
    pub inside: Inside,
}

impl TypeLayout<'_> {
    /// Of a slice, `str` or `dyn` type: of the part that does not vary.
    pub fn size_bytes(&self) -> u64 {
        self.layout.size.bytes()
    }

    pub fn align_bytes(&self) -> u64 {
        self.layout.align.abi.bytes()
    }

    pub fn is_sized(&self) -> bool {
        self.layout.is_sized()
    }

    pub fn has_no_bytes(&self) -> bool {
        self.layout.is_sized() && self.layout.size == Size::ZERO
    }

    pub fn is_uninhabited(&self) -> bool {
        self.layout.uninhabited
    }

    pub fn field_offset_bytes(&self, field: u32) -> u64 {
        self.layout.fields.offset(field as usize).bytes()
    }

    pub fn repr(&self) -> BackendRepr {
        self.layout.backend_repr
    }
}

impl<'db> World<'db> {
    pub fn layout(&self, ty: Ty<'db>) -> Result<TypeLayout<'db>, Refusal> {
        let known = self.layouts.borrow().get(&ty).cloned();
        let found: Result<TypeLayout<'db>, Refusal> = known.unwrap_or_else(|| {
            let found: Result<TypeLayout<'db>, Refusal> = match layout_of(self.db, ty.store(), self.env.store()) {
                Ok(Laid { layout, inside }) => Ok(TypeLayout { ty, layout, inside }),
                Err(why) => Err(Refusal { is_mistake: why.is_mistake, ..Refusal::anywhere(format!("the type `{}`: {}", self.short_name(ty), why.what)) }),
            };
            self.layouts.borrow_mut().insert(ty, found.clone());
            // Two copies would both free what is in it.
            if self.is_live_adt(ty) && self.is_copy(ty) && self.needs_drop(ty) {
                let wrong = Refusal::mistake(format!("the trait `Copy` cannot be implemented for `{}`", self.short_name(ty)), Span::default());
                self.layouts.borrow_mut().insert(ty, Err(wrong.clone()));
                return Err(wrong);
            }
            found
        });
        found.iter().for_each(|of| self.note_all(&of.inside));
        found
    }

    /// The type of a field, by its place in the source. Of a wide pointer: 0
    /// the address, 1 the length or the table. Of an enum: a field of
    /// `variant`.
    pub fn field_type(&self, ty: Ty<'db>, variant: Option<EnumVariantId>, field: u32) -> Result<Ty<'db>, Refusal> {
        let none = || Refusal::anywhere(format!("field {field} of `{}`", self.type_name(ty)));
        let types = self.interner().default_types();
        match ty.kind() {
            TyKind::Adt(adt, args) => {
                self.note(adt.def_id());
                let of: VariantId = match (adt.def_id(), variant) {
                    (AdtId::StructId(id), _) => id.into(),
                    (AdtId::UnionId(id), _) => id.into(),
                    (AdtId::EnumId(_), Some(id)) => id.into(),
                    (AdtId::EnumId(_), None) => return Err(none()),
                };
                if let Some(known) = self.field_types.borrow().get(&(ty, variant, field)) {
                    return Ok(*known);
                }
                let of_source = self.db.field_types(of).iter().nth(field as usize).ok_or_else(none)?.1;
                let found: Ty<'db> = self.fill(of_source.ty().instantiate_identity().skip_norm_wip(), args)?;
                self.field_types.borrow_mut().insert((ty, variant, field), found);
                Ok(found)
            }
            TyKind::Tuple(items) => items.as_slice().get(field as usize).copied().ok_or_else(none),
            TyKind::Closure(_, args) => args.as_closure().tupled_upvars_ty().as_tuple().and_then(|items| items.as_slice().get(field as usize).copied()).ok_or_else(none),
            TyKind::Coroutine(id, args) => {
                let captured: Vec<Ty<'db>> = args.as_coroutine().tupled_upvars_ty().as_tuple().map(|items| items.to_vec()).unwrap_or_default();
                match (field as usize).checked_sub(captured.len()) {
                    None => Ok(captured[field as usize]),
                    Some(0) => Ok(types.types.u32),
                    Some(kept) => self.kept_types(id.0, args)?.get(kept - 1).copied().ok_or_else(none),
                }
            }
            TyKind::Array(item, _) | TyKind::Slice(item) => Ok(item),
            TyKind::Str => Ok(types.types.u8),
            TyKind::Ref(..) | TyKind::RawPtr(..) if field == 0 => Ok(Ty::new_ptr(self.interner(), types.types.unit, Mutability::Mut)),
            TyKind::Ref(_, to, _) | TyKind::RawPtr(to, _) => match self.pointer_tail(to)?.kind() {
                TyKind::Slice(_) | TyKind::Str => Ok(types.types.usize),
                TyKind::Dynamic(..) => Ok(Ty::new_ptr(self.interner(), types.types.usize, Mutability::Not)),
                _ => Err(none()),
            },
            // The pointer in a `Box` or a `NonNull`, which is never null: its one
            // field is the pointer as a whole, with its length or table.
            TyKind::Pat(whole, _) if field == 0 => Ok(whole),
            _ => Err(none()),
        }
    }

    pub fn field(&self, of: &TypeLayout<'db>, variant: Option<EnumVariantId>, field: u32) -> Result<TypeLayout<'db>, Refusal> {
        self.layout(self.field_type(of.ty, variant, field)?)
    }

    /// An enum's layout as if it could hold this variant alone: its fields are
    /// the variant's.
    pub fn variant_layout(&self, of: &TypeLayout<'db>, variant: EnumVariantId) -> TypeLayout<'db> {
        let index: usize = self.variant_index(variant);
        let layout: Layout = match &of.layout.variants {
            Variants::Single { index: only } if only.0 == index => return of.clone(),
            Variants::Multiple { variants, .. } => {
                let one = &variants[VariantIndex(index)];
                Layout {
                    fields: FieldsShape::Arbitrary { offsets: one.field_offsets.clone(), in_memory_order: one.field_offsets.indices().collect::<Vec<_>>().into_iter().collect::<IndexVec<u32, FieldIndex>>() },
                    variants: Variants::Single { index: VariantIndex(index) },
                    backend_repr: one.backend_repr,
                    size: one.size,
                    ..(*of.layout).clone()
                }
            }
            // A variant that no value can be: it has no place in memory.
            Variants::Single { .. } | Variants::Empty => {
                let count: usize = VariantId::from(variant).fields(self.db).fields().len();
                Layout {
                    fields: FieldsShape::Arbitrary { offsets: (0..count).map(|_| Size::ZERO).collect(), in_memory_order: (0..count).map(<FieldIndex as rustc_index::Idx>::new).collect() },
                    variants: Variants::Single { index: VariantIndex(index) },
                    uninhabited: true,
                    ..(*of.layout).clone()
                }
            }
        };
        TypeLayout { ty: of.ty, layout: Arc::new(layout), inside: of.inside.clone() }
    }

    /// The variant's place among its enum's, from 0.
    pub fn variant_index(&self, variant: EnumVariantId) -> usize {
        variant.index(self.db)
    }

    /// What decides whether a pointer to `ty` is wide: `ty`, or the last field
    /// of the last field.
    pub fn pointer_tail(&self, mut ty: Ty<'db>) -> Result<Ty<'db>, Refusal> {
        loop {
            match ty.kind() {
                TyKind::Adt(adt, _) if adt.is_struct() => {
                    let AdtId::StructId(id) = adt.def_id() else { return Ok(ty) };
                    self.note(id.into());
                    let count: usize = VariantId::from(id).fields(self.db).fields().len();
                    if count == 0 {
                        return Ok(ty);
                    }
                    ty = self.field_type(ty, None, count as u32 - 1)?;
                }
                TyKind::Tuple(items) => match items.as_slice().last() {
                    Some(last) => ty = *last,
                    None => return Ok(ty),
                },
                _ => return Ok(ty),
            }
        }
    }

    /// Whether a pointer to `ty` has a length or a table beside the address.
    pub fn is_wide_behind_pointer(&self, ty: Ty<'db>) -> Result<bool, Refusal> {
        Ok(matches!(self.pointer_tail(ty)?.kind(), TyKind::Slice(_) | TyKind::Str | TyKind::Dynamic(..)))
    }
}
