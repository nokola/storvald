//! Instructions of x86 that `core::arch` asks for by LLVM's names.
//!
//! Follows `intrinsics/llvm_x86.rs` of rustc_codegen_cranelift (MIT or
//! Apache-2.0).

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};

use super::lanes::Lanes;
use crate::code::call::Argument;
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::spot::Spot;
use crate::steps::BinaryOp;

impl<'db> Maker<'_, 'db> {
    pub fn vector_instruction(&mut self, name: &str, args: &[Argument<'db>], to: &Spot<'db>) -> Done<()> {
        let held: Vec<Held<'db>> = args.iter().map(|arg| arg.held.clone()).collect();
        let known: Option<()> = match name.strip_prefix("llvm.x86.") {
            Some(short) => self.x86_instruction(short, &held, to)?,
            None if name.starts_with("llvm.prefetch.") => Some(()),
            None => None,
        };
        known.ok_or_else(|| self.refuse(format!("the instruction `{name}`")))
    }

    /// `None`: not known.
    fn x86_instruction(&mut self, name: &str, args: &[Held<'db>], to: &Spot<'db>) -> Done<Option<()>> {
        match (name, args) {
            // A hint: slower without it, but right.
            ("sse2.pause" | "sse2.clflush" | "avx.vzeroupper", _) => {}
            ("sse.sfence" | "sse2.lfence" | "sse2.mfence", _) => {
                self.bcx.ins().fence();
            }
            ("sse3.ldu.dq", [at]) => {
                let at: Value = self.one(at)?;
                let vector: Value = crate::code::pointer::Pointer::new(at).load(self, types::I8X16);
                self.store_vector(to, vector)?;
            }
            ("ssse3.pshuf.b.128", [bytes, order]) => {
                let (bytes, order): (Value, Value) = (self.one(bytes)?, self.one(order)?);
                let (bytes, order): (Value, Value) = (self.as_type(bytes, types::I8X16), self.as_type(order, types::I8X16));
                let vector: Value = self.bcx.ins().x86_pshufb(bytes, order);
                self.store_vector(to, vector)?;
            }
            ("sse2.packsswb.128" | "sse2.packssdw.128" | "sse2.packuswb.128" | "sse41.packusdw", [one, other]) => {
                let Some(values) = self.whole_vectors(&[one, other]) else { return Ok(None) };
                let vector: Value = match name.contains("packus") {
                    true => self.bcx.ins().unarrow(values[0], values[1]),
                    false => self.bcx.ins().snarrow(values[0], values[1]),
                };
                self.store_vector(to, vector)?;
            }
            ("sse2.pavg.b" | "sse2.pavg.w", [one, other]) => {
                let Some(values) = self.whole_vectors(&[one, other]) else { return Ok(None) };
                let vector: Value = self.bcx.ins().avg_round(values[0], values[1]);
                self.store_vector(to, vector)?;
            }
            ("sse2.pmadd.wd", [one, other]) => self.pairs_multiplied(one, other, to)?,
            ("sse2.psad.bw", [one, other]) => self.differences_added(one, other, to)?,
            ("sse2.psll.w" | "sse2.psll.d" | "sse2.psll.q" | "sse2.psrl.w" | "sse2.psrl.d" | "sse2.psrl.q" | "sse2.psra.w" | "sse2.psra.d", [vector, by]) => self.shifted_by_one(name, vector, by, to)?,
            ("addcarry.32" | "addcarry.64", [carry, one, other]) => self.add_with_carry(BinaryOp::Add, carry, one, other, to)?,
            ("subborrow.32" | "subborrow.64", [carry, one, other]) => self.add_with_carry(BinaryOp::Sub, carry, one, other, to)?,
            (_, [one, other]) if name.contains(".comi") || name.contains(".ucomi") => return self.first_compared(name, one, other, to),
            (_, [one, other]) if name.contains(".min.") || name.contains(".max.") => return self.smaller_or_larger(name, one, other, to),
            (_, [one]) if name.contains(".cvt") => return self.converted(name, one, to),
            _ => return Ok(None),
        }
        Ok(Some(()))
    }

    /// Two neighbours each: their products added up.
    fn pairs_multiplied(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let (one, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        let mut products: Vec<Value> = Vec::with_capacity(one.len());
        for (one, other) in one.into_iter().zip(other) {
            let one: Value = self.bcx.ins().sextend(types::I32, one);
            let other: Value = self.bcx.ins().sextend(types::I32, other);
            products.push(self.bcx.ins().imul(one, other));
        }
        let sums: Vec<Value> = products.chunks(2).map(|pair| self.bcx.ins().iadd(pair[0], pair[1])).collect();
        self.write_lanes(to, &sums)
    }

    /// How far apart the bytes are, added up for each half.
    fn differences_added(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let (one, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        let mut sums: Vec<Value> = Vec::new();
        for (one, other) in one.chunks(8).zip(other.chunks(8)) {
            let mut sum: Value = self.int(types::I64, 0);
            for (one, other) in one.iter().zip(other) {
                let larger: Value = self.bcx.ins().umax(*one, *other);
                let smaller: Value = self.bcx.ins().umin(*one, *other);
                let apart: Value = self.bcx.ins().isub(larger, smaller);
                let apart: Value = self.bcx.ins().uextend(types::I64, apart);
                sum = self.bcx.ins().iadd(sum, apart);
            }
            sums.push(sum);
        }
        self.write_lanes(to, &sums)
    }

    /// Shifts all numbers by the one number in `by`. Too far gives 0, or for a
    /// signed number its sign.
    fn shifted_by_one(&mut self, name: &str, vector: &Held<'db>, by: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let of: Lanes<'db> = self.lanes_of(&vector.of)?;
        let by: Value = self.one(by)?;
        let by: Value = self.as_type(by, types::I64X2);
        let by: Value = self.bcx.ins().extractlane(by, 0);
        let bits: i64 = i64::from(of.ty.bits());
        let is_too_far: Value = self.bcx.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, by, bits);
        let last: Value = self.int(types::I64, bits as u128 - 1);
        let mut results: Vec<Value> = Vec::with_capacity(of.count as usize);
        for lane in self.read_lanes(vector)? {
            results.push(match name.contains("psra") {
                true => {
                    let by: Value = self.bcx.ins().select(is_too_far, last, by);
                    self.bcx.ins().sshr(lane, by)
                }
                false => {
                    let shifted: Value = if name.contains("psll") { self.bcx.ins().ishl(lane, by) } else { self.bcx.ins().ushr(lane, by) };
                    let zero: Value = self.int(of.ty, 0);
                    self.bcx.ins().select(is_too_far, zero, shifted)
                }
            });
        }
        self.write_lanes(to, &results)
    }

    /// Gives `(u8, number)`: whether it was too large, and the sum.
    fn add_with_carry(&mut self, op: BinaryOp, carry: &Held<'db>, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let (carry, one, other): (Value, Value, Value) = (self.one(carry)?, self.one(one)?, self.one(other)?);
        let ty: Type = self.type_of(one);
        let has_carry: Value = self.bcx.ins().icmp_imm_u(IntCC::NotEqual, carry, 0);
        let carry: Value = self.bcx.ins().uextend(ty, has_carry);
        let (sum, first): (Value, Value) = self.with_overflow(op, one, other, false)?;
        let (sum, second): (Value, Value) = self.with_overflow(op, sum, carry, false)?;
        let has_carry: Value = self.bcx.ins().bor(first, second);
        self.store(to, &Held::two(has_carry, sum, to.of.clone()))
    }

    /// The first numbers of both, as a 0 or a 1.
    fn first_compared(&mut self, name: &str, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<Option<()>> {
        let condition: FloatCC = match name.split("omi").nth(1).and_then(|rest| rest.split('.').next()) {
            Some("eq") => FloatCC::Equal,
            Some("lt") => FloatCC::LessThan,
            Some("le") => FloatCC::LessThanOrEqual,
            Some("gt") => FloatCC::GreaterThan,
            Some("ge") => FloatCC::GreaterThanOrEqual,
            Some("neq") => FloatCC::NotEqual,
            _ => return Ok(None),
        };
        let (one, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        let is_so: Value = self.bcx.ins().fcmp(condition, one[0], other[0]);
        let is_so: Value = self.bcx.ins().uextend(types::I32, is_so);
        self.store(to, &Held::one(is_so, to.of.clone()))?;
        Ok(Some(()))
    }

    /// `ps`, `pd`: each pair. `ss`, `sd`: the first, with the rest of `one`.
    /// Where one is no number, the second counts.
    fn smaller_or_larger(&mut self, name: &str, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<Option<()>> {
        let condition: FloatCC = if name.contains(".min.") { FloatCC::LessThan } else { FloatCC::GreaterThan };
        let is_first_only: bool = name.ends_with(".ss") || name.ends_with(".sd");
        let (one, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        let mut results: Vec<Value> = one.clone();
        let count: usize = if is_first_only { 1 } else { one.len() };
        for lane in 0..count {
            let is_one: Value = self.bcx.ins().fcmp(condition, one[lane], other[lane]);
            results[lane] = self.bcx.ins().select(is_one, one[lane], other[lane]);
        }
        self.write_lanes(to, &results)?;
        Ok(Some(()))
    }

    /// A number that does not fit becomes the smallest one, as the processor
    /// has it.
    fn converted(&mut self, name: &str, from: &Held<'db>, to: &Spot<'db>) -> Done<Option<()>> {
        let is_rounded: bool = !name.contains(".cvtt");
        let to_first: Option<Type> = match name {
            "sse.cvtss2si" | "sse.cvttss2si" | "sse2.cvtsd2si" | "sse2.cvttsd2si" => Some(types::I32),
            "sse.cvtss2si64" | "sse.cvttss2si64" | "sse2.cvtsd2si64" | "sse2.cvttsd2si64" => Some(types::I64),
            "sse2.cvtps2dq" | "sse2.cvttps2dq" | "sse2.cvtpd2dq" | "sse2.cvttpd2dq" => None,
            _ => return Ok(None),
        };
        let mut lanes: Vec<Value> = self.read_lanes(from)?;
        if let Some(ty) = to_first {
            let number: Value = self.as_whole_number(lanes[0], ty, is_rounded);
            self.store(to, &Held::one(number, to.of.clone()))?;
            return Ok(Some(()));
        }
        for lane in &mut lanes {
            *lane = self.as_whole_number(*lane, types::I32, is_rounded);
        }
        while lanes.len() < 4 {
            lanes.push(self.int(types::I32, 0));
        }
        self.write_lanes(to, &lanes)?;
        Ok(Some(()))
    }

    fn as_whole_number(&mut self, value: Value, to: Type, is_rounded: bool) -> Value {
        let value: Value = if is_rounded { self.bcx.ins().nearest(value) } else { value };
        let number: Value = self.bcx.ins().fcvt_to_sint_sat(to, value);
        let smallest: Value = self.int(to, 1 << (to.bits() - 1));
        let limit: f64 = 2_f64.powi(to.bits() as i32 - 1);
        let limit: Value = match self.type_of(value) {
            types::F32 => self.bcx.ins().f32const(limit as f32),
            _ => self.bcx.ins().f64const(limit),
        };
        // True for one that is no number too.
        let is_out: Value = self.bcx.ins().fcmp(FloatCC::UnorderedOrGreaterThanOrEqual, value, limit);
        self.bcx.ins().select(is_out, smallest, number)
    }
}
