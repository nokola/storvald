//! `+`, `==`, `!`, `as` and the others on numbers and pointers. On every other
//! type an operator is a call.

use hir_def::hir::{ArithOp, BinaryOp as WrittenOp, CmpOp, ExprId, Ordering, UnaryOp};
use hir_ty::Adjust;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::places::Use;
use super::types::is_scalar;
use super::{Adjusted, Builder, Done};
use crate::steps::*;

impl<'db> Builder<'db> {
    /// `-x` or `!x` of a number or a `bool`. `None`: a call.
    pub fn unary(&mut self, expr: ExprId, op: UnaryOp, inner: ExprId) -> Done<Option<Value<'db>>> {
        let inner = Adjusted::fully(self, inner);
        if !is_scalar(self.type_of(inner)) || is_scalar(self.infer.expr_ty(expr)) != is_scalar(self.type_of(inner)) {
            return Ok(None);
        }
        let value: Operand<'db> = self.operand(inner, Use::Now)?;
        Ok(Some(match op {
            UnaryOp::Neg => Value::Negate(value),
            UnaryOp::Not | UnaryOp::Deref => Value::Not(value),
        }))
    }

    /// An operator between two numbers, `bool`s, `char`s or pointers. `None`:
    /// a call, or `&&` and `||`, which don't always work out both sides.
    pub fn binary(&mut self, op: WrittenOp, left: ExprId, right: ExprId) -> Done<Option<Value<'db>>> {
        let op: BinaryOp = match op {
            WrittenOp::ArithOp(op) => arithmetic(op),
            WrittenOp::CmpOp(op) => comparison(op),
            WrittenOp::LogicOp(_) | WrittenOp::Assignment { .. } => return Ok(None),
        };
        let Some((left, right)) = self.builtin_sides(left, right) else { return Ok(None) };
        let [left, right] = <[_; 2]>::try_from(self.operands(&[left, right])?).expect("two for two");
        Ok(Some(Value::Binary { op, left, right }))
    }

    /// Both sides of an operator that needs no call, without the `&` that
    /// rust-analyzer adds for one.
    pub fn builtin_sides(&self, left: ExprId, right: ExprId) -> Option<(Adjusted, Adjusted)> {
        let left: Adjusted = self.without_borrow(left);
        let right: Adjusted = self.without_borrow(right);
        (is_scalar(self.type_of(left)) && is_scalar(self.type_of(right))).then_some((left, right))
    }

    fn without_borrow(&self, expr: ExprId) -> Adjusted {
        let expr = Adjusted::fully(self, expr);
        match self.adjustments(expr.id).last() {
            Some(last) if matches!(last.kind, Adjust::Borrow(_)) => expr.without_last(),
            _ => expr,
        }
    }

    /// `from as to`.
    pub fn cast(&mut self, from: ExprId, to: Ty<'db>) -> Done<Value<'db>> {
        let is_coercion: bool = self.infer.coercion_casts.contains(&from);
        let from = Adjusted::fully(self, from);
        let from_ty: Ty<'db> = self.types.normalize(self.type_of(from));
        if is_coercion {
            return Ok(Value::Use(self.operand(from, Use::Now)?));
        }
        if let TyKind::Adt(def, _) = from_ty.kind() {
            let held: Place<'db> = self.place(from, Use::Now)?;
            let number_ty: Ty<'db> = self.types.discriminant(def.def_id());
            let number: LocalId = self.set_temp(number_ty, Value::Discriminant(held));
            return Ok(Value::Cast { how: Cast::Number, from: Operand::Copy(Place::of(number)), to });
        }
        let mut value: Operand<'db> = self.operand(from, Use::Now)?;
        let is_pointer = |ty: Ty<'db>| matches!(ty.kind(), TyKind::RawPtr(..) | TyKind::FnPtr(..) | TyKind::Ref(..));
        let mut from_is_pointer: bool = is_pointer(from_ty);
        if let TyKind::FnDef(..) = from_ty.kind() {
            let signature = from_ty.fn_sig(self.types.interner());
            let pointer_ty: Ty<'db> = Ty::new_fn_ptr(self.types.interner(), signature);
            let pointer: LocalId = self.set_temp(
                pointer_ty,
                Value::Cast { how: Cast::FunctionPointer, from: value, to: pointer_ty },
            );
            value = Operand::Copy(Place::of(pointer));
            from_is_pointer = true;
        }
        let how: Cast = if from_is_pointer || is_pointer(self.types.normalize(to)) { Cast::Pointer } else { Cast::Number };
        Ok(Value::Cast { how, from: value, to })
    }
}

pub fn arithmetic(op: ArithOp) -> BinaryOp {
    match op {
        ArithOp::Add => BinaryOp::Add,
        ArithOp::Sub => BinaryOp::Sub,
        ArithOp::Mul => BinaryOp::Mul,
        ArithOp::Div => BinaryOp::Div,
        ArithOp::Rem => BinaryOp::Rem,
        ArithOp::Shl => BinaryOp::Shl,
        ArithOp::Shr => BinaryOp::Shr,
        ArithOp::BitXor => BinaryOp::BitXor,
        ArithOp::BitOr => BinaryOp::BitOr,
        ArithOp::BitAnd => BinaryOp::BitAnd,
    }
}

fn comparison(op: CmpOp) -> BinaryOp {
    match op {
        CmpOp::Eq { negated: false } => BinaryOp::Eq,
        CmpOp::Eq { negated: true } => BinaryOp::Ne,
        CmpOp::Ord { ordering: Ordering::Less, strict: true } => BinaryOp::Lt,
        CmpOp::Ord { ordering: Ordering::Less, strict: false } => BinaryOp::Le,
        CmpOp::Ord { ordering: Ordering::Greater, strict: true } => BinaryOp::Gt,
        CmpOp::Ord { ordering: Ordering::Greater, strict: false } => BinaryOp::Ge,
    }
}
