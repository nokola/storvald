//! Small functions between two ways to call: a closure as a function pointer,
//! `Some` as a function, `main` as the player calls it.

use base_db::Crate;
use hir_def::{CallableDefId, FunctionId, StaticId, VariantId};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::ClosureKind;
use rustc_type_ir::inherent::IntoKind;

use super::writer::Writer;
use crate::refusal::Refusal;
use crate::steps::*;
use crate::world::{Instance, What};

impl<'db> Writer<'_, 'db> {
    pub fn constructor(&mut self, variant: VariantId, ty: Ty<'db>, field_count: usize) {
        let fields: Vec<Operand<'db>> = (0..field_count).map(|index| Operand::Move(self.param(index))).collect();
        self.set(Place::of(RETURNED), Value::Aggregate { of: Aggregate::Adt { variant, ty }, fields });
    }

    /// Calls a function pointer, or a function by its own type, with the
    /// arguments in the second parameter: a tuple.
    pub fn call_through_pointer(&mut self, by: Ty<'db>) -> Result<(), Refusal> {
        let (function, place): (Ty<'db>, Place<'db>) = match by.kind() {
            TyKind::Ref(_, to, _) => (to, self.param(0).then(Part::Deref)),
            _ => (by, self.param(0)),
        };
        let declared = function.callable_sig(self.world.interner()).ok_or_else(|| Refusal::anywhere("a call of something that is no function"))?;
        let count: u32 = declared.skip_binder().inputs().len() as u32;
        let args: Vec<Operand<'db>> = (0..count).map(|field| Operand::Move(self.param(1).then(Part::Field(field)))).collect();
        let what: Callee<'db> = match function.kind() {
            TyKind::FnDef(id, types) => match id.0 {
                CallableDefId::FunctionId(id) => Callee::Function { id, args: types },
                CallableDefId::StructId(id) => return self.made_of(id.into(), types, args),
                CallableDefId::EnumVariantId(id) => return self.made_of(id.into(), types, args),
            },
            _ => Callee::Pointer(Operand::Copy(place)),
        };
        self.call(what, args, Place::of(RETURNED));
        Ok(())
    }

    fn made_of(&mut self, variant: VariantId, types: GenericArgs<'db>, fields: Vec<Operand<'db>>) -> Result<(), Refusal> {
        let ty: Ty<'db> = self.world.type_of_variant(variant, types);
        self.set(Place::of(RETURNED), Value::Aggregate { of: Aggregate::Adt { variant, ty }, fields });
        Ok(())
    }

    pub fn put_in_place(&mut self) {
        let both: Place<'db> = self.param(0).then(Part::Deref);
        let to: Place<'db> = both.then(Part::Field(0)).then(Part::Deref);
        self.set(to, Value::Use(Operand::Move(both.then(Part::Field(1)))));
    }

    /// The closure itself is the first parameter, its arguments are in a
    /// tuple. It is dropped after the call.
    pub fn closure_by_value(&mut self, params: &[Ty<'db>]) -> Result<(), Refusal> {
        let [this, args] = params else { return Err(Refusal::anywhere("a closure without its arguments in a tuple")) };
        let TyKind::Closure(_, types) = this.kind() else { return Err(Refusal::anywhere("a closure of another type")) };
        let is_mut: bool = self.world.closure_kind(types) == ClosureKind::FnMut;
        let (of, name, mutability) = match is_mut {
            true => (self.world.lang_items().FnMut, "call_mut", Mutability::Mut),
            false => (self.world.lang_items().Fn, "call", Mutability::Not),
        };
        let call: FunctionId = of.and_then(|of| self.world.method_of(of, name)).ok_or_else(|| Refusal::anywhere("a call of a closure without `core`"))?;
        let reference: Ty<'db> = self.reference(*this, mutability);
        let borrowed: Place<'db> = self.local(reference);
        self.set(borrowed.clone(), Value::Address(self.param(0)));
        self.at_panic = self.cleanup(self.param(0), *this, None);
        self.call_function(call, &[(*this).into(), (*args).into()], vec![Operand::Move(borrowed), Operand::Move(self.param(1))], Place::of(RETURNED));
        self.at_panic = None;
        if self.world.needs_drop(*this) {
            self.drop(self.param(0), DropWhat::All);
        }
        Ok(())
    }

    /// Passes everything on.
    pub fn call_as_is(&mut self, id: FunctionId, types: GenericArgs<'db>) {
        let args: Vec<Operand<'db>> = (0..self.param_count()).map(|index| Operand::Move(self.param(index))).collect();
        self.call(Callee::Function { id, args: types }, args, Place::of(RETURNED));
    }

    /// The same with `self` taken from its address.
    pub fn self_by_address(&mut self, id: FunctionId, types: GenericArgs<'db>) {
        let this = Operand::Move(self.param(0).then(Part::Deref));
        let others = (1..self.param_count()).map(|index| Operand::Move(self.param(index)));
        let args: Vec<Operand<'db>> = std::iter::once(this).chain(others).collect();
        self.call(Callee::Function { id, args: types }, args, Place::of(RETURNED));
    }

    /// Writes a reference to the static, with the table of its type.
    pub fn allocator(&mut self, id: StaticId) -> Result<(), Refusal> {
        let from = Operand::Constant(Constant::Static { id, ty: self.reference(self.world.type_of_static(id), Mutability::Not) });
        self.set(self.param(0).then(Part::Deref), Value::Cast { how: Cast::Unsize, from, to: self.world.allocator_type()? });
        Ok(())
    }

    /// Calls the function in each of these statics.
    pub fn before_main(&mut self, program: Crate) -> Result<(), Refusal> {
        for id in self.world.before_main(program) {
            let ty: Ty<'db> = self.world.fill(self.world.type_of_static(id), GenericArgs::empty())?;
            let returns: Ty<'db> = ty.callable_sig(self.world.interner()).ok_or_else(|| Refusal::anywhere("a call of something that is no function"))?.skip_binder().output();
            let of: Place<'db> = self.local(self.reference(ty, Mutability::Not));
            self.set(of.clone(), Value::Use(Operand::Constant(Constant::Static { id, ty: self.reference(ty, Mutability::Not) })));
            // C's own say with it whether the start failed. Rinko goes on.
            let returned: Place<'db> = self.local(returns);
            self.call(Callee::Pointer(Operand::Copy(of.then(Part::Deref))), Vec::new(), returned);
        }
        Ok(())
    }

    /// Calls `main` or a test, and makes an exit code of what it returns.
    pub fn main(&mut self, id: FunctionId, types: GenericArgs<'db>) -> Result<(), Refusal> {
        let returned_by = |id: FunctionId, types: GenericArgs<'db>| -> Result<Ty<'db>, Refusal> { Ok(self.world.signature(&Instance::new(What::Function(id), types))?.returns) };
        let returns: Ty<'db> = returned_by(id, types)?;
        let i32: Ty<'db> = self.world.interner().default_types().types.i32;
        let none = || Refusal::anywhere("a `main` that returns something, without `std`");
        let report: Option<FunctionId> = self.world.lang_items().Termination.and_then(|of| self.world.method_of(of, "report"));
        let code_ty: Option<Ty<'db>> = report.map(|report| returned_by(report, GenericArgs::new_from_slice(&[returns.into()]))).transpose()?;
        let result: Place<'db> = self.local(returns);
        self.call(Callee::Function { id, args: types }, Vec::new(), result.clone());
        if returns.is_unit() {
            self.set(Place::of(RETURNED), Value::Use(self.number(0, i32)));
            return Ok(());
        }
        let (report, code_ty): (FunctionId, Ty<'db>) = (report.ok_or_else(none)?, code_ty.ok_or_else(none)?);
        let code: Place<'db> = self.local(code_ty);
        self.call_function(report, &[returns.into()], vec![Operand::Move(result)], code.clone());
        let to_i32: FunctionId = self.world.own_method(code_ty, "to_i32")?;
        self.call_function(to_i32, &[], vec![Operand::Move(code)], Place::of(RETURNED));
        Ok(())
    }
}
