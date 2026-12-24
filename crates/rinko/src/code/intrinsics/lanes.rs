//! The numbers of a vector, one by one.

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Type, Value};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_type_ir::inherent::IntoKind;

use crate::code::held::{Form, Held};
use crate::code::maker::{Done, Maker};
use crate::code::number::is_signed;
use crate::code::pointer::Pointer;
use crate::code::shape::Shape;
use crate::code::spot::{Spot, SpotForm};
use crate::world::TypeLayout;

/// What a vector is made of.
#[derive(Clone, Debug)]
pub(super) struct Lanes<'db> {
    pub ty: Type,
    pub is_signed: bool,
    pub count: u64,
    pub item: TypeLayout<'db>,
}

impl<'db> Maker<'_, 'db> {
    /// `repr(simd)` is a struct around an array.
    pub(super) fn lanes_of(&self, of: &TypeLayout<'db>) -> Done<Lanes<'db>> {
        let none = || self.refuse_type("a vector as", of);
        if !matches!(of.ty.kind(), TyKind::Adt(..)) {
            return Err(none());
        }
        let array: Ty<'db> = self.world.field_type(of.ty, None, 0)?;
        let TyKind::Array(item, count) = array.kind() else { return Err(none()) };
        let item: TypeLayout<'db> = self.world.layout(item)?;
        let Shape::One(ty) = self.shape(&item) else { return Err(none()) };
        Ok(Lanes { ty, is_signed: is_signed(item.ty), count: self.world.usize_of(count)?, item })
    }

    pub(super) fn read_lanes(&mut self, held: &Held<'db>) -> Done<Vec<Value>> {
        let lanes: Lanes<'db> = self.lanes_of(&held.of)?;
        if let Form::One(vector) = held.form
            && let Some(ty) = lanes.ty.by(lanes.count as u32)
        {
            let vector: Value = self.as_type(vector, ty);
            return Ok((0..lanes.count).map(|lane| self.bcx.ins().extractlane(vector, lane as u8)).collect());
        }
        let start: Pointer = self.in_memory(held)?;
        Ok((0..lanes.count).map(|lane| start.plus(self, lane * u64::from(lanes.ty.bytes())).load(self, lanes.ty)).collect())
    }

    pub(super) fn write_lanes(&mut self, to: &Spot<'db>, values: &[Value]) -> Done<()> {
        let space: Pointer = match to.form {
            SpotForm::At(at) => at,
            _ => self.stack_space(to.of.size_bytes(), to.of.align_bytes())?,
        };
        let mut at: u64 = 0;
        for value in values {
            let part: Pointer = space.plus(self, at);
            part.store(self, *value);
            at += u64::from(self.type_of(*value).bytes());
        }
        match to.form {
            SpotForm::At(_) => Ok(()),
            _ => {
                let held: Held<'db> = self.in_registers(Held::at(space, to.of.clone()));
                self.store(to, &held)
            }
        }
    }

    /// The vectors in registers, when this is one the processor has
    /// instructions for.
    pub(super) fn whole_vectors(&mut self, vectors: &[&Held<'db>]) -> Option<Vec<Value>> {
        let mut values: Vec<Value> = Vec::with_capacity(vectors.len());
        for held in vectors {
            let Form::One(value) = held.form else { return None };
            let lanes: Lanes<'db> = self.lanes_of(&held.of).ok()?;
            let ty: Type = lanes.ty.by(lanes.count as u32)?;
            values.push(self.as_type(value, ty));
        }
        Some(values)
    }

    /// A vector of 16 bytes as the value of this type.
    pub(super) fn store_vector(&mut self, to: &Spot<'db>, vector: Value) -> Done<()> {
        let Shape::One(ty) = self.shape(&to.of) else { return Err(self.refuse_type("a vector as", &to.of)) };
        let vector: Value = self.as_type(vector, ty);
        self.store(to, &Held::one(vector, to.of.clone()))
    }

    /// All bits 1 where the two compare so, and 0 where they do not.
    pub(super) fn lane_mask(&mut self, (int, float): (IntCC, FloatCC), one: Value, other: Value, to: Type) -> Value {
        let is_so: Value = match self.type_of(one).is_float() {
            true => self.bcx.ins().fcmp(float, one, other),
            false => self.bcx.ins().icmp(int, one, other),
        };
        self.bcx.ins().bmask(to, is_so)
    }
}
