//! Works out how a type lies in memory, with the calculator that rustc and
//! rust-analyzer share.
//!
//! rust-analyzer has a query of its own for this, and it is not used for
//! types with fields: it gives two of them another order than rustc. A struct
//! whose last field may be `?Sized` keeps it last whatever stands there, so
//! that a `&Mutex<[u8; 4]>` can become a `&Mutex<[u8]>`. A closure keeps
//! nothing in place.
//!
//! Follows `layout.rs` of rustc_ty_utils, and `layout/adt.rs` of
//! ra_ap_hir-analysis (MIT or Apache-2.0).

use std::cmp;
use std::sync::Arc;

use hir_def::attrs::AttrFlags;
use hir_def::signatures::{StructFlags, StructSignature};
use hir_def::{AdtId, EnumId, HasModule as _, StructId, VariantId};
use hir_ty::consteval::try_const_usize;
use hir_ty::db::HirDatabase;
use hir_ty::layout::{Layout, LayoutError, RustcEnumVariantIdx, RustcFieldIdx};
use hir_ty::next_solver::infer::DbInternerInferExt;
use hir_ty::next_solver::infer::traits::ObligationCause;
use hir_ty::next_solver::{DbInterner, GenericArgs, StoredTy, Ty, TyKind, TypingMode};
use hir_ty::representability::{Representability, representability};
use hir_ty::traits::StoredParamEnvAndCrate;
use rustc_abi::{Integer, LayoutCalculator, ReprOptions, StructKind, TargetDataLayout};
use rustc_index::IndexVec;
use rustc_type_ir::TypeVisitableExt as _;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

/// The layout of a type without parameters. Kept by rust-analyzer's database
/// until something it depends on changes.
#[salsa::tracked(cycle_result = endless, returns(clone))]
pub fn layout_of(db: &dyn HirDatabase, ty: StoredTy, env: StoredParamEnvAndCrate) -> Result<Arc<Layout>, LayoutError> {
    let ty: Ty<'_> = ty.as_ref();
    let data_layout: &TargetDataLayout = db.target_data_layout_or_default(env.krate);
    let query = Query { db, env: &env, data_layout, calculator: LayoutCalculator::new(data_layout) };
    query.layout(if ty.has_aliases() { query.without_aliases(ty) } else { ty })
}

/// A type that has itself as a field: `struct Endless(Endless);`.
fn endless(_: &dyn HirDatabase, _: salsa::Id, _: StoredTy, _: StoredParamEnvAndCrate) -> Result<Arc<Layout>, LayoutError> {
    Err(LayoutError::RecursiveTypeWithoutIndirection)
}

struct Query<'db> {
    db: &'db dyn HirDatabase,
    env: &'db StoredParamEnvAndCrate,
    data_layout: &'db TargetDataLayout,
    calculator: LayoutCalculator<&'db TargetDataLayout>,
}

impl<'db> Query<'db> {
    fn layout(&self, ty: Ty<'db>) -> Result<Arc<Layout>, LayoutError> {
        let layout: Layout = match ty.kind() {
            TyKind::Adt(def, args) => match def.def_id() {
                AdtId::StructId(id) if repr_of(self.db, id.into()).simd() => return self.known_to_database(ty),
                id => self.adt(id, args)?,
            },
            TyKind::Tuple(items) => {
                let kind: StructKind = if items.is_empty() { StructKind::AlwaysSized } else { StructKind::MaybeUnsized };
                self.fields_in_a_row(items.as_slice(), kind)?
            }
            TyKind::Closure(_, args) => {
                let captured = args.as_closure().tupled_upvars_ty().as_tuple().ok_or(LayoutError::Unknown)?;
                self.fields_in_a_row(captured.as_slice(), StructKind::AlwaysSized)?
            }
            TyKind::Array(item, count) => {
                let count: u128 = try_const_usize(self.db, count).ok_or(LayoutError::HasErrorConst)?;
                self.calculator.array_like::<_, _, ()>(&*self.of_part(item)?, Some(count as u64))?
            }
            TyKind::Slice(item) => self.calculator.array_like::<_, _, ()>(&*self.of_part(item)?, None)?,
            // Numbers and pointers: these it has right, and none has a field
            // with a type of the project.
            _ => return self.known_to_database(ty),
        };
        Ok(Arc::new(layout))
    }

    fn of_part(&self, ty: Ty<'db>) -> Result<Arc<Layout>, LayoutError> {
        layout_of(self.db, ty.store(), self.env.clone())
    }

    fn known_to_database(&self, ty: Ty<'db>) -> Result<Arc<Layout>, LayoutError> {
        self.db.layout_of_ty(ty.store(), self.env.clone()).map(|layout| Arc::new((*layout).clone()))
    }

