//! `as`, and the conversions Rust makes by itself.
//!
//! Follows `cast.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::condcodes::FloatCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};
use hir_def::{CallableDefId, Lookup};
use hir_ty::next_solver::{Ty, TyKind};
use rinko_player::message;
use rinko_player::name::Name;
use rustc_type_ir::ClosureKind;
use rustc_type_ir::inherent::IntoKind;

use super::held::Held;
use super::maker::{Done, Maker};
use super::number::is_signed;
use super::shape::Shape;
use super::target::CRules;
use crate::steps::{Cast, Operand};
use crate::world::{Instance, Resolved, TypeLayout, What};

impl<'db> Maker<'_, 'db> {
    pub fn cast(&mut self, how: Cast, from: &Operand<'db>, to: Ty<'db>) -> Done<Held<'db>> {
        let to: TypeLayout<'db> = self.layout(to)?;
        let from: Held<'db> = self.operand(from)?;
        match how {
            Cast::Number => {
                let value: Value = self.number_value(&from)?;
                let Shape::One(ty) = self.shape(&to) else { return Err(self.refuse_type("a cast of a number to", &to)) };
                let value: Value = self.number_as(value, is_signed(from.of.ty), ty, is_signed(to.ty))?;
                Ok(Held::one(value, to))
            }
            Cast::Pointer => self.pointer_as(&from, to),
            Cast::FunctionPointer => {
                let value: Value = self.function_pointer(from.of.ty)?;
                Ok(Held::one(value, to))
            }
            Cast::Unsize => self.unsized_pointer(&from, to),
        }
    }

    /// The number `as` starts from: of an enum without fields, its variant's.
    fn number_value(&mut self, from: &Held<'db>) -> Done<Value> {
        match from.of.ty.kind() {
            TyKind::Adt(adt, _) if adt.is_enum() => {
                let number: Held<'db> = self.discriminant_of(from)?;
                self.one(&number)
            }
            _ => self.one(from),
        }
    }

    pub fn number_as(&mut self, value: Value, from_signed: bool, to: Type, to_signed: bool) -> Done<Value> {
        let from: Type = self.type_of(value);
        if from == to {
            return Ok(value);
        }
        if let (Some(bits), true) = (self.known_number(value), to.is_int()) {
            let bits: u128 = if from_signed { sign_extended(bits, from.bits()) } else { bits };
            return Ok(self.int(to, bits));
        }
        if [from, to].iter().any(|ty| *ty == types::F16 || *ty == types::F128) {
            return Err(self.refuse("`f16` and `f128` numbers"));
        }
        Ok(match (from.is_int(), to.is_int()) {
            (true, true) => self.int_as(value, from_signed, to),
            (true, false) if from == types::I128 => {
                let name: &str = match (from_signed, to == types::F32) {
                    (true, true) => "__floattisf",
                    (true, false) => "__floattidf",
                    (false, true) => "__floatuntisf",
                    (false, false) => "__floatuntidf",
                };
                let value: Value = if self.target.rules == CRules::WindowsX64 { self.by_address(value) } else { value };
                self.call_foreign_with(name, to, value)
            }
            (true, false) => {
                // The processor converts numbers of 32 and 64 bits.
                let value: Value = if from.bits() < 32 { self.int_as(value, from_signed, types::I32) } else { value };
                match from_signed || from.bits() < 32 {
                    true => self.bcx.ins().fcvt_from_sint(to, value),
                    false => self.bcx.ins().fcvt_from_uint(to, value),
                }
            }
            (false, true) => self.float_as_int(value, to, to_signed),
            (false, false) if to == types::F64 => self.bcx.ins().fpromote(to, value),
            (false, false) => self.bcx.ins().fdemote(to, value),
        })
    }

    fn call_foreign_with(&mut self, name: &str, returns: Type, value: Value) -> Value {
        self.call_foreign(name, &[returns], &[value])[0]
    }

    pub fn int_as(&mut self, value: Value, is_signed: bool, to: Type) -> Value {
        let from: Type = self.type_of(value);
        match (from.bits().cmp(&to.bits()), is_signed) {
            (std::cmp::Ordering::Equal, _) => value,
            (std::cmp::Ordering::Greater, _) => self.bcx.ins().ireduce(to, value),
            (std::cmp::Ordering::Less, true) => self.bcx.ins().sextend(to, value),
            (std::cmp::Ordering::Less, false) => match self.wide.get(&value) {
                Some(wide) if to == types::I64 => *wide,
                Some(wide) if to.bits() < 64 => self.bcx.ins().ireduce(to, *wide),
                _ => self.bcx.ins().uextend(to, value),
            },
        }
    }

    /// Too large becomes the largest, too small the smallest, and "not a
    /// number" 0.
    fn float_as_int(&mut self, value: Value, to: Type, is_signed: bool) -> Value {
        if to == types::I128 {
            let is_short: bool = self.type_of(value) == types::F32;
            let name: &str = match (is_signed, is_short) {
                (true, true) => "__fixsfti",
                (true, false) => "__fixdfti",
                (false, true) => "__fixunssfti",
                (false, false) => "__fixunsdfti",
            };
            let is_windows: bool = self.target.rules == CRules::WindowsX64;
            let returned: Value = self.call_foreign_with(name, if is_windows { types::I64X2 } else { types::I128 }, value);
            let converted: Value = self.as_type(returned, types::I128);
            // The functions leave "not a number" open.
            let is_number: Value = self.bcx.ins().fcmp(FloatCC::Equal, value, value);
            let zero: Value = self.int(types::I128, 0);
            return self.bcx.ins().select(is_number, converted, zero);
        }
        if to.bits() >= 32 {
            return match is_signed {
                true => self.bcx.ins().fcvt_to_sint_sat(to, value),
                false => self.bcx.ins().fcvt_to_uint_sat(to, value),
            };
        }
        let bits: u32 = to.bits();
        let (value, smallest, largest): (Value, i64, i64) = match is_signed {
            true => (self.bcx.ins().fcvt_to_sint_sat(types::I32, value), -(1 << (bits - 1)), (1 << (bits - 1)) - 1),
            false => (self.bcx.ins().fcvt_to_uint_sat(types::I32, value), 0, (1 << bits) - 1),
        };
        let smallest: Value = self.int(types::I32, smallest as u128);
        let largest: Value = self.int(types::I32, largest as u128);
        let limited: Value = match is_signed {
            true => {
                let value: Value = self.bcx.ins().smax(value, smallest);
                self.bcx.ins().smin(value, largest)
            }
            false => self.bcx.ins().umin(value, largest),
        };
        self.bcx.ins().ireduce(to, limited)
    }

    fn pointer_as(&mut self, from: &Held<'db>, to: TypeLayout<'db>) -> Done<Held<'db>> {
        match (self.shape(&from.of), self.shape(&to)) {
            (Shape::Two(..), Shape::Two(..)) => self.as_layout(from, to),
            (Shape::Two(..), Shape::One(ty)) => {
                let (address, _): (Value, Value) = self.two(from)?;
                Ok(Held::one(self.int_as(address, false, ty), to))
            }
            (Shape::One(_), Shape::One(ty)) => {
                let address: Value = self.one(from)?;
                Ok(Held::one(self.int_as(address, is_signed(from.of.ty), ty), to))
            }
            // A function's own type, or a closure, as an address.
            (Shape::Nothing, Shape::One(_)) => Ok(Held::one(self.function_pointer(from.of.ty)?, to)),
            _ => Err(self.refuse_type("a cast of a pointer to", &to)),
        }
    }

    /// The address of the function a type stands for.
    pub fn function_pointer(&mut self, of: Ty<'db>) -> Done<Value> {
        let resolved: Resolved<'db> = match of.kind() {
            TyKind::FnDef(id, args) => match id.0 {
                CallableDefId::FunctionId(id) => self.world.resolve_for_pointer(id, args)?,
                CallableDefId::StructId(id) => Resolved::Made(Instance::new(What::Constructor(id.into()), args)),
                CallableDefId::EnumVariantId(id) => Resolved::Made(Instance::new(What::Constructor(id.into()), args)),
            },
            // It captures nothing, so it takes nothing but its parameters.
            TyKind::Closure(id, args) => Resolved::Made(Instance::new(
                match self.world.closure_kind(args) {
                    ClosureKind::FnOnce => What::Closure(id.0),
                    _ => What::ClosureByValue(id.0),
                },
                args,
            )),
            _ => return Err(self.refuse(format!("the address of a function: `{}`", self.world.type_name(of)))),
        };
        let to: message::Target = self.callable(&resolved)?;
        Ok(self.address_of_name(to))
    }

    /// The name of what a call resolved to, for one that has an address.
    pub fn callable(&mut self, of: &Resolved<'db>) -> Done<message::Target> {
        Ok(match of {
            Resolved::Made(instance) | Resolved::Intrinsic { instance, fallback: true, .. } => {
                self.links.need(*instance);
                message::Target::Function(self.world.name(instance))
            }
            Resolved::Compiled { symbol, .. } => message::Target::Compiled(symbol.into()),
            Resolved::Foreign { name, instance } => {
                let name: Name = super::call::foreign_name(name).into();
                if let What::Function(id) = instance.what {
                    self.links.need_foreign(name, id.lookup(self.world.db).container);
                }
                message::Target::Foreign(name)
            }
            Resolved::Intrinsic { name, .. } => return Err(self.refuse(format!("the address of `{name}`"))),
            Resolved::ThroughTable { .. } | Resolved::Nothing => return Err(self.refuse("the address of a function that has none")),
        })
    }
}

fn sign_extended(bits: u128, from_bits: u32) -> u128 {
    let shift: u32 = 128 - from_bits;
    ((bits << shift) as i128 >> shift) as u128
}
