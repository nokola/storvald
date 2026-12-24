//! Questions about types while a function is turned into steps: is it `Copy`,
//! does it need a drop, what type has a field.
//!
//! A type can still name the function's own parameters here, so an answer
//! holds for every type they can stand for.

use std::cell::RefCell;

use base_db::Crate;
use hir_def::layout::{Integer, IntegerType};
use hir_def::signatures::EnumSignature;
use hir_def::{AdtId, EnumVariantId, VariantId};
use hir_ty::consteval::try_const_usize;
use hir_ty::db::{DropGlue, HirDatabase};
use hir_ty::next_solver::infer::InferCtxt;
use hir_ty::next_solver::infer::select::EvaluationResult;
use hir_ty::next_solver::{DbInterner, EarlyBinder, ParamEnv, Region, Ty, TyKind};
use hir_ty::traits::structurally_normalize_ty;
use rustc_ast_ir::{IntTy, Mutability, UintTy};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind, Ty as _};

use super::states::state_type;
use crate::steps::{Local, Part, Place};
use crate::world::{has_effect_when_dropped, holds_future, kept_of};

pub struct Types<'db> {
    pub db: &'db dyn HirDatabase,
    /// The one the function is in.
    pub krate: Crate,
    pub infcx: InferCtxt<'db>,
    /// What the function's bounds say of its parameters.
    pub env: ParamEnv<'db>,
    copy: RefCell<FxHashMap<Ty<'db>, bool>>,
    drop: RefCell<FxHashMap<Ty<'db>, bool>>,
    effects: RefCell<FxHashMap<Ty<'db>, bool>>,
    fields: RefCell<FxHashMap<FieldOf<'db>, Ty<'db>>>,
}

type FieldOf<'db> = (Ty<'db>, Option<EnumVariantId>, u32);

impl<'db> Types<'db> {
    pub fn new(db: &'db dyn HirDatabase, krate: Crate, infcx: InferCtxt<'db>, env: ParamEnv<'db>) -> Types<'db> {
        let (copy, drop, effects, fields) = Default::default();
        Types { db, krate, infcx, env, copy, drop, effects, fields }
    }

    pub fn interner(&self) -> DbInterner<'db> {
        self.infcx.interner
    }