    fn fields_in_a_row(&self, types: &[Ty<'db>], kind: StructKind) -> Result<Layout, LayoutError> {
        let fields: Vec<Arc<Layout>> = types.iter().map(|&ty| self.of_part(ty)).collect::<Result<_, _>>()?;
        let fields: Vec<&Layout> = fields.iter().map(|field| &**field).collect();
        let fields: IndexVec<RustcFieldIdx, &&Layout> = fields.iter().collect();
        Ok(self.calculator.univariant(&fields, &ReprOptions::default(), kind)?)
    }

    fn adt(&self, id: AdtId, args: GenericArgs<'db>) -> Result<Layout, LayoutError> {
        if representability(self.db, id) == Representability::Infinite {
            return Err(LayoutError::RecursiveTypeWithoutIndirection);
        }
        let repr: ReprOptions = repr_of(self.db, id);
        let variants: Vec<VariantId> = match id {
            AdtId::StructId(id) => vec![id.into()],
            AdtId::UnionId(id) => vec![id.into()],
            AdtId::EnumId(id) => id.enum_variants(self.db).variants.values().map(|&(variant, _)| variant.into()).collect(),
        };
        let fields: Vec<Vec<Arc<Layout>>> =
            variants.into_iter().map(|variant| self.variant_fields(variant, args)).collect::<Result<_, _>>()?;
        let fields: Vec<Vec<&Layout>> = fields.iter().map(|fields| fields.iter().map(|field| &**field).collect()).collect();
        let fields: IndexVec<RustcEnumVariantIdx, IndexVec<RustcFieldIdx, &&Layout>> =
            fields.iter().map(|fields| fields.iter().collect()).collect();
        if let AdtId::UnionId(_) = id {
            return Ok(self.calculator.layout_of_union(&repr, &fields)?);
        }
        let numbers: Vec<(RustcEnumVariantIdx, i128)> = match id {
            AdtId::EnumId(id) => self.variant_numbers(id),
            AdtId::StructId(_) | AdtId::UnionId(_) => Vec::new(),
        };
        let layout: Layout = self.calculator.layout_of_struct_or_enum(
            &repr,
            &fields,
            matches!(id, AdtId::EnumId(_)),
            matches!(id, AdtId::StructId(id) if hides_free_values(self.db, id)),
            |least, most| number_type(self.data_layout, &repr, least, most).unwrap_or((Integer::I8, false)),
            numbers.into_iter(),
            !matches!(id, AdtId::StructId(id) if may_end_unsized(self.db, id)),
        )?;
        Ok(layout)
    }

    fn variant_fields(&self, variant: VariantId, args: GenericArgs<'db>) -> Result<Vec<Arc<Layout>>, LayoutError> {
        let interner: DbInterner<'db> = DbInterner::new_no_crate(self.db);
        let types = self.db.field_types(variant);
        types.iter().map(|(_, field)| self.of_part(field.ty().instantiate(interner, args).skip_norm_wip())).collect()
    }

    fn variant_numbers(&self, id: EnumId) -> Vec<(RustcEnumVariantIdx, i128)> {
        let variants = id.enum_variants(self.db).variants.values().enumerate();
        variants
            .filter_map(|(index, &(variant, _))| {
                Some((RustcEnumVariantIdx(index), self.db.const_eval_discriminant(variant).ok()?))
            })
            .collect()
    }

    /// With the types that `T::Item` and the like stand for.
    fn without_aliases(&self, ty: Ty<'db>) -> Ty<'db> {
        let infcx = DbInterner::new_with(self.db, self.env.krate).infer_ctxt().build(TypingMode::PostAnalysis);
        infcx.at(&ObligationCause::dummy(), self.env.param_env(self.db)).deeply_normalize(ty).unwrap_or(ty)
    }
}

fn repr_of(db: &dyn HirDatabase, id: AdtId) -> ReprOptions {
    AttrFlags::repr(db, id).unwrap_or_default()
}

/// Whether an enum around it may not use bit patterns it never has: another
/// thread can write to it meanwhile.
fn hides_free_values(db: &dyn HirDatabase, id: StructId) -> bool {
    StructSignature::of(db, id).flags.intersects(StructFlags::IS_UNSAFE_CELL | StructFlags::IS_UNSAFE_PINNED)
}

/// Whether the struct's last field, as it is declared, can be a slice or a
/// `dyn` type for some types of its parameters.
#[salsa::tracked(returns(copy))]
fn may_end_unsized(db: &dyn HirDatabase, id: StructId) -> bool {
    let types = db.field_types(id.into());
    let Some((_, last)) = types.iter().last() else { return false };
    let ty: Ty<'_> = last.ty().instantiate_identity().skip_norm_wip();
    match ty.kind() {
        TyKind::Param(_) | TyKind::Alias(..) | TyKind::Adt(..) | TyKind::Tuple(_) => {
            let infcx = DbInterner::new_with(db, id.krate(db)).infer_ctxt().build(TypingMode::PostAnalysis);
            !infcx.type_is_sized_modulo_regions(db.trait_environment(id.into()), ty)
        }
        TyKind::Slice(_) | TyKind::Str | TyKind::Dynamic(..) | TyKind::Foreign(_) => true,
        _ => false,
    }
}

/// The integer that says which variant is there, for the lowest and the
/// highest number.
fn number_type(data_layout: &TargetDataLayout, repr: &ReprOptions, least: i128, most: i128) -> Result<(Integer, bool), LayoutError> {
    let unsigned: Integer = Integer::fit_unsigned(cmp::max(least as u128, most as u128));
    let signed: Integer = cmp::max(Integer::fit_signed(least), Integer::fit_signed(most));
    if let Some(asked) = repr.int {
        let number: Integer = Integer::from_attr(data_layout, asked);
        let needed: Integer = if asked.is_signed() { signed } else { unsigned };
        return if number < needed { Err(LayoutError::UserReprTooSmall) } else { Ok((number, asked.is_signed())) };
    }
    // C has a smallest size for enums, Rust makes them as small as it can.
    let at_least: Integer = if repr.c() { data_layout.c_enum_min_size } else { Integer::I8 };
    Ok(if unsigned <= signed { (cmp::max(unsigned, at_least), false) } else { (cmp::max(signed, at_least), true) })
}
