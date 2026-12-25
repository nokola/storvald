//! Calls: of functions, methods, closures, and of operators on types that
//! have their own.

use hir_def::hir::{Expr, ExprId};
use hir_def::signatures::FunctionSignature;
use hir_def::{CallableDefId, FunctionId, VariantId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::places::Use;
use super::{Adjusted, Builder, Done};
use crate::refusal::no_operator;
use crate::steps::*;

/// Which arguments of a call are no arguments: the function has them as generic
/// parameters. In `_mm_shuffle_epi32(vector, 5)` it is the second one, as the
/// call means `_mm_shuffle_epi32::<5>(vector)`.
///
/// Functions of `core::arch` have `#[rustc_legacy_const_generics]` for it.
pub(super) fn constants_among_arguments(db: &dyn HirDatabase, function: FunctionId, count: usize) -> &[u32] {
    let signature: &FunctionSignature = FunctionSignature::of(db, function);
    match count > signature.params.len() {
        true => signature.legacy_const_generics_indices(db, function).unwrap_or_default(),
        false => &[],
    }
}

impl<'db> Builder<'db> {
    /// Ends the block with a call that comes back.
    pub fn call(&mut self, what: Callee<'db>, args: Vec<Operand<'db>>, to: Place<'db>) {
        let span: Span = self.span();
        self.call_at(span, what, args, to);
    }

    pub fn call_at(&mut self, span: Span, what: Callee<'db>, args: Vec<Operand<'db>>, to: Place<'db>) {
        self.forget_moved(&args);
        let then: BlockId = self.new_block();
        self.end_from(span, End::Call(Call { what, args, to, then: Some(then) }));
        self.start(then);
    }

    /// As `call_at`, for one that may never come back: `returns` is `!` then.
    fn call_expr(&mut self, span: Span, what: Callee<'db>, args: Vec<Operand<'db>>, to: &Place<'db>, returns: Ty<'db>) {
        if !returns.is_never() {
            return self.call_at(span, what, args, to.clone());
        }
        self.end_from(span, End::Call(Call { what, args, to: to.clone(), then: None }));
        self.stop();
    }

    /// `callee(args)`.
    pub fn call_of(&mut self, to: &Place<'db>, call: ExprId, callee: ExprId, args: &[ExprId]) -> Done<()> {
        let returns: Ty<'db> = self.infer.expr_ty(call);
        if let Some((id, generic_args)) = self.infer.method_resolution(call) {
            return self.call_of_closure(to, Callee::Function { id, args: generic_args }, callee, args, returns);
        }
        let callee = Adjusted::fully(self, callee);
        let callee_ty: Ty<'db> = self.types.normalize(self.type_of(callee));
        match callee_ty.kind() {
            TyKind::FnDef(id, generic_args) => {
                // A name needs nothing worked out. An expression that gives a
                // function's own type may do more than that.
                if !self.is_quiet(callee)? {
                    self.operand(callee, Use::Now)?;
                }
                match id.0 {
                    CallableDefId::FunctionId(id) => {
                        let span: Span = self.span();
                        if returns.is_never()
                            && let Some((panic, text)) = self.panic_with_text(call, args)
                        {
                            let what = Callee::Function { id: panic, args: GenericArgs::empty() };
                            self.call_expr(span, what, vec![Operand::Constant(Constant::Str(text.into()))], to, returns);
                            return Ok(());
                        }
                        let constants: &[u32] = constants_among_arguments(self.db, id, args.len());
                        let args: Vec<ExprId> = (0..).zip(args).filter(|(place, _)| !constants.contains(place)).map(|(_, &arg)| arg).collect();
                        self.call_function(span, to, id, generic_args, &args, returns)
                    }
                    CallableDefId::StructId(id) => self.construct(to, id.into(), args, returns),
                    CallableDefId::EnumVariantId(id) => self.construct(to, id.into(), args, returns),
                }
            }
            TyKind::FnPtr(..) => {
                let mut all: Vec<Adjusted> = vec![callee];
                all.extend(args.iter().map(|&arg| Adjusted::fully(self, arg)));
                let mut operands: Vec<Operand<'db>> = self.operands(&all)?;
                let pointer: Operand<'db> = operands.remove(0);
                let span: Span = self.span();
                self.call_expr(span, Callee::Pointer(pointer), operands, to, returns);
                Ok(())
            }
            _ => Err(self.mistake("a call of something that is no function")),
        }
    }

    fn call_function(
        &mut self,
        span: Span,
        to: &Place<'db>,
        id: FunctionId,
        generic_args: GenericArgs<'db>,
        args: &[ExprId],
        returns: Ty<'db>,
    ) -> Done<()> {
        let operands: Vec<Operand<'db>> = self.parts(args)?;
        self.call_expr(span, Callee::Function { id, args: generic_args }, operands, to, returns);
        Ok(())
    }

    /// `receiver.method(args)`, and an operator that has a function.
    pub fn call_method(&mut self, to: &Place<'db>, call: ExprId, args: &[ExprId]) -> Done<()> {
        let Some((id, generic_args)) = self.infer.method_resolution(call) else {
            let what: String = match self.store[call] {
                Expr::BinaryOp { op: Some(op), .. } => no_operator(op, &self.shown_type(self.infer.expr_ty(args[0]))),
                _ => "a method or an operator the type does not have".to_string(),
            };
            return Err(self.mistake(what));
        };
        // A panic in `a.b().c()` names the place of `c`, not that of `a`.
        let span: Span = match self.store[call] {
            Expr::MethodCall { .. } => self.spans.of_name(call),
            _ => self.span(),
        };
        self.call_function(span, to, id, generic_args, args, self.infer.expr_ty(call))
    }

    /// A call of a closure or of an `impl Fn`: through the trait, whose
    /// function takes the arguments as one tuple.
    fn call_of_closure(
        &mut self,
        to: &Place<'db>,
        what: Callee<'db>,
        callee: ExprId,
        args: &[ExprId],
        returns: Ty<'db>,
    ) -> Done<()> {
        let mut all: Vec<Adjusted> = vec![Adjusted::fully(self, callee)];
        all.extend(args.iter().map(|&arg| Adjusted::fully(self, arg)));
        let types: Vec<Ty<'db>> = all[1..].iter().map(|&arg| self.type_of(arg)).collect();
        let mut operands: Vec<Operand<'db>> = self.operands(&all)?;
        let fields: Vec<Operand<'db>> = operands.split_off(1);
        let ty: Ty<'db> = Ty::new_tup(self.types.interner(), &types);
        let tuple: Operand<'db> = if fields.is_empty() {
            Operand::Constant(Constant::NoBytes(ty))
        } else {
            self.forget_moved(&fields);
            let tuple: LocalId = self.set_temp(ty, Value::Aggregate { of: Aggregate::Tuple(ty), fields });
            self.consume(Place::of(tuple), ty)
        };
        operands.push(tuple);
        let span: Span = self.span();
        self.call_expr(span, what, operands, to, returns);
        Ok(())
    }

    /// `Point(1, 2)` and `Some(x)`: a value, not a call.
    fn construct(&mut self, to: &Place<'db>, variant: VariantId, args: &[ExprId], ty: Ty<'db>) -> Done<()> {
        let fields: Vec<Operand<'db>> = self.parts(args)?;
        self.set_moving(to, Value::Aggregate { of: Aggregate::Adt { variant, ty }, fields });
        Ok(())
    }

    /// Sets a place to a value whose operands were made for it.
    pub fn set_moving(&mut self, to: &Place<'db>, value: Value<'db>) {
        match &value {
            Value::Use(operand)
            | Value::Repeat { item: operand, .. }
            | Value::Cast { from: operand, .. }
            | Value::Not(operand)
            | Value::Negate(operand) => self.forget_moved(std::slice::from_ref(operand)),
            Value::Aggregate { fields, .. } => self.forget_moved(fields),
            Value::Address(_) | Value::Len(_) | Value::Discriminant(_) | Value::Binary { .. } => {}
        }
        self.set(to.clone(), value);
    }
}