    pub fn unit(&self) -> Ty<'db> {
        Ty::new_unit(self.interner())
    }

    pub fn bool(&self) -> Ty<'db> {
        Ty::new_bool(self.interner())
    }

    pub fn usize(&self) -> Ty<'db> {
        Ty::new_usize(self.interner())
    }

    pub fn reference(&self, to: Ty<'db>, mutability: Mutability) -> Ty<'db> {
        Ty::new_ref(self.interner(), Region::new_erased(self.interner()), to, mutability)
    }

    /// `<T as Iterator>::Item` as the type it stands for, where that is known.
    pub fn normalize(&self, ty: Ty<'db>) -> Ty<'db> {
        structurally_normalize_ty(&self.infcx, ty, self.env)
    }

    /// Whether reading a value leaves the place as it is.
    pub fn is_copy(&self, ty: Ty<'db>) -> bool {
        match ty.kind() {
            TyKind::Ref(_, _, Mutability::Mut) | TyKind::Str | TyKind::Slice(_) | TyKind::Dynamic(..) => return false,
            _ if ty.is_trivially_pure_clone_copy() => return true,
            _ => {}
        }
        if let Some(&known) = self.copy.borrow().get(&ty) {
            return known;
        }
        let is_copy: bool = self.infcx.type_is_copy_modulo_regions(self.env, ty);
        self.copy.borrow_mut().insert(ty, is_copy);
        is_copy
    }

    /// Whether dropping a value can do anything at all. A parameter `T` can,
    /// unless its bounds say `Copy`.
    pub fn needs_drop(&self, ty: Ty<'db>) -> bool {
        match ty.kind() {
            TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Uint(_)
            | TyKind::Float(_)
            | TyKind::Str
            | TyKind::Never
            | TyKind::Ref(..)
            | TyKind::RawPtr(..)
            | TyKind::FnDef(..)
            | TyKind::FnPtr(..) => return false,
            _ => {}
        }
        if let Some(&known) = self.drop.borrow().get(&ty) {
            return known;
        }
        let needs: bool = self.db.has_drop_glue(ty, self.infcx.typing_env(self.env)) != DropGlue::None
            || holds_future(&self.infcx, self.env, ty);
        self.drop.borrow_mut().insert(ty, needs);
        needs
    }

    /// Whether anyone can tell that a value was not dropped: it gives a lock
    /// back, closes a file, says something. Not for one that only holds memory.
    pub fn has_effect_when_dropped(&self, ty: Ty<'db>) -> bool {
        if !self.needs_drop(ty) {
            return false;
        }
        if let Some(&known) = self.effects.borrow().get(&ty) {
            return known;
        }
        let has: bool = has_effect_when_dropped(&self.infcx, self.env, ty).0;
        self.effects.borrow_mut().insert(ty, has);
        has
    }

    /// Whether its size is known where the function is written. A value of
    /// any other type stays where it is.
    ///
    /// Says yes to a struct that ends with a slice: none is ever a value.
    pub fn is_sized(&self, ty: Ty<'db>) -> bool {
        match ty.kind() {
            TyKind::Str | TyKind::Slice(_) | TyKind::Dynamic(..) => false,
            TyKind::Param(_) | TyKind::Alias(..) => self.has_known_size(ty),
            _ => true,
        }
    }

    /// As `is_sized`, for every type.
    pub fn has_known_size(&self, ty: Ty<'db>) -> bool {
        self.infcx.type_is_sized_modulo_regions(self.env, ty)
    }

    /// The type of a field: of a struct, a union, a tuple, a closure, or of an
    /// enum's `variant`. `None`: there is no such field.
    pub fn field(&self, ty: Ty<'db>, variant: Option<EnumVariantId>, field: u32) -> Option<Ty<'db>> {
        if let Some(&known) = self.fields.borrow().get(&(ty, variant, field)) {
            return Some(known);
        }
        let found: Ty<'db> = match (self.normalize(ty).kind(), variant) {
            (TyKind::Adt(_, args), Some(variant)) => {
                self.declared_field(variant.into(), field)?.instantiate(self.interner(), args).skip_norm_wip()
            }
            (TyKind::Adt(def, args), None) => {
                let variant: VariantId = VariantId::from_non_enum(def.def_id())?;
                self.declared_field(variant, field)?.instantiate(self.interner(), args).skip_norm_wip()
            }
            (TyKind::Tuple(fields), None) => *fields.as_slice().get(field as usize)?,
            (TyKind::Closure(..), None) => *self.captured(ty)?.as_tuple()?.as_slice().get(field as usize)?,
            (TyKind::Coroutine(id, args), None) => {
                let captured = self.captured(ty)?.as_tuple()?;
                match (field as usize).checked_sub(captured.len()) {
                    None => captured.as_slice()[field as usize],
                    Some(0) => state_type(self.interner()),
                    // WARNING: not while the block itself is built.
                    Some(kept) => {
                        let kept = kept_of(self.db, id.0).ok()?.types.get(kept - 1)?.as_ref();
                        EarlyBinder::bind(kept).instantiate(self.interner(), args).skip_norm_wip()
                    }
                }
            }
            _ => return None,
        };
        let found: Ty<'db> = self.normalize(found);
        self.fields.borrow_mut().insert((ty, variant, field), found);
        Some(found)
    }

    /// What a closure or an `async` block captured, as a tuple.
    pub fn captured(&self, ty: Ty<'db>) -> Option<Ty<'db>> {
        match self.normalize(ty).kind() {
            TyKind::Closure(_, args) => Some(args.as_closure().tupled_upvars_ty()),
            TyKind::Coroutine(_, args) => Some(args.as_coroutine().tupled_upvars_ty()),
            _ => None,
        }
    }

    fn declared_field(&self, variant: VariantId, field: u32) -> Option<EarlyBinder<'db, Ty<'db>>> {
        let id = la_arena::Idx::from_raw(la_arena::RawIdx::from_u32(field));
        Some(self.db.field_types(variant).get(id)?.ty())
    }

    /// The type of what a place holds. `None`: the path does not fit the
    /// types.
    pub fn place(&self, locals: &[Local<'db>], place: &Place<'db>) -> Option<Ty<'db>> {
        let mut ty: Ty<'db> = locals[place.local.0 as usize].ty;
        let mut variant: Option<EnumVariantId> = None;
        for &part in &place.path {
            match part {
                Part::Variant(id) => variant = Some(id),
                Part::Field(field) => ty = self.field(ty, variant.take(), field)?,
                Part::Deref => ty = self.normalize(ty).builtin_deref(true)?,
                Part::Index(_) | Part::IndexInside { .. } | Part::ConstantIndex { .. } => ty = self.normalize(ty).builtin_index()?,
                Part::Subslice { from, to, from_end } => {
                    if let TyKind::Array(item, count) = self.normalize(ty).kind() {
                        let (from, to): (u64, u64) = (from.into(), to.into());
                        let len: u64 = match from_end {
                            false => to - from,
                            true => u64::try_from(try_const_usize(self.db, count)?).ok()?.checked_sub(from + to)?,
                        };
                        ty = Ty::new_array(self.interner(), item, len);
                    }
                }
                Part::As(other) => ty = other,
            }
        }
        Some(ty)
    }

    /// The type of the number that says which variant an enum holds: its
    /// `repr`, or `isize`.
    pub fn discriminant(&self, adt: AdtId) -> Ty<'db> {
        let interner: DbInterner<'db> = self.interner();
        let AdtId::EnumId(id) = adt else { return Ty::new_u8(interner) };
        let (integer, is_signed) = match EnumSignature::variant_body_type(self.db, id) {
            IntegerType::Pointer(true) => return Ty::new_int(interner, IntTy::Isize),
            IntegerType::Pointer(false) => return Ty::new_uint(interner, UintTy::Usize),
            IntegerType::Fixed(integer, is_signed) => (integer, is_signed),
        };
        if is_signed {
            Ty::new_int(interner, match integer {
                Integer::I8 => IntTy::I8,
                Integer::I16 => IntTy::I16,
                Integer::I32 => IntTy::I32,
                Integer::I64 => IntTy::I64,
                Integer::I128 => IntTy::I128,
            })
        } else {
            Ty::new_uint(interner, match integer {
                Integer::I8 => UintTy::U8,
                Integer::I16 => UintTy::U16,
                Integer::I32 => UintTy::U32,
                Integer::I64 => UintTy::U64,
                Integer::I128 => UintTy::U128,
            })
        }
    }

    /// The number that says that an enum holds `variant`, as bits of `ty`.
    /// `None`: its value does not compile.
    pub fn variant_number(&self, variant: EnumVariantId, ty: Ty<'db>) -> Option<u128> {
        Some(self.cut(self.db.const_eval_discriminant(variant).ok()? as u128, ty))
    }

    /// Whether a value can change behind a `&`: it has a `Cell` in it.
    pub fn has_cell(&self, ty: Ty<'db>) -> bool {
        let Some(freeze) = self.interner().lang_items().Freeze else { return true };
        !matches!(
            self.infcx.type_implements_trait(freeze, [ty], self.env),
            EvaluationResult::EvaluatedToOk | EvaluationResult::EvaluatedToOkModuloRegions
        )
    }

    /// Whether the type says itself what a drop of it does.
    pub fn has_own_drop(&self, adt: AdtId) -> bool {
        self.db.destructor(adt).is_some()
    }

    /// How many bits a number, `bool` or `char` has.
    fn bits(&self, ty: Ty<'db>) -> u32 {
        // Every target Rinko has machine code for.
        let pointer_bits: u32 = 64;
        match ty.kind() {
            TyKind::Bool => 8,
            TyKind::Char => 32,
            TyKind::Int(int) => int.bit_width().map_or(pointer_bits, |bits| bits as u32),
            TyKind::Uint(uint) => uint.bit_width().map_or(pointer_bits, |bits| bits as u32),
            TyKind::Float(float) => float.bit_width() as u32,
            _ => 128,
        }
    }

    /// Only the bits that a value of `ty` has.
    pub fn cut(&self, bits: u128, ty: Ty<'db>) -> u128 {
        match self.bits(ty) {
            128 => bits,
            count => bits & ((1 << count) - 1),
        }
    }

    /// Compares two numbers of one type, given as their bits, as `<` does.
    pub fn order(&self, left: u128, right: u128, ty: Ty<'db>) -> std::cmp::Ordering {
        if let TyKind::Int(_) = ty.kind() {
            let shift: u32 = 128 - self.bits(ty);
            let signed = |bits: u128| ((bits << shift) as i128) >> shift;
            signed(left).cmp(&signed(right))
        } else {
            left.cmp(&right)
        }
    }
}

/// Whether operators work on it without a trait's help: numbers, `bool`,
/// `char` and pointers.
pub fn is_scalar(ty: Ty<'_>) -> bool {
    matches!(
        ty.kind(),
        TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Uint(_)
            | TyKind::Float(_)
            | TyKind::RawPtr(..)
            | TyKind::FnPtr(..)
    )
}
