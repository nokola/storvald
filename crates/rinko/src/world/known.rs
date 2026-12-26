//! Things live code needs by name: functions of `core` that machine code calls
//! for the compiler, statics, and the number behind each variant of an enum.

use std::cell::RefCell;

use base_db::Crate;
use hir_def::src::HasSource;
use hir_def::{AdtId, AssocItemId, EnumVariantId, FunctionId, HasModule, ItemContainerId, Lookup, StaticId, TraitId, VariantId};
use hir_ty::method_resolution::InherentImpls;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::fast_reject::{TreatParams, simplify_type};
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::World;
use crate::refusal::Refusal;

#[derive(Default)]
pub(super) struct Known {
    methods: RefCell<FxHashMap<String, FunctionId>>,
    discriminants: RefCell<FxHashMap<EnumVariantId, i128>>,
}

/// Where a static is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedStatic {
    /// Rinko makes it, under this name.
    Made(String),
    /// rustc compiled it into the player: its symbol.
    Compiled(String),
    /// The symbol of a compiled function that gives this thread's address of
    /// it.
    CompiledThreadLocal(String),
    /// In a library of the operating system.
    Foreign(String),
}

impl<'db> World<'db> {
    /// A function of a type's own `impl` in the crate the type is of, such as
    /// `Formatter::write_str`. Of a trait's, not.
    pub fn own_method(&self, ty: Ty<'db>, name: &str) -> Result<FunctionId, Refusal> {
        let none = || Refusal::anywhere(format!("a `{}` without `{name}`", self.type_name(ty)));
        let TyKind::Adt(adt, _) = ty.kind() else { return Err(none()) };
        let key: String = format!("{}::{name}", self.adt_name(adt.def_id()));
        if let Some(known) = self.known.methods.borrow().get(&key) {
            return Ok(*known);
        }
        let krate: Crate = adt.def_id().krate(self.db);
        let simple = simplify_type(self.interner(), ty, TreatParams::InstantiateWithInfer).ok_or_else(none)?;
        let impls = InherentImpls::for_crate(self.db, krate).for_self_ty(&simple);
        let mut items = impls.iter().flat_map(|id| id.impl_items(self.db).items.iter());
        let found: FunctionId = items
            .find_map(|(one, item)| match item {
                AssocItemId::FunctionId(id) if one.as_str() == name => Some(*id),
                _ => None,
            })
            .ok_or_else(none)?;
        self.known.methods.borrow_mut().insert(key, found);
        Ok(found)
    }

    /// A trait's function by its name.
    pub fn method_of(&self, of: TraitId, name: &str) -> Option<FunctionId> {
        of.trait_items(self.db).items.iter().find_map(|(one, item)| match item {
            AssocItemId::FunctionId(id) if one.as_str() == name => Some(*id),
            _ => None,
        })
    }

    pub fn resolve_static(&self, id: StaticId) -> Result<ResolvedStatic, Refusal> {
        self.refuse_gathered(id)?;
        if let ItemContainerId::ExternBlockId(_) = id.lookup(self.db).container {
            let name: String = self.link_name(id.krate(self.db), &id.lookup(self.db).source(self.db).value);
            if self.is_live(id.krate(self.db))
                && let Some(live) = self.exported_static(&name)
            {
                return self.resolve_static(live);
            }
            return Ok(ResolvedStatic::Foreign(name));
        }
        let name: String = self.static_name(id);
        if self.is_live(id.krate(self.db)) {
            return Ok(ResolvedStatic::Made(name));
        }
        let compiled: String = self.compiled_static_name(id);
        if self.is_thread_local(id) {
            // rustc makes it where other crates can come to the thread-local.
            return match self.compiled.symbol(&format!("{compiled}::{{shim:tls#0}}")) {
                Some(symbol) => Ok(ResolvedStatic::CompiledThreadLocal(symbol.to_string())),
                None => Err(Refusal::anywhere(format!("`{name}`, a thread-local that its crate keeps to itself"))),
            };
        }
        if let Some(symbol) = self.compiled.symbol(&compiled) {
            return Ok(ResolvedStatic::Compiled(symbol.to_string()));
        }
        let ty: Ty<'db> = self.db.type_for_static(id).instantiate_identity().skip_norm_wip();
        // A second copy of it would keep a value of its own.
        match self.has_cell(self.fill(ty, GenericArgs::empty())?)? {
            true => Err(Refusal::anywhere(format!("`{name}`, which the player has no symbol for"))),
            false => Ok(ResolvedStatic::Made(name)),
        }
    }

    /// Whether a shared reference can change something in a value of this
    /// type: it has an `UnsafeCell`.
    pub fn has_cell(&self, ty: Ty<'db>) -> Result<bool, Refusal> {
        let is_any = |fields: Vec<Ty<'db>>| -> Result<bool, Refusal> {
            for field in fields {
                if self.has_cell(field)? {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        match ty.kind() {
            TyKind::Adt(adt, _) if Some(adt.def_id()) == self.lang_items().UnsafeCell.map(AdtId::from) => Ok(true),
            TyKind::Adt(adt, _) => {
                self.note(adt.def_id());
                let variants: Vec<(VariantId, Option<EnumVariantId>)> = match adt.def_id() {
                    AdtId::StructId(id) => vec![(id.into(), None)],
                    AdtId::UnionId(id) => vec![(id.into(), None)],
                    AdtId::EnumId(id) => id.enum_variants(self.db).variants.values().map(|(variant, _)| ((*variant).into(), Some(*variant))).collect(),
                };
                for (of, variant) in variants {
                    let count: u32 = of.fields(self.db).fields().len() as u32;
                    if is_any((0..count).map(|field| self.field_type(ty, variant, field)).collect::<Result<_, _>>()?)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            TyKind::Tuple(items) => is_any(items.as_slice().to_vec()),
            TyKind::Array(item, _) => self.has_cell(item),
            _ => Ok(false),
        }
    }

    /// The number `as` gives for the variant.
    pub fn discriminant(&self, variant: EnumVariantId) -> Result<i128, Refusal> {
        self.note(variant.lookup(self.db).parent.into());
        if let Some(known) = self.known.discriminants.borrow().get(&variant) {
            return Ok(*known);
        }
        let found: i128 = self.db.const_eval_discriminant(variant).map_err(|_| Refusal::anywhere(format!("the number of `{}`, which it can't work out", self.enum_variant_name(variant))))?;
        self.known.discriminants.borrow_mut().insert(variant, found);
        Ok(found)
    }

    /// The variants of an enum, in the order of the source.
    pub fn enum_variants(&self, ty: Ty<'db>) -> Option<Vec<EnumVariantId>> {
        let TyKind::Adt(adt, _) = ty.kind() else { return None };
        let AdtId::EnumId(id) = adt.def_id() else { return None };
        self.note(id.into());
        Some(id.enum_variants(self.db).variants.values().map(|(variant, _)| *variant).collect())
    }

    /// What `Value::Discriminant` gives for this type.
    pub fn discriminant_type(&self, ty: Ty<'db>) -> Ty<'db> {
        ty.discriminant_ty(self.interner())
    }
}
