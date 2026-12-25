//! Works out how a type lies in memory, with rustc's own calculator.
//!
//! rust-analyzer has a query for this, and it is not used: its calculator is
//! of another version than rustc's, and writes a `None` with other bits. It
//! also gives two kinds of types another order of fields. A struct whose last
//! field may be `?Sized` keeps it last whatever stands there, so that a
//! `&Mutex<[u8; 4]>` can become a `&Mutex<[u8]>`. A closure keeps nothing in
//! place.
//!
//! WARNING: live code and compiled code hand each other values, so
//! `rustc_layout` in `Cargo.toml` has to be of the rustc that compiles the
//! project.
//!
//! Follows `layout.rs` of rustc_ty_utils, and `layout.rs` and `layout/adt.rs`
//! of ra_ap_hir-analysis (MIT or Apache-2.0).

use std::cell::RefCell;
use std::range::{RangeFrom, RangeToInclusive};
use std::sync::Arc;

use base_db::Crate;
use hir_def::attrs::AttrFlags;
use hir_def::signatures::{StructFlags, StructSignature};
use hir_def::{AdtId, EnumId, HasModule as _, StructId, VariantId};
use hir_ty::consteval::try_const_usize;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::infer::DbInternerInferExt;
use hir_ty::next_solver::{DbInterner, EarlyBinder, GenericArgs, StoredTy, Ty, TyKind, TypingMode};
use hir_ty::traits::StoredParamEnvAndCrate;
use rustc_index::IndexVec;
use rustc_index::bit_set::BitMatrix;
use rustc_layout::{AddressSpace, Align, FieldsShape, Integer, IntegerType, LayoutCalculator, LayoutCalculatorError, NicheOptimizations, ReprFlags, ReprOptions, Size, StructKind, TargetDataLayout, VariantLayout, Variants};
use rustc_type_ir::TypeVisitableExt as _;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};

use super::fill::{Aliases, fill};
use super::futures::{CoroutineId, kept_of};
use super::inside::Inside;
use super::layout_plain;
use crate::build::{FIRST_WAIT, state_type};
use crate::steps::Kept;

/// A variant's place among its enum's, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VariantIndex(pub usize);

/// A field's place in the source, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FieldIndex(pub usize);

impl rustc_index::Idx for VariantIndex {
    fn new(index: usize) -> Self {
        VariantIndex(index)
    }

    fn index(self) -> usize {
        self.0
    }
}

impl rustc_index::Idx for FieldIndex {
    fn new(index: usize) -> Self {
        FieldIndex(index)
    }

    fn index(self) -> usize {
        self.0
    }
}

pub type Layout = rustc_layout::LayoutData<FieldIndex, VariantIndex>;

/// Why a type has no layout, for the person who reads the refusal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NoLayout {
    pub what: String,
    /// Whether the source does not compile.
    pub is_mistake: bool,
}

impl NoLayout {
    pub fn new(what: &str) -> NoLayout {
        NoLayout { what: what.to_owned(), is_mistake: false }
    }

    pub fn mistake(what: &str) -> NoLayout {
        NoLayout { what: what.to_owned(), is_mistake: true }
    }
}

impl<F> From<LayoutCalculatorError<F>> for NoLayout {
    fn from(why: LayoutCalculatorError<F>) -> NoLayout {
        NoLayout::new(match why {
            LayoutCalculatorError::UnexpectedUnsized(_) => "an unsized type stands where a sized one has to",
            LayoutCalculatorError::SizeOverflow => "it is too large",
            LayoutCalculatorError::EmptyUnion => "it is a union without fields",
            LayoutCalculatorError::ReprConflict => "its `#[repr]`s don't fit together",
            LayoutCalculatorError::ZeroLengthSimdType => "it is a vector without items",
            LayoutCalculatorError::OversizedSimdType { .. } => "it is a vector with too many items",
            LayoutCalculatorError::NonPrimitiveSimdType(_) => "it is a vector of something that is no number",
        })
    }
}

