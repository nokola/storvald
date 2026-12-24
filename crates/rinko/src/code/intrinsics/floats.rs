//! Functions of `f32` and `f64`.
//!
//! The ones the processor has no instruction for are C's.

use cranelift_codegen::ir::condcodes::FloatCC;
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};

use super::{Ask, Did};
use crate::code::maker::{Done, Maker};
use crate::code::number::is_signed;
use crate::code::shape::Shape;

impl<'db> Maker<'_, 'db> {
    pub(super) fn about_floats(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        if ask.name == "float_to_int_unchecked" {
            let value: Value = self.asked_one(ask, 0)?;
            let Shape::One(to) = self.shape(&ask.to.of) else { return Ok(Did::Not) };
            let number: Value = self.number_as(value, false, to, is_signed(ask.to.of.ty))?;
            return self.give(ask, number);
        }
        // `sqrtf64` and `sin` with a type argument are named in two ways.
        let name: &str = ask.name.strip_suffix("_fast").or_else(|| ask.name.strip_suffix("_algebraic")).unwrap_or(ask.name);
        let name: &str = ["f16", "f32", "f64", "f128"].iter().find_map(|size| name.strip_suffix(size)).unwrap_or(name).trim_end_matches('_');
        let count: usize = match name {
            "sqrt" | "floor" | "ceil" | "trunc" | "round_ties_even" | "fabs" | "sin" | "cos" | "exp" | "exp2" | "log" | "log2" | "log10" | "round" => 1,
            "copysign" | "minimum" | "maximum" | "minimum_number_nsz" | "maximum_number_nsz" | "pow" | "powi" | "fadd" | "fsub" | "fmul" | "fdiv" | "frem" => 2,
            "fma" | "fmuladd" => 3,
            _ => return Ok(Did::Not),
        };
        let mut args: Vec<Value> = Vec::with_capacity(count);
        for index in 0..count {
            args.push(self.asked_one(ask, index)?);
        }
        let ty: Type = self.type_of(args[0]);
        if ty != types::F32 && ty != types::F64 {
            return Err(self.refuse("`f16` and `f128` numbers"));
        }
        let value: Value = self.float_function(name, ty, &args);
        self.give(ask, value)
    }

    pub(super) fn float_function(&mut self, name: &str, ty: Type, args: &[Value]) -> Value {
        match (name, args) {
            ("sqrt", [one]) => self.bcx.ins().sqrt(*one),
            ("floor", [one]) => self.bcx.ins().floor(*one),
            ("ceil", [one]) => self.bcx.ins().ceil(*one),
            ("trunc", [one]) => self.bcx.ins().trunc(*one),
            ("round_ties_even", [one]) => self.bcx.ins().nearest(*one),
            ("fabs", [one]) => self.bcx.ins().fabs(*one),
            ("copysign", [one, other]) => self.bcx.ins().fcopysign(*one, *other),
            ("minimum", [one, other]) => self.bcx.ins().fmin(*one, *other),
            ("maximum", [one, other]) => self.bcx.ins().fmax(*one, *other),
            ("minimum_number_nsz", [one, other]) => self.number_of_two(FloatCC::LessThan, *one, *other),
            ("maximum_number_nsz", [one, other]) => self.number_of_two(FloatCC::GreaterThan, *one, *other),
            ("fadd", [one, other]) => self.bcx.ins().fadd(*one, *other),
            ("fsub", [one, other]) => self.bcx.ins().fsub(*one, *other),
            ("fmul", [one, other]) => self.bcx.ins().fmul(*one, *other),
            ("fdiv", [one, other]) => self.bcx.ins().fdiv(*one, *other),
            ("fmuladd", [one, other, more]) => {
                let product: Value = self.bcx.ins().fmul(*one, *other);
                self.bcx.ins().fadd(product, *more)
            }
            _ => {
                let is_short: bool = ty == types::F32;
                let of_c: String = match name {
                    "powi" => return self.call_foreign(if is_short { "__powisf2" } else { "__powidf2" }, &[ty], args)[0],
                    "frem" => "fmod".to_string(),
                    _ => name.to_string(),
                };
                let of_c: String = if is_short { of_c + "f" } else { of_c };
                self.call_foreign(&of_c, &[ty], args)[0]
            }
        }
    }

    /// The smaller or larger of two. One that is no number loses.
    fn number_of_two(&mut self, wanted: FloatCC, one: Value, other: Value) -> Value {
        let is_first: Value = self.bcx.ins().fcmp(wanted, one, other);
        let is_only: Value = self.bcx.ins().fcmp(FloatCC::Unordered, other, other);
        let is_first: Value = self.bcx.ins().bor(is_first, is_only);
        self.bcx.ins().select(is_first, one, other)
    }
}
