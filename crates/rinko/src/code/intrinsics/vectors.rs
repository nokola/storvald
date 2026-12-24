//! `simd_…`: the same work on each number of a vector.
//!
//! In one instruction where a vector has 16 bytes and there is one, or else
//! number by number.
//!
//! Follows `intrinsics/simd.rs` of rustc_codegen_cranelift (MIT or Apache-2.0).

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Type, Value, types};

use super::lanes::Lanes;
use super::{Ask, Did};
use crate::code::held::Held;
use crate::code::maker::{Done, Maker};
use crate::code::number::conditions;
use crate::code::pointer::Pointer;
use crate::code::shape::Shape;
use crate::steps::BinaryOp;

impl<'db> Maker<'_, 'db> {
    pub(super) fn vector_intrinsic(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        match ask.name {
            "simd_add" | "simd_sub" | "simd_mul" | "simd_div" | "simd_rem" | "simd_and" | "simd_or" | "simd_xor" | "simd_shl" | "simd_shr" => self.of_two_vectors(ask),
            "simd_saturating_add" | "simd_saturating_sub" => self.limited_vectors(ask),
            "simd_eq" | "simd_ne" | "simd_lt" | "simd_le" | "simd_gt" | "simd_ge" => self.compared_vectors(ask),
            "simd_minimum_number_nsz" | "simd_maximum_number_nsz" => {
                let name: &str = &ask.name["simd_".len()..];
                self.each_lane(ask, 2, |make, _, args| Ok(make.float_function(name, make.type_of(args[0]), args)))
            }
            "simd_fsqrt" | "simd_floor" | "simd_ceil" | "simd_trunc" | "simd_round" | "simd_round_ties_even" | "simd_fabs" | "simd_fsin" | "simd_fcos" | "simd_fexp" | "simd_fexp2" | "simd_flog" | "simd_flog2" | "simd_flog10" => {
                let name: &str = &ask.name["simd_".len()..];
                // `fsqrt` is `sqrt`, but `floor` and `fabs` keep their `f`.
                let name: &str = if matches!(name, "floor" | "fabs") { name } else { name.strip_prefix('f').unwrap_or(name) };
                self.each_lane(ask, 1, |make, _, args| Ok(make.float_function(name, make.type_of(args[0]), args)))
            }
            "simd_fma" => self.each_lane(ask, 3, |make, _, args| Ok(make.float_function("fma", make.type_of(args[0]), args))),
            "simd_relaxed_fma" => self.each_lane(ask, 3, |make, _, args| Ok(make.float_function("fmuladd", make.type_of(args[0]), args))),
            "simd_neg" | "simd_ctpop" | "simd_ctlz" | "simd_cttz" | "simd_bswap" | "simd_bitreverse" => {
                let name: String = ask.name["simd_".len()..].to_string();
                self.each_lane(ask, 1, |make, _, args| Ok(make.lane_of_one(&name, args[0])))
            }
            "simd_cast" | "simd_as" => {
                let to: Lanes<'db> = self.lanes_of(&ask.to.of)?;
                self.each_lane(ask, 1, |make, from, args| make.number_as(args[0], from.is_signed, to.ty, to.is_signed))
            }
            "simd_cast_ptr" | "simd_expose_provenance" | "simd_with_exposed_provenance" => self.each_lane(ask, 1, |_, _, args| Ok(args[0])),
            "simd_splat" => self.splat(ask),
            "simd_extract" | "simd_extract_dyn" => self.extract(ask),
            "simd_insert" | "simd_insert_dyn" => self.insert(ask),
            "simd_shuffle" => self.shuffle(ask),
            "simd_select" => self.select_lanes(ask),
            "simd_bitmask" => self.bit_mask(ask),
            _ if ask.name.starts_with("simd_reduce_") => self.reduce(ask),
            _ => Ok(Did::Not),
        }
    }

    /// Works out each number of the result from the ones in the same place.
    fn each_lane(&mut self, ask: &Ask<'_, 'db>, count: usize, mut work: impl FnMut(&mut Self, &Lanes<'db>, &[Value]) -> Done<Value>) -> Done<Did> {
        let mut vectors: Vec<Vec<Value>> = Vec::with_capacity(count);
        for index in 0..count {
            let held: Held<'db> = self.asked_held(ask, index)?;
            vectors.push(self.read_lanes(&held)?);
        }
        let of: Lanes<'db> = self.lanes_of(&self.asked_held(ask, 0)?.of)?;
        let mut results: Vec<Value> = Vec::with_capacity(vectors[0].len());
        for lane in 0..vectors[0].len() {
            let args: Vec<Value> = vectors.iter().filter_map(|vector| vector.get(lane).copied()).collect();
            results.push(work(self, &of, &args)?);
        }
        self.write_lanes(ask.to, &results)?;
        Ok(Did::It)
    }

    fn of_two_vectors(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let (one, other): (Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?);
        if let Some(values) = self.whole_vectors(&[&one, &other])
            && let [one, other] = values[..]
            && let Some(vector) = self.vector_op(ask.name, one, other)
        {
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        let name: &str = &ask.name["simd_".len()..];
        self.each_lane(ask, 2, |make, of, args| {
            let (one, other): (Value, Value) = (args[0], args[1]);
            if of.ty.is_float() {
                let name: String = format!("f{name}");
                return Ok(make.float_function(&name, of.ty, args));
            }
            Ok(match name {
                "add" => make.bcx.ins().iadd(one, other),
                "sub" => make.bcx.ins().isub(one, other),
                "mul" => make.bcx.ins().imul(one, other),
                "div" => make.divided(BinaryOp::Div, one, other, of.is_signed),
                "rem" => make.divided(BinaryOp::Rem, one, other, of.is_signed),
                "and" => make.bcx.ins().band(one, other),
                "or" => make.bcx.ins().bor(one, other),
                "xor" => make.bcx.ins().bxor(one, other),
                "shl" => make.shifted(BinaryOp::Shl, one, other, of.is_signed),
                _ => make.shifted(BinaryOp::Shr, one, other, of.is_signed),
            })
        })
    }

    /// `None`: the processor has no such instruction.
    fn vector_op(&mut self, name: &str, one: Value, other: Value) -> Option<Value> {
        let lane: Type = self.type_of(one).lane_type();
        let ins = self.bcx.ins();
        Some(match (name, lane.is_float()) {
            ("simd_add", false) => ins.iadd(one, other),
            ("simd_sub", false) => ins.isub(one, other),
            ("simd_mul", false) if lane != types::I8 => ins.imul(one, other),
            ("simd_and", false) => ins.band(one, other),
            ("simd_or", false) => ins.bor(one, other),
            ("simd_xor", false) => ins.bxor(one, other),
            ("simd_add", true) => ins.fadd(one, other),
            ("simd_sub", true) => ins.fsub(one, other),
            ("simd_mul", true) => ins.fmul(one, other),
            ("simd_div", true) => ins.fdiv(one, other),
            _ => return None,
        })
    }

    fn limited_vectors(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let op: BinaryOp = if ask.name == "simd_saturating_add" { BinaryOp::Add } else { BinaryOp::Sub };
        let (one, other): (Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?);
        let of: Lanes<'db> = self.lanes_of(&one.of)?;
        if of.ty.bits() <= 16
            && let Some(values) = self.whole_vectors(&[&one, &other])
            && let [one, other] = values[..]
        {
            let vector: Value = match (op, of.is_signed) {
                (BinaryOp::Add, true) => self.bcx.ins().sadd_sat(one, other),
                (BinaryOp::Add, false) => self.bcx.ins().uadd_sat(one, other),
                (_, true) => self.bcx.ins().ssub_sat(one, other),
                (_, false) => self.bcx.ins().usub_sat(one, other),
            };
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        self.each_lane(ask, 2, |make, of, args| make.limited(op, args[0], args[1], of.is_signed))
    }

    fn compared_vectors(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let op: BinaryOp = match ask.name {
            "simd_eq" => BinaryOp::Eq,
            "simd_ne" => BinaryOp::Ne,
            "simd_lt" => BinaryOp::Lt,
            "simd_le" => BinaryOp::Le,
            "simd_gt" => BinaryOp::Gt,
            _ => BinaryOp::Ge,
        };
        let (one, other): (Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?);
        let of: Lanes<'db> = self.lanes_of(&one.of)?;
        let Some((int, float)): Option<(IntCC, FloatCC)> = conditions(op, of.is_signed) else { return Ok(Did::Not) };
        if let Some(values) = self.whole_vectors(&[&one, &other])
            && let [one, other] = values[..]
        {
            let vector: Value = match of.ty.is_float() {
                true => self.bcx.ins().fcmp(float, one, other),
                false => self.bcx.ins().icmp(int, one, other),
            };
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        let to: Lanes<'db> = self.lanes_of(&ask.to.of)?;
        self.each_lane(ask, 2, |make, _, args| Ok(make.lane_mask((int, float), args[0], args[1], to.ty)))
    }

    fn lane_of_one(&mut self, name: &str, value: Value) -> Value {
        let ty: Type = self.type_of(value);
        match name {
            "neg" if ty.is_float() => self.bcx.ins().fneg(value),
            "neg" => self.bcx.ins().ineg(value),
            "ctpop" => self.bcx.ins().popcnt(value),
            "ctlz" => self.bcx.ins().clz(value),
            "cttz" => self.bcx.ins().ctz(value),
            "bitreverse" => self.bcx.ins().bitrev(value),
            _ if ty.bits() == 8 => value,
            _ => self.bcx.ins().bswap(value),
        }
    }

    fn splat(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let value: Value = self.asked_one(ask, 0)?;
        let of: Lanes<'db> = self.lanes_of(&ask.to.of)?;
        if let (Shape::One(_), Some(ty)) = (self.shape(&ask.to.of), of.ty.by(of.count as u32)) {
            let vector: Value = self.bcx.ins().splat(ty, value);
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        self.write_lanes(ask.to, &vec![value; of.count as usize])?;
        Ok(Did::It)
    }

    fn extract(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let vector: Held<'db> = self.asked_held(ask, 0)?;
        let index: Value = self.asked_one(ask, 1)?;
        let of: Lanes<'db> = self.lanes_of(&vector.of)?;
        if let Some(index) = self.known_number(index).filter(|index| *index < of.count)
            && let Some(values) = self.whole_vectors(&[&vector])
        {
            let value: Value = self.bcx.ins().extractlane(values[0], index as u8);
            return self.give(ask, value);
        }
        let start: Pointer = self.in_memory(&vector)?;
        let value: Value = self.lane_place(start, index, &of).load(self, of.ty);
        self.give(ask, value)
    }

    fn lane_place(&mut self, start: Pointer, index: Value, of: &Lanes<'db>) -> Pointer {
        let pointer: Type = self.pointer();
        let index: Value = self.int_as(index, false, pointer);
        let bytes: Value = self.times(index, u64::from(of.ty.bytes()));
        start.plus_value(self, bytes)
    }

    fn insert(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let vector: Held<'db> = self.asked_held(ask, 0)?;
        let (index, value): (Value, Value) = (self.asked_one(ask, 1)?, self.asked_one(ask, 2)?);
        let of: Lanes<'db> = self.lanes_of(&vector.of)?;
        if let Some(index) = self.known_number(index).filter(|index| *index < of.count)
            && let Some(values) = self.whole_vectors(&[&vector])
        {
            let vector: Value = self.bcx.ins().insertlane(values[0], value, index as u8);
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        let space: Pointer = self.stack_space(vector.of.size_bytes(), vector.of.align_bytes())?;
        self.write(space, &vector)?;
        self.lane_place(space, index, &of).store(self, value);
        let held: Held<'db> = self.in_registers(Held::at(space, vector.of));
        self.store(ask.to, &held)?;
        Ok(Did::It)
    }

    /// The third argument says for each place of the result which number goes
    /// there. The second vector's come after the first one's.
    fn shuffle(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let (one, other, order): (Held<'db>, Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?, self.asked_held(ask, 2)?);
        let of: Lanes<'db> = self.lanes_of(&one.of)?;
        let to: Lanes<'db> = self.lanes_of(&ask.to.of)?;
        let half: u64 = u64::from(of.ty.bytes()) * of.count;
        let both: Pointer = self.stack_space(half * 2, one.of.align_bytes())?;
        self.write(both, &one)?;
        let second: Pointer = both.plus(self, half);
        self.write(second, &other)?;
        let order: Pointer = self.in_memory(&order)?;
        let mut results: Vec<Value> = Vec::with_capacity(to.count as usize);
        for lane in 0..to.count {
            let index: Value = order.plus(self, lane * 4).load(self, types::I32);
            results.push(self.lane_place(both, index, &of).load(self, of.ty));
        }
        self.write_lanes(ask.to, &results)?;
        Ok(Did::It)
    }

    fn select_lanes(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let (mask, one, other): (Held<'db>, Held<'db>, Held<'db>) = (self.asked_held(ask, 0)?, self.asked_held(ask, 1)?, self.asked_held(ask, 2)?);
        if let Some(values) = self.whole_vectors(&[&mask, &one, &other])
            && let [mask, one, other] = values[..]
        {
            // All bits of a mask's number are the same.
            let ty: Type = self.type_of(one);
            let mask: Value = self.as_type(mask, ty);
            let vector: Value = self.bcx.ins().bitselect(mask, one, other);
            self.store_vector(ask.to, vector)?;
            return Ok(Did::It);
        }
        self.each_lane(ask, 3, |make, _, args| Ok(make.bcx.ins().select(args[0], args[1], args[2])))
    }

    /// One bit for each number: whether it is all ones.
    fn bit_mask(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let mask: Held<'db> = self.asked_held(ask, 0)?;
        let Shape::One(to) = self.shape(&ask.to.of) else { return Err(self.refuse_type("the bits of a vector as", &ask.to.of)) };
        if let Some(values) = self.whole_vectors(&[&mask]) {
            let bits: Value = self.bcx.ins().vhigh_bits(types::I32, values[0]);
            let bits: Value = self.int_as(bits, false, to);
            return self.give(ask, bits);
        }
        let mut bits: Value = self.int(to, 0);
        for (index, lane) in self.read_lanes(&mask)?.into_iter().enumerate() {
            let one: Value = self.int(to, 1 << index);
            let zero: Value = self.int(to, 0);
            let bit: Value = self.bcx.ins().select(lane, one, zero);
            bits = self.bcx.ins().bor(bits, bit);
        }
        self.give(ask, bits)
    }

    fn reduce(&mut self, ask: &Ask<'_, 'db>) -> Done<Did> {
        let vector: Held<'db> = self.asked_held(ask, 0)?;
        let of: Lanes<'db> = self.lanes_of(&vector.of)?;
        let name: &str = &ask.name["simd_reduce_".len()..];
        let is_ordered: bool = name.ends_with("_ordered");
        let name: &str = name.trim_end_matches("_unordered").trim_end_matches("_ordered");
        let mut lanes = self.read_lanes(&vector)?.into_iter();
        let start: Option<Value> = if is_ordered { Some(self.asked_one(ask, 1)?) } else { lanes.next() };
        let Some(mut result) = start else { return Ok(Did::Not) };
        for lane in lanes {
            let is_float: bool = of.ty.is_float();
            result = match name {
                "add" if is_float => self.bcx.ins().fadd(result, lane),
                "mul" if is_float => self.bcx.ins().fmul(result, lane),
                "min" if is_float => self.float_function("minimum_number_nsz", of.ty, &[result, lane]),
                "max" if is_float => self.float_function("maximum_number_nsz", of.ty, &[result, lane]),
                "add" => self.bcx.ins().iadd(result, lane),
                "mul" => self.bcx.ins().imul(result, lane),
                "and" | "all" => self.bcx.ins().band(result, lane),
                "or" | "any" => self.bcx.ins().bor(result, lane),
                "xor" => self.bcx.ins().bxor(result, lane),
                "min" if of.is_signed => self.bcx.ins().smin(result, lane),
                "min" => self.bcx.ins().umin(result, lane),
                "max" if of.is_signed => self.bcx.ins().smax(result, lane),
                "max" => self.bcx.ins().umax(result, lane),
                _ => return Ok(Did::Not),
            };
        }
        if let "all" | "any" = name {
            result = self.bcx.ins().icmp_imm_u(IntCC::NotEqual, result, 0);
        }
        self.give(ask, result)
    }
}