/// The sizes and alignments of numbers and pointers on the computer that a
/// crate is built for.
#[salsa::tracked(returns(ref))]
pub fn data_layout_of(db: &dyn HirDatabase, krate: Crate) -> TargetDataLayout {
    let target = krate.workspace_data(db).target.as_ref();
    let found = target.ok().and_then(|target| TargetDataLayout::parse_from_llvm_datalayout_string(&target.data_layout, AddressSpace::ZERO).ok());
    found.unwrap_or_default()
}

/// A layout, and what of the project it depends on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Laid {
    pub layout: Arc<Layout>,
    pub inside: Inside,
}

/// The layout of a type without parameters. Kept by rust-analyzer's database
/// until something it depends on changes.
///
/// Does not ask rust-analyzer whether a type has itself as a field:
/// `representability` takes hours for enums 20 deep. `endless` finds that too.
#[salsa::tracked(cycle_result = endless, returns(clone))]
pub fn layout_of(db: &dyn HirDatabase, ty: StoredTy, env: StoredParamEnvAndCrate) -> Result<Laid, NoLayout> {
    let ty: Ty<'_> = ty.as_ref();
    let data_layout: &TargetDataLayout = data_layout_of(db, env.krate);
    let query = Query { db, env: &env, data_layout, calculator: LayoutCalculator::new(data_layout), inside: RefCell::default() };
    let layout: Layout = query.layout(if ty.has_aliases() { query.without_aliases(ty) } else { ty })?;
    Ok(Laid { layout: Arc::new(layout), inside: query.inside.into_inner().into() })
}

/// A type that has itself as a field: `struct Endless(Endless);`.
fn endless(_: &dyn HirDatabase, _: salsa::Id, _: StoredTy, _: StoredParamEnvAndCrate) -> Result<Laid, NoLayout> {
    Err(NoLayout::mistake("it has itself as a field"))
}

pub(super) struct Query<'db> {
    pub db: &'db dyn HirDatabase,
    pub env: &'db StoredParamEnvAndCrate,
    pub data_layout: &'db TargetDataLayout,
    pub calculator: LayoutCalculator<&'db TargetDataLayout>,
    /// Of what was asked for so far.
    inside: RefCell<Vec<AdtId>>,
}

impl<'db> Query<'db> {
    fn layout(&self, ty: Ty<'db>) -> Result<Layout, NoLayout> {
        match ty.kind() {
            TyKind::Adt(def, args) => match def.def_id() {
                AdtId::StructId(id) if repr_of(self.db, id.into()).simd() => self.vector(id, args),
                id => self.adt(id, args),
            },
            TyKind::Tuple(items) => {
                let kind: StructKind = if items.is_empty() { StructKind::AlwaysSized } else { StructKind::MaybeUnsized };
                self.fields_in_a_row(items.as_slice(), kind)
            }
            TyKind::Closure(_, args) => {
                let captured = args.as_closure().tupled_upvars_ty().as_tuple();
                let captured = captured.ok_or_else(|| NoLayout::new("it is not known what the closure holds"))?;
                self.fields_in_a_row(captured.as_slice(), StructKind::AlwaysSized)
            }
            TyKind::Coroutine(id, args) => self.future(id.0, args),
            TyKind::Array(item, count) => {
                let count: u128 = try_const_usize(self.db, count).ok_or_else(|| NoLayout::new("its length can't be worked out"))?;
                Ok(self.calculator.layout_of_array_like::<_, _, ()>(&*self.of_part(item)?, Some(count as u64))?)
            }
            TyKind::Slice(item) => Ok(self.calculator.layout_of_array_like::<_, _, ()>(&*self.of_part(item)?, None)?),
            _ => layout_plain::layout(self, ty),
        }
    }

    pub fn of_part(&self, ty: Ty<'db>) -> Result<Arc<Layout>, NoLayout> {
        let Laid { layout, inside } = layout_of(self.db, ty.store(), self.env.clone())?;
        inside.iter().for_each(|&id| self.depends_on(id));
        Ok(layout)
    }

