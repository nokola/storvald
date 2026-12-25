//! Instructions of x86 that `core::arch` asks for by LLVM's names.
//!
//! Follows `intrinsics/llvm_x86.rs` of rustc_codegen_cranelift (MIT or
//! Apache-2.0).

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};

use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::pointer::Pointer;
use crate::code::spot::Spot;
use crate::steps::BinaryOp;

impl<'db> Maker<'_, 'db> {
    /// `None`: not known.
    pub(super) fn x86_instruction(&mut self, name: &str, args: &[Held<'db>], to: &Spot<'db>) -> Done<Option<()>> {
        match (name, args) {
            // A hint: slower without it, but right.
            ("sse2.pause" | "sse2.clflush" | "avx.vzeroupper", _) => {}
            ("sse.sfence" | "sse2.lfence" | "sse2.mfence", _) => {
                self.bcx.ins().fence();
            }
            ("sse3.ldu.dq", [at]) => {
                let at: Value = self.one(at)?;
                let vector: Value = Pointer::new(at).load(self, types::I8X16);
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
            ("ssse3.pmul.hr.sw.128", [one, other]) => {
                let Some(values) = self.whole_vectors(&[one, other]) else { return Ok(None) };
                let vector: Value = self.bcx.ins().x86_pmulhrsw(values[0], values[1]);
                self.store_vector(to, vector)?;
            }
            ("ssse3.pmadd.ub.sw.128", [one, other]) => {
                let Some(values) = self.whole_vectors(&[one, other]) else { return Ok(None) };
                // Cranelift takes the signed numbers first.
                let vector: Value = self.bcx.ins().x86_pmaddubsw(values[1], values[0]);
                self.store_vector(to, vector)?;
            }
            ("sse2.pmadd.wd" | "avx2.pmadd.wd", [one, other]) => self.pairs_multiplied(one, other, to)?,
            ("sse2.psad.bw" | "avx2.psad.bw", [one, other]) => self.differences_added(one, other, to)?,
            ("sse2.psll.w" | "sse2.psll.d" | "sse2.psll.q" | "sse2.psrl.w" | "sse2.psrl.d" | "sse2.psrl.q" | "sse2.psra.w" | "sse2.psra.d", [vector, by]) => self.shifted_by_one(name, vector, by, to)?,
            ("avx2.psll.w" | "avx2.psll.d" | "avx2.psll.q" | "avx2.psrl.w" | "avx2.psrl.d" | "avx2.psrl.q" | "avx2.psra.w" | "avx2.psra.d", [vector, by]) => self.shifted_by_one(name, vector, by, to)?,
            ("avx2.pshuf.b", [bytes, order]) => self.in_halves(bytes, order, to, types::I8X16, |maker, bytes, order| maker.bcx.ins().x86_pshufb(bytes, order))?,
            ("avx2.pmul.hr.sw", [one, other]) => self.in_halves(one, other, to, types::I16X8, |maker, one, other| maker.bcx.ins().x86_pmulhrsw(one, other))?,
            ("avx2.pmadd.ub.sw", [one, other]) => self.in_halves(one, other, to, types::I8X16, |maker, one, other| maker.bcx.ins().x86_pmaddubsw(other, one))?,
            ("avx2.packsswb", [one, other]) => self.in_halves(one, other, to, types::I16X8, |maker, one, other| maker.bcx.ins().snarrow(one, other))?,
            ("avx2.packssdw", [one, other]) => self.in_halves(one, other, to, types::I32X4, |maker, one, other| maker.bcx.ins().snarrow(one, other))?,
            ("avx2.packuswb", [one, other]) => self.in_halves(one, other, to, types::I16X8, |maker, one, other| maker.bcx.ins().unarrow(one, other))?,
            ("avx2.packusdw", [one, other]) => self.in_halves(one, other, to, types::I32X4, |maker, one, other| maker.bcx.ins().unarrow(one, other))?,
            ("avx2.pavg.b", [one, other]) => self.in_halves(one, other, to, types::I8X16, |maker, one, other| maker.bcx.ins().avg_round(one, other))?,
            ("avx2.pavg.w", [one, other]) => self.in_halves(one, other, to, types::I16X8, |maker, one, other| maker.bcx.ins().avg_round(one, other))?,
            ("sse2.pmulh.w" | "sse2.pmulhu.w" | "avx2.pmulh.w" | "avx2.pmulhu.w", [one, other]) => self.upper_halves_of_products(one, other, to)?,
            ("avx2.permd" | "avx2.permps", [vector, order]) => self.picked_by_number(vector, order, to)?,
            ("avx.ldu.dq.256", [at]) => {
                let from: Pointer = Pointer::new(self.one(at)?);
                let halves: [Value; 2] = [0, 16].map(|at| from.plus(self, at).load(self, types::I8X16));
                self.write_lanes(to, &halves)?;
            }
            (_, [vector, by]) if name.starts_with("avx2.psllv.") || name.starts_with("avx2.psrlv.") || name.starts_with("avx2.psrav.") => self.shifted_each(name, vector, by, to)?,
            (_, [one, other]) if name.contains(".psign.") => self.with_signs_of(one, other, to)?,
            (_, [vector, how]) if name.contains(".round.p") => return self.rounded(vector, how, to),
            ("addcarry.32" | "addcarry.64", [carry, one, other]) => self.add_with_carry(BinaryOp::Add, carry, one, other, to)?,
            ("subborrow.32" | "subborrow.64", [carry, one, other]) => self.add_with_carry(BinaryOp::Sub, carry, one, other, to)?,
            (_, [one, other, how]) if name.contains(".cmp.") => return self.each_compared(name, one, other, how, to),
            (_, [one, other]) if name.contains(".comi") || name.contains(".ucomi") => return self.first_compared(name, one, other, to),
            (_, [one, other]) if name.contains(".min.") || name.contains(".max.") => return self.smaller_or_larger(name, one, other, to),
            (_, [one]) if name.contains(".cvt") => return self.converted(name, one, to),
            _ => return Ok(None),
        }
        Ok(Some(()))
    }

    /// Vectors of 32 bytes: `make` for the first 16 bytes of both, and for the
    /// others. That is what these instructions of the processor do.
    fn in_halves(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>, half: Type, make: impl Fn(&mut Self, Value, Value) -> Value) -> Done<()> {
        let (one, other): (Pointer, Pointer) = (self.in_memory(one)?, self.in_memory(other)?);
        let mut made: Vec<Value> = Vec::with_capacity(2);
        for at in [0, 16] {
            let one: Value = one.plus(self, at).load(self, half);
            let other: Value = other.plus(self, at).load(self, half);
            made.push(make(self, one, other));
        }
        self.write_lanes(to, &made)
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
        let by: Value = self.one(by)?;
        let by: Value = self.as_type(by, types::I64X2);
        let by: Value = self.bcx.ins().extractlane(by, 0);
        let mut results: Vec<Value> = self.read_lanes(vector)?;
        results.iter_mut().for_each(|lane| *lane = self.shifted_with_limit(name, *lane, by));
        self.write_lanes(to, &results)
    }

    /// `shifted_by_one`, with a number of its own for each.
    fn shifted_each(&mut self, name: &str, vector: &Held<'db>, by: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let (mut results, by): (Vec<Value>, Vec<Value>) = (self.read_lanes(vector)?, self.read_lanes(by)?);
        for (lane, by) in results.iter_mut().zip(by) {
            *lane = self.shifted_with_limit(name, *lane, by);
        }
        self.write_lanes(to, &results)
    }

    fn shifted_with_limit(&mut self, name: &str, number: Value, by: Value) -> Value {
        let (ty, of_by): (Type, Type) = (self.type_of(number), self.type_of(by));
        let bits: i64 = i64::from(ty.bits());
        let is_too_far: Value = self.bcx.ins().icmp_imm_u(IntCC::UnsignedGreaterThanOrEqual, by, bits);
        if name.contains("psra") {
            let last: Value = self.int(of_by, bits as u128 - 1);
            let by: Value = self.bcx.ins().select(is_too_far, last, by);
            return self.bcx.ins().sshr(number, by);
        }
        let shifted: Value = if name.contains("psll") { self.bcx.ins().ishl(number, by) } else { self.bcx.ins().ushr(number, by) };
        let zero: Value = self.int(ty, 0);
        self.bcx.ins().select(is_too_far, zero, shifted)
    }

    /// The upper 16 bits of each product.
    fn upper_halves_of_products(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let is_signed: bool = self.lanes_of(&one.of)?.is_signed;
        let (mut results, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        for (lane, other) in results.iter_mut().zip(other) {
            let [one, other]: [Value; 2] = [*lane, other].map(|number| self.int_as(number, is_signed, types::I32));
            let product: Value = self.bcx.ins().imul(one, other);
            let upper: Value = self.bcx.ins().ushr_imm_u(product, 16);
            *lane = self.bcx.ins().ireduce(types::I16, upper);
        }
        self.write_lanes(to, &results)
    }

    /// Of `vector`, the numbers at the 8 places in `order`. Only the last 3 bits of
    /// a place count.
    fn picked_by_number(&mut self, vector: &Held<'db>, order: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let ty: Type = self.lanes_of(&vector.of)?.ty;
        let from: Pointer = self.in_memory(vector)?;
        let mut results: Vec<Value> = self.read_lanes(order)?;
        for lane in &mut results {
            let at: Value = self.bcx.ins().band_imm_u(*lane, 7);
            let at: Value = self.bcx.ins().uextend(types::I64, at);
            let at: Value = self.bcx.ins().imul_imm_s(at, i64::from(ty.bytes()));
            *lane = from.plus_value(self, at).load(self, ty);
        }
        self.write_lanes(to, &results)
    }

    /// Each number of `one`: with the other sign where the one in `other` is
    /// negative, and 0 where that is 0.
    fn with_signs_of(&mut self, one: &Held<'db>, other: &Held<'db>, to: &Spot<'db>) -> Done<()> {
        let (mut results, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        for (lane, other) in results.iter_mut().zip(other) {
            let turned: Value = self.bcx.ins().ineg(*lane);
            let is_negative: Value = self.bcx.ins().icmp_imm_s(IntCC::SignedLessThan, other, 0);
            let number: Value = self.bcx.ins().select(is_negative, turned, *lane);
            // `other` is the 0 there.
            let is_zero: Value = self.bcx.ins().icmp_imm_u(IntCC::Equal, other, 0);
            *lane = self.bcx.ins().select(is_zero, other, number);
        }
        self.write_lanes(to, &results)
    }

    /// Each to a whole number. `how`: to the nearest, down, up, towards 0, or as the
    /// processor is set, which is to the nearest in Rust.
    fn rounded(&mut self, vector: &Held<'db>, how: &Held<'db>, to: &Spot<'db>) -> Done<Option<()>> {
        let how: Value = self.one(how)?;
        let Some(how) = self.known_number(how) else { return Ok(None) };
        let mut results: Vec<Value> = self.read_lanes(vector)?;
        for lane in &mut results {
            *lane = match how & 7 {
                1 => self.bcx.ins().floor(*lane),
                2 => self.bcx.ins().ceil(*lane),
                3 => self.bcx.ins().trunc(*lane),
                _ => self.bcx.ins().nearest(*lane),
            };
        }
        self.write_lanes(to, &results)?;
        Ok(Some(()))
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
    /// All bits 1 where it is so. `how`: one of 32, the last 16 of which differ
    /// from the others only in what the processor notes about no number.
    fn each_compared(&mut self, name: &str, one: &Held<'db>, other: &Held<'db>, how: &Held<'db>, to: &Spot<'db>) -> Done<Option<()>> {
        /// For each `how` from the right: whether it is so when the first is
        /// smaller, both are equal, the first is larger, one is no number.
        const ANSWERS: u64 = 0xf465_0b9a_7ced_8312;
        let how: Value = self.one(how)?;
        let how: Value = self.bcx.ins().uextend(types::I64, how);
        let first: Value = self.bcx.ins().ishl_imm_u(how, 2);
        let answers: Value = self.int(types::I64, u128::from(ANSWERS));
        let [smaller, equal, larger, none]: [Value; 4] = [0, 1, 2, 3].map(|at| self.int(types::I64, at));
        let is_first_only: bool = name.ends_with(".ss") || name.ends_with(".sd");
        let (one, other): (Vec<Value>, Vec<Value>) = (self.read_lanes(one)?, self.read_lanes(other)?);
        let mut results: Vec<Value> = one.clone();
        let count: usize = if is_first_only { 1 } else { one.len() };
        for lane in 0..count {
            let mut at: Value = larger;
            for (condition, value) in [(FloatCC::Equal, equal), (FloatCC::LessThan, smaller), (FloatCC::Unordered, none)] {
                let is_so: Value = self.bcx.ins().fcmp(condition, one[lane], other[lane]);
                at = self.bcx.ins().select(is_so, value, at);
            }
            // The upper bits of the number to shift by don't count.
            let at: Value = self.bcx.ins().iadd(first, at);
            let answer: Value = self.bcx.ins().ushr(answers, at);
            let answer: Value = self.bcx.ins().band_imm_u(answer, 1);
            let whole: Type = self.type_of(one[lane]).as_int();
            results[lane] = self.bcx.ins().bmask(whole, answer);
        }
        self.write_lanes(to, &results)?;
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
