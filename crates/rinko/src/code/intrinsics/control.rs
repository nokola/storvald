//! Where the program goes on, and what it may take for granted.

use cranelift_codegen::ir::{InstBuilder, Value, types};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use super::{Ask, Did};
use crate::code::call::Argument;
use crate::code::held::{Form, Held};
use crate::code::maker::{Done, Maker};
use crate::world::{Resolved, TypeLayout};

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_control(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        match ask.name {
            "abort" | "abort_immediate" | "unreachable" => {
                self.trap();
                return Ok(Did::End);
            }
            "breakpoint" => {
                self.bcx.ins().debugtrap();
            }
            "assume" | "cold_path" | "forget" | "const_deallocate" => {}
            // Its own body gives no memory, and a constant would write there.
            "const_allocate" => return Err(self.refuse("a constant that makes memory of its own")),
            "is_val_statically_known" | "ub_checks" => return self.give_bool(ask, false),
            "overflow_checks" => {
                let checks: bool = self.world.has_debug_assertions(self.world.krate);
                return self.give_bool(ask, checks);
            }
            "likely" | "unlikely" | "black_box" | "rustc_peek" => {
                let held: Held<'db> = self.asked_held(ask, 0)?;
                self.store(ask.to, &held)?;
            }
            "select_unpredictable" => return self.selected(ask),
            "caller_location" => {
                let at: Value = self.location_here()?;
                return self.give(ask, at);
            }
            "const_eval_select" => return self.call_at_run_time(ask),
            "catch_unwind" => {
                let args: [Value; 3] = [self.asked_one(ask, 0)?, self.asked_one(ask, 1)?, self.asked_one(ask, 2)?];
                let caught: Value = self.call_foreign("rinko_catch", &[types::I32], &args)[0];
                let caught: Value = self.int_as(caught, false, types::I8);
                return self.give(ask, caught);
            }
            "return_address" => {
                let ty = self.pointer();
                let at: Value = self.bcx.ins().get_return_address(ty);
                return self.give(ask, at);
            }
            _ => return Ok(Did::Not),
        }
        Ok(Did::It)
    }

    fn selected(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let condition: Value = self.asked_one(ask, 0)?;
        let (one, other): (Held<'db>, Held<'db>) = (self.asked_held(ask, 1)?, self.asked_held(ask, 2)?);
        let (one, other): (Held<'db>, Held<'db>) = (self.in_registers(one), self.in_registers(other));
        let form: Form = match (one.form, other.form) {
            (Form::One(one), Form::One(other)) => Form::One(self.bcx.ins().select(condition, one, other)),
            (Form::Two(one, one_more), Form::Two(other, other_more)) => {
                let first: Value = self.bcx.ins().select(condition, one, other);
                Form::Two(first, self.bcx.ins().select(condition, one_more, other_more))
            }
            (Form::At(one), Form::At(other)) => {
                let (one, other): (Value, Value) = (one.address(self), other.address(self));
                Form::At(crate::code::pointer::Pointer::new(self.bcx.ins().select(condition, one, other)))
            }
            _ => return Ok(Did::It),
        };
        self.store(ask.to, &Held { form, of: one.of })?;
        Ok(Did::It)
    }

    /// `const_eval_select(args, in_a_const, while_it_runs)`: calls the last one.
    fn call_at_run_time(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let tuple: Held<'db> = self.asked_held(ask, 0)?;
        let function: Ty<'db> = self.asked_type(ask, 2)?;
        let TyKind::FnDef(id, types) = function.kind() else { return Err(self.refuse(format!("`const_eval_select` with `{}`", self.world.type_name(function)))) };
        let hir_def::CallableDefId::FunctionId(id) = id.0 else { return Err(self.refuse("`const_eval_select` with a constructor")) };
        let TyKind::Tuple(items) = tuple.of.ty.kind() else { return Err(self.refuse_type("`const_eval_select` with", &tuple.of)) };
        let mut args: Vec<Argument<'db>> = Vec::new();
        for field in 0..items.as_slice().len() as u32 {
            args.push(Argument { held: self.field(&tuple, field)?, is_moved: true });
        }
        let resolved: Resolved<'db> = self.world.resolve(id, types).map_err(|why| self.at_span(why))?;
        let returned: TypeLayout<'db> = ask.to.of.clone();
        let is_never: bool = returned.ty.is_never();
        match self.call_resolved(&resolved, args, ask.to)? {
            true => Ok(Did::End),
            false if is_never => {
                self.trap();
                Ok(Did::End)
            }
            false => Ok(Did::It),
        }
    }
}