    fn depends_on(&self, id: AdtId) {
        let mut inside = self.inside.borrow_mut();
        // Someone else's type stays as it is.
        if !inside.contains(&id) && id.krate(self.db).data(self.db).origin.is_local() {
            inside.push(id);
        }
    }

    /// The future of an `async` block: what it captured, its state, and the
    /// locals it keeps. Those that are never needed at the same time share
    /// their memory.
    fn future(&self, id: CoroutineId<'db>, args: GenericArgs<'db>) -> Result<Layout, NoLayout> {
        let kept: Arc<Kept> = kept_of(self.db, id)?;
        let interner: DbInterner<'db> = DbInterner::new_no_crate(self.db);
        let captured = args.as_coroutine().tupled_upvars_ty().as_tuple();
        let captured = captured.ok_or_else(|| NoLayout::new("it is not known what the `async` block holds"))?;
        let captured: Vec<Arc<Layout>> = captured.iter().map(|ty| self.of_part(ty)).collect::<Result<_, _>>()?;
        let of_kept = |ty: &StoredTy| self.of_part(EarlyBinder::bind(ty.as_ref()).instantiate(interner, args).skip_norm_wip());
        let locals: Vec<Arc<Layout>> = kept.types.iter().map(of_kept).collect::<Result<_, _>>()?;
        let state: Arc<Layout> = self.of_part(state_type(interner))?;

        let state: &Layout = &state;
        let captured: Vec<&Layout> = captured.iter().map(|field| &**field).collect();
        let locals: Vec<&Layout> = locals.iter().map(|local| &**local).collect();
        // Where it does not wait it holds none of them.
        let mut at_states: IndexVec<VariantIndex, IndexVec<FieldIndex, usize>> = (0..FIRST_WAIT).map(|_| IndexVec::new()).collect();
        at_states.extend(kept.at_waits.iter().map(|here| here.iter().map(|&local| local as usize).collect()));
        let mut together: BitMatrix<usize, usize> = BitMatrix::new(locals.len(), locals.len());
        for &(one, other) in &kept.together {
            together.insert(one as usize, other as usize);
            together.insert(other as usize, one as usize);
        }
        let layout: Layout = self.calculator.layout_of_coroutine(
            &locals.iter().collect::<IndexVec<usize, _>>(),
            captured.iter().collect(),
            &at_states,
            &together,
            |_| &state,
        )?;
        Ok(with_kept_fields(layout, &kept, captured.iter().any(|field| field.uninhabited)))
    }

