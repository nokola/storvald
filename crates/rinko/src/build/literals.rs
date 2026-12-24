//! Constants as they stand in the source: numbers, text, names of constants.

use hir_def::hir::{ExprId, Literal};
use hir_def::signatures::{StaticFlags, StaticSignature};
use hir_def::{ConstParamId, StaticId};
use hir_ty::next_solver::{Const, GenericArgs, ParamConst, Ty, TyKind};
use rustc_apfloat::Float;
use rustc_ast_ir::{FloatTy, Mutability};
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::Builder;
use crate::steps::*;

impl<'db> Builder<'db> {
    /// `is_negative`: the literal has a `-` before it. It belongs to the
    /// number: `-128i8` has no `128i8` in it.
    pub fn literal(&self, literal: &Literal, ty: Ty<'db>, is_negative: bool) -> Constant<'db> {
        let number = |bits: u128| {
            let bits: u128 = if is_negative { bits.wrapping_neg() } else { bits };
            Constant::Bits { bits: self.types.cut(bits, ty), ty }
        };
        match literal {
            Literal::String(text) => Constant::Str(text.as_str().into()),
            Literal::ByteString(bytes) => Constant::Bytes(bytes.clone()),
            Literal::CString(bytes) => Constant::CStr(bytes.iter().copied().chain([0]).collect()),
            &Literal::Char(letter) => number(u32::from(letter).into()),
            &Literal::Bool(yes) => number(yes.into()),
            &Literal::Int(value, _) => number(value as u128),
            &Literal::Uint(value, _) => number(value),
            Literal::Float(value, _) => {
                let bits: u128 = match ty.kind() {
                    TyKind::Float(FloatTy::F16) => signed(value.to_f16(), is_negative).to_bits(),
                    TyKind::Float(FloatTy::F32) => signed(value.to_f32(), is_negative).to_bits(),
                    TyKind::Float(FloatTy::F128) => signed(value.to_f128(), is_negative).to_bits(),
                    _ => signed(value.to_f64(), is_negative).to_bits(),
                };
                Constant::Bits { bits, ty }
            }
        }
    }

    pub fn named_constant(&self, id: ConstBody<'db>, args: GenericArgs<'db>, ty: Ty<'db>) -> Constant<'db> {
        Constant::Named(Box::new(NamedConst { id, args, ty }))
    }

    pub fn const_param(&self, id: ConstParamId) -> Constant<'db> {
        let index: u32 = hir_ty::type_or_const_param_idx(self.db, id.into());
        let value: Const<'db> = Const::new_param(self.types.interner(), ParamConst { id, index });
        Constant::Param { value, ty: self.db.const_param_ty(id) }
    }

    /// The address of a static, and its type: a `&'static T`, or for a
    /// `static mut` a `*mut T`.
    pub fn static_address(&self, id: StaticId, expr: ExprId) -> (Constant<'db>, Ty<'db>) {
        let held: Ty<'db> = self.infer.expr_ty(expr);
        let is_mut: bool = StaticSignature::of(self.db, id).flags.contains(StaticFlags::MUTABLE);
        let ty: Ty<'db> = if is_mut {
            Ty::new_ptr(self.types.interner(), held, Mutability::Mut)
        } else {
            self.types.reference(held, Mutability::Not)
        };
        (Constant::Static { id, ty }, ty)
    }
}

fn signed<F: Float>(value: F, is_negative: bool) -> F {
    if is_negative { -value } else { value }
}