    fn fields_in_a_row(&self, types: &[Ty<'db>], kind: StructKind) -> Result<Layout, NoLayout> {
        let fields: Vec<Arc<Layout>> = types.iter().map(|&ty| self.of_part(ty)).collect::<Result<_, _>>()?;
        let fields: Vec<&Layout> = fields.iter().map(|field| &**field).collect();
        let fields: IndexVec<FieldIndex, &&Layout> = fields.iter().collect();
        Ok(self.calculator.layout_of_univariant(&fields, &ReprOptions::default(), kind)?)
    }

    /// `#[repr(simd)] struct Four([f32; 4]);`.
    fn vector(&self, id: StructId, args: GenericArgs<'db>) -> Result<Layout, NoLayout> {
        let none = || NoLayout::new("it is a vector of an unknown kind");
        let interner: DbInterner<'db> = DbInterner::new_no_crate(self.db);
        let (_, only) = self.db.field_types(id.into()).iter().next().ok_or_else(none)?;
        let TyKind::Array(item, count) = only.ty().instantiate(interner, args).skip_norm_wip().kind() else { return Err(none()) };
        let count: u128 = try_const_usize(self.db, count).ok_or_else(none)?;
        let is_packed: bool = repr_of(self.db, id.into()).packed();
        Ok(self.calculator.layout_of_simd_type(self.of_part(item)?, count as u64, is_packed)?)
    }

    fn adt(&self, id: AdtId, args: GenericArgs<'db>) -> Result<Layout, NoLayout> {
        self.depends_on(id);
        let repr: ReprOptions = repr_of(self.db, id);
        let variants: Vec<VariantId> = match id {
            AdtId::StructId(id) => vec![id.into()],
            AdtId::UnionId(id) => vec![id.into()],
            AdtId::EnumId(id) => id.enum_variants(self.db).variants.values().map(|&(variant, _)| variant.into()).collect(),
        };
        let fields: Vec<Vec<Arc<Layout>>> =
            variants.into_iter().map(|variant| self.variant_fields(variant, args)).collect::<Result<_, _>>()?;
        let fields: Vec<Vec<&Layout>> = fields.iter().map(|fields| fields.iter().map(|field| &**field).collect()).collect();
        let fields: IndexVec<VariantIndex, IndexVec<FieldIndex, &&Layout>> =
            fields.iter().map(|fields| fields.iter().collect()).collect();
        if let AdtId::UnionId(_) = id {
            return Ok(self.calculator.layout_of_union(&repr, &fields)?);
        }
        let numbers: Vec<(VariantIndex, u128)> = match id {
            AdtId::EnumId(id) => self.variant_numbers(id),
            AdtId::StructId(_) | AdtId::UnionId(_) => Vec::new(),
        };
        let hides_free_values: bool = matches!(id, AdtId::StructId(id) if hides_free_values(self.db, id));
        let layout: Layout = self.calculator.layout_of_struct_or_enum(
            &repr,
            &fields,
            matches!(id, AdtId::EnumId(_)),
            if hides_free_values { NicheOptimizations::Disabled } else { NicheOptimizations::Enabled },
            |least, most| self.number_type(&repr, least, most),
            numbers.into_iter(),
            !matches!(id, AdtId::StructId(id) if may_end_unsized(self.db, id)),
        )?;
        Ok(layout)
    }

    fn variant_fields(&self, variant: VariantId, args: GenericArgs<'db>) -> Result<Vec<Arc<Layout>>, NoLayout> {
        let interner: DbInterner<'db> = DbInterner::new_no_crate(self.db);
        let types = self.db.field_types(variant);
        types.iter().map(|(_, field)| self.of_part(field.ty().instantiate(interner, args).skip_norm_wip())).collect()
    }

    /// The number of each variant, as the bits of a value of its type.
    fn variant_numbers(&self, id: EnumId) -> Vec<(VariantIndex, u128)> {
        let ty: IntegerType = repr_of(self.db, id.into()).discr_type();
        let size = Integer::from_attr(self.data_layout, ty).size();
        let variants = id.enum_variants(self.db).variants.values().enumerate();
        variants
            .filter_map(|(index, &(variant, _))| {
                let number: i128 = self.db.const_eval_discriminant(variant).ok()?;
                Some((VariantIndex(index), size.truncate(number as u128)))
            })
            .collect()
    }

    /// The integer that says which variant is there, for the lowest and the
    /// highest number, and whether it has a sign.
    fn number_type(&self, repr: &ReprOptions, least: RangeFrom<i128>, most: RangeToInclusive<u128>) -> (Integer, bool) {
        if let Some(asked) = repr.int {
            return (Integer::from_attr(self.data_layout, asked), asked.is_signed());
        }
        let unsigned: Integer = Integer::fit_unsigned((least.start as u128).max(most.last));
        let signed: Integer = Integer::fit_signed(least.start).max(Integer::fit_signed(most.last as i128));
        // C has a smallest size for enums, Rust makes them as small as it can.
        let at_least: Integer = if repr.c() { self.data_layout.c_enum_min_size } else { Integer::I8 };
        if unsigned <= signed { (unsigned.max(at_least), false) } else { (signed.max(at_least), true) }
    }

    /// The last field of the last field: what a pointer to `ty` is wide for.
    pub fn tail(&self, mut ty: Ty<'db>) -> Ty<'db> {
        let mut seen: Vec<Ty<'db>> = Vec::new();
        loop {
            if seen.contains(&ty) {
                // It has itself as its last field.
                return ty;
            }
            seen.push(ty);
            let last: Option<Ty<'db>> = match ty.kind() {
                TyKind::Adt(def, args) => match def.def_id() {
                    AdtId::StructId(id) => {
                        self.depends_on(id.into());
                        let types = self.db.field_types(id.into());
                        let interner: DbInterner<'db> = DbInterner::new_no_crate(self.db);
                        types.iter().last().map(|(_, field)| field.ty().instantiate(interner, args).skip_norm_wip())
                    }
                    _ => None,
                },
                TyKind::Tuple(items) => items.as_slice().last().copied(),
                _ => None,
            };
            let Some(last) = last else { return ty };
            ty = if last.has_aliases() { self.without_aliases(last) } else { last };
        }
    }

    /// With the types that `T::Item` and the like stand for.
    fn without_aliases(&self, ty: Ty<'db>) -> Ty<'db> {
        let infcx = DbInterner::new_with(self.db, self.env.krate).infer_ctxt().build(TypingMode::PostAnalysis);
        fill(&infcx, self.env.as_ref(self.db), &Aliases::default(), ty, GenericArgs::empty()).unwrap_or(ty)
    }
}

/// The calculator gives each state fields of its own. Here all of them are the
/// future's: whatever its state, a local is at one place.
fn with_kept_fields(layout: Layout, kept: &Kept, uninhabited: bool) -> Layout {
    let own_count: usize = layout.fields.count();
    let mut offsets: IndexVec<FieldIndex, Size> = (0..own_count).map(|field| layout.fields.offset(field)).collect();
    offsets.resize(own_count + kept.types.len(), Size::ZERO);
    if let Variants::Multiple { variants, .. } = &layout.variants {
        for (wait, here) in kept.at_waits.iter().enumerate() {
            let state: &VariantLayout<FieldIndex> = &variants[VariantIndex(FIRST_WAIT as usize + wait)];
            for (&local, &offset) in here.iter().zip(&state.field_offsets) {
                offsets[FieldIndex(own_count + local as usize)] = offset;
            }
        }
    }
    let mut in_order: Vec<FieldIndex> = offsets.indices().collect();
    in_order.sort_by_key(|&field| offsets[field]);
    Layout {
        fields: FieldsShape::Arbitrary { offsets, in_memory_order: IndexVec::from_raw(in_order) },
        variants: Variants::Single { index: VariantIndex(0) },
        uninhabited,
        ..layout
    }
}

/// `#[repr(…)]`, in the calculator's words.
fn repr_of(db: &dyn HirDatabase, id: AdtId) -> ReprOptions {
    let written: rustc_abi::ReprOptions = AttrFlags::repr(db, id).unwrap_or_default();
    let align = |align: rustc_abi::Align| Align::from_bytes(align.bytes()).ok();
    ReprOptions {
        int: written.int.map(|number| match number {
            rustc_abi::IntegerType::Pointer(is_signed) => IntegerType::Pointer(is_signed),
            rustc_abi::IntegerType::Fixed(size, is_signed) => {
                let size: Integer = match size {
                    rustc_abi::Integer::I8 => Integer::I8,
                    rustc_abi::Integer::I16 => Integer::I16,
                    rustc_abi::Integer::I32 => Integer::I32,
                    rustc_abi::Integer::I64 => Integer::I64,
                    rustc_abi::Integer::I128 => Integer::I128,
                };
                IntegerType::Fixed(size, is_signed)
            }
        }),
        align: written.align.and_then(align),
        pack: written.pack.and_then(align),
        flags: ReprFlags::from_bits_truncate(written.flags.bits()),
        ..ReprOptions::default()
    }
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
